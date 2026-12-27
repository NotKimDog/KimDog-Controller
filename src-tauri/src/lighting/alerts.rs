//! Telemetry lighting effects: flags, driver aids, DRS, fuel and RPM styles.
//!
//! The highest priority effect that is enabled, has data and is active owns the
//! lights it was aimed at. An effect whose game sends no data never fires.

use super::effects::{colour, scale, Pixel, OFF};
use crate::telemetry::TelemetryStatus;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, f64::consts::TAU};

pub const PATTERNS: [&str; 3] = ["Solid", "Blink", "Pulse"];
pub const TARGETS: [&str; 3] = ["Wheel LEDs", "Buttons", "Both"];

/// Effect name and the games whose telemetry can trigger it.
pub const EFFECTS: &[(&str, &str)] = &[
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
    ("Parking Lights", TRUCKS),
    ("Low Beam", TRUCKS),
    ("High Beam", TRUCKS),
    ("Beacon", TRUCKS),
    ("Brake Lights", TRUCKS),
    ("Reversing", TRUCKS),
    ("Parking Brake", TRUCKS),
    ("Engine Brake", TRUCKS),
    ("Retarder", TRUCKS),
    ("Cruise Control", TRUCKS),
    ("Wipers", TRUCKS),
    ("Differential Lock", TRUCKS),
    ("Engine Off", TRUCKS),
    ("Speeding", TRUCKS),
    ("Low Air Pressure", TRUCKS),
    ("Low Oil Pressure", TRUCKS),
    ("Coolant Warning", TRUCKS),
    ("Battery Warning", TRUCKS),
    ("Low AdBlue", TRUCKS),
];

const TRUCKS: &str = "American Truck Simulator and Euro Truck Simulator 2";

/// The truck's lamps and warnings: name, colour, pattern, priority, first and
/// last LED. Each has its own few LEDs, so several can show at once.
const TRUCK_EFFECTS: &[(&str, &str, &str, u16, u8, u8)] = &[
    ("Parking Lights", "#FFAA00", "Solid", 50, 5, 6),
    ("Low Beam", "#F0F0E6", "Solid", 60, 5, 6),
    ("High Beam", "#2F6BFF", "Solid", 70, 5, 6),
    ("Beacon", "#FFAA00", "Blink", 150, 4, 7),
    ("Brake Lights", "#FF0000", "Solid", 300, 3, 8),
    ("Reversing", "#FFFFFF", "Solid", 350, 9, 10),
    ("Parking Brake", "#FF0000", "Solid", 250, 1, 2),
    ("Engine Brake", "#FF7A00", "Solid", 200, 9, 10),
    ("Retarder", "#FF7A00", "Pulse", 210, 9, 10),
    ("Cruise Control", "#00FF88", "Solid", 120, 4, 4),
    ("Wipers", "#00AAFF", "Pulse", 100, 7, 7),
    ("Differential Lock", "#FFD400", "Solid", 110, 3, 3),
    ("Engine Off", "#742FA6", "Pulse", 10, 1, 10),
    ("Speeding", "#FF0000", "Blink", 500, 1, 10),
    ("Low Air Pressure", "#FF0000", "Blink", 850, 1, 2),
    ("Low Oil Pressure", "#FF0000", "Blink", 840, 1, 2),
    ("Coolant Warning", "#FF3300", "Blink", 830, 9, 10),
    ("Battery Warning", "#FFB000", "Blink", 820, 9, 10),
    ("Low AdBlue", "#00AAFF", "Blink", 800, 9, 10),
];

pub fn is_truck(effect: &str) -> bool {
    TRUCK_EFFECTS.iter().any(|entry| entry.0 == effect)
}

