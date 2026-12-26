//! Simucube gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Wheelbase;

pub const MAKER: Maker = Maker {
    name: "Simucube",
    own_vendor: None,
    products: &[
        (0x16d0, 0x0d5a, "1 Wheelbase", Wheelbase),
        (0x16d0, 0x0d61, "2 Sport", Wheelbase),
        (0x16d0, 0x0d60, "2 Pro", Wheelbase),
        (0x16d0, 0x0d5f, "2 Ultimate", Wheelbase),
    ],
};
