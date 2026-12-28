//! Settings stored on the steering wheel. Only the ones the attached wheel
//! answers for are offered, and every write is confirmed by reading it back.
//!
//! Registers and scales follow the command table of the previous KimDog app and
//! Boxflat.

use super::buttons;
use crate::state::AppState;
use serde::Serialize;

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    /// A slider, or a list when the definition has choices.
    Number,
    /// Red, green and blue packed into one number.
    Colour,
}

struct Definition {
    key: &'static str,
    label: &'static str,
    tab: &'static str,
    section: &'static str,
    register: &'static [u8],
    width: usize,
    shape: Shape,
    min: u32,
    max: u32,
    step: u32,
    unit: &'static str,
    /// Named values counting up from `min`; empty for a slider.
    choices: &'static [&'static str],
}

const fn number(
    key: &'static str,
    label: &'static str,
    (tab, section): (&'static str, &'static str),
    register: &'static [u8],
    width: usize,
    (min, max, step, unit): (u32, u32, u32, &'static str),
) -> Definition {
    Definition {
        key,
        label,
        tab,
        section,
        register,
        width,
        shape: Shape::Number,
        min,
        max,
        step,
        unit,
        choices: &[],
    }
}

const fn choice(
    key: &'static str,
    label: &'static str,
    place: (&'static str, &'static str),
    register: &'static [u8],
    min: u32,
    choices: &'static [&'static str],
) -> Definition {
    let max = min + choices.len() as u32 - 1;
    let mut definition = number(key, label, place, register, 1, (min, max, 1, ""));
    definition.choices = choices;
    definition
}

const fn shaped(mut definition: Definition, shape: Shape) -> Definition {
    definition.shape = shape;
    definition
}

const PERCENT: (u32, u32, u32, &str) = (0, 100, 1, "%");
const SPEED: (u32, u32, u32, &str) = (125, 5000, 125, "ms");
const STANDBY: &[&str] = &[
    "Off",
    "Constant",
    "Breathing",
    "Colour Cycle",
    "Rainbow",
    "Sand Flow",
];

const DEFINITIONS: &[Definition] = &[
    choice(
        "paddles-mode",
        "Paddle Mode",
        ("general", "Paddles"),
        &[3],
        1,
        &["Buttons", "Combined Clutch", "Separate Clutch Axes"],
    ),
    number(
        "clutch-point",
        "Clutch Bite Point",
        ("general", "Paddles"),
        &[9],
        1,
        PERCENT,
    ),
    choice(
        "stick-mode",
        "Stick D-Pad Mode",
        ("general", "Sticks and Knobs"),
        &[5],
        0,
        &["None", "Left Stick", "Right Stick"],
    ),
    choice(
        "knob-mode",
        "Knob Mode",
        ("general", "Sticks and Knobs"),
        &[10],
        0,
        &["Buttons", "Rotary / Band"],
    ),
    number(
        "idle-timeout",
        "Auto-Sleep After Idle",
        ("general", "Sleep"),
        &[33],
        2,
        (0, 600, 1, "min"),
    ),
    choice(
        "sleep-mode",
        "Sleep Light Mode",
        ("general", "Sleep"),
        &[32],
        0,
        &["Off", "Breathing"],
    ),
    shaped(
        number(
            "sleep-colour",
            "Sleep Light Colour",
            ("general", "Sleep"),
            &[36, 255, 1, 255],
            3,
            (0, 0xff_ff_ff, 1, ""),
        ),
        Shape::Colour,
    ),
    number(
        "sleep-speed",
        "Sleep Light Speed",
        ("general", "Sleep"),
        &[34, 0],
        2,
        SPEED,
    ),
    choice(
        "telemetry-mode",
        "Indicator Mode",
        ("indicator", "Indicator Lights"),
        &[28, 0],
        0,
        &["Off", "Telemetry", "Non-telemetry"],
    ),
    number(
        "rpm-brightness",
        "Indicator Brightness",
        ("indicator", "Indicator Lights"),
        &[27, 0, 255],
        1,
        PERCENT,
    ),
    number(
        "flags-brightness",
        "Flag Light Brightness",
        ("indicator", "Indicator Lights"),
        &[27, 2, 255],
        1,
        PERCENT,
    ),
    choice(
        "indicator-standby",
        "Standby Effect",
        ("indicator", "Standby"),
        &[29, 0],
        0,
        STANDBY,
    ),
    number(
        "buttons-brightness",
        "Button Light Brightness",
        ("buttons", "Button Lights"),
        &[27, 1, 255],
        1,
        PERCENT,
    ),
    choice(
        "buttons-standby",
        "Idle Effect",
        ("buttons", "Idle"),
        &[29, 1],
        0,
        STANDBY,
    ),
];

#[derive(Serialize)]
pub struct Setting {
    key: &'static str,
    label: &'static str,
    tab: &'static str,
    section: &'static str,
    min: u32,
    max: u32,
    step: u32,
    unit: &'static str,
    choices: &'static [&'static str],
    colour: bool,
    value: u32,
    /// KimDog is driving the lights, so this is what the wheel goes back to.
    held: bool,
}

