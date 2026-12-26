//! SimJack gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Pedals;

pub const MAKER: Maker = Maker {
    name: "SimJack",
    own_vendor: None,
    products: &[(0x2497, 0x5757, "Pedals", Pedals)],
};
