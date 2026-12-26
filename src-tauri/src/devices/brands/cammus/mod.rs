//! Cammus gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::{Pedals, Wheelbase};

pub const MAKER: Maker = Maker {
    name: "Cammus",
    own_vendor: Some(0x3416),
    products: &[
        (0x3416, 0x0301, "C5 Wheelbase", Wheelbase),
        (0x3416, 0x0302, "C12 Wheelbase", Wheelbase),
        (0x3416, 0x1018, "CP5 Pedals", Pedals),
        (0x3416, 0x1019, "LC100 Pedals", Pedals),
    ],
};
