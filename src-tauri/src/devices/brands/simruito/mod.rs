//! SimRuito gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Pedals;

pub const MAKER: Maker = Maker {
    name: "SimRuito",
    own_vendor: None,
    products: &[(0x5487, 0x5401, "Pedals", Pedals)],
};
