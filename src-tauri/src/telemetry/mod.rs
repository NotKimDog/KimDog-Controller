pub mod install;

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryStatus {
    pub engine_ready: bool,
    pub active_game: Option<String>,
    pub connected: bool,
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupportedGame {
    pub id: String,
    pub name: String,
    pub status: String,
    pub notes: String,
}

#[derive(Default)]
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
    pub fn default_status() -> Self {
        Self {
            engine_ready: cfg!(windows),
            active_game: None,
            connected: false,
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
                "Waiting for a supported game"
            } else {
                "Windows shared-memory telemetry is unavailable on this platform"
            }
            .into(),
            supported_games: supported_games(),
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
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        unsafe {
            let handle = OpenFileMappingW(4, 0, wide.as_ptr());
            if handle.is_null() {
                return None;
            }
            let view = MapViewOfFile(handle, 4, 0, 0, length);
            let result = if view.is_null() {
                None
            } else {
                // The game owns this memory. Reject observed changes during the copy.
                let copy = || {
                    (0..length)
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

fn decode_scs(data: &[u8], game: i32) -> Option<Sample> {
    if data.len() != 21600
        || data[0] == 0
        || data[4] != 0
        || int(data, 40) != 12
        || int(data, 52) != game
    {
        return None;
    }
    let sequence = u64::from_le_bytes(bytes(data, 8));
    if sequence == 0 {
        return None;
    }
    Some(Sample {
        sequence,
        rpm: rpm(float(data, 952)),
        max_rpm: rpm(float(data, 740)).filter(|r| *r >= 500),
        speed_kmh: speed(float(data, 948)),
        gear: gear(int(data, 504)),
        left: data[1580] != 0,
        right: data[1581] != 0,
        turns: Some((data[1578] != 0, data[1579] != 0)),
        truck_lights: Some(if data[1583] != 0 {
            2
        } else if data[1582] != 0 {
            1
        } else {
            0
        }),
        truck_wipers: Some(data[1577] != 0),
        selectors: [
            (int(data, 84) >= 1).then(|| data[1606] != 0),
            (int(data, 84) >= 2).then(|| data[1607] != 0),
        ],
    })
}

fn read_game(name: &str) -> Option<Sample> {
    match name {
        "American Truck Simulator" | "Euro Truck Simulator 2" => {
            let data = mapping::read(r"Local\SCSTelemetry", 21600)?;
            decode_scs(
                &data,
                if name == "American Truck Simulator" {
                    2
                } else {
                    1
                },
            )
        }
        "Assetto Corsa" => {
            if int(&mapping::read(r"Local\acpmf_graphics", 8)?, 4) != 2 {
                return None;
            }
            let data = mapping::read(r"Local\acpmf_physics", 32)?;
            let max_rpm = mapping::read(r"Local\acpmf_static", 416)
                .and_then(|data| rpm(int(&data, 412) as f32))
                .filter(|r| *r >= 500);
            Some(Sample {
                sequence: int(&data, 0) as u64,
                rpm: rpm(int(&data, 20) as f32),
                max_rpm,
                gear: int(&data, 16).checked_sub(1).and_then(gear),
                speed_kmh: (0.0..=1500.0)
                    .contains(&float(&data, 28))
                    .then(|| float(&data, 28)),
                ..Default::default()
            })
        }
        "RaceRoom Racing Experience" => {
            let data = mapping::read("$R3E", 1412)?;
            if int(&data, 0) != 3
                || int(&data, 4) != 5
                || int(&data, 8) < 1408
                || [20, 24, 28, 36, 1388]
                    .into_iter()
                    .any(|offset| int(&data, offset) != 0)
            {
                return None;
            }
            let time = f64::from_le_bytes(bytes(&data, 48));
            if !time.is_finite() || time < 0.0 {
                return None;
            }
            let convert = |raw| rpm(float(&data, raw) * (60.0 / std::f32::consts::TAU));
            Some(Sample {
                sequence: time.to_bits(),
                rpm: convert(1396),
                max_rpm: convert(1400).filter(|r| *r >= 500),
                gear: gear(int(&data, 1408)),
                ..Default::default()
            })
        }
        _ => None,
    }
}

pub fn start(app: &Arc<crate::state::AppState>) {
    let weak = Arc::downgrade(app);
    std::thread::spawn(move || monitor(weak));
    #[cfg(windows)]
    {
        let weak = Arc::downgrade(app);
        tauri::async_runtime::spawn(farming(weak));
    }
}

pub fn supports_game(name: &str) -> bool {
    matches!(
        name,
        "American Truck Simulator"
            | "Euro Truck Simulator 2"
            | "Assetto Corsa"
            | "RaceRoom Racing Experience"
            | "Farming Simulator 22"
            | "Farming Simulator 25"
    )
}

fn monitor(app: Weak<crate::state::AppState>) {
    let mut last = None;
    let mut advanced = false;
    let mut changed = Instant::now();
    while let Some(state) = app.upgrade() {
        let games = state.presets.read().running_games.clone();
        let source = games.iter().find(|name| supports_game(name));
        if !source.is_some_and(|name| name.starts_with("Farming Simulator")) {
            let mut status = TelemetryStatus::default_status();
            status.active_game = source.cloned().or_else(|| games.first().cloned());
            if let Some((name, sample)) = source.and_then(|name| read_game(name).map(|s| (name, s)))
            {
                let key = (name.clone(), sample.sequence);
                if last.as_ref() != Some(&key) {
                    advanced = last.as_ref().is_some_and(|(previous, _)| previous == name);
                    changed = Instant::now();
                    last = Some(key);
                }
                if advanced && changed.elapsed() < Duration::from_secs(1) {
                    update(&mut status, sample);
                } else {
                    status.note = "Waiting for fresh telemetry frames".into();
                }
            } else {
                last = None;
                if source.is_some() && cfg!(windows) {
                    status.note = "Waiting for a live driving session and telemetry feed".into();
                }
            }
            *state.telemetry.write() = status;
        } else {
            last = None;
        }
        let interval = if source.is_some() { 16 } else { 100 };
        drop(state);
        std::thread::sleep(Duration::from_millis(interval));
    }
}

fn update(status: &mut TelemetryStatus, sample: Sample) {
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
async fn farming(app: Weak<crate::state::AppState>) {
    use tokio::{
        io::AsyncReadExt,
        net::windows::named_pipe::ServerOptions,
        time::{sleep, timeout},
    };
    let active = |state: &crate::state::AppState| {
        state
            .presets
            .read()
            .running_games
            .iter()
            .find(|name| name.starts_with("Farming Simulator"))
            .cloned()
    };
    while let Some(state) = app.upgrade() {
        let Some(name) = active(&state) else {
            drop(state);
            sleep(Duration::from_millis(500)).await;
            continue;
        };
        let mut status = TelemetryStatus::default_status();
        status.active_game = Some(name.clone());
        status.note = "Waiting for the MOZA farming telemetry mod".into();
        *state.telemetry.write() = status.clone();
        drop(state);
        if let Ok(mut pipe) = ServerOptions::new()
            .access_outbound(false)
            .reject_remote_clients(true)
            .first_pipe_instance(true)
            .create(r"\\.\pipe\MozaTelemetry")
        {
            while timeout(Duration::from_millis(500), pipe.connect())
                .await
                .is_err()
            {
                if !app
                    .upgrade()
                    .is_some_and(|s| active(&s).as_ref() == Some(&name))
                {
                    break;
                }
            }
            let mut buffer = Vec::new();
            let mut chunk = [0; 4096];
            let mut previous_physics = None;
            let mut updated = Instant::now();
            while let Some(state) = app.upgrade() {
                if active(&state).as_ref() != Some(&name) {
                    break;
                }
                drop(state);
                match timeout(Duration::from_millis(200), pipe.read(&mut chunk)).await {
                    Ok(Ok(n)) if n > 0 => {
                        buffer.extend_from_slice(&chunk[..n]);
                        if buffer.len() > 1_048_576 {
                            break;
                        }
                        let mut frames = serde_json::Deserializer::from_slice(&buffer)
                            .into_iter::<serde_json::Value>();
                        let mut malformed = false;
                        while let Some(frame) = frames.next() {
                            let data = match frame {
                                Ok(data) => data,
                                Err(error) => {
                                    malformed = !error.is_eof();
                                    break;
                                }
                            };
                            let physics = data["currentPhysicsTime"].as_f64();
                            if physics.is_some() && physics == previous_physics {
                                continue;
                            }
                            previous_physics = physics;
                            updated = Instant::now();
                            let mut sample = Sample::default();
                            if data["isInVehicle"].as_bool() == Some(true) {
                                sample.left = data["leftTurnIndicator"].as_bool() == Some(true);
                                sample.right = data["rightTurnIndicator"].as_bool() == Some(true);
                                if data["isMotorStarted"].as_bool() != Some(false) {
                                    sample.rpm =
                                        data["Rpm"].as_f64().and_then(|value| rpm(value as f32));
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
                            update(&mut status, sample);
                        }
                        if malformed {
                            break;
                        }
                        buffer.drain(..frames.byte_offset());
                    }
                    Ok(_) => break,
                    Err(_) => {}
                }
                if updated.elapsed() > Duration::from_secs(1) {
                    status = TelemetryStatus::default_status();
                    status.active_game = Some(name.clone());
                    status.note = "Waiting for fresh Farming Simulator telemetry".into();
                }
                if let Some(state) = app.upgrade() {
                    *state.telemetry.write() = status.clone();
                }
            }
        } else if let Some(state) = app.upgrade() {
            state.telemetry.write().note =
                "The MOZA telemetry pipe is unavailable. Check whether Pit House is using it."
                    .into();
        }
        sleep(Duration::from_millis(500)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