/// Whether a game sends what an effect needs, so the menu can leave out the rest.
pub fn applies(effect: &str, game: &str) -> bool {
    let truck = matches!(game, "American Truck Simulator" | "Euro Truck Simulator 2");
    if is_truck(effect) {
        return truck;
    }
    let f1 = game.starts_with("F1");
    let assetto = game.starts_with("Assetto Corsa");
    let ac = game == "Assetto Corsa";
    let acc = game == "Assetto Corsa Competizione";
    let evo = game == "Assetto Corsa Evo";
    let raceroom = game.starts_with("RaceRoom");
    let outgauge = matches!(game, "Live for Speed" | "BeamNG.drive");
    match effect {
        "Turn Left Indicator" | "Turn Right Indicator" => {
            truck || outgauge || game.starts_with("Farming")
        }
        "Pit Limiter" => f1 || assetto || raceroom || game == "Le Mans Ultimate",
        "ABS On" | "TC On" => f1 || acc || evo || raceroom,
        "ABS Active" | "TC Active" => assetto || raceroom || outgauge || game == "Le Mans Ultimate",
        "DRS On" | "DRS Available" => f1 || assetto || raceroom,
        "Wheel Spin" | "Wheel Lock" => {
            acc || evo || game == "Assetto Corsa Rally" || game.starts_with("Forza")
        }
        "Yellow Flag" => f1 || acc || ac || raceroom || game.starts_with("rFactor"),
        "Blue Flag" => f1 || acc || ac || raceroom,
        "Green Flag" => f1 || raceroom,
        "White Flag" | "Black Flag" => acc || ac || raceroom,
        // Fuel comes from nearly everything.
        _ => true,
    }
}

/// The name a truck's own set of effects is saved under.
pub fn truck_key(sample: &TelemetryStatus) -> Option<String> {
    let game = match sample.active_game.as_deref()? {
        "American Truck Simulator" => "ATS",
        "Euro Truck Simulator 2" => "ETS2",
        _ => return None,
    };
    let part = |name: &str| sample.metadata.get(name).map_or("", |value| value.trim());
    let model = part("Truck model");
    (!model.is_empty()).then(|| {
        format!("{game} \u{b7} {} {model}", part("Truck make"))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    })
}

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
    /// Whether the RPM bar stays on around this effect's LEDs. Unset means the
    /// usual for the effect: kept for truck lamps, taken over for the rest.
    pub keep_rpm: Option<bool>,
    /// Whether it dims while a truck's engine is off. Unset means the usual for
    /// the effect: the headlight ones dim.
    pub dim_engine_off: Option<bool>,
    /// Percent of its brightness left when dimmed.
    pub engine_off: u8,
}

impl Default for Rule {
    fn default() -> Self {
        Self::named("Pit Limiter")
    }
}

/// Rev light effects were removed: the RPM bar has its own settings. Saved ones
/// are dropped as they are read, so older settings still open.
fn retired(rule: &Rule) -> bool {
    rule.effect.starts_with("RPM (")
}

pub fn current_rules<'de, D: serde::Deserializer<'de>>(source: D) -> Result<Vec<Rule>, D::Error> {
    let mut rules = Vec::<Rule>::deserialize(source)?;
    rules.retain(|rule| !retired(rule));
    Ok(rules)
}

pub fn current_sets<'de, D: serde::Deserializer<'de>>(
    source: D,
) -> Result<BTreeMap<String, Vec<Rule>>, D::Error> {
    let mut sets = BTreeMap::<String, Vec<Rule>>::deserialize(source)?;
    for rules in sets.values_mut() {
        rules.retain(|rule| !retired(rule));
    }
    Ok(sets)
}

impl Rule {
    pub fn named(effect: &str) -> Self {
        let mut rule = Self::general(effect);
        if let Some(&(_, colour, pattern, priority, first, last)) =
            TRUCK_EFFECTS.iter().find(|entry| entry.0 == effect)
        {
            rule.colour = colour.into();
            rule.pattern = pattern.into();
            rule.priority = priority;
            rule.first_led = first;
            rule.last_led = last;
        }
        rule
    }

    fn general(effect: &str) -> Self {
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
            priority: if has("Indicator") {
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
            keep_rpm: None,
            dim_engine_off: None,
            engine_off: 40,
        }
    }

    pub fn valid(&self) -> bool {
        EFFECTS.iter().any(|(name, _)| *name == self.effect)
            && crate::lighting::parse_colour(&self.colour).is_some()
            && crate::lighting::parse_colour(&self.secondary).is_some()
            && PATTERNS.contains(&self.pattern.as_str())
            && TARGETS.contains(&self.target.as_str())
            && self.priority <= 1000
            && self.engine_off <= 100
            && (0.0..=1.0).contains(&self.brightness)
            && (0.5..=10.0).contains(&self.flash_hz)
            && (1..=10).contains(&self.first_led)
            && (self.first_led..=10).contains(&self.last_led)
            && (0.0..=1000.0).contains(&self.fuel_litres)
    }

