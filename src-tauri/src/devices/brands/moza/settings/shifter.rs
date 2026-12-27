//! Shifter settings.

use super::*;

pub(super) const SHIFTER_REGISTER: (u8, u8) = (81, 82);
pub(super) const SHIFTER_LIGHTS: &[(&str, u32)] = &[
    ("Red", 0),
    ("Amber", 1),
    ("Yellow", 2),
    ("Green", 3),
    ("Cyan", 4),
    ("Blue", 5),
    ("Purple", 6),
    ("White", 7),
];
pub(super) static SHIFTER_ITEMS: &[Item] = &[
    item(
        "direction",
        "Shifter",
        "Direction",
        SHIFTER_REGISTER,
        &[5],
        2,
        AXIS_DIRECTION,
    ),
    item(
        "paddleSync",
        "Sequential",
        "Act as the paddle shifters",
        SHIFTER_REGISTER,
        &[6],
        2,
        Kind::Choice(&[("Off", 1), ("On", 2)]),
    ),
    item(
        "lightBrightness",
        "Sequential",
        "Button light brightness",
        SHIFTER_REGISTER,
        &[3],
        2,
        range(0.0, 10.0, 1.0, "", 1.0, 0.0),
    ),
    item(
        "lightOne",
        "Sequential",
        "First button colour",
        SHIFTER_REGISTER,
        &[4],
        2,
        Kind::BytePick(0, SHIFTER_LIGHTS),
    ),
    item(
        "lightTwo",
        "Sequential",
        "Second button colour",
        SHIFTER_REGISTER,
        &[4],
        2,
        Kind::BytePick(1, SHIFTER_LIGHTS),
    ),
];
