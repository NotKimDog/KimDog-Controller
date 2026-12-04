mod f1;
mod games;
#[cfg(test)]
use games::decode_scs;
pub mod install;

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedState {
    Unavailable,
    Idle,
    Waiting,
    Connected,
    Weak,
    Lost,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryStatus {
    pub engine_ready: bool,
    pub active_game: Option<String>,
    pub connected: bool,
    pub feed_state: FeedState,
    pub rpm: Option<u32>,
    pub max_rpm: Option<u32>,
    pub speed_kmh: Option<f32>,
    pub gear: Option<i8>,
    pub left: bool,
    pub right: bool,
    pub selectors: [Option<bool>; 2],
    pub turns: Option<(bool, bool)>,
    pub truck_lights: Option<u8>,
    pub truck_wipers: Option<bool>,
    pub note: String,
    pub supported_games: Vec<SupportedGame>,
    pub setup: Option<SetupGuide>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportedGame {
    pub id: String,
    pub name: String,
    pub status: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupGuide {
    pub game: String,
    pub steps: Vec<String>,
}

fn udp_setup(game: &str, year: u16) -> SetupGuide {
    SetupGuide {
        game: game.into(),
        steps: vec![
            "In the game, open Settings > Telemetry Settings.".into(),
            "Turn UDP Telemetry on and UDP Broadcast Mode off.".into(),
            "Set UDP IP Address to 127.0.0.1 and UDP Port to 20777.".into(),
            format!("Set UDP Format to {year}, then start a driving session."),
        ],
    }
}

#[derive(Clone, Default)]
struct Sample {
    sequence: u64,
    rpm: Option<u32>,
    max_rpm: Option<u32>,
    speed_kmh: Option<f32>,
    gear: Option<i8>,
    left: bool,
    right: bool,
    selectors: [Option<bool>; 2],
    turns: Option<(bool, bool)>,
    truck_lights: Option<u8>,
    truck_wipers: Option<bool>,
}

impl TelemetryStatus {
    pub(crate) fn expects_feed(&self) -> bool {
        self.engine_ready && self.active_game.as_deref().is_some_and(supports_game)
    }

    fn without_feed(game: Option<&String>) -> Self {
        let mut status = Self::default_status();
        if let Some(game) = game {
            status.active_game = Some(game.clone());
            status.feed_state = FeedState::Unavailable;
            status.note = if status
                .supported_games
                .iter()
                .any(|entry| entry.name == *game)
            {
                format!("Telemetry is unavailable on this platform for {game}")
            } else {
                format!("No telemetry integration for {game}")
            };
        }
        status
    }

    pub fn default_status() -> Self {
        Self {
            engine_ready: true,
            active_game: None,
            connected: false,
            feed_state: FeedState::Idle,
            rpm: None,
            max_rpm: None,
            speed_kmh: None,
            gear: None,
            left: false,
            right: false,
            selectors: [None; 2],
            turns: None,
            truck_lights: None,
            truck_wipers: None,
            note: if cfg!(windows) {
                "Waiting for a game"
            } else {
                "Waiting for a game with UDP telemetry"
            }
            .into(),
            supported_games: supported_games(),
            setup: None,
        }
    }
}

pub fn supported_games() -> Vec<SupportedGame> {
    [
        (
            "ats",
            "American Truck Simulator",
            "Requires the KimDog SCS telemetry plug-in",
            true,
        ),
        (
            "ets2",
            "Euro Truck Simulator 2",
            "Requires the KimDog SCS telemetry plug-in",
            true,
        ),
        (
            "ac",
            "Assetto Corsa",
            "Built-in shared memory during a driving session",
            true,
        ),
        (
            "ac-evo",
            "Assetto Corsa Evo",
            "Built-in shared memory during a driving session",
            true,
        ),
        (
            "acc",
            "Assetto Corsa Competizione",
            "Built-in shared memory during a driving session",
            true,
        ),
        (
            "ac-rally",
            "Assetto Corsa Rally",
            "Built-in shared memory during a rally stage",
            true,
        ),
        (
            "iracing",
            "iRacing",
            "Built-in iRacing SDK shared memory during a driving session",
            true,
        ),
        (
            "raceroom",
            "RaceRoom Racing Experience",
            "Built-in shared memory API 3.5",
            true,
        ),
        (
            "fs22",
            "Farming Simulator 22",
            "Requires the MOZA telemetry mod",
            true,
        ),
        (
            "fs25",
            "Farming Simulator 25",
            "Requires the MOZA telemetry mod",
            true,
        ),
    ]
    .into_iter()
    .map(|(id, name, notes, ready)| SupportedGame {
        id: id.into(),
        name: name.into(),
        status: if cfg!(windows) && ready {
            "available"
        } else {
            "pending port"
        }
        .into(),
        notes: notes.into(),
    })
    .chain(
        games::F1
            .iter()
            .map(|&(name, f1::Format { year, .. })| SupportedGame {
                id: format!("f1-{year}"),
                name: name.into(),
                status: "available".into(),
                notes: format!("Enable UDP Telemetry to 127.0.0.1:20777 with UDP Format {year}."),
            }),
    )
    .collect()
}

#[cfg(windows)]
mod mapping {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> *mut c_void;
        fn MapViewOfFile(
            handle: *mut c_void,
            access: u32,
            high: u32,
            low: u32,
            length: usize,
        ) -> *const u8;
        fn UnmapViewOfFile(address: *const u8) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    pub fn read(name: &str, length: usize) -> Option<Vec<u8>> {
        read_range(name, 0, length)
    }

    pub fn read_range(name: &str, offset: usize, length: usize) -> Option<Vec<u8>> {
        let end = offset.checked_add(length)?;
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        unsafe {
            let handle = OpenFileMappingW(4, 0, wide.as_ptr());
            if handle.is_null() {
                return None;
            }
            let view = MapViewOfFile(handle, 4, 0, 0, end);
            let result = if view.is_null() {
                None
            } else {
                // The game owns this memory. Reject observed changes during the copy.
                let copy = || {
                    (offset..end)
                        .map(|i| view.add(i).read_volatile())
                        .collect::<Vec<_>>()
                };
                let first = copy();
                let second = copy();
                UnmapViewOfFile(view);
                (first == second).then_some(first)
            };
            CloseHandle(handle);
            result
        }
    }
}

#[cfg(not(windows))]
mod mapping {
    pub fn read(_: &str, _: usize) -> Option<Vec<u8>> {
        None
    }
    pub fn read_range(_: &str, _: usize, _: usize) -> Option<Vec<u8>> {
        None
    }
}

fn bytes<const N: usize>(data: &[u8], offset: usize) -> [u8; N] {
    data[offset..offset + N]
        .try_into()
        .expect("bounded telemetry frame")
}
fn int(data: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(bytes(data, offset))
}
fn float(data: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(bytes(data, offset))
}
fn rpm(value: f32) -> Option<u32> {
    (0.0..=50000.0)
        .contains(&value)
        .then(|| value.round() as u32)
}
fn speed(value: f32) -> Option<f32> {
    value.is_finite().then(|| value.abs() * 3.6)
}
fn gear(value: i32) -> Option<i8> {
    (-32..=32).contains(&value).then_some(value as i8)
}

pub fn start(app: &Arc<crate::state::AppState>, handle: tauri::AppHandle) {
    let weak = Arc::downgrade(app);
    std::thread::spawn(move || monitor(weak, handle));
    #[cfg(windows)]
    {
        let weak = Arc::downgrade(app);
        tauri::async_runtime::spawn(farming(weak));
    }
}

pub fn supports_game(name: &str) -> bool {
    f1::format(name).is_some()
        || (cfg!(windows)
            && matches!(
                name,
                "American Truck Simulator"
                    | "Euro Truck Simulator 2"
                    | "Assetto Corsa"
                    | "Assetto Corsa Rally"
                    | "Assetto Corsa Evo"
                    | "Assetto Corsa Competizione"
                    | "iRacing"
                    | "RaceRoom Racing Experience"
                    | "Farming Simulator 22"
                    | "Farming Simulator 25"
            ))
}

fn freshness(last: Option<Instant>, now: Instant) -> FeedState {
    let Some(last) = last else {
        return FeedState::Waiting;
    };
    let age = now.saturating_duration_since(last);
    if age < Duration::from_millis(350) {
        FeedState::Connected
    } else if age < Duration::from_secs(2) {
        FeedState::Weak
    } else {
        FeedState::Lost
    }
}

fn feed_status(
    name: &str,
    waiting_note: &str,
    last: Option<&(Instant, Sample)>,
    now: Instant,
) -> TelemetryStatus {
    let mut status = TelemetryStatus::default_status();
    status.active_game = Some(name.into());
    status.feed_state = freshness(last.map(|(received, _)| *received), now);
    match status.feed_state {
        FeedState::Connected => {
            if let Some((_, sample)) = last {
                update(&mut status, sample);
            }
        }
        FeedState::Weak => status.note = "Telemetry interrupted · waiting for fresh frames".into(),
        FeedState::Lost => status.note = "Telemetry feed lost · still listening".into(),
        _ => status.note = waiting_note.into(),
    }
    status
}

#[cfg(windows)]
fn selected_game(state: &crate::state::AppState) -> Option<String> {
    state
        .presets
        .read()
        .running_games
        .iter()
        .find(|name| supports_game(name))
        .cloned()
}

fn monitor(app: Weak<crate::state::AppState>, handle: tauri::AppHandle) {
    let mut previous = None;
    let mut sequence = None;
    let mut last = None;
    let mut f1_receiver = None;
    let mut changed_at = Instant::now();
    let mut running_notified = std::collections::HashSet::new();
    while let Some(state) = app.upgrade() {
        if state.rgb_stop.load(std::sync::atomic::Ordering::Acquire) {
            return;
        }
        let games = state.presets.read().running_games.clone();
        running_notified.retain(|name| games.contains(name));
        let source = games.iter().find(|name| supports_game(name));
        if source != previous.as_ref() {
            previous = source.cloned();
            sequence = None;
            last = None;
            f1_receiver = None;
            changed_at = Instant::now();
            games::reset_iracing();
        }
        let f1_format = source.and_then(|name| f1::format(name));
        match (source, f1_format) {
            (Some(name), Some(format)) => {
                let now = Instant::now();
                let receiver = f1_receiver.get_or_insert_with(f1::Receiver::new);
                let waiting =
                    "Enable F1 UDP Telemetry to 127.0.0.1:20777 in the game's telemetry settings.";
                let mut status = match receiver.read(format, now) {
                    Ok(sample) => {
                        if let Some(sample) = sample {
                            last = Some((now, sample));
                        }
                        feed_status(name, waiting, last.as_ref(), now)
                    }
                    Err(error) => {
                        let mut status = feed_status(name, error, None, now);
                        status.feed_state = FeedState::Unavailable;
                        status
                    }
                };
                if last.is_none() && changed_at.elapsed() >= Duration::from_secs(3) {
                    let guide = udp_setup(name, format.year);
                    if running_notified.insert(name.clone()) {
                        request_setup_notification(&handle, &guide);
                    }
                    status.setup = Some(guide);
                }
                *state.telemetry.write() = status;
            }
            (Some(name), None) if cfg!(windows) && games::is_farming(name) => {}
            (Some(name), None) if cfg!(windows) => {
                let now = Instant::now();
                let ambiguous = games::uses_shared_assetto_tags(name)
                    && games
                        .iter()
                        .filter(|game| games::uses_shared_assetto_tags(game))
                        .take(2)
                        .count()
                        > 1;
                if ambiguous {
                    last = None;
                    sequence = None;
                } else if let Some(sample) = games::read_shared_memory(name) {
                    if sequence
                        .replace(sample.sequence)
                        .is_some_and(|old| old != sample.sequence)
                    {
                        last = Some((now, sample));
                    }
                }
                *state.telemetry.write() = feed_status(
                    name,
                    if ambiguous {
                        "Close the other Assetto Corsa game using the same shared memory."
                    } else {
                        "Waiting for a live driving session and telemetry feed"
                    },
                    last.as_ref(),
                    now,
                );
            }
            _ => {
                *state.telemetry.write() = TelemetryStatus::without_feed(games.first());
            }
        }
        let interval = if source.is_some() { 16 } else { 100 };
        drop(state);
        std::thread::sleep(Duration::from_millis(interval));
    }
}

fn request_setup_notification(handle: &tauri::AppHandle, guide: &SetupGuide) {
    #[cfg(windows)]
    {
        use tauri_plugin_notification::NotificationExt;
        let notification = handle
            .notification()
            .builder()
            .title(format!("{} telemetry setup", guide.game))
            .body(guide.steps.join("\n"));
        if let Err(error) = notification.show() {
            tracing::warn!("Could not show telemetry setup notification: {error}");
        }
    }
    #[cfg(not(windows))]
    let _ = (handle, guide);
}

fn update(status: &mut TelemetryStatus, sample: &Sample) {
    status.connected = true;
    status.note = "Receiving live game telemetry".into();
    status.rpm = sample.rpm;
    status.max_rpm = sample.max_rpm;
    status.speed_kmh = sample.speed_kmh;
    status.gear = sample.gear;
    status.left = sample.left;
    status.right = sample.right;
    status.selectors = sample.selectors;
    status.turns = sample.turns;
    status.truck_lights = sample.truck_lights;
    status.truck_wipers = sample.truck_wipers;
}

#[cfg(windows)]
#[derive(Default)]
struct FarmingFrames {
    buffer: Vec<u8>,
    previous_physics: Option<f64>,
}

#[cfg(windows)]
impl FarmingFrames {
    fn mark_disconnected(last: &mut Option<(Instant, Sample)>, now: Instant) {
        if let Some((received, _)) = last {
            if let Some(weak_since) = now.checked_sub(Duration::from_millis(350)) {
                *received = (*received).min(weak_since);
            }
        }
    }

    fn push(&mut self, chunk: &[u8], last: &mut Option<(Instant, Sample)>) -> bool {
        self.buffer.extend_from_slice(chunk);
        if self.buffer.len() > 1_048_576 {
            return false;
        }
        let mut frames =
            serde_json::Deserializer::from_slice(&self.buffer).into_iter::<serde_json::Value>();
        let mut malformed = false;
        while let Some(frame) = frames.next() {
            let data = match frame {
                Ok(data) => data,
                Err(error) => {
                    malformed = !error.is_eof();
                    break;
                }
            };
            if !data["isInVehicle"].is_boolean() && !data["currentPhysicsTime"].is_number() {
                continue;
            }
            let physics = data["currentPhysicsTime"].as_f64();
            if physics.is_some() && physics == self.previous_physics {
                continue;
            }
            self.previous_physics = physics;
            let mut sample = Sample::default();
            if data["isInVehicle"].as_bool() == Some(true) {
                sample.left = data["leftTurnIndicator"].as_bool() == Some(true);
                sample.right = data["rightTurnIndicator"].as_bool() == Some(true);
                if data["isMotorStarted"].as_bool() != Some(false) {
                    sample.rpm = data["Rpm"].as_f64().and_then(|value| rpm(value as f32));
                    sample.max_rpm = data["maxRpm"]
                        .as_f64()
                        .and_then(|value| rpm(value as f32))
                        .filter(|r| *r >= 500);
                    sample.gear = data["gear"]
                        .as_i64()
                        .and_then(|value| i32::try_from(value).ok())
                        .and_then(gear);
                }
            }
            *last = Some((Instant::now(), sample));
        }
        if malformed {
            return false;
        }
        self.buffer.drain(..frames.byte_offset());
        true
    }
}

#[cfg(windows)]
async fn farming(app: Weak<crate::state::AppState>) {
    use tokio::{
        io::AsyncReadExt,
        net::windows::named_pipe::ServerOptions,
        time::{sleep, timeout},
    };
    let active = |state: &crate::state::AppState| {
        if state.rgb_stop.load(std::sync::atomic::Ordering::Acquire) {
            return None;
        }
        selected_game(state).filter(|name| games::is_farming(name))
    };
    let mut previous_game = None;
    let mut last = None;
    let publish = |state: &crate::state::AppState, name: &str, last: Option<&(Instant, Sample)>| {
        if active(state).as_deref() == Some(name) {
            *state.telemetry.write() = feed_status(
                name,
                "Waiting for the MOZA farming telemetry mod",
                last,
                Instant::now(),
            );
        }
    };
    while let Some(state) = app.upgrade() {
        if state.rgb_stop.load(std::sync::atomic::Ordering::Acquire) {
            return;
        }
        let Some(name) = active(&state) else {
            previous_game = None;
            last = None;
            drop(state);
            sleep(Duration::from_millis(200)).await;
            continue;
        };
        if previous_game.as_ref() != Some(&name) {
            previous_game = Some(name.clone());
            last = None;
        }
        publish(&state, &name, last.as_ref());
        drop(state);
        if let Ok(mut pipe) = ServerOptions::new()
            .access_outbound(false)
            .reject_remote_clients(true)
            .first_pipe_instance(true)
            .create(r"\\.\pipe\MozaTelemetry")
        {
            let connected = loop {
                match timeout(Duration::from_millis(200), pipe.connect()).await {
                    Ok(result) => break result.is_ok(),
                    Err(_) => {
                        let Some(state) = app.upgrade() else {
                            return;
                        };
                        if active(&state).as_deref() != Some(&name) {
                            break false;
                        }
                        publish(&state, &name, last.as_ref());
                    }
                }
            };
            if !connected {
                sleep(Duration::from_millis(200)).await;
                continue;
            }
            let mut frames = FarmingFrames::default();
            let mut chunk = [0; 4096];
            while let Some(state) = app.upgrade() {
                if active(&state).as_ref() != Some(&name) {
                    break;
                }
                drop(state);
                match timeout(Duration::from_millis(200), pipe.read(&mut chunk)).await {
                    Ok(Ok(n)) if n > 0 => {
                        if !frames.push(&chunk[..n], &mut last) {
                            break;
                        }
                    }
                    Ok(_) => break,
                    Err(_) => {}
                }
                if let Some(state) = app.upgrade() {
                    publish(&state, &name, last.as_ref());
                }
            }
            FarmingFrames::mark_disconnected(&mut last, Instant::now());
            if let Some(state) = app.upgrade() {
                publish(&state, &name, last.as_ref());
            }
        } else if let Some(state) = app.upgrade() {
            if active(&state).as_deref() == Some(&name) {
                let mut status = feed_status(
                    &name,
                    "The MOZA telemetry pipe is unavailable. Check whether Pit House is using it.",
                    last.as_ref(),
                    Instant::now(),
                );
                if status.feed_state == FeedState::Waiting {
                    status.feed_state = FeedState::Unavailable;
                }
                *state.telemetry.write() = status;
            }
        }
        sleep(Duration::from_millis(500)).await;
    }
}

#[cfg(test)]
mod tests {

    #[cfg(windows)]
    #[test]
    fn farming_feed_clears_on_disconnect_and_accepts_the_first_frame_after_reconnect() {
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::windows::named_pipe::{ClientOptions, ServerOptions},
            time::timeout,
        };

        tauri::async_runtime::block_on(async {
            timeout(Duration::from_secs(5), async {
                let pipe_name = format!(r"\\.\pipe\KimDog-Farming-Test-{}", uuid::Uuid::new_v4());
                let name = "Farming Simulator 25";
                let mut last = None;
                for rpm in [1250, 2000] {
                    let mut pipe = ServerOptions::new().create(&pipe_name).unwrap();
                    let mut client = ClientOptions::new().open(&pipe_name).unwrap();
                    pipe.connect().await.unwrap();

                    let mut frames = FarmingFrames::default();
                    let frame =
                        format!(r#"{{"currentPhysicsTime":10,"isInVehicle":true,"Rpm":{rpm}}}"#);
                    let (first, second) = frame.as_bytes().split_at(20);
                    let mut partial = [0; 20];
                    client.write_all(first).await.unwrap();
                    pipe.read_exact(&mut partial).await.unwrap();
                    assert!(frames.push(&partial, &mut last));
                    assert!(last
                        .as_ref()
                        .is_none_or(|(_, sample)| sample.rpm != Some(rpm)));

                    let mut tail = vec![0; second.len()];
                    client.write_all(second).await.unwrap();
                    pipe.read_exact(&mut tail).await.unwrap();
                    assert!(frames.push(&tail, &mut last));
                    let live = feed_status(name, "", last.as_ref(), Instant::now());
                    assert_eq!(live.feed_state, FeedState::Connected);
                    assert_eq!(live.rpm, Some(rpm));

                    drop(client);
                    match pipe.read(&mut partial).await {
                        Ok(0) => {}
                        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {}
                        other => panic!("Expected a disconnected pipe, got {other:?}"),
                    }
                    let now = Instant::now();
                    FarmingFrames::mark_disconnected(&mut last, now);
                    let interrupted = feed_status(name, "", last.as_ref(), now);
                    assert_eq!(interrupted.feed_state, FeedState::Weak);
                    assert_eq!(interrupted.rpm, None);
                    let lost = feed_status(name, "", last.as_ref(), now + Duration::from_secs(2));
                    assert_eq!(lost.feed_state, FeedState::Lost);
                }
            })
            .await
            .expect("Farming Simulator pipe test timed out");
        });
    }

    use super::*;
    #[test]
    fn stale_feed_clears_values_before_becoming_lost() {
        let start = Instant::now();
        let sample = (
            start,
            Sample {
                rpm: Some(1800),
                left: true,
                ..Sample::default()
            },
        );
        let read = |age| {
            feed_status(
                "Farming Simulator 25",
                "Waiting",
                Some(&sample),
                start + Duration::from_millis(age),
            )
        };
        assert_eq!(read(100).feed_state, FeedState::Connected);
        assert_eq!(read(100).rpm, Some(1800));
        let weak = read(400);
        assert_eq!(weak.feed_state, FeedState::Weak);
        assert!(!weak.connected);
        assert!(!weak.left);
        assert_eq!(weak.rpm, None);
        assert_eq!(read(2000).feed_state, FeedState::Lost);
    }

    #[cfg(windows)]
    #[test]
    fn windows_reader_reads_an_actual_named_telemetry_mapping() {
        use std::{ffi::c_void, ptr};
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn CreateFileMappingW(
                file: *mut c_void,
                attributes: *const c_void,
                protect: u32,
                high: u32,
                low: u32,
                name: *const u16,
            ) -> *mut c_void;
            fn MapViewOfFile(
                handle: *mut c_void,
                access: u32,
                high: u32,
                low: u32,
                length: usize,
            ) -> *const u8;
            fn UnmapViewOfFile(address: *const u8) -> i32;
            fn CloseHandle(handle: *mut c_void) -> i32;
        }
        let name = format!(r"Local\KimDogTelemetryTest-{}", uuid::Uuid::new_v4());
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        unsafe {
            let handle = CreateFileMappingW(
                (-1isize) as *mut c_void,
                ptr::null(),
                4,
                0,
                21600,
                wide.as_ptr(),
            );
            assert!(!handle.is_null());
            let data = MapViewOfFile(handle, 2, 0, 0, 21600);
            assert!(!data.is_null());
            let mut frame = vec![0u8; 21600];
            frame[0] = 1;
            frame[8] = 1;
            frame[40] = 12;
            frame[52] = 2;
            frame[952..956].copy_from_slice(&1750f32.to_le_bytes());
            ptr::copy_nonoverlapping(frame.as_ptr(), data.cast_mut(), frame.len());
            let sample = mapping::read(&name, frame.len()).and_then(|data| decode_scs(&data, 2));
            UnmapViewOfFile(data);
            CloseHandle(handle);
            assert_eq!(sample.unwrap().rpm, Some(1750));
        }
    }

    #[test]
    fn reads_revision_twelve_truck_frame_and_rejects_pause_or_wrong_game() {
        let mut data = vec![0u8; 21600];
        data[0] = 1;
        data[8] = 1;
        data[40] = 12;
        data[52] = 2;
        data[952..956].copy_from_slice(&1500f32.to_le_bytes());
        data[948..952].copy_from_slice(&20f32.to_le_bytes());
        data[1580] = 1;
        let sample = decode_scs(&data, 2).unwrap();
        assert_eq!(sample.rpm, Some(1500));
        assert_eq!(sample.speed_kmh, Some(72.0));
        assert!(sample.left);
        assert!(decode_scs(&data, 1).is_none());
        data[4] = 1;
        assert!(decode_scs(&data, 2).is_none());
    }
}
