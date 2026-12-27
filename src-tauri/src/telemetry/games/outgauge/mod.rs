pub(in crate::telemetry) mod beamng_drive;
pub(in crate::telemetry) mod live_for_speed;

use crate::telemetry::{float, gear, rpm, speed, DriverInputs, Sample};

pub(in crate::telemetry) fn decode(data: &[u8]) -> Option<Sample> {
    if !matches!(data.len(), 92 | 96) {
        return None;
    }
    let pedal = |offset| {
        let v = float(data, offset);
        (0.0..=1.0).contains(&v).then_some(v)
    };
    let available = u32::from_le_bytes(data[40..44].try_into().ok()?);
    let lit = u32::from_le_bytes(data[44..48].try_into().ok()?);
    let left = lit & (1 << 5) != 0;
    let right = lit & (1 << 6) != 0;
    let mut sample = Sample {
        rpm: rpm(float(data, 16)),
        speed_kmh: speed(float(data, 12)).filter(|value| *value <= 1600.0),
        gear: gear(i32::from(data[10]) - 1),
        inputs: DriverInputs {
            throttle: pedal(48),
            brake: pedal(52),
            clutch: pedal(56),
            steering: None,
        },
        left,
        right,
        turns: (available & 0x60 != 0).then_some((left, right)),
        ..Default::default()
    };
    for (label, offset) in [
        ("Turbo boost (bar)", 20),
        ("Engine temperature (°C)", 24),
        ("Fuel (0–1)", 28),
        ("Oil temperature (°C)", 36),
    ] {
        let value = float(data, offset);
        if value.is_finite() {
            sample.extra.insert(label.into(), value);
        }
    }
    for (bit, label) in [
        (0, "Shift light"),
        (1, "High beams"),
        (2, "Handbrake"),
        (4, "Traction control light"),
        (5, "Left indicator lamp"),
        (6, "Right indicator lamp"),
        (8, "Oil warning"),
        (9, "Battery warning"),
        (10, "ABS light"),
    ] {
        if available & (1 << bit) != 0 {
            sample
                .extra
                .insert(label.into(), f32::from(u8::from(lit & (1 << bit) != 0)));
        }
    }
    Some(sample)
}
