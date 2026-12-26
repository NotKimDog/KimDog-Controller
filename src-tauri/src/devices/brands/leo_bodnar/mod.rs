//! Leo Bodnar gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Pedals;

pub const MAKER: Maker = Maker {
    name: "Leo Bodnar",
    own_vendor: None,
    products: &[
        (0x1dd2, 0x100c, "Pedals", Pedals),
        (0x1dd2, 0x22d0, "Load Cell Pedals", Pedals),
    ],
};
