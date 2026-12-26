//! Logitech wheels, bases and add-ons.

use crate::devices::{
    wheels::{Control, Model, Report},
    DeviceKind,
};
pub const VENDOR: u16 = 0x046d;
pub const NAME: &str = "Logitech";

const fn wheel(product: u16) -> Model {
    Model {
        product,
        min_range: 40,
        max_range: 900,
        // Strength is applied by the driver on the PC, not by the wheel.
        strength: false,
        rev_lights: true,
    }
}

/// The wheels that share one command set: G29, G923 (PlayStation), G27, G25 and
/// Driving Force GT. The G920 and Xbox G923 speak a different protocol.
pub const MODELS: &[Model] = &[
    wheel(0xc24f),
    wheel(0xc266),
    wheel(0xc29b),
    wheel(0xc299),
    Model {
        rev_lights: false,
        ..wheel(0xc29a)
    },
];

/// The five rev lights, one bit each.
pub fn lights(mask: u8) -> Report {
    vec![0xf8, 0x12, mask, 0, 0, 0, 0]
}

pub fn reports(control: Control, value: u16) -> Vec<Report> {
    let [low, high] = value.to_le_bytes();
    match control {
        Control::Range => vec![vec![0xf8, 0x81, low, high, 0, 0, 0]],
        Control::Centring if value == 0 => vec![vec![0xf5, 0, 0, 0, 0, 0, 0]],
        Control::Centring => {
            // The same two-slope curve as the Linux driver.
            let magnitude = u32::from(value) * 0xffff / 100;
            let (slope, ceiling) = if magnitude <= 0xaaaa {
                (0x0c * magnitude, 0x80 * magnitude)
            } else {
                let over = magnitude - 0xaaaa;
                (0x0c * 0xaaaa + 0x06 * over, 0x80 * 0xaaaa + 0xff * over)
            };
            let slope = ((slope >> 1) / 0xaaaa) as u8;
            let ceiling = (ceiling / 0xaaaa) as u8;
            vec![
                vec![0xfe, 0x0d, slope, slope, ceiling, 0, 0],
                vec![0x14, 0, 0, 0, 0, 0, 0],
            ]
        }
        // Switching the lights is done as the game runs; strength is not held.
        Control::RevLights | Control::Strength => Vec::new(),
    }
}

/// What a Logitech game controller is, or `None` for gamepads and the like.
/// `name` is in lower case.
pub fn kind(name: &str, driving: bool) -> Option<DeviceKind> {
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    if has(&["pedal"]) {
        Some(DeviceKind::Pedals)
    } else if has(&["shifter"]) {
        Some(DeviceKind::Shifter)
    } else if has(&["handbrake"]) {
        Some(DeviceKind::Handbrake)
    } else if driving || has(&["wheel", "rs50"]) {
        Some(DeviceKind::Wheelbase)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_wheels_from_gamepads() {
        assert_eq!(kind("pro racing wheel", false), Some(DeviceKind::Wheelbase));
        assert_eq!(kind("pro racing pedals", false), Some(DeviceKind::Pedals));
        assert_eq!(kind("logitech f310 gamepad", false), None);
    }
}
