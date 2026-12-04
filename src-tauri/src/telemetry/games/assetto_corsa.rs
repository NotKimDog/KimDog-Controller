use crate::telemetry::{float, gear, int, mapping, rpm, Sample};

pub(super) fn read() -> Option<Sample> {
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
