use crate::telemetry::{
    bytes, float, gear, int, mapping, rpm, speed, DriverInputs, Sample, SetupGuide,
};

pub(in crate::telemetry) const NAME: &str = "Le Mans Ultimate";
const MAPPING: &str = "LMU_Data";
// Windows SDK SharedMemoryObjectOut and TelemInfoV01, packed to four bytes.
const TELEMETRY: usize = 128_464;
const VEHICLE_SIZE: usize = 1888;
const MAX_VEHICLES: usize = 104;
const WHEELS: usize = 848;
const WHEEL_SIZE: usize = 260;

pub(in crate::telemetry) fn setup() -> SetupGuide {
    SetupGuide {
        game: NAME.into(),
        steps: vec![
            "In Le Mans Ultimate, open Settings > Gameplay and turn on Enable Plugins.".into(),
            "Restart the game and enter the player car on track to start its built-in shared-memory feed.".into(),
        ],
    }
}

fn player_offset(header: &[u8]) -> Option<usize> {
    let &[active, player, has_vehicle, _] = header else {
        return None;
    };
    let (active, player) = (usize::from(active), usize::from(player));
    (has_vehicle == 1 && active <= MAX_VEHICLES && player < active)
        .then_some(TELEMETRY + 4 + player * VEHICLE_SIZE)
}

pub(in crate::telemetry) fn read() -> Option<Sample> {
    let header = mapping::read_range(MAPPING, TELEMETRY, 4)?;
    let offset = player_offset(&header)?;
    let data = mapping::read_range(MAPPING, offset, VEHICLE_SIZE)?;
    let check = mapping::read_range(MAPPING, TELEMETRY, 4)?;
    if player_offset(&check) != Some(offset) {
        return None;
    }
    let mut sample = decode(&data)?;
    if let Some(scoring) = mapping::read_range(MAPPING, 1632, 344) {
        for (label, offset) in [
            ("Layout length (m)", 88),
            ("Rain intensity (0–1)", 220),
            ("Ambient temperature (°C)", 228),
            ("Track temperature (°C)", 236),
            ("Average surface wetness (0–1)", 332),
        ] {
            let value = f64::from_le_bytes(bytes(&scoring, offset)) as f32;
            if value.is_finite() {
                sample.extra.insert(label.into(), value);
            }
        }
        let remaining = float(&scoring, 340);
        if remaining.is_finite() && remaining >= 0.0 {
            sample
                .extra
                .insert("Session time remaining (s)".into(), remaining);
        }
    }
    Some(sample)
}

