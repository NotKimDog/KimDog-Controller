use crate::telemetry::games::scs_software;
use crate::telemetry::Sample;

pub(in crate::telemetry) fn read() -> Option<Sample> {
    scs_software::read(2)
}
