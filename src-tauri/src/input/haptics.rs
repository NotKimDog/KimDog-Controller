//! Vibration played through a MOZA base: engine revs, ABS and gear shifts.
//!
//! The base's own firmware (1.2.10.10 or newer) makes the vibration. We only say
//! how fast and how strong, about 60 times a second, so a game keeps full use of
//! force feedback. An effect keeps playing until it is told to stop, so every
//! one that starts is stopped again, including before the port is released.
//!
//! The frame layout is the one documented by the AZOM SimHub plug-in from
//! captures of Pit House.

use crate::{
    state::AppState,
    telemetry::{FeedState, TelemetryStatus},
    wheelbase::apply::Session,
};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tauri::State;

const GROUP: u8 = 0x2d;
const BASE: u8 = 0x13;
const COMMAND: u8 = 0x77;
const SHIFT_LASTS: Duration = Duration::from_millis(120);
/// Assumed when a game reports revs but no limit.
const REDLINE: f64 = 8000.0;

/// The order is the firmware's effect number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Gear,
    Engine,
    Abs,
}

const EFFECTS: [Effect; 3] = [Effect::Gear, Effect::Engine, Effect::Abs];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    pub on: bool,
    /// Percent of the strongest the firmware can play.
    pub strength: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub engine: Channel,
    pub abs: Channel,
    pub gear: Channel,
}

impl Default for Settings {
    fn default() -> Self {
        let channel = |strength| Channel { on: true, strength };
        Self {
            enabled: false,
            engine: channel(20),
            abs: channel(35),
            gear: channel(40),
        }
    }
}

impl Settings {
    fn channel(&self, effect: Effect) -> Channel {
        match effect {
            Effect::Gear => self.gear,
            Effect::Engine => self.engine,
            Effect::Abs => self.abs,
        }
    }

    fn valid(&self) -> bool {
        EFFECTS
            .iter()
            .all(|&effect| self.channel(effect).strength <= 100)
    }
}

pub struct Store {
    pub settings: Settings,
    /// An effect being tried out from the app, and when it was asked for.
    test: Option<(Effect, Instant)>,
    path: PathBuf,
}

impl Store {
    pub fn open(path: PathBuf) -> Self {
        let settings = std::fs::read(&path)
            .ok()
            .and_then(|file| serde_json::from_slice::<Settings>(&file).ok())
            .filter(Settings::valid)
            .unwrap_or_default();
        Self {
            settings,
            test: None,
            path,
        }
    }
}

/// How fast and how strong one effect should play right now.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tone {
    hz: f64,
    /// 0 to 1.
    strength: f64,
}

/// The nine bytes after the command: a zero, the effect, playing, then period,
/// frequency and strength.
fn payload(effect: Effect, tone: Option<Tone>) -> [u8; 9] {
    let mut bytes = [0, effect as u8, 0, 0, 0, 0, 0, 0, 0];
    let Some(tone) = tone else { return bytes };
    let period: u16 = match effect {
        // A shift is a single knock, so its period is a fixed placeholder.
        Effect::Gear => 15,
        Effect::Engine => (1000.0 / tone.hz).floor().clamp(1.0, 65535.0) as u16,
        Effect::Abs => (2000.0 / tone.hz).floor().clamp(1.0, 65535.0) as u16,
    };
    let scaled = |share: f64| (share.clamp(0.0, 1.0) * 65535.0).round() as u16;
    bytes[2] = 1;
    bytes[3..5].copy_from_slice(&period.to_be_bytes());
    bytes[5..7].copy_from_slice(&scaled(tone.hz / 200.0).to_be_bytes());
    bytes[7..9].copy_from_slice(&scaled(tone.strength).to_be_bytes());
    bytes
}

/// Revs as a share of the limit, mapped to a pitch that rises with them.
fn engine_hz(share: f64) -> f64 {
    20.0 + 80.0 * share.clamp(0.0, 1.0)
}

/// The test pattern at `age`: `None` once it is over, `Some(None)` in a gap.
fn test_tone(effect: Effect, age: Duration) -> Option<Option<(f64, f64)>> {
    let ms = age.as_millis();
    match effect {
        Effect::Engine => {
            (ms < 2000).then(|| Some((engine_hz(0.25 + 0.75 * ms as f64 / 2000.0), 1.0)))
        }
        Effect::Abs => (ms < 1000).then_some(Some((30.0, if ms % 160 < 80 { 1.0 } else { 0.2 }))),
        Effect::Gear => (ms < 250).then(|| (!(70..180).contains(&ms)).then_some((100.0, 1.0))),
    }
}

