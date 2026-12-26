//! SimXperience gear, by USB number.

use super::Maker;
use crate::devices::DeviceKind::Wheelbase;

pub const MAKER: Maker = Maker {
    name: "SimXperience",
    own_vendor: None,
    products: &[(0x1fc9, 0x804c, "AccuForce Pro", Wheelbase)],
};
