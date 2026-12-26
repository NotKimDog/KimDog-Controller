//! Telemetry lighting effects: flags, driver aids, DRS, fuel and RPM styles.
//!
//! The highest priority effect that is enabled, has data and is active owns the
//! lights it was aimed at. An effect whose game sends no data never fires.

use super::effects::{colour, mix, scale, Pixel, OFF};
use crate::telemetry::TelemetryStatus;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, f64::consts::TAU};

pub const PATTERNS: [&str; 3] = ["Solid", "Blink", "Pulse"];
pub const TARGETS: [&str; 3] = ["Wheel LEDs", "Buttons", "Both"];

/// Effect name and the games whose telemetry can trigger it.
pub const EFFECTS: &[(&str, &str)] = &[
    ("RPM (Standard Color)", "Any game that sends engine RPM"),
    (
        "RPM (Per-Gear Standard Color)",
        "Any game that sends RPM and gear",
    ),
    ("RPM (Gradient Color)", "Any game that sends engine RPM"),
    (
        "RPM (Per-Gear Gradient Color)",
        "Any game that sends RPM and gear",
    ),
    ("RPM (Racing)", "Any game that sends engine RPM"),
    (
        "Fuel",
        "Truck sims, Farming Simulator and most circuit racers",
    ),
    (
        "Pit Limiter",
        "F1, Assetto Corsa titles, RaceRoom, Le Mans Ultimate",
    ),
    ("ABS On", "F1, ACC, Assetto Corsa Evo, RaceRoom"),
    (
        "ABS Active",
        "Assetto Corsa titles, Le Mans Ultimate, RaceRoom, OutGauge games",
    ),
    ("TC On", "F1, ACC, Assetto Corsa Evo, RaceRoom"),
    (
        "TC Active",
        "Assetto Corsa titles, Le Mans Ultimate, RaceRoom, OutGauge games",
    ),
    ("DRS On", "F1, Assetto Corsa titles, RaceRoom"),
    ("DRS Available", "F1, Assetto Corsa titles, RaceRoom"),
    ("Wheel Spin", "ACC, Assetto Corsa Evo and Rally, Forza"),
    ("Wheel Lock", "ACC, Assetto Corsa Evo and Rally, Forza"),
    ("Turn Left Indicator", "ATS, ETS2 and games that send lamps"),
    (
        "Turn Right Indicator",
        "ATS, ETS2 and games that send lamps",
    ),
    ("Yellow Flag", "F1, ACC, Assetto Corsa, RaceRoom, rFactor"),
    ("Blue Flag", "F1, ACC, Assetto Corsa, RaceRoom"),
    ("Green Flag", "F1, RaceRoom"),
    ("White Flag", "ACC, Assetto Corsa, RaceRoom"),
    ("Black Flag", "ACC, Assetto Corsa, RaceRoom"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub effect: String,
    pub enabled: bool,
    pub colour: String,
    pub secondary: String,
    pub pattern: String,
    pub target: String,
    pub priority: u16,
    pub brightness: f64,
    pub flash_hz: f64,
    pub first_led: u8,
    pub last_led: u8,
    pub fuel_litres: f64,
    pub gear_limits: BTreeMap<u8, u32>,
}

impl Default for Rule {
    fn default() -> Self {
        Self::named("Pit Limiter")
    }
}

fn is_rpm(effect: &str) -> bool {
    effect.starts_with("RPM (")
}

impl Rule {
    pub fn named(effect: &str) -> Self {
        let has = |word: &str| effect.contains(word);
        Self {
            effect: effect.into(),
            enabled: false,
            colour: if has("Yellow") || effect == "Fuel" {
                "#FFB000"
            } else if has("Lock") {
                "#FF0000"
            } else if has("Blue") {
                "#0088FF"
            } else if has("White") {
                "#FFFFFF"
            } else if has("Black") {
                "#8040FF"
            } else if has("Green") || has("Indicator") {
                "#00FF00"
            } else {
                "#00DDFF"
            }
            .into(),
            secondary: "#FF0000".into(),
            pattern: "Solid".into(),
            target: TARGETS[0].into(),
            priority: if is_rpm(effect) {
                0
            } else if has("Indicator") {
                900
            } else if has("Flag") {
                700
            } else {
                100
            },
            brightness: 1.,
            flash_hz: 3.,
            first_led: if effect == "Turn Right Indicator" {
                6
            } else {
                1
            },
            last_led: if effect == "Turn Left Indicator" {
                5
            } else {
                10
            },
            fuel_litres: 5.,
            gear_limits: BTreeMap::new(),
        }
    }

    pub fn valid(&self) -> bool {
        EFFECTS.iter().any(|(name, _)| *name == self.effect)
            && crate::lighting::parse_colour(&self.colour).is_some()
            && crate::lighting::parse_colour(&self.secondary).is_some()
            && PATTERNS.contains(&self.pattern.as_str())
            && TARGETS.contains(&self.target.as_str())
            && self.priority <= 1000
            && (0.0..=1.0).contains(&self.brightness)
            && (0.5..=10.0).contains(&self.flash_hz)
            && (1..=10).contains(&self.first_led)
            && (self.first_led..=10).contains(&self.last_led)
            && (0.0..=1000.0).contains(&self.fuel_litres)
            && self
                .gear_limits
                .iter()
                .all(|(gear, rpm)| (1..=32).contains(gear) && (500..=50_000).contains(rpm))
    }

    fn on_leds(&self) -> bool {
        self.target != "Buttons"
    }

    fn on_buttons(&self) -> bool {
        self.target != "Wheel LEDs" && !is_rpm(&self.effect)
    }
}

/// Whether ABS is cutting in, where the game says.
pub(crate) fn abs_active(sample: &TelemetryStatus) -> Option<bool> {
    let extra = |key: &str| sample.extra.get(key).copied();
    extra("ABS setting")
        .map(|v| v == 5.)
        .or_else(|| {
            ["ABS active", "ABS in action", "ABS light"]
                .iter()
                .find_map(|key| extra(key))
                .map(|v| v > 0.)
        })
        .or_else(|| {
            (sample.active_game.as_deref() == Some("Assetto Corsa"))
                .then(|| extra("ABS").map(|v| v > 0.))
                .flatten()
        })
}

/// `None` when the running game does not report what this effect needs.
/// `Some(true)` while the thing is happening.
pub fn signal(rule: &Rule, sample: &TelemetryStatus) -> Option<bool> {
    let extra = |key: &str| sample.extra.get(key).copied();
    let any = |keys: &[&str]| keys.iter().find_map(|key| extra(key)).map(|v| v > 0.);
    let game = sample.active_game.as_deref().unwrap_or("");
    let flag = |name: &str, f1: Option<f32>, ac: Option<f32>| -> Option<bool> {
        if let Some(current) = sample.metadata.get("Flag name") {
            return Some(current == name);
        }
        if let (Some(value), Some(code)) = (extra("FIA flag"), f1) {
            return (value >= 0.).then_some(value == code);
        }
        if let (Some(value), Some(code)) = (extra("Flag"), ac) {
            if game == "Assetto Corsa" {
                return Some(value == code);
            }
        }
        extra(&format!("{name} flag")).map(|v| v > 0.)
    };
    let slip = |spinning: bool| -> Option<bool> {
        let ratios: Vec<f32> = ["Front left", "Front right", "Rear left", "Rear right"]
            .iter()
            .filter_map(|corner| extra(&format!("{corner} tyre slip ratio")))
            .collect();
        if ratios.is_empty() {
            return None;
        }
        // Forza scales the ratio so that 1.0 is the limit of grip.
        let limit = if game.starts_with("Forza") { 1. } else { 0.2 };
        let pedal = if spinning {
            sample.inputs.throttle
        } else {
            sample.inputs.brake
        };
        let moving = sample.speed_kmh.is_none_or(|speed| speed > 8.);
        Some(
            moving
                && pedal.is_some_and(|value| value > 0.2)
                && ratios.iter().any(|&ratio| {
                    if spinning {
                        ratio > limit
                    } else {
                        ratio < -limit
                    }
                }),
        )
    };
    let lamp = |right: bool| -> Option<bool> {
        match sample.turns {
            Some(turns) => Some(if right { turns.1 } else { turns.0 }),
            None => {
                let lit = if right { sample.right } else { sample.left };
                lit.then_some(true)
            }
        }
    };
    match rule.effect.as_str() {
        name if is_rpm(name) => (sample.rpm.is_some()
            && (!name.contains("Per-Gear") || sample.gear.is_some()))
        .then_some(true),
        "Fuel" => ["Fuel (L)", "Fuel in tank (kg)", "Fuel (kg)"]
            .iter()
            .find_map(|key| extra(key))
            .map(|fuel| f64::from(fuel) <= rule.fuel_litres),
        "Pit Limiter" => any(&["Pit limiter", "Pit speed limiter"]),
        "ABS On" => extra("ABS setting")
            .map(|v| v == 1. || v == 5.)
            .or_else(|| any(&["ABS level"]))
            .or_else(|| {
                game.starts_with("F1")
                    .then(|| any(&["ABS"]))
                    .unwrap_or_default()
            }),
        "ABS Active" => abs_active(sample),
        "TC On" => extra("TC setting")
            .map(|v| v == 1. || v == 5.)
            .or_else(|| any(&["TC level", "Traction control setting"])),
        "TC Active" => extra("TC setting")
            .map(|v| v == 5.)
            .or_else(|| {
                any(&[
                    "Traction control active",
                    "Traction control in action",
                    "Traction control light",
                ])
            })
            .or_else(|| {
                (game == "Assetto Corsa")
                    .then(|| any(&["Traction control"]))
                    .unwrap_or_default()
            }),
        "DRS On" => any(&["DRS enabled", "DRS open", "DRS"]),
        "DRS Available" => any(&["DRS available", "DRS available (graphics)", "DRS allowed"]),
        "Wheel Spin" => slip(true),
        "Wheel Lock" => slip(false),
        "Turn Left Indicator" => lamp(false),
        "Turn Right Indicator" => lamp(true),
        "Yellow Flag" => flag("Yellow", Some(3.), Some(2.))
            .or_else(|| extra("Yellow flag state").map(|v| v > 0.)),
        "Blue Flag" => flag("Blue", Some(2.), Some(1.)),
        "Green Flag" => flag("Green", Some(1.), None),
        "White Flag" => flag("White", None, Some(4.)),
        "Black Flag" => flag("Black", None, Some(3.)),
        _ => None,
    }
}

/// The highest priority effect that wants the given lights right now.
pub fn winner<'a>(
    rules: &'a [Rule],
    sample: &TelemetryStatus,
    buttons: bool,
    skip_rpm: bool,
) -> Option<&'a Rule> {
    rules
        .iter()
        .filter(|rule| {
            rule.enabled
                && if buttons {
                    rule.on_buttons()
                } else {
                    rule.on_leds()
                }
                && !(skip_rpm && is_rpm(&rule.effect))
                && signal(rule, sample) == Some(true)
        })
        // The first of equal priorities wins.
        .rev()
        .max_by_key(|rule| rule.priority)
}

