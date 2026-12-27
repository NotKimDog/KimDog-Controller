//! What was driven: for how long, how far, the laps and how hot the base got.
//!
//! Everything comes from the running game's own telemetry and the base's own
//! readings, and stays in one file in Documents. A lap time only counts when the
//! lap was finished while this was watching.

use crate::{state::AppState, telemetry::FeedState, telemetry::TelemetryStatus};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};

/// A game that goes quiet for longer than this has finished that drive.
const IDLE_ENDS: i64 = 5 * 60 * 1000;
/// Shorter than this, with no lap, was a menu or a quick look.
const WORTH_KEEPING: f64 = 30.0;
const MOST_KEPT: usize = 2000;
const SAVE_EVERY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Drive {
    /// When it began, in milliseconds since 1970. Also tells drives apart.
    pub started: i64,
    pub ended: i64,
    pub game: String,
    pub car: String,
    pub track: String,
    pub moving_seconds: f64,
    pub distance_km: f64,
    pub top_kmh: f32,
    pub laps: u32,
    pub best_lap_seconds: Option<f32>,
    /// Degrees Celsius: motor, power stage, controller.
    pub peak_motor: Option<f32>,
    pub peak_mosfet: Option<f32>,
    pub peak_mcu: Option<f32>,
}

/// One look at the game and the base.
#[derive(Debug, Default, Clone)]
struct Frame {
    game: String,
    car: String,
    track: String,
    sequence: Option<u64>,
    speed_kmh: Option<f32>,
    last_lap: Option<f32>,
    lap_invalid: bool,
    /// Controller, power stage, motor.
    temperatures: [Option<f32>; 3],
}

struct Live {
    drive: Drive,
    looked: i64,
    sequence: Option<u64>,
    last_lap: f32,
    lap_spoilt: bool,
}

pub struct History {
    path: PathBuf,
    /// Oldest first.
    past: Vec<Drive>,
    live: Option<Live>,
    /// Deleted drives, remembered so the account's copy cannot bring them back.
    removed: BTreeSet<i64>,
    unsaved: bool,
}

fn removed_file(path: &Path) -> PathBuf {
    path.with_file_name("drive-history-removed.json")
}

