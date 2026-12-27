//! Dash and rev lights settings.

use super::*;

pub(super) const DASH_REGISTER: (u8, u8) = (51, 50);
pub(super) const fn dash(
    key: &'static str,
    group: &'static str,
    label: &'static str,
    id: &'static [u8],
    size: usize,
    kind: Kind,
) -> Item {
    item(key, group, label, DASH_REGISTER, id, size, kind)
}
macro_rules! rev_light {
    ($number:literal, $index:literal) => {
        [
            dash(
                concat!("revColour", $number),
                "Rev light colours",
                concat!("Light ", $number),
                &[11, 0, $index],
                3,
                Kind::Colour,
            ),
            dash(
                concat!("revPercent", $number),
                "Rev points by percent",
                concat!("Light ", $number),
                &[5],
                10,
                Kind::BytePercent($index),
            ),
            dash(
                concat!("revRpm", $number),
                "Rev points by RPM",
                concat!("Light ", $number),
                &[14, $index],
                4,
                range(2000.0, 18000.0, 100.0, " rpm", 1.0, 0.0),
            ),
        ]
    };
}
pub(super) static REV_LIGHTS: [[Item; 3]; 10] = [
    rev_light!("1", 0),
    rev_light!("2", 1),
    rev_light!("3", 2),
    rev_light!("4", 3),
    rev_light!("5", 4),
    rev_light!("6", 5),
    rev_light!("7", 6),
    rev_light!("8", 7),
    rev_light!("9", 8),
    rev_light!("10", 9),
];
pub(super) static DASH_ITEMS: &[Item] = &[
    dash(
        "revLights",
        "Dash lights",
        "Rev lights",
        &[17, 0],
        1,
        Kind::Choice(&[("Off", 0), ("Follow revs", 1), ("Always on", 2)]),
    ),
    dash(
        "flagLights",
        "Dash lights",
        "Flag lights",
        &[17, 2],
        1,
        Kind::Choice(&[("Off", 0), ("Follow flags", 1), ("Always on", 2)]),
    ),
    dash(
        "revStyle",
        "Dash lights",
        "Rev light style",
        &[7],
        1,
        Kind::Choice(&[("Mode 1", 0), ("Mode 2", 1)]),
    ),
    dash(
        "revBy",
        "Dash lights",
        "Rev points are set by",
        &[13],
        1,
        Kind::Choice(&[("Percent", 0), ("RPM", 1)]),
    ),
    dash(
        "revBrightness",
        "Dash lights",
        "Rev light brightness",
        &[10, 0],
        1,
        range(0.0, 15.0, 1.0, "", 1.0, 0.0),
    ),
    dash(
        "flagBrightness",
        "Dash lights",
        "Flag light brightness",
        &[10, 2],
        1,
        range(0.0, 15.0, 1.0, "", 1.0, 0.0),
    ),
    dash(
        "revBlink",
        "Dash lights",
        "Redline blink interval",
        &[12],
        4,
        range(0.0, 1000.0, 50.0, " ms", 1.0, 0.0),
    ),
];
