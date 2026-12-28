//! Thrustmaster wheels, bases and add-ons.

use crate::devices::{
    wheels::{Control, Model, Report},
    DeviceKind,
};
pub const VENDOR: u16 = 0x044f;
pub const NAME: &str = "Thrustmaster";
/// The output report its force feedback commands travel in.
pub const REPORT_ID: u8 = 0x60;

const fn wheel(product: u16, max_range: u16) -> Model {
    Model {
        product,
        min_range: 40,
        max_range,
        strength: true,
        rev_lights: false,
    }
}

/// T300 RS (three modes), T248, TX, TS-XW and TS-PC.
pub const MODELS: &[Model] = &[
    wheel(0xb66e, 1080),
    wheel(0xb66f, 1080),
    wheel(0xb66d, 1080),
    wheel(0xb696, 900),
    wheel(0xb669, 900),
    wheel(0xb692, 1080),
    wheel(0xb689, 1080),
];

/// The model behind a product number. Some report only the name of the mode
/// they are in, such as "Thrustmaster Advanced Mode Racer".
pub fn model_name(product: u16) -> Option<&'static str> {
    match product {
        0xb66d..=0xb66f => Some("T300"),
        0xb696 => Some("T248"),
        0xb669 => Some("TX"),
        0xb692 => Some("TS-XW"),
        0xb689 => Some("TS-PC"),
        _ => None,
    }
}

pub fn reports(control: Control, value: u16) -> Vec<Report> {
    let percent = (u32::from(value.min(100)) * 0xffff / 100) as u16;
    match control {
        Control::Range => {
            let [low, high] = value.saturating_mul(0x3c).to_le_bytes();
            vec![vec![0x08, 0x11, low, high]]
        }
        Control::Strength => vec![vec![0x02, (percent >> 8) as u8]],
        Control::Centring => {
            let [low, high] = percent.to_le_bytes();
            vec![vec![0x08, 0x04, 0x01, 0x00], vec![0x08, 0x03, low, high]]
        }
        Control::RevLights => Vec::new(),
    }
}

/// What a Thrustmaster game controller is, or `None` for flight gear and pads.
/// `name` is in lower case.
pub fn kind(name: &str, driving: bool) -> Option<DeviceKind> {
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if has(&["rudder", "tfrp"]) {
        None
    } else if has(&["pedal", "t-lcm"]) {
        Some(DeviceKind::Pedals)
    } else if has(&["shifter", "gear shift", "th8"]) {
        Some(DeviceKind::Shifter)
    } else if has(&["handbrake", "tss "]) {
        Some(DeviceKind::Handbrake)
    } else if driving || has(&["wheel"]) {
        Some(DeviceKind::Wheelbase)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_add_ons_from_bases_and_flight_gear() {
        assert_eq!(kind("t248", true), Some(DeviceKind::Wheelbase));
        assert_eq!(kind("t-lcm", false), Some(DeviceKind::Pedals));
        assert_eq!(kind("th8a", false), Some(DeviceKind::Shifter));
        assert_eq!(kind("tfrp rudder pedals", false), None);
        assert_eq!(model_name(0xb696), Some("T248"));
    }
}
