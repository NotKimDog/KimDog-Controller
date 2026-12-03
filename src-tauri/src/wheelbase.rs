use serde::Serialize;
use std::collections::BTreeMap;

pub type Values = BTreeMap<String, i32>;

#[derive(Serialize)]
pub struct Control {
    key: &'static str,
    label: &'static str,
    min: i32,
    max: i32,
    unit: &'static str,
    group: &'static str,
    #[serde(skip)]
    default: i32,
}

const STEERING: &str = "Steering";
const RESPONSE: &str = "Force feedback";
const EFFECTS: &str = "Mechanical effects";

const fn control(
    key: &'static str,
    label: &'static str,
    bounds: (i32, i32),
    unit: &'static str,
    group: &'static str,
    default: i32,
) -> Control {
    Control {
        key,
        label,
        min: bounds.0,
        max: bounds.1,
        unit,
        group,
        default,
    }
}

pub const CONTROLS: &[Control] = &[
    control(
        "maximumSteeringAngle",
        "Steering range",
        (10, 2700),
        "°",
        STEERING,
        900,
    ),
    control(
        "maximumGameSteeringAngle",
        "In-game steering range",
        (10, 2700),
        "°",
        STEERING,
        900,
    ),
    control(
        "softLimitStrength",
        "Soft stop strength",
        (0, 100),
        "%",
        STEERING,
        100,
    ),
    control(
        "gameForceFeedbackStrength",
        "Game force feedback",
        (0, 100),
        "%",
        RESPONSE,
        80,
    ),
    control("maximumTorque", "Torque limit", (0, 100), "%", RESPONSE, 85),
    control(
        "gameForceFeedbackFilter",
        "Force feedback smoothing",
        (0, 100),
        "%",
        RESPONSE,
        0,
    ),
    control(
        "maximumSteeringSpeed",
        "Maximum wheel speed",
        (0, 200),
        "%",
        RESPONSE,
        100,
    ),
    control(
        "gameForceFeedbackReversal",
        "Reverse force feedback",
        (0, 1),
        "",
        RESPONSE,
        0,
    ),
    control(
        "mechanicalDamper",
        "Natural damping",
        (0, 100),
        "%",
        EFFECTS,
        20,
    ),
    control(
        "mechanicalFriction",
        "Natural friction",
        (0, 100),
        "%",
        EFFECTS,
        0,
    ),
    control(
        "naturalInertiaV2",
        "Natural inertia",
        (0, 600),
        "%",
        EFFECTS,
        250,
    ),
    control(
        "mechanicalSpringStrength",
        "Wheel spring",
        (0, 100),
        "%",
        EFFECTS,
        0,
    ),
    control(
        "speedDependentDamping",
        "Speed-dependent damping",
        (0, 100),
        "%",
        EFFECTS,
        0,
    ),
    control(
        "initialSpeedDependentDamping",
        "Damping start speed",
        (0, 400),
        "km/h",
        EFFECTS,
        75,
    ),
];

pub fn preset_value(profile: &crate::lighting::LightingProfile, key: &str) -> Option<i32> {
    if let Some(value) = profile
        .wheelbase
        .as_ref()
        .and_then(|values| values.get(key))
    {
        // KimDog stores edited angles in degrees.
        return Some(*value);
    }
    let value = profile
        .moza
        .as_ref()
        .filter(|preset| preset.device_type == "Motor")?
        .device_params
        .get(key)?;
    let raw = value.as_i64().or_else(|| value.as_bool().map(i64::from))?;
    let raw = i32::try_from(raw).ok()?;
    match key {
        // Pit House stores these two angle fields in half-degrees, as the base does.
        "maximumSteeringAngle" | "maximumGameSteeringAngle" => raw.checked_mul(2),
        _ => Some(raw),
    }
}

pub fn settings(profile: &crate::lighting::LightingProfile) -> Values {
    CONTROLS
        .iter()
        .map(|spec| {
            let value = preset_value(profile, spec.key)
                .filter(|value| (spec.min..=spec.max).contains(value))
                .unwrap_or(spec.default);
            (spec.key.to_owned(), value)
        })
        .collect()
}

pub fn validate(values: &Values) -> Result<(), String> {
    if values.len() != CONTROLS.len() {
        return Err("The wheelbase preset is missing settings.".into());
    }
    for spec in CONTROLS {
        if !values
            .get(spec.key)
            .is_some_and(|value| (spec.min..=spec.max).contains(value))
        {
            return Err(format!(
                "{} must be between {} and {}.",
                spec.label, spec.min, spec.max
            ));
        }
    }
    Ok(())
}
