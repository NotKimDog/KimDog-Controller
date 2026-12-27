use crate::telemetry::{bytes, float, gear, int, mapping, rpm, speed, DriverInputs, Sample};

const SIZE: usize = 2008;

pub(super) fn read() -> Option<Sample> {
    for name in ["$R3E", r"Local\$R3E"] {
        if let Some(data) = mapping::read(name, SIZE) {
            return decode(&data);
        }
    }
    None
}

fn decode(data: &[u8]) -> Option<Sample> {
    // The player/vehicle prefix is shared by SDK 3.5 and 3.6.
    if data.len() < SIZE
        || int(data, 0) != 3
        || !matches!(int(data, 4), 5 | 6)
        || int(data, 8) < SIZE as i32
        || [20, 24, 28, 36, 1388]
            .into_iter()
            .any(|offset| int(data, offset) != 0)
    {
        return None;
    }
    let time = f64::from_le_bytes(bytes(data, 48));
    if !time.is_finite() || time < 0.0 {
        return None;
    }
    let convert = |raw| rpm(float(data, raw) * (60.0 / std::f32::consts::TAU));
    let input = |offset, min| {
        let value = float(data, offset);
        (min..=1.0).contains(&value).then_some(value)
    };
    let mut sample = Sample {
        sequence: u64::from(int(data, 44) as u32),
        rpm: convert(1396),
        max_rpm: convert(1400).filter(|r| *r >= 500),
        speed_kmh: speed(float(data, 1392)).filter(|value| *value <= 600.0),
        gear: gear(int(data, 1408)),
        inputs: DriverInputs {
            throttle: input(1504, 0.0),
            brake: input(1512, 0.0),
            clutch: input(1520, 0.0),
            steering: input(1524, -1.0),
        },
        ..Default::default()
    };
    for (label, offset) in [
        ("Layout length (m)", 736),
        ("Session time remaining (s)", 820),
        ("Lap distance (m)", 1040),
        ("Track progress (0–1)", 1044),
        ("Best lap time (s)", 1068),
        ("Last lap time (s)", 1084),
        ("Current lap time (s)", 1100),
        ("Vehicle mass (kg)", 1452),
        ("Fuel (L)", 1456),
        ("Fuel capacity (L)", 1460),
        ("Fuel per lap (L)", 1464),
        ("Engine temperature (°C)", 1480),
        ("Oil temperature (°C)", 1484),
        ("Brake bias", 1596),
        ("Battery charge", 1608),
        ("Oil pressure", 1492),
        ("Fuel pressure", 1488),
        ("Turbo pressure", 1496),
        ("Virtual energy capacity", 1472),
        ("Virtual energy remaining", 1468),
        ("Pit stop duration (s)", 908),
        ("Pit stop elapsed time (s)", 912),
        ("Traction control (%)", 1948),
    ] {
        let value = float(data, offset);
        if value.is_finite() && value >= 0.0 {
            sample.extra.insert(label.into(), value);
        }
    }
    for (label, offset) in [
        ("Laps completed", 1028),
        ("Race position", 988),
        ("Sector index", 1036),
        ("Forward gears", 1412),
        ("Steering lock (°)", 1528),
        ("Steering wheel range (°)", 1532),
        ("Pit limiter", 1572),
        // Driver aids: 1 or 5 is fitted and on, 5 is working right now.
        ("ABS setting", 1536),
        ("TC setting", 1540),
        ("DRS available", 1560),
        ("DRS enabled", 1568),
        ("Yellow flag", 932),
        ("Blue flag", 964),
        ("Black flag", 968),
        ("Green flag", 972),
        ("White flag", 980),
    ] {
        let value = int(data, offset);
        if value >= 0 {
            sample.extra.insert(label.into(), value as f32);
        }
    }
    for (key, label, unit, offset) in [
        ("position", "Position", "m", 56),
        ("velocity", "Velocity", "m/s", 80),
        ("local_velocity", "Local velocity", "m/s", 104),
        ("acceleration", "Acceleration", "m/s²", 128),
        ("local_acceleration", "Local acceleration", "m/s²", 152),
        ("orientation", "Orientation", "rad", 176),
        ("angular_velocity", "Angular velocity", "rad/s", 248),
        ("local_g", "Local g-force", "g", 296),
    ] {
        for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
            let value = f64::from_le_bytes(bytes(data, offset + index * 8));
            if value.is_finite() {
                sample
                    .native_channels
                    .push(crate::telemetry::NativeChannel {
                        id: format!("raceroom.{key}.{}", axis.to_ascii_lowercase()),
                        label: format!("{label} {axis}"),
                        unit: unit.into(),
                        value,
                    });
            }
        }
    }
    for (label, offset) in [
        ("Steering force", 320),
        ("Steering force percentage", 328),
        ("Engine torque (N·m)", 336),
        ("Downforce (N)", 344),
        ("Battery voltage (V)", 352),
    ] {
        let value = f64::from_le_bytes(bytes(data, offset));
        if value.is_finite() && (value as f32).is_finite() {
            sample.extra.insert(label.into(), value as f32);
        }
    }
    for (label, offset) in [("Track", 600), ("Layout", 664)] {
        let field = &data[offset..offset + 64];
        let end = field
            .iter()
            .position(|&byte| byte == 0)
            .unwrap_or(field.len());
        let value = String::from_utf8_lossy(&field[..end]);
        if !value.trim().is_empty() {
            sample.metadata.insert(label.into(), value.into_owned());
        }
    }
    for (index, corner) in ["Front left", "Front right", "Rear left", "Rear right"]
        .into_iter()
        .enumerate()
    {
        for (label, offset) in [
            ("wheel angular speed (rad/s)", 1632),
            ("wheel speed (m/s)", 1648),
            ("tyre grip", 1664),
            ("tyre wear", 1680),
            ("tyre pressure (kPa)", 1712),
            ("tyre dirt", 1728),
            ("brake pressure", 1920),
            ("tyre load (N)", 1968),
        ] {
            let value = float(data, offset + index * 4);
            if value.is_finite() && value >= 0.0 {
                sample.extra.insert(format!("{corner} {label}"), value);
            }
        }
        for (component, label) in ["left", "centre", "right"].into_iter().enumerate() {
            let value = float(data, 1744 + index * 24 + component * 4);
            if value.is_finite() && value >= 0.0 {
                sample
                    .extra
                    .insert(format!("{corner} tyre {label} temperature (°C)"), value);
            }
        }
        let brake_temperature = float(data, 1856 + index * 16);
        if brake_temperature.is_finite() && brake_temperature >= 0.0 {
            sample.extra.insert(
                format!("{corner} brake temperature (°C)"),
                brake_temperature,
            );
        }
    }
    Some(sample)
}

