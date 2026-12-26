//! Oddor gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Handbrake;

pub const MAKER: Maker = Maker {
    name: "Oddor",
    own_vendor: None,
    products: &[(0x1021, 0x1888, "Handbrake", Handbrake)],
};
