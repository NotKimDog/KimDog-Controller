//! VRS gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::{Pedals, Wheel, Wheelbase};

pub const MAKER: Maker = Maker {
    name: "VRS",
    own_vendor: None,
    products: &[
        (0x0483, 0xa355, "DirectForce Pro", Wheelbase),
        (0x0483, 0xa44c, "R295", Wheel),
        (0x0483, 0xa3be, "DirectForce Pro Pedals", Pedals),
    ],
};