#[derive(Serialize)]
pub struct Wheel {
    model: String,
    settings: Vec<Setting>,
}

fn decode(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0, |total, &byte| total << 8 | u32::from(byte))
}

/// The number on screen for the bytes a register holds.
fn shown(item: &Definition, bytes: &[u8]) -> Option<u32> {
    let value = decode(bytes);
    // A value outside the known range means this wheel uses the register
    // differently, so leave it alone.
    (item.min..=item.max).contains(&value).then_some(value)
}

/// A value as the screen words it.
fn named(item: &Definition, value: u32) -> String {
    value
        .checked_sub(item.min)
        .and_then(|index| item.choices.get(index as usize))
        .map_or_else(
            || format!("{value}{}", item.unit),
            |name| (*name).to_string(),
        )
}

/// The two settings KimDog overrides while it drives the indicator lights:
/// the lighting mode, then the standby effect.
fn override_slot(key: &str) -> Option<usize> {
    match key {
        "telemetry-mode" => Some(0),
        "indicator-standby" => Some(1),
        _ => None,
    }
}

/// What the wheel will be put back to, while KimDog is holding this setting.
fn held(state: &AppState, model: &str, key: &str) -> Option<u32> {
    if !state.rgb.read().wheel.settings.enabled {
        return None;
    }
    let &(mode, standby) = state.wheel_lighting_originals.lock().get(model)?;
    Some(u32::from([mode, standby][override_slot(key)?]))
}

pub fn load(state: &AppState) -> Result<Wheel, String> {
    buttons::with_wheel(state, |port, model| {
        let plain = crate::devices::moza::plain_rim(&model);
        let settings = DEFINITIONS
            .iter()
            .filter(|item| !(plain && (item.tab == "buttons" || item.section == "Paddles")))
            .filter_map(|item| {
                let live = shown(item, &buttons::read(port, item.register, item.width).ok()?)?;
                let held = held(state, &model, item.key);
                Some(Setting {
                    key: item.key,
                    label: item.label,
                    tab: item.tab,
                    section: item.section,
                    min: item.min,
                    max: item.max,
                    step: item.step,
                    unit: item.unit,
                    choices: item.choices,
                    colour: item.shape == Shape::Colour,
                    value: held.unwrap_or(live),
                    held: held.is_some(),
                })
            })
            .collect();
        Ok(Wheel { model, settings })
    })
}

pub fn save(state: &AppState, key: &str, value: u32) -> Result<(), String> {
    let item = DEFINITIONS
        .iter()
        .find(|item| item.key == key)
        .ok_or("Unknown wheel setting.")?;
    if !(item.min..=item.max).contains(&value) {
        return Err(format!("{} is outside the supported range.", item.label));
    }
    buttons::with_wheel(state, |port, model| {
        if let Some(slot) = override_slot(key) {
            let holding = held(state, &model, key).is_some();
            // Either way this is now the user's choice to put back later.
            if let Some(original) = state.wheel_lighting_originals.lock().get_mut(&model) {
                if slot == 0 {
                    original.0 = value as u8;
                } else {
                    original.1 = value as u8;
                }
            }
            remember(state);
            if holding {
                return Ok(());
            }
        }
        buttons::write(port, item.register, &value.to_be_bytes()[4 - item.width..]).map_err(
            |error| {
                // Say what it kept, so a rim that refuses a choice can be told apart.
                let kept = buttons::read(port, item.register, item.width)
                    .ok()
                    .map(|bytes| decode(&bytes));
                match kept {
                    Some(kept) => format!("{error} It still says {}.", named(item, kept)),
                    None => error.to_string(),
                }
            },
        )
    })
}

pub type Originals = std::collections::HashMap<String, (u8, u8)>;

fn originals_file(documents: &std::path::Path) -> std::path::PathBuf {
    documents.join("KimDog Controller/wheel-lighting.json")
}

/// Entries are only left behind when KimDog closed without putting a wheel back.
pub fn recall(documents: &std::path::Path) -> Originals {
    std::fs::read(originals_file(documents))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn remember(state: &AppState) {
    let Ok(bytes) = serde_json::to_vec(&*state.wheel_lighting_originals.lock()) else {
        return;
    };
    if let Err(error) = crate::presets::atomic_save(&originals_file(&state.documents), &bytes) {
        tracing::warn!("Could not note the wheel's lighting mode: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_are_unique_and_fit_their_width() {
        for (index, item) in DEFINITIONS.iter().enumerate() {
            assert!(item.min <= item.max, "{}", item.key);
            assert!(item.max < 1 << (8 * item.width), "{}", item.key);
            assert!(DEFINITIONS[..index]
                .iter()
                .all(|other| other.key != item.key));
        }
        assert_eq!(decode(&[1, 44]), 300);
    }
}
