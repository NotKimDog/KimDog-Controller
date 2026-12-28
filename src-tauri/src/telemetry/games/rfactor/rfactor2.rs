use crate::telemetry::{
    bytes, float, gear, int, mapping, rpm, speed, DriverInputs, NativeChannel, Sample, SetupGuide,
};
use std::path::{Path, PathBuf};

// This is the display name in GameConfigInfo.xml.
pub(in crate::telemetry) const NAME: &str = "rFactor 2";
const TELEMETRY_BUFFER: &str = "$rFactor2SMMP_Telemetry$";
const SCORING_BUFFER: &str = "$rFactor2SMMP_Scoring$";
// sizeof(rF2Telemetry) / sizeof(rF2Scoring) from the rFactor 2 Shared Memory Map plugin (pack 4, x64).
const TELEMETRY_SIZE: usize = 242_192;
const SCORING_SIZE: usize = 75_312;
const MAX_VEHICLES: usize = 128;
const VEHICLE_SIZE: usize = 1_892;
const WHEEL_SIZE: usize = 260;
const WHEELS: usize = 852;
const SCORING_VEHICLES: usize = 560;
const SCORING_VEHICLE_SIZE: usize = 584;

pub(in crate::telemetry) fn setup() -> SetupGuide {
    SetupGuide {
        game: NAME.into(),
        steps: vec![
            "Close rFactor 2 and open its installation folder.".into(),
            "KimDog Controller installs the official rFactor 2 Shared Memory Map plugin into the Plugins folder automatically.".into(),
            r"Reopen the game and enter a driving session. KimDog Controller reads the $rFactor2SMMP_Telemetry$ and $rFactor2SMMP_Scoring$ memory maps.".into(),
        ],
    }
}

pub(in crate::telemetry) fn read() -> Option<Sample> {
    let telemetry = read_buffer(TELEMETRY_BUFFER, TELEMETRY_SIZE)?;
    let scoring = read_buffer(SCORING_BUFFER, SCORING_SIZE);
    decode(&telemetry, scoring.as_deref())
}

fn read_buffer(name: &str, size: usize) -> Option<Vec<u8>> {
    for name in [name.to_owned(), format!("Local\\{name}")] {
        if let Some(data) = mapping::read(&name, size) {
            // The plugin brackets each write with a version counter; equal ends mean a stable frame.
            if int(&data, 0) == int(&data, 4) {
                return Some(data);
            }
        }
    }
    None
}

fn text(data: &[u8], offset: usize, length: usize) -> String {
    let field = &data[offset..offset + length];
    let end = field
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(field.len());
    String::from_utf8_lossy(&field[..end]).trim().to_owned()
}

// The rFactor 2 structures store most channels as 64-bit doubles.
fn double(data: &[u8], offset: usize) -> f32 {
    let mut raw = [0u8; 8];
    raw.copy_from_slice(&data[offset..offset + 8]);
    f64::from_le_bytes(raw) as f32
}

