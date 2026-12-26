//! Simgrade gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Pedals;

pub const MAKER: Maker = Maker {
    name: "Simgrade",
    own_vendor: None,
    products: &[(0x1209, 0x3115, "VX-Pro Pedals", Pedals)],
};
