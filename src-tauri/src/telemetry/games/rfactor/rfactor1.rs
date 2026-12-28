use crate::telemetry::{
    bytes, float, gear, int, mapping, rpm, speed, DriverInputs, NativeChannel, Sample, SetupGuide,
};
use std::path::{Path, PathBuf};

// This is the display name in GameConfigInfo.xml.
pub(in crate::telemetry) const NAME: &str = "rFactor";
// sizeof(rfShared) from the rFactor Shared Memory Map plugin (pack 1, Win32 long/bool).
const SIZE: usize = 11_367;
const MAX_VEHICLES: usize = 64;
const WHEEL_SIZE: usize = 67;
const VEHICLE_SIZE: usize = 168;
const WHEELS: usize = 263;
const VEHICLES: usize = 615;

/// Automobilista is built on rFactor 1 and takes the same plugin.
pub(in crate::telemetry) const AUTOMOBILISTA: &str = "Automobilista";

pub(in crate::telemetry) fn setup(name: &str) -> SetupGuide {
    SetupGuide {
        game: name.into(),
        steps: vec![
            format!("Close {name} and open its installation folder."),
            "Download the rFactor Shared Memory Map plugin (rFactorSharedMemoryMap) from its official GitHub releases.".into(),
            format!("Copy rFactorSharedMemoryMap.dll into the {name} Plugins folder."),
            r"Reopen the game and enter a driving session. KimDog Controller reads the $rFactorShared$ memory map automatically.".into(),
        ],
    }
}

pub(in crate::telemetry) fn read() -> Option<Sample> {
    for name in ["$rFactorShared$", r"Local\$rFactorShared$"] {
        if let Some(data) = mapping::read(name, SIZE) {
            return decode(&data);
        }
    }
    None
}

#[cfg(windows)]
pub(in crate::telemetry) fn install(root: &Path, executable: &str) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    use std::{fs, io::Read, time::Duration};

    const PLUGIN_URL: &str = "https://github.com/dallongo/rFactorSharedMemoryMap/releases/download/2.0.0.0/rFactorSharedMemoryMap.dll";
    const PLUGIN_HASH: &str = "ee5a9065de009e72632442e3899b3bdddd4d9a1dfcc7658ecc1ed89c6dbc0e23";
    const PLUGIN_FILE: &str = "rFactorSharedMemoryMap.dll";
    const LIMIT: u64 = 8 * 1024 * 1024;

    if !root.is_absolute() || !root.join(executable).is_file() {
        return Err(format!(
            "Choose the installation folder containing {executable}."
        ));
    }
    let plugins = root.join("Plugins");
    let destination = plugins.join(PLUGIN_FILE);
    let matches = |bytes: &[u8]| {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>()
            == PLUGIN_HASH
    };
    if let Ok(existing) = fs::read(&destination) {
        if matches(&existing) {
            return Ok(destination);
        }
        return Err("A different rFactorSharedMemoryMap.dll is installed. Review your existing rFactor plugins before adding telemetry.".into());
    }
    if running(executable) {
        return Err("Close the game before installing its telemetry plugin.".into());
    }
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|error| error.to_string())?;
    let response = client
        .get(PLUGIN_URL)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|error| {
            format!("Could not download the official rFactor Shared Memory Map plugin: {error}")
        })?;
    let mut bytes = Vec::new();
    response
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > LIMIT || !matches(&bytes) {
        return Err(
            "The downloaded rFactor plugin did not match the expected release checksum.".into(),
        );
    }
    fs::create_dir_all(&plugins).map_err(|error| error.to_string())?;
    let temporary = plugins.join(format!(".kimdog-{}.tmp", uuid::Uuid::new_v4()));
    crate::presets::atomic_save(&temporary, &bytes).map_err(|error| error.to_string())?;
    let linked = fs::hard_link(&temporary, &destination);
    let _ = fs::remove_file(&temporary);
    if let Err(error) = linked {
        if error.kind() != std::io::ErrorKind::AlreadyExists || !destination.is_file() {
            return Err(format!(
                "Could not install the rFactor telemetry plugin: {error}"
            ));
        }
    }
    Ok(destination)
}

