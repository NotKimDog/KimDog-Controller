//! Fanatec gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::{Handbrake, Pedals, Shifter, Wheelbase};

pub const MAKER: Maker = Maker {
    name: "Fanatec",
    own_vendor: Some(0x0eb7),
    products: &[
        (0x0eb7, 0x0001, "ClubSport Wheel Base V2", Wheelbase),
        (0x0eb7, 0x0004, "ClubSport Wheel Base V2.5", Wheelbase),
        (0x0eb7, 0x0005, "CSL Elite Wheel Base PS4", Wheelbase),
        (0x0eb7, 0x0006, "Podium DD1", Wheelbase),
        (0x0eb7, 0x0007, "Podium DD2", Wheelbase),
        (0x0eb7, 0x0011, "CSR Elite Wheel Base", Wheelbase),
        (0x0eb7, 0x0020, "DD Wheel Base", Wheelbase),
        (0x0eb7, 0x0197, "Porsche 911 Wheel", Wheelbase),
        (0x0eb7, 0x0e03, "CSL Elite Wheel Base", Wheelbase),
        (0x0eb7, 0x183b, "ClubSport Pedals V3", Pedals),
        (0x0eb7, 0x6204, "CSL Elite Pedals", Pedals),
        (0x0eb7, 0x6205, "CSL Pedals", Pedals),
        (0x0eb7, 0x6206, "CSL Elite Pedals V2", Pedals),
        (0x0eb7, 0x1a92, "ClubSport Shifter", Shifter),
        (0x0eb7, 0x1a93, "ClubSport Handbrake", Handbrake),
    ],
};