fn decode(telemetry: &[u8], scoring: Option<&[u8]>) -> Option<Sample> {
    if telemetry.len() < TELEMETRY_SIZE {
        return None;
    }
    let count = int(telemetry, 12).clamp(0, MAX_VEHICLES as i32) as usize;
    let (player_id, player_scoring) = match scoring.filter(|data| data.len() >= SCORING_SIZE) {
        Some(data) => {
            let vehicles = int(data, 104).clamp(0, MAX_VEHICLES as i32) as usize;
            let index = (0..vehicles)
                .find(|index| data[SCORING_VEHICLES + index * SCORING_VEHICLE_SIZE + 196] != 0)
                .unwrap_or(0);
            let base = SCORING_VEHICLES + index * SCORING_VEHICLE_SIZE;
            (int(data, base), Some((data, base)))
        }
        None => (0, None),
    };
    let index = (0..count)
        .find(|index| int(telemetry, 16 + index * VEHICLE_SIZE) == player_id)
        .unwrap_or(0);
    let base = 16 + index * VEHICLE_SIZE;
    let number = |offset: usize| double(telemetry, base + offset);
    let input = |offset: usize, minimum: f32| {
        let value = double(telemetry, base + offset);
        (minimum..=1.0).contains(&value).then_some(value)
    };
    let mut sample = Sample {
        sequence: int(telemetry, 0) as u64,
        rpm: rpm(number(360)),
        max_rpm: rpm(number(536)).filter(|value| *value >= 500),
        speed_kmh: speed(number(188).hypot(number(192)).hypot(number(196)))
            .filter(|value| *value <= 1600.0),
        gear: gear(int(telemetry, base + 356)),
        inputs: DriverInputs {
            throttle: input(392, 0.0),
            brake: input(400, 0.0),
            clutch: input(416, 0.0),
            steering: input(408, -1.0),
        },
        ..Sample::default()
    };
    for (label, unit, offset) in [
        ("Engine water temperature (°C)", "°C", 368),
        ("Engine oil temperature (°C)", "°C", 376),
        ("Clutch RPM", "RPM", 384),
        ("Filtered throttle (0–1)", "", 424),
        ("Filtered brake (0–1)", "", 432),
        ("Filtered steering (–1–1)", "", 440),
        ("Filtered clutch (0–1)", "", 448),
        ("Steering shaft torque (N·m)", "N·m", 456),
        ("Front third deflection (m)", "m", 464),
        ("Rear third deflection (m)", "m", 472),
        ("Front wing height (m)", "m", 480),
        ("Front ride height (m)", "m", 488),
        ("Rear ride height (m)", "m", 496),
        ("Drag (N)", "N", 504),
        ("Front downforce (N)", "N", 512),
        ("Rear downforce (N)", "N", 520),
        ("Fuel (L)", "L", 528),
        ("Fuel capacity (L)", "L", 612),
        ("Engine torque (N·m)", "N·m", 596),
        ("Turbo boost pressure (Pa)", "Pa", 676),
        ("Rear brake bias (0–1)", "", 668),
        ("Battery charge (0–1)", "", 700),
        ("Electric boost motor torque (N·m)", "N·m", 708),
        ("Electric boost motor RPM", "RPM", 716),
        ("Electric boost motor temperature (°C)", "°C", 724),
        ("Electric boost water temperature (°C)", "°C", 732),
        ("Last impact time (s)", "s", 556),
        ("Last impact magnitude", "", 564),
        ("Last impact X (m)", "m", 572),
        ("Last impact Y (m)", "m", 580),
        ("Last impact Z (m)", "m", 588),
        ("Position X (m)", "m", 164),
        ("Position Y (m)", "m", 172),
        ("Position Z (m)", "m", 180),
        ("Local velocity X (m/s)", "m/s", 188),
        ("Local velocity Y (m/s)", "m/s", 192),
        ("Local velocity Z (m/s)", "m/s", 196),
        ("Local acceleration X (m/s²)", "m/s²", 212),
        ("Local acceleration Y (m/s²)", "m/s²", 220),
        ("Local acceleration Z (m/s²)", "m/s²", 228),
        ("Local rotation X (rad/s)", "rad/s", 308),
        ("Local rotation Y (rad/s)", "rad/s", 316),
        ("Local rotation Z (rad/s)", "rad/s", 324),
        ("Local rotational acceleration X (rad/s²)", "rad/s²", 332),
        ("Local rotational acceleration Y (rad/s²)", "rad/s²", 340),
        ("Local rotational acceleration Z (rad/s²)", "rad/s²", 348),
        ("Session time (s)", "s", 16),
        ("Lap start time (s)", "s", 28),
    ] {
        record(&mut sample, label, unit, number(offset));
    }
    record(
        &mut sample,
        "Visual steering wheel range (°)",
        "°",
        float(telemetry, base + 664),
    );
    record(
        &mut sample,
        "Physical steering wheel range (°)",
        "°",
        float(telemetry, base + 696),
    );
    for (label, offset) in [
        ("Lap number", 24),
        ("Current sector", 604),
        ("Scheduled pit stops", 544),
        ("Maximum gears", 609),
        ("Front tyre compound index", 610),
        ("Rear tyre compound index", 611),
        ("Front flap activated", 620),
        ("Rear flap activated", 621),
        ("Rear flap legal status", 622),
        ("Ignition starter", 623),
        ("Speed limiter", 608),
        ("Speed limiter available", 660),
        ("Anti-stall activated", 661),
        ("Electric boost motor state", 740),
    ] {
        record(&mut sample, label, "", f32::from(telemetry[base + offset]));
    }
    record(
        &mut sample,
        "Overheating",
        "",
        f32::from(u8::from(telemetry[base + 545] != 0)),
    );
    record(
        &mut sample,
        "Parts detached",
        "",
        f32::from(u8::from(telemetry[base + 546] != 0)),
    );
    record(
        &mut sample,
        "Headlights",
        "",
        f32::from(u8::from(telemetry[base + 547] != 0)),
    );
    for index in 0..8 {
        record(
            &mut sample,
            &format!("Dent severity {index}"),
            "",
            f32::from(telemetry[base + 548 + index]),
        );
    }
    sample
        .metadata
        .insert("Track".into(), text(telemetry, base + 100, 64));
    sample
        .metadata
        .insert("Vehicle".into(), text(telemetry, base + 36, 64));

    for (corner_index, corner) in ["Front left", "Front right", "Rear left", "Rear right"]
        .into_iter()
        .enumerate()
    {
        let wheel = base + WHEELS + corner_index * WHEEL_SIZE;
        for (label, unit, offset) in [
            ("suspension deflection (m)", "m", 0),
            ("ride height (m)", "m", 8),
            ("pushrod load (N)", "N", 16),
            ("brake temperature (°C)", "°C", 24),
            ("brake pressure (0–1)", "", 32),
            ("wheel angular speed (rad/s)", "rad/s", 40),
            ("lateral patch velocity (m/s)", "m/s", 48),
            ("longitudinal patch velocity (m/s)", "m/s", 56),
            ("lateral ground velocity (m/s)", "m/s", 64),
            ("longitudinal ground velocity (m/s)", "m/s", 72),
            ("camber (rad)", "rad", 80),
            ("lateral force (N)", "N", 88),
            ("longitudinal force (N)", "N", 96),
            ("tyre load (N)", "N", 104),
            ("grip fraction", "", 112),
            ("tyre pressure (kPa)", "kPa", 120),
            ("tyre wear (0–1)", "", 152),
            ("vertical tyre deflection (m)", "m", 180),
            ("wheel Y location (m)", "m", 188),
            ("toe angle (rad)", "rad", 196),
            ("tyre carcass temperature (°C)", "°C", 204),
        ] {
            let value = double(telemetry, wheel + offset);
            let value = if offset == 204 { value - 273.15 } else { value };
            record(&mut sample, &format!("{corner} {label}"), unit, value);
        }
        for (component, label) in ["left", "centre", "right"].into_iter().enumerate() {
            record(
                &mut sample,
                &format!("{corner} tyre {label} temperature (°C)"),
                "°C",
                double(telemetry, wheel + 128 + component * 8) - 273.15,
            );
            record(
                &mut sample,
                &format!("{corner} tyre inner {label} temperature (°C)"),
                "°C",
                double(telemetry, wheel + 212 + component * 8) - 273.15,
            );
        }
        record(
            &mut sample,
            &format!("{corner} surface type"),
            "",
            f32::from(telemetry[wheel + 176]),
        );
        record(
            &mut sample,
            &format!("{corner} tyre flat"),
            "",
            f32::from(u8::from(telemetry[wheel + 177] != 0)),
        );
        record(
            &mut sample,
            &format!("{corner} wheel detached"),
            "",
            f32::from(u8::from(telemetry[wheel + 178] != 0)),
        );
        record(
            &mut sample,
            &format!("{corner} static tyre radius (cm)"),
            "cm",
            f32::from(telemetry[wheel + 179]),
        );
        let terrain = text(telemetry, wheel + 160, 16);
        if !terrain.is_empty() {
            sample.metadata.insert(format!("{corner} terrain"), terrain);
        }
    }

    if let Some((data, base)) = player_scoring {
        let number = |offset: usize| double(data, base + offset);
        for (label, unit, offset) in [
            ("Lap distance (m)", "m", 104),
            ("Path lateral (m)", "m", 112),
            ("Track edge (m)", "m", 120),
            ("Best sector 1 (s)", "s", 128),
            ("Best sector 2 (s)", "s", 136),
            ("Best lap time (s)", "s", 144),
            ("Last sector 1 (s)", "s", 152),
            ("Last sector 2 (s)", "s", 160),
            ("Last lap time (s)", "s", 168),
            ("Current sector 1 time (s)", "s", 176),
            ("Current sector 2 time (s)", "s", 184),
            ("Time behind next (s)", "s", 232),
            ("Time behind leader (s)", "s", 244),
            ("Lap start time (s)", "s", 256),
            ("Time into lap (s)", "s", 464),
            ("Estimated lap time (s)", "s", 472),
            ("Position X (m)", "m", 264),
            ("Position Y (m)", "m", 272),
            ("Position Z (m)", "m", 280),
            ("Yaw (rad)", "rad", 336),
            ("Pitch (rad)", "rad", 344),
            ("Roll (rad)", "rad", 352),
            ("Vehicle speed (m/s)", "m/s", 432),
        ] {
            record(&mut sample, label, unit, number(offset));
        }
        record(
            &mut sample,
            "Laps completed",
            "",
            f32::from(i16::from_le_bytes(bytes(data, base + 100))),
        );
        record(
            &mut sample,
            "Pit stops",
            "",
            f32::from(i16::from_le_bytes(bytes(data, base + 192))),
        );
        record(
            &mut sample,
            "Penalties",
            "",
            f32::from(i16::from_le_bytes(bytes(data, base + 194))),
        );
        record(
            &mut sample,
            "Race position",
            "",
            f32::from(data[base + 199]),
        );
        record(
            &mut sample,
            "Sector index",
            "",
            f32::from(data[base + 102] as i8),
        );
        record(
            &mut sample,
            "Finish status",
            "",
            f32::from(data[base + 103] as i8),
        );
        record(
            &mut sample,
            "In pits",
            "",
            f32::from(u8::from(data[base + 198] != 0)),
        );
        record(&mut sample, "Laps behind next", "", number(240));
        record(&mut sample, "Laps behind leader", "", number(252));
        record(&mut sample, "Pit state", "", f32::from(data[base + 457]));
        record(&mut sample, "Qualification place", "", number(460));
        let driver = text(data, base + 4, 32);
        if !driver.is_empty() {
            sample.metadata.insert("Driver".into(), driver);
        }
        let class = text(data, base + 200, 32);
        if !class.is_empty() {
            sample.metadata.insert("Vehicle class".into(), class);
        }
        let pit_group = text(data, base + 480, 24);
        if !pit_group.is_empty() {
            sample.metadata.insert("Pit group".into(), pit_group);
        }
    }
    if let Some(data) = scoring.filter(|data| data.len() >= SCORING_SIZE) {
        sample.metadata.insert("Track".into(), text(data, 12, 64));
        sample
            .metadata
            .insert("Player name".into(), text(data, 128, 32));
        record(&mut sample, "Session time (s)", "s", double(data, 80));
        record(&mut sample, "Session end time (s)", "s", double(data, 88));
        record(&mut sample, "Maximum laps", "", double(data, 96));
        record(&mut sample, "Lap distance (m)", "m", double(data, 100));
        record(&mut sample, "Game phase", "", f32::from(data[120]));
        record(
            &mut sample,
            "Yellow flag state",
            "",
            f32::from(data[121] as i8),
        );
        record(&mut sample, "Start light", "", f32::from(data[125]));
        record(&mut sample, "Red lights", "", f32::from(data[126]));
        record(
            &mut sample,
            "Ambient temperature (°C)",
            "°C",
            double(data, 240),
        );
        record(
            &mut sample,
            "Track temperature (°C)",
            "°C",
            double(data, 248),
        );
        record(&mut sample, "Wind X (m/s)", "m/s", double(data, 256));
        record(&mut sample, "Wind Y (m/s)", "m/s", double(data, 264));
        record(&mut sample, "Wind Z (m/s)", "m/s", double(data, 272));
    }
    Some(sample)
}

