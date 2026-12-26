//! MMOS gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Wheelbase;

pub const MAKER: Maker = Maker {
    name: "MMOS",
    own_vendor: None,
    products: &[(0xf055, 0x0ffb, "Wheelbase", Wheelbase)],
};
