//! Handbrake settings.

use super::*;

pub(super) const HANDBRAKE_REGISTER: (u8, u8) = (91, 92);
pub(super) const fn lever(key: &'static str, label: &'static str, id: &'static [u8]) -> Item {
    item(
        key,
        "Curve",
        label,
        HANDBRAKE_REGISTER,
        id,
        4,
        percent_float(),
    )
}
pub(super) static HANDBRAKE_ITEMS: &[Item] = &[
    item(
        "direction",
        "Lever",
        "Direction",
        HANDBRAKE_REGISTER,
        &[1],
        2,
        AXIS_DIRECTION,
    ),
    item(
        "mode",
        "Lever",
        "Acts As",
        HANDBRAKE_REGISTER,
        &[11],
        2,
        Kind::Choice(&[("Axis", 0), ("Button", 1)]),
    ),
    item(
        "threshold",
        "Lever",
        "Button Trigger Point",
        HANDBRAKE_REGISTER,
        &[10],
        2,
        range(0.0, 100.0, 1.0, "%", 1.0, 0.0),
    ),
    item(
        "min",
        "Lever",
        "Range Start",
        HANDBRAKE_REGISTER,
        &[2],
        2,
        range(0.0, 100.0, 1.0, "%", 1.0, 0.0),
    ),
    item(
        "max",
        "Lever",
        "Range End",
        HANDBRAKE_REGISTER,
        &[3],
        2,
        range(0.0, 100.0, 1.0, "%", 1.0, 0.0),
    ),
    lever("y1", "At 20%", &[5]),
    lever("y2", "At 40%", &[6]),
    lever("y3", "At 60%", &[7]),
    lever("y4", "At 80%", &[8]),
    lever("y5", "At 100%", &[9]),
];