    /// One of the truck's headlight effects.
    pub fn is_headlight(&self) -> bool {
        matches!(
            self.effect.as_str(),
            "Parking Lights" | "Low Beam" | "High Beam"
        )
    }

    /// How much of its brightness this effect shows just now.
    pub fn engine_dim(&self, sample: &TelemetryStatus) -> f64 {
        let dims = self.dim_engine_off.unwrap_or_else(|| self.is_headlight());
        if dims && sample.extra.get("Engine running") == Some(&0.) {
            f64::from(self.engine_off) / 100.
        } else {
            1.
        }
    }

    pub fn keeps_rpm(&self) -> bool {
        self.keep_rpm.unwrap_or_else(|| is_truck(&self.effect))
    }

    pub fn on_leds(&self) -> bool {
        self.target != "Buttons"
    }

    fn on_buttons(&self) -> bool {
        self.target != "Wheel LEDs"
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
        "Parking Lights" => any(&["Parking lights"]),
        "Low Beam" => any(&["Low beams"]),
        "High Beam" => any(&["High beams"]),
        "Beacon" => any(&["Beacon"]),
        "Brake Lights" => any(&["Brake lights"]),
        "Reversing" => any(&["Reverse lights"]),
        "Parking Brake" => any(&["Parking brake"]),
        "Engine Brake" => any(&["Engine brake"]),
        "Retarder" => any(&["Retarder level"]),
        "Cruise Control" => any(&["Cruise control"]),
        "Wipers" => sample.truck_wipers,
        "Differential Lock" => any(&["Differential lock"]),
        "Engine Off" => extra("Ignition on")
            .zip(extra("Engine running"))
            .map(|(ignition, engine)| ignition > 0. && engine == 0.),
        "Speeding" => extra("Speed limit (km/h)")
            .zip(sample.speed_kmh)
            .map(|(limit, speed)| limit > 0. && speed > limit + 3.),
        "Low Air Pressure" => any(&["Low air pressure"]),
        "Low Oil Pressure" => any(&["Low oil pressure"]),
        "Coolant Warning" => any(&["Coolant temperature warning"]),
        "Battery Warning" => any(&["Battery voltage warning"]),
        "Low AdBlue" => any(&["Low AdBlue"]),
        _ => None,
    }
}

/// The highest priority effect that wants the given lights right now.
pub fn winner<'a>(rules: &'a [Rule], sample: &TelemetryStatus, buttons: bool) -> Option<&'a Rule> {
    rules
        .iter()
        .filter(|rule| {
            rule.enabled
                && if buttons {
                    rule.on_buttons()
                } else {
                    rule.on_leds()
                }
                // Effects that keep the RPM bar are drawn over it instead.
                && (buttons || !rule.keeps_rpm())
                && signal(rule, sample) == Some(true)
        })
        // The first of equal priorities wins.
        .rev()
        .max_by_key(|rule| rule.priority)
}

/// The LEDs a rule covers, out of `count`.
fn span(rule: &Rule, count: usize) -> std::ops::Range<usize> {
    // Rules are written for a ten LED wheel; stretch them over other lengths.
    let first = (usize::from(rule.first_led) - 1) * count / 10;
    let end = (usize::from(rule.last_led) * count).div_ceil(10).min(count);
    first..end.max(first)
}

/// Whether the buttons have been given the truck's own lights to follow and they
/// are off, which leaves the buttons dark.
pub fn button_lamps_off(rules: &[Rule], sample: &TelemetryStatus) -> bool {
    rules.iter().any(|rule| {
        rule.enabled
            && rule.on_buttons()
            && rule.is_headlight()
            && signal(rule, sample) == Some(false)
    })
}

/// Draws one effect on its own LEDs, leaving the rest of the bar as it is.
pub fn paste(
    rule: &Rule,
    sample: &TelemetryStatus,
    seconds: f64,
    brightness: f64,
    frame: &mut [Pixel],
) {
    let lamps = bar(rule, sample, seconds, brightness, frame.len());
    let span = span(rule, frame.len());
    frame[span.clone()].copy_from_slice(&lamps[span]);
}

