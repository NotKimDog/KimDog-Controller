//! Simagic gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::{Handbrake, Wheelbase};

pub const MAKER: Maker = Maker {
    name: "Simagic",
    own_vendor: Some(0x3670),
    products: &[
        (0x0483, 0x0522, "Wheelbase", Wheelbase),
        (0x3670, 0x0500, "EVO Sport Wheelbase", Wheelbase),
        (0x3670, 0x0501, "EVO Wheelbase", Wheelbase),
        (0x3670, 0x0502, "EVO Pro Wheelbase", Wheelbase),
        (0x3670, 0x0a04, "TB-RS Handbrake", Handbrake),
        (0x0483, 0x0530, "TB-1 Handbrake", Handbrake),
    ],
};