impl History {
    pub fn open(documents: &Path) -> Self {
        let path = documents.join("KimDog Controller/drive-history.json");
        let past = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                // Kept aside rather than written over.
                tracing::warn!("Could not read drive history: {error}");
                let _ = std::fs::rename(&path, path.with_extension("unreadable.json"));
                Vec::new()
            }),
            Err(_) => Vec::new(),
        };
        let removed = std::fs::read(removed_file(&path))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            past,
            live: None,
            removed,
            unsaved: false,
        }
    }

    /// Newest first, with the drive still going on in front.
    pub fn drives(&self) -> Vec<Drive> {
        self.live
            .iter()
            .map(|live| &live.drive)
            .filter(|drive| worth_keeping(drive))
            .chain(self.past.iter().rev())
            .cloned()
            .collect()
    }

    pub fn remove(&mut self, started: Option<i64>) {
        match started {
            Some(started) => {
                self.removed.insert(started);
                self.past.retain(|drive| drive.started != started);
                self.live.take_if(|live| live.drive.started == started);
            }
            None => {
                let all = self.past.iter().map(|drive| drive.started);
                self.removed.extend(all);
                self.removed
                    .extend(self.live.iter().map(|live| live.drive.started));
                self.past.clear();
                self.live = None;
            }
        }
        self.unsaved = true;
    }

    /// Takes in what the account holds and returns what it is missing:
    /// finished drives, and deletions.
    fn merge(&mut self, theirs: Vec<Drive>, gone: &[i64]) -> (Vec<Drive>, Vec<i64>) {
        let known: BTreeSet<i64> = theirs.iter().map(|drive| drive.started).collect();
        let before = self.past.len();
        self.past.retain(|drive| !gone.contains(&drive.started));
        self.unsaved |= before != self.past.len();
        let missing = self
            .past
            .iter()
            .filter(|drive| !known.contains(&drive.started))
            .cloned()
            .collect();
        let mine: BTreeSet<i64> = self.past.iter().map(|drive| drive.started).collect();
        for drive in theirs {
            if !mine.contains(&drive.started) && !self.removed.contains(&drive.started) {
                self.past.push(drive);
                self.unsaved = true;
            }
        }
        self.past.sort_by_key(|drive| drive.started);
        let extra = self.past.len().saturating_sub(MOST_KEPT);
        self.past.drain(..extra);
        let deleted = self
            .removed
            .iter()
            .copied()
            .filter(|started| !gone.contains(started))
            .collect();
        (missing, deleted)
    }

    fn finish(&mut self) {
        let Some(live) = self.live.take() else { return };
        if worth_keeping(&live.drive) {
            self.past.push(live.drive);
            let extra = self.past.len().saturating_sub(MOST_KEPT);
            self.past.drain(..extra);
            self.unsaved = true;
        }
    }

    /// `frame` is nothing while no game is sending.
    fn look(&mut self, now: i64, frame: Option<&Frame>) {
        let Some(frame) = frame else {
            if self
                .live
                .as_ref()
                .is_some_and(|live| now - live.looked > IDLE_ENDS)
            {
                self.finish();
            }
            return;
        };
        // A new game, car or track is a new drive. A name not sent yet is not a change.
        let differs =
            |before: &str, after: &str| !after.is_empty() && !before.is_empty() && before != after;
        if self.live.as_ref().is_some_and(|live| {
            live.drive.game != frame.game
                || differs(&live.drive.car, &frame.car)
                || differs(&live.drive.track, &frame.track)
                || now - live.looked > IDLE_ENDS
        }) {
            self.finish();
        }
        let live = self.live.get_or_insert_with(|| Live {
            drive: Drive {
                started: now,
                ended: now,
                game: frame.game.clone(),
                ..Drive::default()
            },
            looked: now,
            sequence: None,
            // Whatever is showing at the start was driven before.
            last_lap: frame.last_lap.unwrap_or(0.0),
            lap_spoilt: false,
        });
        let seconds = ((now - live.looked).max(0) as f64 / 1000.0).min(2.0);
        // The same numbered packet again means the game is paused.
        let fresh = frame.sequence.is_none() || frame.sequence != live.sequence;
        live.looked = now;
        live.sequence = frame.sequence;
        let drive = &mut live.drive;
        if drive.car.is_empty() {
            drive.car.clone_from(&frame.car);
        }
        if drive.track.is_empty() {
            drive.track.clone_from(&frame.track);
        }
        if let Some(speed) = frame
            .speed_kmh
            .filter(|speed| (1.0..1500.0).contains(speed))
        {
            if fresh {
                drive.ended = now;
                drive.moving_seconds += seconds;
                drive.distance_km += f64::from(speed) * seconds / 3600.0;
                drive.top_kmh = drive.top_kmh.max(speed);
                self.unsaved = true;
            }
        }
        for (peak, reading) in [
            &mut drive.peak_mcu,
            &mut drive.peak_mosfet,
            &mut drive.peak_motor,
        ]
        .into_iter()
        .zip(frame.temperatures)
        {
            if let Some(reading) = reading {
                *peak = Some(peak.map_or(reading, |peak| peak.max(reading)));
            }
        }
        live.lap_spoilt |= frame.lap_invalid;
        if let Some(lap) = frame.last_lap {
            if (lap - live.last_lap).abs() > 0.0005 {
                // Games use zero, minus one or a huge number for "no time yet".
                if (10.0..3600.0).contains(&lap) {
                    drive.laps += 1;
                    if !live.lap_spoilt {
                        drive.best_lap_seconds =
                            Some(drive.best_lap_seconds.map_or(lap, |best| best.min(lap)));
                    }
                    drive.ended = now;
                    live.lap_spoilt = frame.lap_invalid;
                    self.unsaved = true;
                }
                live.last_lap = lap;
            }
        }
    }

    fn save(&mut self) {
        if !self.unsaved {
            return;
        }
        if let Ok(bytes) = serde_json::to_vec(&self.removed) {
            if let Err(error) = crate::presets::atomic_save(&removed_file(&self.path), &bytes) {
                tracing::warn!("Could not save deleted drives: {error}");
            }
        }
        let drives: Vec<&Drive> = self
            .past
            .iter()
            .chain(
                self.live
                    .iter()
                    .map(|live| &live.drive)
                    .filter(|drive| worth_keeping(drive)),
            )
            .collect();
        match serde_json::to_vec(&drives)
            .map_err(std::io::Error::other)
            .and_then(|bytes| crate::presets::atomic_save(&self.path, &bytes))
        {
            Ok(()) => self.unsaved = false,
            Err(error) => tracing::warn!("Could not save drive history: {error}"),
        }
    }
}

