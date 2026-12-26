//! Heusinkveld gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::{Handbrake, Pedals, Shifter};

pub const MAKER: Maker = Maker {
    name: "Heusinkveld",
    own_vendor: Some(0x30b7),
    products: &[
        (0x30b7, 0x1001, "Sprint Pedals", Pedals),
        (0x30b7, 0x1003, "Ultimate Pedals", Pedals),
        (0x30b7, 0x1002, "Handbrake V2", Handbrake),
        (0x10c4, 0x8b82, "Handbrake", Handbrake),
        (0xa020, 0x3142, "Sequential Shifter", Shifter),
    ],
};
