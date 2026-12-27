pub mod apply;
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
const RESPONSE: &str = "Force Feedback";
const EFFECTS: &str = "Mechanical Effects";
const GAME: &str = "Game Effects";
const EQUALISER: &str = "Equaliser";
const CURVE: &str = "Force Curve";

impl Control {
    pub(crate) fn key(&self) -> &str {
        self.key
    }
    pub(crate) fn label(&self) -> &str {
        self.label
    }
    pub(crate) fn unit(&self) -> &str {
        self.unit
    }
}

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
        "Steering Range",
        (10, 2700),
        "°",
        STEERING,
        900,
    ),
    control(
        "maximumGameSteeringAngle",
        "In-Game Steering Range",
        (10, 2700),
        "°",
        STEERING,
        900,
    ),
    control(
        "softLimitStrength",
        "Soft Stop Strength",
        (0, 100),
        "%",
        STEERING,
        100,
    ),
    control(
        "gameForceFeedbackStrength",
        "Game Force Feedback",
        (0, 100),
        "%",
        RESPONSE,
        80,
    ),
    control("maximumTorque", "Torque Limit", (0, 100), "%", RESPONSE, 85),
    control(
        "gameForceFeedbackFilter",
        "Force Feedback Interpolation",
        (0, 100),
        "%",
        RESPONSE,
        0,
    ),
    control(
        "maximumSteeringSpeed",
        "Maximum Wheel Speed",
        (0, 200),
        "%",
        RESPONSE,
        100,
    ),
    control(
        "gameForceFeedbackReversal",
        "Reverse Force Feedback",
        (0, 1),
        "",
        RESPONSE,
        0,
    ),
    control(
        "mechanicalDamper",
        "Natural Damping",
        (0, 100),
        "%",
        EFFECTS,
        20,
    ),
    control(
        "mechanicalFriction",
        "Natural Friction",
        (0, 100),
        "%",
        EFFECTS,
        0,
    ),
    control(
        "naturalInertiaV2",
        "Natural Inertia",
        (0, 600),
        "%",
        EFFECTS,
        250,
    ),
    control(
        "mechanicalSpringStrength",
        "Wheel Spring",
        (0, 100),
        "%",
        EFFECTS,
        0,
    ),
    control(
        "speedDependentDamping",
        "Speed-Dependent Damping",
        (0, 100),
        "%",
        EFFECTS,
        0,
    ),
    control(
        "initialSpeedDependentDamping",
        "Damping Start Speed",
        (0, 400),
        "km/h",
        EFFECTS,
        75,
    ),
    control(
        "setGameSpringValue",
        "Game Spring",
        (0, 100),
        "%",
        GAME,
        100,
    ),
    control(
        "setGameDampingValue",
        "Game Damping",
        (0, 100),
        "%",
        GAME,
        50,
    ),
    control(
        "setGameInertiaValue",
        "Game Inertia",
        (0, 100),
        "%",
        GAME,
        50,
    ),
    control(
        "setGameFrictionValue",
        "Game Friction",
        (0, 100),
        "%",
        GAME,
        50,
    ),
    control("equalizerGain1", "10 Hz", (0, 400), "%", EQUALISER, 100),
    control("equalizerGain2", "15 Hz", (0, 400), "%", EQUALISER, 100),
    control("equalizerGain3", "25 Hz", (0, 400), "%", EQUALISER, 100),
    control("equalizerGain4", "40 Hz", (0, 400), "%", EQUALISER, 100),
    control("equalizerGain5", "60 Hz", (0, 400), "%", EQUALISER, 100),
    control("equalizerGain6", "100 Hz", (0, 400), "%", EQUALISER, 0),
    control("ffbCurveX1", "Point 1 Input", (0, 100), "%", CURVE, 20),
    control("ffbCurveX2", "Point 2 Input", (0, 100), "%", CURVE, 40),
    control("ffbCurveX3", "Point 3 Input", (0, 100), "%", CURVE, 60),
    control("ffbCurveX4", "Point 4 Input", (0, 100), "%", CURVE, 80),
    control("ffbCurveY1", "Point 1 Output", (0, 100), "%", CURVE, 20),
    control("ffbCurveY2", "Point 2 Output", (0, 100), "%", CURVE, 40),
    control("ffbCurveY3", "Point 3 Output", (0, 100), "%", CURVE, 60),
    control("ffbCurveY4", "Point 4 Output", (0, 100), "%", CURVE, 80),
    control("ffbCurveY5", "Point 5 Output", (0, 100), "%", CURVE, 100),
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
    let params = &profile
        .moza
        .as_ref()
        .filter(|preset| preset.device_type == "Motor")?
        .device_params;
    if let Some(point) = key.strip_prefix("ffbCurve") {
        return curve_value(params.get("forceFeedbackMaping")?.as_str()?, point);
    }
    let value = params.get(key)?;
    let raw = value.as_i64().or_else(|| value.as_bool().map(i64::from))?;
    let raw = i32::try_from(raw).ok()?;
    match key {
        // Pit House stores these two angle fields in half-degrees, as the base does.
        "maximumSteeringAngle" | "maximumGameSteeringAngle" => raw.checked_mul(2),
        _ => Some(raw),
    }
}

/// Pit House packs the force curve into characters: (0, 0), four (input, output)
/// points, then nothing and the output at full input.
fn curve_value(packed: &str, point: &str) -> Option<i32> {
    let values: Vec<i32> = packed.chars().map(|byte| byte as i32).collect();
    if values.len() != 12 {
        return None;
    }
    let (axis, number) = point.split_at_checked(1)?;
    let number: usize = number.parse().ok()?;
    match (axis, number) {
        ("X", 1..=4) => Some(values[number * 2]),
        ("Y", 1..=5) => Some(values[number * 2 + 1]),
        _ => None,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_pit_house_force_curve() {
        let packed = "\0\0\u{14}\u{2e}\u{28}\u{48}\u{3c}\u{56}\u{50}\u{5e}\0\u{64}";
        for (point, value) in [("X1", 20), ("Y1", 46), ("X4", 80), ("Y4", 94), ("Y5", 100)] {
            assert_eq!(curve_value(packed, point), Some(value));
        }
        assert_eq!(curve_value(packed, "X5"), None);
        assert_eq!(curve_value("", "X1"), None);
    }
}
