//! Lite Star gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Wheelbase;

pub const MAKER: Maker = Maker {
    name: "Lite Star",
    own_vendor: None,
    products: &[(0x11ff, 0x2141, "GT987 Wheel", Wheelbase)],
};