#[cfg(windows)]
fn running(executable: &str) -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system.processes().values().any(|process| {
        process
            .name()
            .to_string_lossy()
            .eq_ignore_ascii_case(executable)
    })
}

fn text(data: &[u8], offset: usize, length: usize) -> String {
    let field = &data[offset..offset + length];
    let end = field
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).trim().to_owned()
}

fn decode(data: &[u8]) -> Option<Sample> {
    if data.len() < SIZE || !data.starts_with(b"3.") {
        return None;
    }
    let number = |offset: usize| float(data, offset);
    let short = |offset: usize| f32::from(i16::from_le_bytes(bytes(data, offset)));
    let byte = |offset: usize| f32::from(data[offset]);
    let flag = |offset: usize| f32::from(u8::from(data[offset] != 0));
    let input = |offset: usize, minimum: f32| {
        let value = float(data, offset);
        (minimum..=1.0).contains(&value).then_some(value)
    };
    let mut sample = Sample {
        sequence: f64::from(number(535)).to_bits() as u64,
        rpm: rpm(number(188)),
        max_rpm: rpm(number(228)).filter(|value| *value >= 500),
        speed_kmh: speed(number(180)).filter(|value| *value <= 1600.0),
        gear: gear(int(data, 184)),
        inputs: DriverInputs {
            throttle: input(204, 0.0),
            brake: input(208, 0.0),
            clutch: input(216, 0.0),
            steering: input(212, -1.0),
        },
        ..Sample::default()
    };
    for (label, unit, offset) in [
        ("Engine water temperature (°C)", "°C", 192),
        ("Engine oil temperature (°C)", "°C", 196),
        ("Clutch RPM", "RPM", 200),
        ("Steering arm force", "N", 220),
        ("Fuel (L)", "L", 224),
        ("Ambient temperature (°C)", "°C", 595),
        ("Track temperature (°C)", "°C", 599),
        ("Wind X (m/s)", "m/s", 603),
        ("Wind Y (m/s)", "m/s", 607),
        ("Wind Z (m/s)", "m/s", 611),
        ("Position X (m)", "m", 84),
        ("Position Y (m)", "m", 88),
        ("Position Z (m)", "m", 92),
        ("Local velocity X (m/s)", "m/s", 96),
        ("Local velocity Y (m/s)", "m/s", 100),
        ("Local velocity Z (m/s)", "m/s", 104),
        ("Local acceleration X (m/s²)", "m/s²", 108),
        ("Local acceleration Y (m/s²)", "m/s²", 112),
        ("Local acceleration Z (m/s²)", "m/s²", 116),
        ("Orientation X row", "", 120),
        ("Orientation Y row", "", 132),
        ("Orientation Z row", "", 144),
        ("Local rotation X (rad/s)", "rad/s", 156),
        ("Local rotation Y (rad/s)", "rad/s", 160),
        ("Local rotation Z (rad/s)", "rad/s", 164),
        ("Local rotational acceleration X (rad/s²)", "rad/s²", 168),
        ("Local rotational acceleration Y (rad/s²)", "rad/s²", 172),
        ("Local rotational acceleration Z (rad/s²)", "rad/s²", 176),
        ("Last impact time (s)", "s", 243),
        ("Last impact magnitude", "", 247),
        ("Last impact X (m)", "m", 251),
        ("Last impact Y (m)", "m", 255),
        ("Last impact Z (m)", "m", 259),
        ("Session time (s)", "s", 535),
        ("Session end time (s)", "s", 539),
        ("Lap start time (s)", "s", 16),
        ("Lap distance (m)", "m", 547),
    ] {
        record(&mut sample, label, unit, number(offset));
    }
    for (label, offset) in [
        ("Lap number", 12),
        ("Maximum laps", 543),
        ("Number of vehicles", 551),
        ("Session delta time (s)", 8),
    ] {
        record(&mut sample, label, "", number(offset));
    }
    for (label, offset) in [
        ("Scheduled pit stops", 232),
        ("Game phase", 555),
        ("Start light", 560),
        ("Red lights", 561),
    ] {
        record(&mut sample, label, "", byte(offset));
    }
    record(
        &mut sample,
        "Yellow flag state",
        "",
        f32::from(data[556] as i8),
    );
    record(&mut sample, "Overheating", "", flag(233));
    record(&mut sample, "Parts detached", "", flag(234));
    record(&mut sample, "In realtime", "", flag(562));
    for (index, label) in ["Sector 1", "Sector 2", "Sector 3"].into_iter().enumerate() {
        record(
            &mut sample,
            &format!("{label} yellow"),
            "",
            flag(557 + index),
        );
    }
    for index in 0..8 {
        record(
            &mut sample,
            &format!("Dent severity {index}"),
            "",
            byte(235 + index),
        );
    }
    sample.metadata.insert("Track".into(), text(data, 20, 64));
    sample
        .metadata
        .insert("Player name".into(), text(data, 563, 32));

    for (index, corner) in ["Front left", "Front right", "Rear left", "Rear right"]
        .into_iter()
        .enumerate()
    {
        let base = WHEELS + index * WHEEL_SIZE;
        for (label, unit, offset) in [
            ("wheel angular speed (rad/s)", "rad/s", 0),
            ("suspension deflection (m)", "m", 4),
            ("ride height (m)", "m", 8),
            ("tyre load (N)", "N", 12),
            ("lateral force (N)", "N", 16),
            ("grip fraction", "", 20),
            ("brake temperature (°C)", "°C", 24),
            ("tyre pressure (kPa)", "kPa", 28),
            ("tyre wear (0–1)", "", 44),
        ] {
            record(
                &mut sample,
                &format!("{corner} {label}"),
                unit,
                number(base + offset),
            );
        }
        for (component, label) in ["left", "centre", "right"].into_iter().enumerate() {
            record(
                &mut sample,
                &format!("{corner} tyre {label} temperature (°C)"),
                "°C",
                number(base + 32 + component * 4),
            );
        }
        record(
            &mut sample,
            &format!("{corner} surface type"),
            "",
            byte(base + 64),
        );
        record(
            &mut sample,
            &format!("{corner} tyre flat"),
            "",
            flag(base + 65),
        );
        record(
            &mut sample,
            &format!("{corner} wheel detached"),
            "",
            flag(base + 66),
        );
        let terrain = text(data, base + 48, 16);
        if !terrain.is_empty() {
            sample.metadata.insert(format!("{corner} terrain"), terrain);
        }
    }

    let count = int(data, 551).clamp(0, MAX_VEHICLES as i32) as usize;
    let player = (0..count)
        .find(|index| data[VEHICLES + index * VEHICLE_SIZE + 84] != 0)
        .unwrap_or(0);
    if count > 0 {
        let base = VEHICLES + player * VEHICLE_SIZE;
        for (label, unit, offset) in [
            ("Lap distance (m)", "m", 36),
            ("Path lateral (m)", "m", 40),
            ("Track edge (m)", "m", 44),
            ("Best sector 1 (s)", "s", 48),
            ("Best sector 2 (s)", "s", 52),
            ("Best lap time (s)", "s", 56),
            ("Last sector 1 (s)", "s", 60),
            ("Last sector 2 (s)", "s", 64),
            ("Last lap time (s)", "s", 68),
            ("Current sector 1 time (s)", "s", 72),
            ("Current sector 2 time (s)", "s", 76),
            ("Time behind next (s)", "s", 120),
            ("Time behind leader (s)", "s", 128),
            ("Lap start time (s)", "s", 136),
            ("Position X (m)", "m", 140),
            ("Position Y (m)", "m", 144),
            ("Position Z (m)", "m", 148),
            ("Yaw (rad)", "rad", 152),
            ("Pitch (rad)", "rad", 156),
            ("Roll (rad)", "rad", 160),
            ("Vehicle speed (m/s)", "m/s", 164),
        ] {
            record(&mut sample, label, unit, number(base + offset));
        }
        record(&mut sample, "Laps completed", "", short(base + 32));
        record(&mut sample, "Pit stops", "", short(base + 80));
        record(&mut sample, "Penalties", "", short(base + 82));
        record(&mut sample, "Race position", "", byte(base + 87));
        record(
            &mut sample,
            "Sector index",
            "",
            f32::from(data[base + 34] as i8),
        );
        record(
            &mut sample,
            "Finish status",
            "",
            f32::from(data[base + 35] as i8),
        );
        record(&mut sample, "In pits", "", flag(base + 86));
        record(&mut sample, "Laps behind next", "", number(base + 124));
        record(&mut sample, "Laps behind leader", "", number(base + 132));
        let driver = text(data, base, 32);
        if !driver.is_empty() {
            sample.metadata.insert("Driver".into(), driver);
        }
        let class = text(data, base + 88, 32);
        if !class.is_empty() {
            sample.metadata.insert("Vehicle class".into(), class);
        }
    }
    Some(sample)
}

