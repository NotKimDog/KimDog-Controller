//! Steering wheel settings.

use super::*;

pub(super) const RIM_REGISTER: (u8, u8) = (64, 63);
pub(super) const fn knob(key: &'static str, label: &'static str, id: &'static [u8]) -> Item {
    item(
        key,
        "Rotary Knobs",
        label,
        RIM_REGISTER,
        id,
        1,
        Kind::Choice(&[("Buttons", 0), ("Knob", 1)]),
    )
}

/// The rim's built-in shortcuts, one bit each of a four-byte value.
pub(super) const fn combination(
    key: &'static str,
    label: &'static str,
    byte: usize,
    bit: u8,
) -> Item {
    item(
        key,
        "Button Combinations",
        label,
        RIM_REGISTER,
        &[19],
        4,
        Kind::Bit(byte, bit),
    )
}

/// Boxflat names these two commands but not what their values do, so they are
/// shown as numbers and only where the rim reports 0 or 1.
pub(super) const fn unnamed_mode(
    key: &'static str,
    label: &'static str,
    id: &'static [u8],
) -> Item {
    warn(
        item(
            key,
            "Paddles",
            label,
            RIM_REGISTER,
            id,
            1,
            Kind::Choice(&[("Setting 0", 0), ("Setting 1", 1)]),
        ),
        "What these two values do is not documented. Change it? You can change it back the same way.",
    )
}

pub(super) static WHEEL_ITEMS: &[Item] = &[
    item(
        "paddles",
        "Paddles",
        "Clutch Paddle Mode",
        RIM_REGISTER,
        &[3],
        1,
        Kind::Choice(&[("Buttons", 1), ("Combined", 2), ("Split", 3)]),
    ),
    item(
        "bitePoint",
        "Paddles",
        "Clutch Bite Point",
        RIM_REGISTER,
        &[9],
        1,
        range(5.0, 95.0, 1.0, "%", 1.0, 0.0),
    ),
    item(
        "stick",
        "Sticks",
        "Stick D-Pad Mode",
        RIM_REGISTER,
        &[5],
        1,
        Kind::Choice(&[("None", 0), ("Left", 1), ("Right", 2)]),
    ),
    // Only wheels with their own screen answer this one.
    item(
        "screenRotate",
        "Screen",
        "Auto-Rotate Screen",
        RIM_REGISTER,
        &[16],
        1,
        ON_OFF,
    ),
    unnamed_mode("paddleAdaptive", "Paddle Adaptive Mode", &[11]),
    unnamed_mode("paddleButton", "Paddle Button Mode", &[13]),
    knob("knob1", "Knob 1", &[42, 0]),
    knob("knob2", "Knob 2", &[42, 1]),
    knob("knob3", "Knob 3", &[42, 2]),
    knob("knob4", "Knob 4", &[42, 3]),
    knob("knob5", "Knob 5", &[42, 4]),
    combination("comboStick", "Left Stick Mode (Hold Both Sticks)", 3, 0),
    combination("comboBase", "Wheelbase Settings (Button 34 + D-Pad)", 3, 3),
    combination("combo360", "360 Degrees (Button 33 + Up)", 1, 0),
    combination("combo540", "540 Degrees (Button 33 + Right)", 1, 1),
    combination("combo720", "720 Degrees (Button 33 + Down)", 1, 2),
    combination("combo900", "900 Degrees (Button 33 + Left)", 1, 3),
    combination(
        "comboDash",
        "Switch Dash Display (Button 32 + Left or Right)",
        3,
        1,
    ),
    combination("comboCentre", "Set Centre (Both Paddles + Button 1)", 3, 5),
];