fn worth_keeping(drive: &Drive) -> bool {
    drive.laps > 0 || drive.moving_seconds >= WORTH_KEEPING
}

fn frame(status: &TelemetryStatus, temperatures: [Option<f32>; 3]) -> Option<Frame> {
    if status.feed_state != FeedState::Connected {
        return None;
    }
    let named = |keys: &[&str]| {
        keys.iter()
            .find_map(|&key| status.metadata.get(key))
            .map(|value| value.trim().to_string())
            .unwrap_or_default()
    };
    let value = |keys: &[&str]| keys.iter().find_map(|&key| status.extra.get(key).copied());
    let mut track = named(&["Track", "Track location"]);
    let layout = named(&["Track configuration", "Track variation"]);
    if !track.is_empty() && !layout.is_empty() {
        track = format!("{track} ({layout})");
    }
    Some(Frame {
        game: status.active_game.clone()?,
        car: named(&["Car model", "Car name"]),
        track,
        sequence: status.source_sequence,
        speed_kmh: status.speed_kmh,
        last_lap: value(&["Last lap time (s)", "Last lap time", "Last stage time (s)"]).or_else(
            || {
                status
                    .native_channels
                    .iter()
                    .find(|channel| channel.id == "LapLastLapTime")
                    .map(|channel| channel.value as f32)
            },
        ),
        lap_invalid: value(&["Lap invalid", "Lap invalidated"]).is_some_and(|flag| flag > 0.0),
        temperatures,
    })
}

pub fn start(state: &Arc<AppState>) {
    let state = state.clone();
    std::thread::spawn(move || {
        let mut saved = Instant::now();
        while !state.rgb_stop.load(Ordering::Acquire) {
            let temperatures = {
                let health = state.base_health.read();
                match health.at {
                    Some(at) if at.elapsed() < Duration::from_secs(5) => health.temperatures,
                    _ => [None; 3],
                }
            };
            let frame = frame(&state.telemetry.read(), temperatures);
            let mut history = state.drive_history.lock();
            history.look(chrono::Utc::now().timestamp_millis(), frame.as_ref());
            if saved.elapsed() >= SAVE_EVERY {
                history.save();
                saved = Instant::now();
            }
            drop(history);
            std::thread::sleep(Duration::from_millis(100));
        }
        let mut history = state.drive_history.lock();
        history.finish();
        history.save();
    });
}

/// Brings this PC and the account to the same drive history. Does nothing when
/// signed out.
pub async fn sync(state: &AppState, account: &crate::account::Account) -> Result<(), String> {
    let Some(reply) = account.cloud_drives().await? else {
        return Ok(());
    };
    let theirs: Vec<Drive> = serde_json::from_value(reply["drives"].clone())
        .map_err(|_| "The website returned an invalid drive history.")?;
    let gone: Vec<i64> = serde_json::from_value(reply["removed"].clone())
        .map_err(|_| "The website returned an invalid drive history.")?;
    let (missing, deleted) = {
        let mut history = state.drive_history.lock();
        let found = history.merge(theirs, &gone);
        history.save();
        found
    };
    if missing.is_empty() && deleted.is_empty() {
        return Ok(());
    }
    // The website takes a hundred drives at a time.
    let mut batches: Vec<&[Drive]> = missing.chunks(100).collect();
    if batches.is_empty() {
        batches.push(&[]);
    }
    for (index, drives) in batches.into_iter().enumerate() {
        let removed: &[i64] = if index == 0 { &deleted } else { &[] };
        account
            .save_cloud_drives(serde_json::json!({"drives": drives, "removed": removed}))
            .await?;
    }
    Ok(())
}

