//! FFBeast gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Wheelbase;

pub const MAKER: Maker = Maker {
    name: "FFBeast",
    own_vendor: None,
    products: &[(0x045b, 0x59d7, "Wheelbase", Wheelbase)],
};