fn decode(data: &[u8]) -> Option<Sample> {
    if data.len() != VEHICLE_SIZE {
        return None;
    }
    let number = |offset| f64::from_le_bytes(bytes(data, offset));
    let elapsed = number(12);
    if !elapsed.is_finite() || elapsed < 0.0 {
        return None;
    }
    let [vx, vy, vz] = [184, 192, 200].map(number);
    let input = |offset, min| {
        let value = number(offset) as f32;
        (min..=1.0).contains(&value).then_some(value)
    };
    let mut sample = Sample {
        sequence: elapsed.to_bits(),
        rpm: rpm(number(356) as f32),
        max_rpm: rpm(number(532) as f32).filter(|value| *value >= 500),
        speed_kmh: speed(vx.hypot(vy).hypot(vz) as f32),
        gear: gear(int(data, 352)),
        inputs: DriverInputs {
            throttle: input(388, 0.0),
            brake: input(396, 0.0),
            steering: input(404, -1.0),
            clutch: input(412, 0.0),
        },
        ..Sample::default()
    };
    for (label, range) in [
        ("Vehicle", 32..96),
        ("Track", 96..160),
        ("Front tyre compound", 620..638),
        ("Rear tyre compound", 638..656),
    ] {
        let text = &data[range];
        let size = text
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(text.len());
        let text = String::from_utf8_lossy(&text[..size]);
        if !text.trim().is_empty() {
            sample.metadata.insert(label.into(), text.into_owned());
        }
    }
    let mut record = |label: &str, value: f32| {
        if value.is_finite() {
            sample.extra.insert(label.into(), value);
        }
    };
    for (label, offset) in [
        ("Session time (s)", 12),
        ("Engine water temperature (°C)", 364),
        ("Engine oil temperature (°C)", 372),
        ("Clutch speed (RPM)", 380),
        ("Steering shaft torque (N·m)", 452),
        ("Front ride height (m)", 484),
        ("Rear ride height (m)", 492),
        ("Aerodynamic drag (N)", 500),
        ("Front downforce (N)", 508),
        ("Rear downforce (N)", 516),
        ("Fuel (L)", 524),
        ("Engine torque (N·m)", 592),
        ("Fuel capacity (L)", 608),
        ("Rear brake bias (0–1)", 664),
        ("Turbo boost pressure", 672),
        ("Delta to best (s)", 696),
        ("Battery charge (0–1)", 704),
        ("Electric motor torque (N·m)", 712),
        ("Electric motor RPM", 720),
    ] {
        record(label, number(offset) as f32);
    }
    record("Lap number", int(data, 20) as f32);
    let lap_time = elapsed - number(24);
    if lap_time >= 0.0 {
        record("Current lap time (s)", lap_time as f32);
    }
    for (label, offset) in [
        ("Pit speed limiter", 604),
        ("ABS active", 746),
        ("Traction control active", 747),
        ("Lap invalidated", 745),
        ("Track limits steps", 767),
    ] {
        record(label, f32::from(data[offset]));
    }
    for (label, offset) in [
        ("Regen", 768),
        ("State of charge (%)", 772),
        ("Virtual energy", 776),
        ("Gap to car ahead (s)", 780),
        ("Gap to car behind (s)", 784),
    ] {
        record(label, float(data, offset));
    }
    for (axis, axis_name) in ["X", "Y", "Z"].into_iter().enumerate() {
        for (label, unit, offset) in [
            ("Position", "m", 160),
            ("Local velocity", "m/s", 184),
            ("Local acceleration", "m/s²", 208),
            ("Angular velocity", "rad/s", 304),
        ] {
            record(
                &format!("{label} {axis_name} ({unit})"),
                number(offset + axis * 8) as f32,
            );
        }
    }
    for (wheel, corner) in ["Front left", "Front right", "Rear left", "Rear right"]
        .into_iter()
        .enumerate()
    {
        let base = WHEELS + wheel * WHEEL_SIZE;
        for (label, offset) in [
            ("suspension deflection (m)", 0),
            ("ride height (m)", 8),
            ("suspension force (N)", 16),
            ("brake temperature (°C)", 24),
            ("brake pressure (0–1)", 32),
            ("wheel rotation (rad/s)", 40),
            ("lateral tyre force (N)", 88),
            ("longitudinal tyre force (N)", 96),
            ("tyre load (N)", 104),
            ("tyre grip (0–1)", 112),
            ("tyre pressure (kPa)", 120),
            ("left tyre temperature (K)", 128),
            ("centre tyre temperature (K)", 136),
            ("right tyre temperature (K)", 144),
            ("tyre wear (0–1)", 152),
            ("tyre carcass temperature (K)", 204),
        ] {
            record(&format!("{corner} {label}"), number(base + offset) as f32);
        }
        record(
            &format!("{corner} tyre detached"),
            f32::from(data[base + 178]),
        );
    }
    Some(sample)
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    let mut data = vec![1; VEHICLE_SIZE];
    for (at, value) in [(184, 25.0f64), (356, 5400.0), (532, 8000.0)] {
        data[at..at + 8].copy_from_slice(&value.to_le_bytes());
    }
    data[352..356].copy_from_slice(&3i32.to_le_bytes());
    decode(&data).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_the_player_vehicle_and_validates_slot_index() {
        assert_eq!(
            player_offset(&[3, 1, 1, 0]),
            Some(TELEMETRY + 4 + VEHICLE_SIZE)
        );
        assert_eq!(player_offset(&[3, 3, 1, 0]), None);
        assert_eq!(player_offset(&[3, 0, 0, 0]), None);
    }

    #[test]
    fn decodes_vehicle_and_fourth_wheel_at_sdk_offsets() {
        let mut data = [0; VEHICLE_SIZE];
        for (offset, value) in [
            (12, 20.0f64),
            (24, 10.0),
            (184, 25.0),
            (356, 5400.0),
            (532, 8000.0),
            (388, 0.75),
            (WHEELS + 3 * WHEEL_SIZE + 104, 3200.0),
        ] {
            data[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
        }
        let sample = decode(&data).unwrap();
        assert_eq!(
            (sample.speed_kmh, sample.rpm, sample.max_rpm),
            (Some(90.0), Some(5400), Some(8000))
        );
        assert_eq!(sample.inputs.throttle, Some(0.75));
        assert_eq!(sample.extra["Rear right tyre load (N)"], 3200.0);
        assert_eq!(sample.extra["Current lap time (s)"], 10.0);
    }
}
