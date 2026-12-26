//! Simnet gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Pedals;

pub const MAKER: Maker = Maker {
    name: "Simnet",
    own_vendor: None,
    products: &[(0xcafe, 0xa301, "SP Pedals", Pedals)],
};
