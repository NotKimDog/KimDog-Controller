use super::assetto_shared::decode_physics;
use crate::telemetry::{int, mapping, Sample};

pub(super) fn read() -> Option<Sample> {
    if int(&mapping::read(r"Local\acevo_pmf_graphics", 8)?, 4) != 2 {
        return None;
    }
    let data = mapping::read(r"Local\acevo_pmf_physics", 592)?;
    decode_physics(&data)
}