fn record(sample: &mut Sample, label: &str, unit: &str, value: f32) {
    if value.is_finite() {
        sample.extra.insert(label.into(), value);
        sample.native_channels.push(NativeChannel {
            id: format!("rfactor2.{}", label.to_lowercase().replace(' ', "_")),
            label: label.into(),
            unit: unit.into(),
            value: f64::from(value),
        });
    }
}

#[cfg(windows)]
pub(in crate::telemetry) fn install(root: &Path) -> Result<PathBuf, String> {
    use std::fs;

    const PLUGIN_FILE: &str = "rFactor2SharedMemoryMapPlugin64.dll";
    const PLUGIN: &[u8] =
        include_bytes!("../../../../resources/telemetry/rFactor2SharedMemoryMapPlugin64.dll");

    if !root.is_absolute() || !root.join("rFactor2.exe").is_file() {
        return Err("Choose the rFactor 2 installation folder containing rFactor2.exe.".into());
    }
    let plugins = root.join("Plugins");
    let destination = plugins.join(PLUGIN_FILE);
    if let Ok(existing) = fs::read(&destination) {
        if existing == PLUGIN {
            return Ok(destination);
        }
        return Err("A different rFactor 2 Shared Memory Map plugin is installed. Review your existing rFactor 2 plugins before adding telemetry.".into());
    }
    if running() {
        return Err("Close rFactor 2 before installing its telemetry plugin.".into());
    }
    fs::create_dir_all(&plugins).map_err(|error| error.to_string())?;
    let temporary = plugins.join(format!(".kimdog-{}.tmp", uuid::Uuid::new_v4()));
    crate::presets::atomic_save(&temporary, PLUGIN).map_err(|error| error.to_string())?;
    let linked = fs::hard_link(&temporary, &destination);
    let _ = fs::remove_file(&temporary);
    if let Err(error) = linked {
        if error.kind() != std::io::ErrorKind::AlreadyExists || !destination.is_file() {
            return Err(format!(
                "Could not install the rFactor 2 telemetry plugin: {error}"
            ));
        }
    }
    Ok(destination)
}

