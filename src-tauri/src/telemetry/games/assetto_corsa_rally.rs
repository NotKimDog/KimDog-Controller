use super::assetto_shared::decode_physics;
use crate::telemetry::{mapping, Sample};

const MAX_RPM_OFFSET: usize = 588;

pub(super) fn read() -> Option<Sample> {
    // Rally can leave the graphics status at zero during a live stage.
    // The telemetry monitor requires advancing physics packets.
    let data = mapping::read(r"Local\acpmf_physics", MAX_RPM_OFFSET + 4)?;
    decode_live_physics(&data)
}

fn decode_live_physics(data: &[u8]) -> Option<Sample> {
    let sample = decode_physics(data)?;
    (sample.sequence != 0
        && sample.rpm.is_some()
        && sample.max_rpm.is_some()
        && sample.speed_kmh.is_some())
    .then_some(sample)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_live_rally_physics_without_a_graphics_status() {
        let mut physics = [0; MAX_RPM_OFFSET + 4];
        assert!(decode_live_physics(&physics).is_none());
        physics[0..4].copy_from_slice(&25235i32.to_le_bytes());
        physics[16..20].copy_from_slice(&3i32.to_le_bytes());
        physics[20..24].copy_from_slice(&3920i32.to_le_bytes());
        physics[28..32].copy_from_slice(&47.65f32.to_le_bytes());
        physics[MAX_RPM_OFFSET..].copy_from_slice(&7250i32.to_le_bytes());
        let sample = decode_live_physics(&physics).unwrap();
        assert_eq!(
            (sample.rpm, sample.max_rpm, sample.gear),
            (Some(3920), Some(7250), Some(2))
        );
    }
}