/// A filled-in frame, so the catalogue lists every value this reader takes.
#[cfg(test)]
pub(in crate::telemetry) fn demo() -> Vec<Sample> {
    let put = |data: &mut [u8], at: usize, value: [u8; 4]| data[at..at + 4].copy_from_slice(&value);
    let mut data = vec![1; SIZE];
    for (at, value) in [
        (0, 3i32),
        (4, 6),
        (8, SIZE as i32),
        (20, 0),
        (24, 0),
        (28, 0),
        (36, 0),
        (1388, 0),
        (1408, 3),
    ] {
        put(&mut data, at, value.to_le_bytes());
    }
    for (at, value) in [(1392, 50.0f32), (1396, 500.0), (1400, 800.0)] {
        put(&mut data, at, value.to_le_bytes());
    }
    decode(&data).into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_both_current_minors_and_reads_live_inputs() {
        let mut data = [0; SIZE];
        for (offset, value) in [(0, 3i32), (4, 6), (8, 2200), (44, 22), (1408, 4)] {
            data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (offset, value) in [(1392, 25.0f32), (1504, 0.5)] {
            data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        let sample = decode(&data).unwrap();
        assert_eq!(
            (sample.speed_kmh, sample.gear, sample.inputs.throttle),
            (Some(90.0), Some(4), Some(0.5))
        );
        data[4] = 5;
        assert!(decode(&data).is_some());
        data[24] = 1;
        assert!(decode(&data).is_none());
    }
}
