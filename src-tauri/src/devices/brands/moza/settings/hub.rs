//! Hub settings.

use super::*;

pub(super) const HUB_REGISTER: (u8, u8) = (100, 100);
pub(super) const fn port(
    key: &'static str,
    label: &'static str,
    id: &'static [u8],
    size: usize,
) -> Item {
    item(
        key,
        "Ports",
        label,
        HUB_REGISTER,
        id,
        size,
        Kind::Port { pedals: false },
    )
}
pub(super) static HUB_ITEMS: &[Item] = &[
    item(
        "pedalsPort",
        "Ports",
        "Pedals Port",
        HUB_REGISTER,
        &[6],
        2,
        Kind::Port { pedals: true },
    ),
    port("port1", "Port 1", &[3], 2),
    port("port2", "Port 2", &[4], 2),
    port("port3", "Port 3", &[5, 1], 1),
];