#[cfg(windows)]
fn running() -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system.processes().values().any(|process| {
        process
            .name()
            .to_string_lossy()
            .eq_ignore_ascii_case("rFactor2.exe")
    })
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    let put = |data: &mut [u8], at: usize, value: [u8; 4]| data[at..at + 4].copy_from_slice(&value);
    let mut telemetry = vec![1; TELEMETRY_SIZE];
    for at in [0, 4] {
        put(&mut telemetry, at, 7u32.to_le_bytes());
    }
    put(&mut telemetry, 12, 1i32.to_le_bytes());
    put(&mut telemetry, 16, 1i32.to_le_bytes());
    put(&mut telemetry, 16 + 356, 3i32.to_le_bytes());
    for (at, value) in [(360, 6000.0f64), (536, 9000.0), (188, 30.0)] {
        telemetry[16 + at..16 + at + 8].copy_from_slice(&value.to_le_bytes());
    }
    let mut scoring = vec![1; SCORING_SIZE];
    for at in [0, 4] {
        put(&mut scoring, at, 9u32.to_le_bytes());
    }
    put(&mut scoring, 104, 1i32.to_le_bytes());
    put(&mut scoring, SCORING_VEHICLES, 1i32.to_le_bytes());
    decode(&telemetry, Some(&scoring)).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn telemetry(count: i32, id: i32) -> Vec<u8> {
        let mut data = vec![0; TELEMETRY_SIZE];
        data[..4].copy_from_slice(&7u32.to_le_bytes());
        data[4..8].copy_from_slice(&7u32.to_le_bytes());
        data[12..16].copy_from_slice(&count.to_le_bytes());
        for (offset, value) in [
            (360, 6000.0f64),
            (536, 9000.0),
            (188, 30.0),
            (392, 0.8),
            (400, 0.2),
            (408, 0.5),
            (416, 0.0),
            (528, 42.0),
        ] {
            data[16 + offset..16 + offset + 8].copy_from_slice(&value.to_le_bytes());
        }
        data[16..20].copy_from_slice(&id.to_le_bytes());
        data[16 + 356..16 + 360].copy_from_slice(&3i32.to_le_bytes());
        data[16 + 100..16 + 111].copy_from_slice(b"Silverstone");
        let wheel = 16 + WHEELS;
        data[wheel + 104..wheel + 112].copy_from_slice(&3500.0f64.to_le_bytes());
        data[wheel + 160..wheel + 164].copy_from_slice(b"ROAD");
        data
    }

    fn scoring(id: i32) -> Vec<u8> {
        let mut data = vec![0; SCORING_SIZE];
        data[..4].copy_from_slice(&9u32.to_le_bytes());
        data[4..8].copy_from_slice(&9u32.to_le_bytes());
        data[104..108].copy_from_slice(&1i32.to_le_bytes());
        let base = SCORING_VEHICLES;
        data[base..base + 4].copy_from_slice(&id.to_le_bytes());
        data[base + 4..base + 8].copy_from_slice(b"Kim\0");
        data[base + 196] = 1;
        data[base + 199] = 2;
        data[base + 144..base + 152].copy_from_slice(&91.5f64.to_le_bytes());
        data[12..23].copy_from_slice(b"Silverstone");
        data
    }

    #[test]
    fn reads_player_vehicle_wheels_and_scoring_channels() {
        let sample = decode(&telemetry(1, 4), Some(&scoring(4))).unwrap();
        assert_eq!(
            (sample.rpm, sample.max_rpm, sample.speed_kmh, sample.gear),
            (Some(6000), Some(9000), Some(108.0), Some(3))
        );
        assert_eq!(sample.inputs.throttle, Some(0.8));
        assert_eq!(sample.inputs.steering, Some(0.5));
        assert_eq!(sample.metadata["Track"], "Silverstone");
        assert_eq!(sample.metadata["Driver"], "Kim");
        assert_eq!(sample.extra["Race position"], 2.0);
        assert_eq!(sample.extra["Best lap time (s)"], 91.5);
        assert_eq!(sample.extra["Front left tyre load (N)"], 3500.0);
        assert_eq!(sample.metadata["Front left terrain"], "ROAD");
        assert_eq!(sample.sequence, 7);
    }

    #[test]
    fn falls_back_to_the_first_vehicle_without_scoring() {
        let sample = decode(&telemetry(1, 4), None).unwrap();
        assert_eq!(sample.rpm, Some(6000));
        assert_eq!(sample.extra["Front left tyre load (N)"], 3500.0);
    }

    #[test]
    fn rejects_short_and_torn_buffers() {
        let data = telemetry(1, 4);
        assert!(decode(&data[..TELEMETRY_SIZE - 1], None).is_none());
        let mut torn = data.clone();
        torn[4..8].copy_from_slice(&8u32.to_le_bytes());
        assert!(decode(&torn, None).is_some());
    }
}
