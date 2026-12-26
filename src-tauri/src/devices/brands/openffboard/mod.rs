//! OpenFFBoard gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Wheelbase;

pub const MAKER: Maker = Maker {
    name: "OpenFFBoard",
    own_vendor: None,
    products: &[(0x1209, 0xffb0, "Wheelbase", Wheelbase)],
};