#[derive(Default)]
pub struct Player {
    playing: [bool; 3],
    gear: Option<i8>,
    shifted: Option<Instant>,
    cleared: bool,
}

impl Player {
    /// The frames this moment calls for, including a stop for anything that
    /// has just gone quiet.
    fn frames(
        &mut self,
        settings: &Settings,
        sample: &TelemetryStatus,
        test: Option<(Effect, Instant)>,
        now: Instant,
    ) -> Vec<[u8; 9]> {
        let live = sample.connected && sample.feed_state == FeedState::Connected;
        let gear = sample.gear.filter(|_| live);
        if gear.is_some_and(|gear| gear != 0 && self.gear.is_some_and(|old| old != gear)) {
            self.shifted = Some(now);
        }
        self.gear = gear;

        let driving = |effect| -> Option<(f64, f64)> {
            if !settings.enabled || !settings.channel(effect).on || !live {
                return None;
            }
            match effect {
                Effect::Engine => {
                    let rpm = f64::from(sample.rpm.filter(|&rpm| rpm > 0)?);
                    let limit = sample
                        .max_rpm
                        .filter(|&limit| limit > 100)
                        .map_or(REDLINE, f64::from);
                    Some((engine_hz(rpm / limit), 1.0))
                }
                Effect::Abs => crate::lighting::alerts::abs_active(sample)
                    .unwrap_or(false)
                    .then_some((30.0, 1.0)),
                Effect::Gear => self
                    .shifted
                    .is_some_and(|at| now.saturating_duration_since(at) < SHIFT_LASTS)
                    .then_some((100.0, 1.0)),
            }
        };

        let mut frames = Vec::new();
        for effect in EFFECTS {
            let tried = test
                .filter(|&(tried, _)| tried == effect)
                .and_then(|(_, at)| test_tone(effect, now.saturating_duration_since(at)));
            let strength = f64::from(settings.channel(effect).strength) / 100.0;
            let tone = tried
                .unwrap_or_else(|| driving(effect))
                .filter(|_| strength > 0.0)
                .map(|(hz, share)| Tone {
                    hz,
                    strength: share * strength,
                });
            let was = std::mem::replace(&mut self.playing[effect as usize], tone.is_some());
            if tone.is_some() || was {
                frames.push(payload(effect, tone));
            }
        }
        frames
    }

    fn send<T: Read + Write>(session: &mut Session<T>, frame: &[u8; 9]) -> io::Result<()> {
        session.send(GROUP, BASE, &[COMMAND], frame)
    }

    /// Call on every pass of the loop that holds the base's port.
    pub fn tick<T: Read + Write>(
        &mut self,
        session: &mut Session<T>,
        app: &AppState,
        sample: &TelemetryStatus,
    ) -> io::Result<()> {
        let (settings, test) = {
            let store = app.haptics.read();
            (store.settings, store.test)
        };
        // A run that was killed mid-effect leaves it playing, so stop all once.
        if !self.cleared {
            for effect in EFFECTS {
                Self::send(session, &payload(effect, None))?;
            }
            self.cleared = true;
        }
        for frame in self.frames(&settings, sample, test, Instant::now()) {
            Self::send(session, &frame)?;
        }
        Ok(())
    }

    /// Stops whatever is playing. Call before letting go of the port.
    pub fn silence<T: Read + Write>(&mut self, session: &mut Session<T>) {
        for effect in EFFECTS {
            if std::mem::take(&mut self.playing[effect as usize]) {
                if let Err(error) = Self::send(session, &payload(effect, None)) {
                    tracing::warn!("Could not stop a vibration effect: {error}");
                }
            }
        }
    }
}

#[tauri::command]
pub fn get_haptics(state: State<'_, Arc<AppState>>) -> Settings {
    state.haptics.read().settings
}

