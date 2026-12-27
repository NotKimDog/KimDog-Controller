use crate::telemetry::{float, gear, int, rpm, Sample};

const MAX_RPM_OFFSET: usize = 588;

pub(in crate::telemetry) fn decode_physics(data: &[u8]) -> Option<Sample> {
    if data.len() < MAX_RPM_OFFSET + 4 {
        return None;
    }
    let speed = float(data, 28);
    let steering = float(data, 24);
    let pedal = |offset| {
        let value = float(data, offset);
        (0.0..=1.0).contains(&value).then_some(value)
    };
    Some(Sample {
        inputs: crate::telemetry::DriverInputs {
            throttle: pedal(4),
            brake: pedal(8),
            // Assetto shared memory reports steerAngle as a normalized input.
            steering: (-1.0..=1.0).contains(&steering).then_some(steering),
            ..Default::default()
        },
        sequence: int(data, 0) as u64,
        rpm: rpm(int(data, 20) as f32),
        max_rpm: rpm(int(data, MAX_RPM_OFFSET) as f32).filter(|rpm| (500..=25_000).contains(rpm)),
        gear: int(data, 16).checked_sub(1).and_then(gear),
        speed_kmh: (0.0..=500.0).contains(&speed).then_some(speed),
        ..Sample::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_assetto_physics_and_live_redline() {
        let mut physics = [0; MAX_RPM_OFFSET + 4];
        physics[0..4].copy_from_slice(&9i32.to_le_bytes());
        physics[16..20].copy_from_slice(&4i32.to_le_bytes());
        physics[20..24].copy_from_slice(&6500i32.to_le_bytes());
        physics[28..32].copy_from_slice(&110.0f32.to_le_bytes());
        physics[24..28].copy_from_slice(&(-0.45f32).to_le_bytes());
        physics[MAX_RPM_OFFSET..].copy_from_slice(&8000i32.to_le_bytes());
        let sample = decode_physics(&physics).unwrap();
        assert_eq!(
            (
                sample.sequence,
                sample.rpm,
                sample.max_rpm,
                sample.gear,
                sample.speed_kmh
            ),
            (9, Some(6500), Some(8000), Some(3), Some(110.0))
        );
        assert_eq!(sample.inputs.steering, Some(-0.45));
        assert!(decode_physics(&physics[..32]).is_none());
    }
}
