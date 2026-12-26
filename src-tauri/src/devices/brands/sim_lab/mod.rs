//! Sim-Lab gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Handbrake;

pub const MAKER: Maker = Maker {
    name: "Sim-Lab",
    own_vendor: None,
    products: &[(0x04d8, 0xe760, "XB1 Handbrake", Handbrake)],
};
