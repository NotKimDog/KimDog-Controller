//! Simsonn gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Pedals;

pub const MAKER: Maker = Maker {
    name: "Simsonn",
    own_vendor: None,
    products: &[
        (0xddfd, 0x5008, "Pedals", Pedals),
        (0xddfd, 0x6011, "Pedals Plus X", Pedals),
    ],
};
