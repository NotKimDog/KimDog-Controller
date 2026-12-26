//! Simtrecs gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Pedals;

pub const MAKER: Maker = Maker {
    name: "Simtrecs",
    own_vendor: None,
    products: &[(0x03eb, 0x2406, "ProPedal GT", Pedals)],
};
