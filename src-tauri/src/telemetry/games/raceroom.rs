use crate::telemetry::{bytes, float, gear, int, mapping, rpm, Sample};

pub(super) fn read() -> Option<Sample> {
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