/// Draws every effect that keeps the RPM bar and is happening over the bar.
pub fn overlay(
    rules: &[Rule],
    sample: &TelemetryStatus,
    seconds: f64,
    brightness: f64,
    frame: &mut [Pixel],
) {
    let mut lit: Vec<&Rule> = rules
        .iter()
        .filter(|rule| {
            rule.enabled && rule.on_leds() && rule.keeps_rpm() && signal(rule, sample) == Some(true)
        })
        .collect();
    // The more important effect is painted last, so it wins a shared LED.
    lit.sort_by_key(|rule| rule.priority);
    for rule in lit {
        paste(rule, sample, seconds, brightness, frame);
    }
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
    seconds: f64,
    brightness: f64,
    count: usize,
) -> Vec<Pixel> {
    let mut frame = vec![OFF; count];
    let span = span(rule, count);
    let (first, length) = (span.start, span.len());
    let factor = level(rule, seconds, brightness * rule.engine_dim(sample));
    // An indicator rule follows the lamp itself, dark phase included.
    let dark = sample.turns.is_some()
        && ((rule.effect == "Turn Left Indicator" && !sample.left)
            || (rule.effect == "Turn Right Indicator" && !sample.right));
    if dark || length == 0 {
        return frame;
    }
    let pixel = scale(main_colour(rule), factor);
    frame[first..first + length].fill(pixel);
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_headlight_effect_dims_with_the_engine_off() {
        let mut data = sample();
        data.extra.insert("Engine running".into(), 0.);
        let mut rule = on("Parking Lights");
        assert_eq!(rule.engine_dim(&data), 0.4);
        rule.dim_engine_off = Some(false);
        assert_eq!(rule.engine_dim(&data), 1.);
        assert_eq!(on("Parking Brake").engine_dim(&data), 1.);
    }

    #[test]
    fn any_effect_can_keep_or_take_the_rpm_bar() {
        let mut data = sample();
        data.extra.insert("Pit limiter".into(), 1.);
        let mut rule = on("Pit Limiter");
        rule.keep_rpm = Some(true);
        assert!(winner(std::slice::from_ref(&rule), &data, false).is_none());
        assert!(winner(std::slice::from_ref(&rule), &data, true).is_none());
        assert!(!on("Pit Limiter").keeps_rpm() && on("Low Beam").keeps_rpm());
    }

    #[test]
    fn a_game_is_only_offered_what_it_sends() {
        let truck = "Euro Truck Simulator 2";
        assert!(applies("Low Beam", truck) && applies("Fuel", truck));
        assert!(!applies("DRS On", truck) && !applies("Yellow Flag", truck));
        assert!(!applies("Low Beam", "Assetto Corsa") && applies("Yellow Flag", "Assetto Corsa"));
    }

    #[test]
    fn truck_lamps_share_the_bar_and_each_truck_is_named() {
        let mut sample = sample();
        sample.active_game = Some("Euro Truck Simulator 2".into());
        sample.metadata.insert("Truck make".into(), "Scania".into());
        sample.metadata.insert("Truck model".into(), "S".into());
        sample.extra.insert("Parking brake".into(), 1.);
        sample.extra.insert("Low beams".into(), 1.);
        assert_eq!(truck_key(&sample).as_deref(), Some("ETS2 \u{b7} Scania S"));
        let rules = [on("Parking Brake"), on("Low Beam")];
        assert!(winner(&rules, &sample, false).is_none());
        let mut frame = vec![[1, 2, 3]; 10];
        overlay(&rules, &sample, 0., 1., &mut frame);
        assert_eq!(frame[0], [255, 0, 0]);
        assert_eq!(frame[4], [240, 240, 230]);
        assert_eq!(frame[3], [1, 2, 3]);
    }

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
        assert_eq!(winner(&rules, &data, false).unwrap().effect, "Yellow Flag");
        data.extra.insert("FIA flag".into(), 0.);
        assert_eq!(winner(&rules, &data, false).unwrap().effect, "Pit Limiter");
        assert!(winner(&rules, &data, true).is_none());
    }

    #[test]
    fn fuel_uses_its_own_limit_and_old_rev_rules_are_dropped() {
        let mut data = sample();
        data.extra.insert("Fuel (L)".into(), 4.);
        assert_eq!(signal(&on("Fuel"), &data), Some(true));
        data.extra.insert("Fuel (L)".into(), 40.);
        assert_eq!(signal(&on("Fuel"), &data), Some(false));

        let saved = r#"{"telemetry_effects":[{"effect":"RPM (Racing)"},{"effect":"Fuel"}]}"#;
        let settings: crate::lighting::Settings = serde_json::from_str(saved).unwrap();
        assert_eq!(settings.telemetry_effects.len(), 1);
    }
}