#[tauri::command]
pub fn set_haptics(state: State<'_, Arc<AppState>>, settings: Settings) -> Result<(), String> {
    state.onboarding.read().require_complete()?;
    if !settings.valid() {
        return Err("Strength goes from 0 to 100%.".into());
    }
    let mut store = state.haptics.write();
    let bytes = serde_json::to_vec_pretty(&settings).map_err(|error| error.to_string())?;
    crate::presets::atomic_save(&store.path, &bytes)
        .map_err(|error| format!("Could not save the vibration settings: {error}"))?;
    store.settings = settings;
    Ok(())
}

#[tauri::command]
pub fn test_haptic(state: State<'_, Arc<AppState>>, effect: Effect) -> Result<(), String> {
    state.onboarding.read().require_complete()?;
    if !state
        .wheel_serial_open
        .load(std::sync::atomic::Ordering::Acquire)
    {
        return Err(
            "KimDog Controller is not connected to a MOZA base. Plug it in and close Pit House."
                .into(),
        );
    }
    state.haptics.write().test = Some((effect, Instant::now()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full(effect: Effect, hz: f64, strength: f64) -> Vec<u8> {
        let mut body = vec![COMMAND];
        body.extend(payload(effect, Some(Tone { hz, strength })));
        crate::devices::protocol::encode(GROUP, BASE, &body).unwrap()
    }

    #[test]
    fn frames_match_the_captured_ones() {
        assert_eq!(
            full(Effect::Gear, 100.0, 1.0),
            [0x7e, 0x0a, 0x2d, 0x13, 0x77, 0, 0, 1, 0, 0x0f, 0x80, 0, 0xff, 0xff, 0xda]
        );
        assert_eq!(
            payload(
                Effect::Engine,
                Some(Tone {
                    hz: 100.0,
                    strength: 0.5
                })
            ),
            [0, 1, 1, 0, 0x0a, 0x80, 0, 0x80, 0]
        );
        assert_eq!(
            payload(
                Effect::Abs,
                Some(Tone {
                    hz: 30.0,
                    strength: 1.0
                })
            ),
            [0, 2, 1, 0, 0x42, 0x26, 0x66, 0xff, 0xff]
        );
        assert_eq!(payload(Effect::Abs, None), [0, 2, 0, 0, 0, 0, 0, 0, 0]);
    }

    fn driving(rpm: u32, gear: i8) -> TelemetryStatus {
        let mut sample = TelemetryStatus::default_status();
        sample.connected = true;
        sample.feed_state = FeedState::Connected;
        sample.rpm = Some(rpm);
        sample.gear = Some(gear);
        sample
    }

    fn effects(frames: &[[u8; 9]]) -> Vec<(u8, u8)> {
        frames.iter().map(|frame| (frame[1], frame[2])).collect()
    }

    #[test]
    fn everything_that_starts_is_stopped_once() {
        let mut settings = Settings {
            enabled: true,
            ..Settings::default()
        };
        let mut player = Player::default();
        let start = Instant::now();
        let mut at = |settings: &Settings, sample: &TelemetryStatus, ms| {
            effects(&player.frames(settings, sample, None, start + Duration::from_millis(ms)))
        };
        assert_eq!(at(&settings, &driving(3000, 2), 0), [(1, 1)]);
        // A shift knocks, then stops.
        assert_eq!(at(&settings, &driving(3000, 3), 20), [(0, 1), (1, 1)]);
        assert_eq!(at(&settings, &driving(3000, 3), 200), [(0, 0), (1, 1)]);
        // The game goes away.
        let gone = TelemetryStatus::default_status();
        assert_eq!(at(&settings, &gone, 220), [(1, 0)]);
        assert!(at(&settings, &gone, 240).is_empty());
        settings.enabled = false;
        assert!(at(&settings, &driving(3000, 4), 260).is_empty());
    }

    #[test]
    fn a_test_plays_without_a_game_and_ends() {
        let settings = Settings::default();
        let mut player = Player::default();
        let start = Instant::now();
        let quiet = TelemetryStatus::default_status();
        let test = Some((Effect::Abs, start));
        let mut at = |ms| {
            effects(&player.frames(&settings, &quiet, test, start + Duration::from_millis(ms)))
        };
        assert_eq!(at(0), [(2, 1)]);
        assert_eq!(at(1200), [(2, 0)]);
        assert!(at(1300).is_empty());
    }
}
