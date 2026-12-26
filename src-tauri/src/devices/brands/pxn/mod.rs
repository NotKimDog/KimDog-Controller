//! PXN gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::{Pedals, Wheelbase};

pub const MAKER: Maker = Maker {
    name: "PXN",
    own_vendor: None,
    products: &[
        (0x11ff, 0x3245, "V10 Wheel", Wheelbase),
        (0x11ff, 0x1212, "V12 Wheelbase", Wheelbase),
        (0x11ff, 0x1112, "V12 Lite Wheelbase", Wheelbase),
        (0x11ff, 0x1211, "V12 Lite Wheelbase", Wheelbase),
        (0x36e6, 0x400f, "VD6 Wheelbase", Wheelbase),
        (0x11ff, 0xa301, "A30 Pedals", Pedals),
    ],
};