/// Brightness of the rule's pattern at this moment.
fn level(rule: &Rule, seconds: f64, brightness: f64) -> f64 {
    let level = rule.brightness * brightness;
    match rule.pattern.as_str() {
        "Blink" if (seconds * rule.flash_hz * 2.) as u64 % 2 != 0 => 0.,
        "Pulse" => level * (0.15 + 0.85 * (1. + (seconds * rule.flash_hz * TAU).sin()) / 2.),
        _ => level,
    }
}

/// The rule's colour, except that turn signals are always green.
fn main_colour(rule: &Rule) -> [u8; 3] {
    if rule.effect.contains("Indicator") {
        super::INDICATOR_GREEN
    } else {
        colour(&rule.colour)
    }
}

/// One flat colour, for the buttons.
pub fn flat(rule: &Rule, seconds: f64, brightness: f64) -> Pixel {
    scale(main_colour(rule), level(rule, seconds, brightness))
}

/// The whole LED bar as this rule wants it.
pub fn bar(
    rule: &Rule,
    sample: &TelemetryStatus,
    idle_rpm: u32,
    fallback_rpm: u32,
    seconds: f64,
    brightness: f64,
    count: usize,
) -> Vec<Pixel> {
    let mut frame = vec![OFF; count];
    // Rules are written for a ten LED wheel; stretch them over other lengths.
    let first = (usize::from(rule.first_led) - 1) * count / 10;
    let end = (usize::from(rule.last_led) * count).div_ceil(10).min(count);
    let length = end.saturating_sub(first);
    let factor = level(rule, seconds, brightness);
    // An indicator rule follows the lamp itself, dark phase included.
    let dark = sample.turns.is_some()
        && ((rule.effect == "Turn Left Indicator" && !sample.left)
            || (rule.effect == "Turn Right Indicator" && !sample.right));
    if dark || length == 0 {
        return frame;
    }
    let lit = if is_rpm(&rule.effect) {
        let limit = sample
            .gear
            .filter(|_| rule.effect.contains("Per-Gear"))
            .and_then(|gear| u8::try_from(gear).ok())
            .and_then(|gear| rule.gear_limits.get(&gear).copied())
            .or(sample.max_rpm)
            .unwrap_or(fallback_rpm);
        let rpm = sample.rpm.unwrap_or(0);
        let fraction = f64::from(rpm.saturating_sub(idle_rpm))
            / f64::from(limit.saturating_sub(idle_rpm).max(1));
        (fraction.clamp(0., 1.) * length as f64).ceil() as usize
    } else {
        length
    };
    let (a, b) = (main_colour(rule), colour(&rule.secondary));
    for i in 0..lit.min(length) {
        let along = i as f64 / length.saturating_sub(1).max(1) as f64;
        let pixel = if rule.effect.contains("Gradient") {
            mix(a, b, along)
        } else if rule.effect == "RPM (Racing)" {
            if (i as f64) < length as f64 * 0.6 {
                [0, 255, 0]
            } else if (i as f64) < length as f64 * 0.8 {
                [255, 180, 0]
            } else {
                [255, 0, 0]
            }
        } else {
            a
        };
        frame[first + i] = scale(pixel, factor);
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> TelemetryStatus {
        let mut sample = TelemetryStatus::default_status();
        sample.connected = true;
        sample
    }

    fn on(effect: &str) -> Rule {
        Rule {
            enabled: true,
            ..Rule::named(effect)
        }
    }

    #[test]
    fn effects_stay_silent_without_data() {
        for (name, _) in EFFECTS {
            assert_eq!(signal(&on(name), &sample()), None, "{name}");
            assert!(Rule::named(name).valid(), "{name}");
        }
    }

    #[test]
    fn highest_priority_active_effect_wins() {
        let mut data = sample();
        data.extra.insert("Pit limiter".into(), 1.);
        data.extra.insert("FIA flag".into(), 3.);
        let rules = [on("Pit Limiter"), on("Yellow Flag"), on("Blue Flag")];
        assert_eq!(
            winner(&rules, &data, false, false).unwrap().effect,
            "Yellow Flag"
        );
        data.extra.insert("FIA flag".into(), 0.);
        assert_eq!(
            winner(&rules, &data, false, false).unwrap().effect,
            "Pit Limiter"
        );
        assert!(winner(&rules, &data, true, false).is_none());
    }

    #[test]
    fn fuel_and_per_gear_rpm_use_their_own_limits() {
        let mut data = sample();
        data.extra.insert("Fuel (L)".into(), 4.);
        assert_eq!(signal(&on("Fuel"), &data), Some(true));
        data.extra.insert("Fuel (L)".into(), 40.);
        assert_eq!(signal(&on("Fuel"), &data), Some(false));

        let mut rule = on("RPM (Per-Gear Standard Color)");
        rule.gear_limits.insert(2, 3000);
        data.rpm = Some(3000);
        data.max_rpm = Some(9000);
        data.gear = Some(2);
        let frame = bar(&rule, &data, 1000, 8000, 0., 1., 10);
        assert!(frame.iter().all(|pixel| *pixel != OFF));
        data.gear = Some(3);
        let frame = bar(&rule, &data, 1000, 8000, 0., 1., 10);
        assert_eq!(frame.iter().filter(|pixel| **pixel != OFF).count(), 3);
    }
}
