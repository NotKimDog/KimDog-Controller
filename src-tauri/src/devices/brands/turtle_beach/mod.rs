//! Turtle Beach gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Wheelbase;

pub const MAKER: Maker = Maker {
    name: "Turtle Beach",
    own_vendor: None,
    products: &[(0x10f5, 0x7077, "VelocityOne Race", Wheelbase)],
};
