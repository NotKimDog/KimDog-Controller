//! Farming Simulator, read from the file its mod writes.

pub(in crate::telemetry) mod farming_simulator_19;
pub(in crate::telemetry) mod farming_simulator_22;
pub(in crate::telemetry) mod farming_simulator_25;
#[cfg(windows)]
mod feed;
#[cfg(windows)]
pub(in crate::telemetry) use feed::*;
