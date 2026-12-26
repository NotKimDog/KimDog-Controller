//! Asetek gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::{Pedals, Wheelbase};

pub const MAKER: Maker = Maker {
    name: "Asetek",
    own_vendor: Some(0x2433),
    products: &[
        (0x2433, 0xf300, "Invicta Wheelbase", Wheelbase),
        (0x2433, 0xf301, "Forte Wheelbase", Wheelbase),
        (0x2433, 0xf303, "La Prima Wheelbase", Wheelbase),
        (0x2433, 0xf306, "Tony Kanaan Wheelbase", Wheelbase),
        (0x2433, 0xf100, "Invicta Pedals", Pedals),
        (0x2433, 0xf101, "Forte Pedals", Pedals),
    ],
};