/// Saves a removal straight away.
pub fn remove(state: &AppState, started: Option<i64>) {
    let mut history = state.drive_history.lock();
    history.remove(started);
    history.save();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history() -> History {
        History {
            path: PathBuf::new(),
            past: Vec::new(),
            live: None,
            removed: BTreeSet::new(),
            unsaved: false,
        }
    }

    fn at(speed: f32, sequence: u64, last_lap: f32) -> Frame {
        Frame {
            game: "Game".into(),
            car: "Car".into(),
            track: "Track".into(),
            sequence: Some(sequence),
            speed_kmh: Some(speed),
            last_lap: Some(last_lap),
            temperatures: [Some(30.0), None, Some(40.0)],
            ..Frame::default()
        }
    }

    #[test]
    fn adds_up_distance_and_time() {
        let mut history = history();
        for second in 0..=60 {
            history.look(second * 1000, Some(&at(120.0, second as u64, 0.0)));
        }
        let drive = history.drives()[0].clone();
        assert_eq!(drive.moving_seconds, 60.0);
        assert!((drive.distance_km - 2.0).abs() < 1e-9);
        assert_eq!(drive.top_kmh, 120.0);
        assert_eq!((drive.peak_motor, drive.peak_mosfet), (Some(40.0), None));
    }

    #[test]
    fn a_paused_game_adds_nothing() {
        let mut history = history();
        for second in 0..100 {
            history.look(second * 1000, Some(&at(100.0, 7, 0.0)));
        }
        assert!(history.drives().is_empty());
    }

    #[test]
    fn counts_only_laps_finished_while_watching() {
        let mut history = history();
        // A time already on show was set earlier.
        history.look(0, Some(&at(100.0, 1, 80.0)));
        history.look(1000, Some(&at(100.0, 2, 80.0)));
        assert!(history.drives().is_empty());
        history.look(2000, Some(&at(100.0, 3, 92.5)));
        history.look(3000, Some(&at(100.0, 4, 91.0)));
        let spoilt = Frame {
            lap_invalid: true,
            ..at(100.0, 5, 91.0)
        };
        history.look(4000, Some(&spoilt));
        history.look(5000, Some(&at(100.0, 6, 60.0)));
        let drive = &history.drives()[0];
        assert_eq!((drive.laps, drive.best_lap_seconds), (3, Some(91.0)));
    }

    #[test]
    fn two_pcs_end_up_with_the_same_drives() {
        let drive = |started| Drive {
            started,
            ..Drive::default()
        };
        let mut history = history();
        history.past = vec![drive(1), drive(2), drive(3)];
        history.remove(Some(3));
        // The account has 2 and 4, and another PC deleted 1.
        let (missing, deleted) = history.merge(vec![drive(2), drive(4), drive(3)], &[1]);
        assert!(missing.is_empty());
        assert_eq!(deleted, [3]);
        let held: Vec<_> = history.past.iter().map(|drive| drive.started).collect();
        assert_eq!(held, [2, 4]);
    }

    #[test]
    fn a_new_car_or_a_long_quiet_ends_the_drive() {
        let mut history = history();
        for second in 0..40 {
            history.look(second * 1000, Some(&at(50.0, second as u64, 0.0)));
        }
        let other = Frame {
            car: "Another".into(),
            ..at(50.0, 100, 0.0)
        };
        history.look(40_000, Some(&other));
        assert_eq!(
            (history.past.len(), history.past[0].car.as_str()),
            (1, "Car")
        );
        history.look(40_000 + IDLE_ENDS + 1, None);
        // Too short to keep.
        assert!(history.live.is_none());
        assert_eq!(history.drives().len(), 1);
        history.remove(Some(history.past[0].started));
        assert!(history.drives().is_empty());
    }
}
