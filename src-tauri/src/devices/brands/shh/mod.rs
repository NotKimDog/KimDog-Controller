//! SHH gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Shifter;

pub const MAKER: Maker = Maker {
    name: "SHH",
    own_vendor: None,
    products: &[(0x16c0, 0x05e1, "Shifter", Shifter)],
};
