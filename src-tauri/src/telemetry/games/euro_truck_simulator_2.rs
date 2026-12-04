use super::scs;
use crate::telemetry::Sample;

pub(super) fn read() -> Option<Sample> {
    scs::read(1)
}
