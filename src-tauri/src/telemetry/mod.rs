#[cfg(windows)]
mod aids;
#[cfg(windows)]
mod alerts;
mod carx_setup;
pub mod forward;
mod games;
use games::codemasters::f1;
#[cfg(test)]
use games::decode_scs;
#[cfg(windows)]
use games::farming;
pub mod install;
#[cfg(windows)]
pub use aids::DriveAids;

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
    pub metadata: std::collections::BTreeMap<String, String>,
    pub source_sequence: Option<u64>,
    pub native_channels: Vec<NativeChannel>,
    pub inputs: DriverInputs,
    pub extra: std::collections::BTreeMap<String, f32>,
    /// What to tell the driver at once, such as "Low Fuel".
    #[serde(default)]
    pub alerts: Vec<String>,
    /// The flag, the forces on the car and fuel use per lap.
    #[cfg(windows)]
    #[serde(default)]
    pub drive: aids::DriveAids,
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
    pub setup_mode: SetupMode,
    pub setup_steps: Vec<String>,
    pub id: String,
    pub name: String,
    pub status: String,
    pub notes: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetupMode {
    Automatic,
    BuiltIn,
    Guided,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NativeChannel {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub value: f64,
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

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct DriverInputs {
    pub throttle: Option<f32>,
    pub brake: Option<f32>,
    pub clutch: Option<f32>,
    pub steering: Option<f32>,
}

#[derive(Clone, Default)]
struct Sample {
    metadata: std::collections::BTreeMap<String, String>,
    native_channels: Vec<NativeChannel>,
    inputs: DriverInputs,
    extra: std::collections::BTreeMap<String, f32>,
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
            metadata: Default::default(),
            source_sequence: None,
            native_channels: Vec::new(),
            inputs: DriverInputs::default(),
            extra: Default::default(),
            alerts: Vec::new(),
            #[cfg(windows)]
            drive: Default::default(),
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
            "Requires the KimDog Controller SCS telemetry plug-in",
            true,
        ),
        (
            "ets2",
            "Euro Truck Simulator 2",
            "Requires the KimDog Controller SCS telemetry plug-in",
            true,
        ),
        (
            "ac",
            "Assetto Corsa",
            "Built-in shared memory with an optional KimDog Telemetry app for additional CSP channels",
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
            "Built-in shared memory API 3.5 and 3.6",
            true,
        ),
        (
            "fs22",
            "Farming Simulator 22",
            "Requires the KimDog Telemetry mod",
            true,
        ),
        (
            "le-mans-ultimate",
            games::le_mans_ultimate::NAME,
            "Built-in LMU_Data shared memory",
            true,
        ),
        (
            "fs25",
            "Farming Simulator 25",
            "Requires the KimDog Telemetry mod",
            true,
        ),
        (
            "fs19",
            "Farming Simulator 19",
            "Requires the KimDog Telemetry mod",
            true,
        ),
        (
            "ams2",
            games::ams2::NAME,
            "Built-in Project CARS 2 shared memory",
            true,
        ),
    ]
    .into_iter()
    .map(|(id, name, notes, ready)| SupportedGame {
        setup_mode: if matches!(id, "ac" | "ats" | "ets2" | "fs19" | "fs22" | "fs25") {
            SetupMode::Automatic
        } else if id == "le-mans-ultimate" && cfg!(windows) {
            SetupMode::Guided
        } else {
            SetupMode::BuiltIn
        },
        setup_steps: match id {
            "ac" => vec!["With CSP installed, use Configure to add the optional KimDog Telemetry Lua app. Open it from the in-game app sidebar if it is not active.".into()],
            "ats" | "ets2" => vec!["Install the telemetry plug-in, then reopen the game and enter a driving session.".into()],
            "fs19" | "fs22" | "fs25" => vec!["Install KimDog Telemetry, then enable it for your save before loading the game.".into()],
            "ams2" => games::ams2::setup().steps,
            "le-mans-ultimate" if cfg!(windows) => games::le_mans_ultimate::setup().steps,
            _ => vec!["Start a driving session. The app reads the game's built-in shared memory automatically.".into()],
        },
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
    .chain([SupportedGame {
        setup_mode: SetupMode::Guided,
        setup_steps: games::live_for_speed::setup().steps,
        id: "lfs".into(),
        name: games::live_for_speed::NAME.into(),
        status: "available".into(),
        notes: "Built-in OutGauge UDP on 127.0.0.1:29998".into(),
    }])
    .chain([SupportedGame {
        setup_mode: if cfg!(windows) { SetupMode::Automatic } else { SetupMode::Guided },
        setup_steps: games::carx_drift_racing_online::setup().steps,
        id: "carx-drift-racing-online".into(),
        name: games::carx_drift_racing_online::NAME.into(),
        status: "available".into(),
        notes: "Requires the KSL ErinsMod OutGauge API".into(),
    }])
    .chain([SupportedGame {
        setup_mode: if cfg!(windows) {
            SetupMode::Automatic
        } else {
            SetupMode::Guided
        },
        setup_steps: games::beamng_drive::setup().steps,
        id: "beamng-drive".into(),
        name: games::beamng_drive::NAME.into(),
        status: "available".into(),
        notes: "OutGauge, MotionSim and optional KimDog Controller engine and wheel telemetry".into(),
    }])
    .chain(games::dirt_rally_2::GAMES.iter().map(|&(name, id)| SupportedGame {
        setup_mode: if cfg!(windows) {
            SetupMode::Automatic
        } else {
            SetupMode::Guided
        },
        setup_steps: games::dirt_rally_2::setup(name).steps,
        id: id.into(),
        name: name.into(),
        status: "available".into(),
        notes: "Built-in UDP telemetry requires a game configuration change".into(),
    }))
    .chain([SupportedGame {
        setup_mode: if cfg!(windows) {
            SetupMode::Automatic
        } else {
            SetupMode::Guided
        },
        setup_steps: games::rfactor1::setup(games::rfactor1::AUTOMOBILISTA).steps,
        id: "automobilista".into(),
        name: games::rfactor1::AUTOMOBILISTA.into(),
        status: "available".into(),
        notes: "Shared memory via the rFactor Shared Memory Map plugin".into(),
    }])
    .chain([SupportedGame {
        setup_mode: if cfg!(windows) { SetupMode::Automatic } else { SetupMode::Guided },
        setup_steps: games::ea_sports_wrc::setup().steps,
        id: games::ea_sports_wrc::ID.into(),
        name: games::ea_sports_wrc::NAME.into(),
        status: "available".into(),
        notes: "Built-in session telemetry on 127.0.0.1:20778".into(),
    }])
    .chain([
        SupportedGame {
            setup_mode: if cfg!(windows) {
                SetupMode::Automatic
            } else {
                SetupMode::Guided
            },
            setup_steps: games::rfactor1::setup(games::rfactor1::NAME).steps,
            id: "rfactor1".into(),
            name: games::rfactor1::NAME.into(),
            status: "available".into(),
            notes: "Shared memory via the rFactor Shared Memory Map plugin ($rFactorShared$)".into(),
        },
        SupportedGame {
            setup_mode: if cfg!(windows) {
                SetupMode::Automatic
            } else {
                SetupMode::Guided
            },
            setup_steps: games::rfactor2::setup().steps,
            id: "rfactor2".into(),
            name: games::rfactor2::NAME.into(),
            status: "available".into(),
            notes: "Shared memory via the rFactor 2 Shared Memory Map plugin ($rFactor2SMMP_$)".into(),
        },
    ])
    .chain(games::forza::GAMES.iter().map(|&(name, id)| SupportedGame {
        setup_mode: SetupMode::Guided,
        setup_steps: games::forza::setup(name).steps,
        id: id.into(),
        name: name.into(),
        status: "available".into(),
        notes: format!(
            "Built-in Forza Data Out UDP on port {}",
            games::forza::port(name)
        ),
    }))
    .chain(
        games::F1
            .iter()
            .map(|&(name, f1::Format { year, .. })| SupportedGame {
                setup_mode: SetupMode::Guided,
                setup_steps: udp_setup(name, year).steps,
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
    crate::spawn_named("telemetry", move || monitor(weak, handle));
    #[cfg(windows)]
    {
        let weak = Arc::downgrade(app);
        tauri::async_runtime::spawn(farming::run(weak));
    }
}

pub fn supports_game(name: &str) -> bool {
    name == games::carx_drift_racing_online::NAME
        || name == games::beamng_drive::NAME
        || games::dirt_rally_2::supports(name)
        || name == games::live_for_speed::NAME
        || games::forza::supports(name)
        || name == games::ea_sports_wrc::NAME
        || f1::format(name).is_some()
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
                    | "Automobilista 2"
                    | games::le_mans_ultimate::NAME
                    | "RaceRoom Racing Experience"
                    | "Farming Simulator 19"
                    | "Farming Simulator 22"
                    | "Farming Simulator 25"
                    | games::rfactor1::NAME
                    | games::rfactor1::AUTOMOBILISTA
                    | games::rfactor2::NAME
            ))
}

fn freshness(
    last: Option<Instant>,
    now: Instant,
    live_window: Duration,
    lost_window: Duration,
) -> FeedState {
    let Some(last) = last else {
        return FeedState::Waiting;
    };
    let age = now.saturating_duration_since(last);
    if age < live_window {
        FeedState::Connected
    } else if age < lost_window {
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
    let (live_window, lost_window) = if games::is_farming(name) {
        (Duration::from_millis(900), Duration::from_secs(4))
    } else {
        (Duration::from_millis(350), Duration::from_secs(2))
    };
    status.feed_state = freshness(
        last.map(|(received, _)| *received),
        now,
        live_window,
        lost_window,
    );
    if let Some((_, sample)) = last {
        update(&mut status, sample);
    }
    match status.feed_state {
        FeedState::Connected => {}
        FeedState::Weak => {
            status.connected = false;
            status.note = "Telemetry interrupted · showing last received values".into();
        }
        FeedState::Lost => {
            status.connected = false;
            status.note = "Telemetry feed lost · showing last received values".into();
        }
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
    let Some(initial) = app.upgrade() else { return };
    let confirmed_path = initial
        .documents
        .join("KimDog Controller/telemetry-confirmed.json");
    drop(initial);
    let mut confirmed: std::collections::BTreeSet<String> = std::fs::read(&confirmed_path)
        .ok()
        .and_then(|file| serde_json::from_slice(&file).ok())
        .unwrap_or_default();
    let mut dirt_configured = false;
    let mut wrc_configured = false;
    let mut previous = None;
    let mut sequence = None;
    let mut last = None;
    let mut retained_status: Option<TelemetryStatus> = None;
    let mut f1_receiver = None;
    let mut dirt_receiver = None;
    let mut beam_receiver = None;
    let mut carx_receiver = None;
    let mut lfs_receiver = None;
    let mut forza_receiver = None;
    let mut wrc_receiver = None;
    let mut changed_at = Instant::now();
    let mut running_notified = std::collections::HashSet::new();
    while let Some(state) = app.upgrade() {
        if state.rgb_stop.load(std::sync::atomic::Ordering::Acquire) {
            return;
        }
        let games = state.presets.read().running_games.clone();
        running_notified.retain(|name| games.contains(name));
        let source = games.iter().find(|name| supports_game(name));
        // With no game open there is nothing to show, so the last readings are let go.
        if games.is_empty() {
            retained_status = None;
        }
        if source != previous.as_ref() {
            dirt_configured = source.is_some_and(|name| {
                games::dirt_rally_2::supports(name)
                    && install::dirt_udp_configured(&state.documents, name)
            });
            wrc_configured = source.is_some_and(|name| name == games::ea_sports_wrc::NAME)
                && games::ea_sports_wrc::configured(&state.documents);
            previous = source.cloned();
            sequence = None;
            last = None;
            f1_receiver = None;
            dirt_receiver = None;
            beam_receiver = None;
            carx_receiver = None;
            lfs_receiver = None;
            forza_receiver = None;
            wrc_receiver = None;
            changed_at = Instant::now();
            games::reset_iracing();
            forward::activate(&state.documents, source.map(String::as_str));
        }
        let f1_format = source.and_then(|name| f1::format(name));
        match (source, f1_format) {
            (Some(name), Some(format)) => {
                let now = Instant::now();
                let receiver = f1_receiver.get_or_insert_with(f1::Receiver::new);
                let waiting = if confirmed.contains(name) {
                    "Waiting for telemetry from a driving session."
                } else {
                    "Waiting for F1 UDP on 127.0.0.1:20777."
                };
                let mut status = match receiver.read(format, now) {
                    Ok(sample) => {
                        if let Some(sample) = sample {
                            if confirmed.insert(name.clone()) {
                                let saved = serde_json::to_vec(&confirmed).ok().and_then(|bytes| {
                                    crate::presets::atomic_save(&confirmed_path, &bytes).ok()
                                });
                                if saved.is_none() {
                                    tracing::warn!("Could not save confirmed telemetry setup");
                                }
                            }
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
                if status.feed_state == FeedState::Waiting
                    && !confirmed.contains(name)
                    && changed_at.elapsed() >= Duration::from_secs(3)
                {
                    let guide = udp_setup(name, format.year);
                    if running_notified.insert(name.clone()) {
                        request_setup_notification(&handle, &guide);
                    }
                    status.setup = Some(guide);
                }
                *state.telemetry.write() = status;
            }
            (Some(name), None)
                if matches!(
                    name.as_str(),
                    games::beamng_drive::NAME
                        | games::carx_drift_racing_online::NAME
                        | games::live_for_speed::NAME
                ) || games::forza::supports(name) =>
            {
                let now = Instant::now();
                let (result, waiting, setup) = if games::forza::supports(name) {
                    (
                        forza_receiver
                            .get_or_insert_with(|| games::forza::Receiver::new(name))
                            .read(now),
                        "Waiting for Forza Data Out UDP on port 5301",
                        games::forza::setup as fn(&str) -> SetupGuide,
                    )
                } else if name == games::beamng_drive::NAME {
                    (
                        beam_receiver
                            .get_or_insert_with(games::beamng_drive::Receiver::new)
                            .read(now),
                        "Waiting for BeamNG OutGauge, MotionSim, or the KimDog Controller add-on",
                        (|_| games::beamng_drive::setup()) as fn(&str) -> SetupGuide,
                    )
                } else if name == games::live_for_speed::NAME {
                    (
                        lfs_receiver
                            .get_or_insert_with(games::live_for_speed::Receiver::new)
                            .read(now),
                        "Waiting for Live for Speed OutGauge UDP on 127.0.0.1:29998",
                        (|_| games::live_for_speed::setup()) as fn(&str) -> SetupGuide,
                    )
                } else {
                    (
                        carx_receiver
                            .get_or_insert_with(games::carx_drift_racing_online::Receiver::new)
                            .read(now),
                        "Waiting for CarX ErinsMod OutGauge UDP",
                        (|_| games::carx_drift_racing_online::setup()) as fn(&str) -> SetupGuide,
                    )
                };
                let mut status = match result {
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
                if status.feed_state == FeedState::Waiting
                    && changed_at.elapsed() >= Duration::from_secs(3)
                {
                    status.setup = Some(setup(name));
                }
                *state.telemetry.write() = status;
            }
            (Some(name), None) if games::dirt_rally_2::supports(name) => {
                let now = Instant::now();
                let receiver = dirt_receiver.get_or_insert_with(games::dirt_rally_2::Receiver::new);
                let waiting = if dirt_configured {
                    "UDP is enabled. Start a stage to receive telemetry."
                } else {
                    "Waiting for DiRT UDP telemetry."
                };
                let mut status = match receiver.read(now) {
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
                if status.feed_state == FeedState::Waiting
                    && !dirt_configured
                    && changed_at.elapsed() >= Duration::from_secs(3)
                {
                    let guide = games::dirt_rally_2::setup(name);
                    if running_notified.insert(name.clone()) {
                        request_setup_notification(&handle, &guide);
                    }
                    status.setup = Some(guide);
                }
                *state.telemetry.write() = status;
            }
            (Some(name), None) if name == games::ea_sports_wrc::NAME => {
                let now = Instant::now();
                let receiver = wrc_receiver
                    .get_or_insert_with(|| games::ea_sports_wrc::Receiver::new(&state.documents));
                let mut status = match receiver.read(now) {
                    Ok(sample) => {
                        if let Some(sample) = sample {
                            last = Some((now, sample));
                        }
                        feed_status(
                            name,
                            "Waiting for an EA SPORTS WRC rally stage on UDP 20778.",
                            last.as_ref(),
                            now,
                        )
                    }
                    Err(error) => {
                        let mut status = feed_status(name, error, None, now);
                        status.feed_state = FeedState::Unavailable;
                        status
                    }
                };
                if last.is_none()
                    && !wrc_configured
                    && changed_at.elapsed() >= Duration::from_secs(3)
                {
                    status.setup = Some(games::ea_sports_wrc::setup());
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
                let mut status = feed_status(
                    name,
                    if ambiguous {
                        "Close the other Assetto Corsa game using the same shared memory."
                    } else {
                        "Waiting for a live driving session and telemetry feed"
                    },
                    last.as_ref(),
                    now,
                );
                if name == games::le_mans_ultimate::NAME
                    && sequence.is_none()
                    && changed_at.elapsed() >= Duration::from_secs(3)
                {
                    status.setup = Some(games::le_mans_ultimate::setup());
                }
                *state.telemetry.write() = status;
            }
            _ => {
                *state.telemetry.write() = retained_status.clone().map_or_else(
                    || TelemetryStatus::without_feed(games.first()),
                    |mut retained| {
                        retained.connected = false;
                        retained.feed_state = FeedState::Lost;
                        retained.note = format!(
                            "{} has no telemetry feed · showing the last sample from {}",
                            games.first().map(String::as_str).unwrap_or("Current game"),
                            retained
                                .active_game
                                .as_deref()
                                .unwrap_or("the previous game")
                        );
                        retained
                    },
                );
            }
        }
        let current = state.telemetry.read();
        let has_sample = current.connected
            || current.source_sequence.is_some()
            || current.rpm.is_some()
            || current.speed_kmh.is_some()
            || current.gear.is_some()
            || current.inputs.throttle.is_some()
            || current.inputs.brake.is_some()
            || current.inputs.clutch.is_some()
            || current.inputs.steering.is_some()
            || !current.extra.is_empty()
            || !current.native_channels.is_empty();
        if has_sample {
            retained_status = Some(current.clone());
        }
        drop(current);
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
    status.source_sequence = (sample.sequence != 0).then_some(sample.sequence);
    status.native_channels.clone_from(&sample.native_channels);
    status.metadata.clone_from(&sample.metadata);
    status.inputs = sample.inputs;
    status.extra.clone_from(&sample.extra);
    // Braking on the engine reads as below zero in some games; show none being made instead.
    for (name, value) in &mut status.extra {
        if name.starts_with("Engine power") || name.starts_with("Engine torque") {
            *value = value.max(0.0);
        }
    }
    for channel in &mut status.native_channels {
        if channel.label.starts_with("Engine power") || channel.label.starts_with("Engine torque") {
            channel.value = channel.value.max(0.0);
        }
    }
    status.alerts = alerts::check(
        status.active_game.as_deref().unwrap_or_default(),
        &status.extra,
        &status.native_channels,
    );
    status.drive = aids::check(
        status.active_game.as_deref().unwrap_or_default(),
        &status.extra,
        &status.native_channels,
        &status.metadata,
    );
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

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn stale_feed_retains_last_values_while_marking_feed_stale() {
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
        assert_eq!(read(400).feed_state, FeedState::Connected);
        let weak = read(1000);
        assert_eq!(weak.feed_state, FeedState::Weak);
        assert!(!weak.connected);
        assert!(weak.left);
        assert_eq!(weak.rpm, Some(1800));
        assert_eq!(read(4000).feed_state, FeedState::Lost);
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