fn record(sample: &mut Sample, label: &str, unit: &str, value: f32) {
    if value.is_finite() {
        sample.extra.insert(label.into(), value);
        sample.native_channels.push(NativeChannel {
            id: format!("rfactor1.{}", label.to_lowercase().replace(' ', "_")),
            label: label.into(),
            unit: unit.into(),
            value: f64::from(value),
        });
    }
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    let put = |data: &mut [u8], at: usize, value: [u8; 4]| data[at..at + 4].copy_from_slice(&value);
    let mut data = vec![1; SIZE];
    data[..7].copy_from_slice(b"3.0.0.0");
    for (at, value) in [(535, 100.0f32), (188, 5500.0), (228, 8000.0), (180, 50.0)] {
        put(&mut data, at, value.to_le_bytes());
    }
    put(&mut data, 184, 4i32.to_le_bytes());
    data[VEHICLES + 84] = 1;
    decode(&data).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Vec<u8> {
        let mut data = vec![0; SIZE];
        data[..7].copy_from_slice(b"3.0.0.0");
        for (offset, value) in [
            (535, 100.0f32),
            (188, 5500.0),
            (228, 8000.0),
            (180, 50.0),
            (204, 0.5),
            (208, 0.25),
            (212, -0.5),
            (216, 0.1),
            (551, 1.0),
        ] {
            data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        data[184..188].copy_from_slice(&4i32.to_le_bytes());
        data[20..20 + 11].copy_from_slice(b"Silverstone");
        data[563..563 + 4].copy_from_slice(b"Kim\0");
        let player = VEHICLES;
        data[player..player + 4].copy_from_slice(b"Kimi");
        data[player + 84] = 1;
        data[player + 87] = 2;
        data[player + 56..player + 60].copy_from_slice(&90.5f32.to_le_bytes());
        data[player + 80..player + 82].copy_from_slice(&3i16.to_le_bytes());
        data[WHEELS + 12..WHEELS + 16].copy_from_slice(&3000.0f32.to_le_bytes());
        data[WHEELS + 48..WHEELS + 52].copy_from_slice(b"ROAD");
        data
    }

    #[test]
    fn reads_player_vehicle_wheels_and_session_channels() {
        let sample = decode(&frame()).unwrap();
        assert_eq!(
            (sample.rpm, sample.max_rpm, sample.speed_kmh, sample.gear),
            (Some(5500), Some(8000), Some(180.0), Some(4))
        );
        assert_eq!(sample.inputs.throttle, Some(0.5));
        assert_eq!(sample.inputs.steering, Some(-0.5));
        assert_eq!(sample.metadata["Track"], "Silverstone");
        assert_eq!(sample.metadata["Driver"], "Kimi");
        assert_eq!(sample.extra["Race position"], 2.0);
        assert_eq!(sample.extra["Best lap time (s)"], 90.5);
        assert_eq!(sample.extra["Pit stops"], 3.0);
        assert_eq!(sample.extra["Front left tyre load (N)"], 3000.0);
        assert_eq!(sample.metadata["Front left terrain"], "ROAD");
        assert!(sample.sequence != 0);
    }

    #[test]
    fn rejects_other_versions_and_short_frames() {
        let mut data = frame();
        assert!(decode(&data[..SIZE - 1]).is_none());
        data[0] = b'2';
        assert!(decode(&data).is_none());
        data[0] = b'3';
        data[551..555].copy_from_slice(&0i32.to_le_bytes());
        assert!(decode(&data).is_some());
    }
}
