//! Settings stored on MOZA hardware itself.
//!
//! The command numbers and value scales are the ones Boxflat uses. Nothing is
//! offered for writing unless the device first answered with a value inside the
//! expected range, and every write is read back.

use crate::devices::{protocol::response_device, DeviceKind};
use crate::{state::AppState, wheelbase_apply::Session};
use serde::Serialize;
use std::{
    io::{self, Read, Write},
    sync::Arc,
    time::{Duration, Instant},
};
use tauri::State;

const BASE: u8 = 0x13;
/// A base plugged in by USB answers its general settings here, as do devices on their own port.
const MAIN: u8 = 0x12;
const WHEEL: u8 = 0x17;
const PEDALS: u8 = 0x19;
const SHIFTER: u8 = 0x1a;
const HANDBRAKE: u8 = 0x1b;
const ANSWER_WITHIN: Duration = Duration::from_millis(700);

#[derive(Clone, Copy)]
enum Kind {
    /// The number on screen is `(wire - add) / mul`.
    Range {
        min: f64,
        max: f64,
        step: f64,
        unit: &'static str,
        mul: f64,
        add: f64,
        /// Sent as a big-endian float rather than an integer.
        float: bool,
    },
    /// Labels and the number each one is on the wire.
    Choice(&'static [(&'static str, u32)]),
}

struct Item {
    key: &'static str,
    group: &'static str,
    label: &'static str,
    /// Overrides the device's own address.
    address: Option<u8>,
    read: u8,
    write: u8,
    read_id: &'static [u8],
    write_id: &'static [u8],
    size: usize,
    kind: Kind,
    /// Asked before writing.
    warning: Option<&'static str>,
}

const fn range(min: f64, max: f64, step: f64, unit: &'static str, mul: f64, add: f64) -> Kind {
    Kind::Range {
        min,
        max,
        step,
        unit,
        mul,
        add,
        float: false,
    }
}
const fn percent_float() -> Kind {
    Kind::Range {
        min: 0.0,
        max: 100.0,
        step: 1.0,
        unit: "%",
        mul: 1.0,
        add: 0.0,
        float: true,
    }
}
const ON_OFF: Kind = Kind::Choice(&[("Off", 0), ("On", 1)]);
const AXIS_DIRECTION: Kind = Kind::Choice(&[("Normal", 0), ("Reversed", 1)]);

#[allow(clippy::too_many_arguments)]
const fn item(
    key: &'static str,
    group: &'static str,
    label: &'static str,
    (read, write): (u8, u8),
    id: &'static [u8],
    size: usize,
    kind: Kind,
) -> Item {
    Item {
        key,
        group,
        label,
        address: None,
        read,
        write,
        read_id: id,
        write_id: id,
        size,
        kind,
        warning: None,
    }
}

/// A general setting of the base, read and written under different ids.
const fn main_item(
    key: &'static str,
    label: &'static str,
    read_id: &'static [u8],
    write_id: &'static [u8],
    kind: Kind,
) -> Item {
    Item {
        key,
        group: "Base",
        label,
        address: Some(MAIN),
        read: 31,
        write: 31,
        read_id,
        write_id,
        size: 1,
        kind,
        warning: None,
    }
}

/// How strongly the base plays one of the effects a game asks for.
const fn game_effect(
    key: &'static str,
    label: &'static str,
    read_id: &'static [u8],
    write_id: &'static [u8],
) -> Item {
    let kind = range(0.0, 100.0, 1.0, "%", 2.55, 0.0);
    let mut item = main_item(key, label, read_id, write_id, kind);
    item.group = "Game effect strength";
    item
}

const fn warn(mut item: Item, warning: &'static str) -> Item {
    item.warning = Some(warning);
    item
}

const BASE_REGISTER: (u8, u8) = (40, 41);
const fn eq(key: &'static str, label: &'static str, id: &'static [u8]) -> Item {
    item(
        key,
        "Force feedback equaliser",
        label,
        BASE_REGISTER,
        id,
        2,
        range(0.0, 400.0, 5.0, "%", 1.0, 0.0),
    )
}
const fn curve(key: &'static str, label: &'static str, id: &'static [u8]) -> Item {
    item(
        key,
        "Force curve",
        label,
        BASE_REGISTER,
        id,
        1,
        range(0.0, 100.0, 1.0, "%", 1.0, 0.0),
    )
}

static BASE_ITEMS: &[Item] = &[
    item(
        "softStrength",
        "Soft stop",
        "Strength",
        BASE_REGISTER,
        &[27],
        2,
        Kind::Choice(&[("Soft", 56), ("Middle", 78), ("Hard", 100)]),
    ),
    item(
        "softStiffness",
        "Soft stop",
        "Stiffness",
        BASE_REGISTER,
        &[31],
        2,
        range(1.0, 10.0, 1.0, "", 400.0 / 9.0, 100.0 - 400.0 / 9.0),
    ),
    item(
        "softRetain",
        "Soft stop",
        "Keep game forces at the stop",
        BASE_REGISTER,
        &[28],
        2,
        ON_OFF,
    ),
    item(
        "road",
        "Feel",
        "Road sensitivity",
        BASE_REGISTER,
        &[12],
        2,
        range(0.0, 10.0, 1.0, "", 4.0, 10.0),
    ),
    game_effect("gameSpring", "Spring", &[79, 8], &[78, 8]),
    game_effect("gameDamper", "Damper", &[79, 9], &[78, 9]),
    game_effect("gameInertia", "Inertia", &[79, 10], &[78, 10]),
    game_effect("gameFriction", "Friction", &[79, 11], &[78, 11]),
    item(
        "wheelInertia",
        "Feel",
        "Steering wheel inertia",
        BASE_REGISTER,
        &[19],
        2,
        range(100.0, 4000.0, 50.0, "", 1.0, 0.0),
    ),
    eq("eq1", "Band 1", &[14]),
    eq("eq2", "Band 2", &[15]),
    eq("eq3", "Band 3", &[16]),
    eq("eq4", "Band 4", &[17]),
    eq("eq5", "Band 5", &[20]),
    eq("eq6", "Band 6", &[44]),
    curve("curveX1", "Point 1 input", &[34, 1]),
    curve("curveX2", "Point 2 input", &[34, 2]),
    curve("curveX3", "Point 3 input", &[34, 3]),
    curve("curveX4", "Point 4 input", &[34, 4]),
    curve("curve1", "Point 1", &[34, 5]),
    curve("curve2", "Point 2", &[34, 6]),
    curve("curve3", "Point 3", &[34, 7]),
    curve("curve4", "Point 4", &[34, 8]),
    curve("curve5", "Point 5", &[34, 9]),
    warn(
        item(
            "protection",
            "Safety",
            "Hands-off protection",
            BASE_REGISTER,
            &[13],
            2,
            ON_OFF,
        ),
        "Hands-off protection stops the wheel spinning up when you let go. Change it?",
    ),
    item(
        "protectionMode",
        "Safety",
        "Protection mode",
        BASE_REGISTER,
        &[45],
        2,
        Kind::Choice(&[("Mode 1", 1), ("Mode 2", 2)]),
    ),
    warn(
        item(
            "temperatureStrategy",
            "Safety",
            "Temperature strategy",
            BASE_REGISTER,
            &[30],
            2,
            Kind::Choice(&[("Conservative", 0), ("Radical", 1)]),
        ),
        "Radical lets the motor run hotter before it backs off. Change it?",
    ),
    warn(
        item(
            "forceFeedback",
            "Safety",
            "Force feedback",
            BASE_REGISTER,
            &[254],
            2,
            Kind::Choice(&[("On", 0), ("Off", 1)]),
        ),
        "This switches the motor's force feedback on or off. Keep hands clear of the rim. Change it?",
    ),
    warn(
        main_item("workMode", "Standby mode", &[52], &[51], ON_OFF),
        "Standby mode changes whether the base drives the motor. Change it?",
    ),
    main_item("baseLight", "Base status light", &[8], &[9], ON_OFF),
    main_item(
        "bluetooth",
        "Bluetooth",
        &[70],
        &[71],
        Kind::Choice(&[("Off", 0), ("On", 85)]),
    ),
    Item {
        key: "startupSound",
        group: "Base",
        label: "Startup sound",
        address: None,
        read: 42,
        write: 42,
        read_id: &[67, 4],
        write_id: &[67, 3],
        size: 1,
        kind: ON_OFF,
        warning: None,
    },
    Item {
        key: "startupVolume",
        group: "Base",
        label: "Startup sound volume",
        address: None,
        read: 42,
        write: 42,
        read_id: &[68, 1],
        write_id: &[68, 0],
        size: 1,
        kind: range(0.0, 100.0, 1.0, "%", 2.55, 0.0),
        warning: None,
    },
];

const RIM_REGISTER: (u8, u8) = (64, 63);
const fn knob(key: &'static str, label: &'static str, id: &'static [u8]) -> Item {
    item(
        key,
        "Rotary knobs",
        label,
        RIM_REGISTER,
        id,
        1,
        Kind::Choice(&[("Buttons", 0), ("Knob", 1)]),
    )
}

static WHEEL_ITEMS: &[Item] = &[
    item(
        "paddles",
        "Paddles",
        "Clutch paddle mode",
        RIM_REGISTER,
        &[3],
        1,
        Kind::Choice(&[("Buttons", 1), ("Combined", 2), ("Split", 3)]),
    ),
    item(
        "bitePoint",
        "Paddles",
        "Clutch bite point",
        RIM_REGISTER,
        &[9],
        1,
        range(5.0, 95.0, 1.0, "%", 1.0, 0.0),
    ),
    item(
        "stick",
        "Sticks",
        "Stick D-pad mode",
        RIM_REGISTER,
        &[5],
        1,
        Kind::Choice(&[("None", 0), ("Left", 1), ("Right", 2)]),
    ),
    knob("knob1", "Knob 1", &[42, 0]),
    knob("knob2", "Knob 2", &[42, 1]),
    knob("knob3", "Knob 3", &[42, 2]),
    knob("knob4", "Knob 4", &[42, 3]),
    knob("knob5", "Knob 5", &[42, 4]),
];

const PEDAL_REGISTER: (u8, u8) = (35, 36);
macro_rules! pedal {
    ($name:literal, $group:literal, $dir:literal, $min:literal, $max:literal, $y:expr) => {
        [
            item(
                concat!($name, "Direction"),
                $group,
                "Direction",
                PEDAL_REGISTER,
                &[$dir],
                2,
                AXIS_DIRECTION,
            ),
            item(
                concat!($name, "Min"),
                $group,
                "Range start",
                PEDAL_REGISTER,
                &[$min],
                2,
                range(0.0, 100.0, 1.0, "%", 1.0, 0.0),
            ),
            item(
                concat!($name, "Max"),
                $group,
                "Range end",
                PEDAL_REGISTER,
                &[$max],
                2,
                range(0.0, 100.0, 1.0, "%", 1.0, 0.0),
            ),
            item(
                concat!($name, "Y1"),
                $group,
                "Curve at 20%",
                PEDAL_REGISTER,
                &[$y[0]],
                4,
                percent_float(),
            ),
            item(
                concat!($name, "Y2"),
                $group,
                "Curve at 40%",
                PEDAL_REGISTER,
                &[$y[1]],
                4,
                percent_float(),
            ),
            item(
                concat!($name, "Y3"),
                $group,
                "Curve at 60%",
                PEDAL_REGISTER,
                &[$y[2]],
                4,
                percent_float(),
            ),
            item(
                concat!($name, "Y4"),
                $group,
                "Curve at 80%",
                PEDAL_REGISTER,
                &[$y[3]],
                4,
                percent_float(),
            ),
            item(
                concat!($name, "Y5"),
                $group,
                "Curve at 100%",
                PEDAL_REGISTER,
                &[$y[4]],
                4,
                percent_float(),
            ),
        ]
    };
}
static THROTTLE: [Item; 8] = pedal!("throttle", "Throttle", 1, 2, 3, [14, 15, 16, 17, 27]);
static BRAKE: [Item; 8] = pedal!("brake", "Brake", 4, 5, 6, [18, 19, 20, 21, 28]);
static CLUTCH: [Item; 8] = pedal!("clutch", "Clutch", 7, 8, 9, [22, 23, 24, 25, 29]);
static BRAKE_SENSOR: [Item; 1] = [item(
    "brakeSensor",
    "Brake",
    "Load cell share",
    PEDAL_REGISTER,
    &[26],
    4,
    percent_float(),
)];

const HANDBRAKE_REGISTER: (u8, u8) = (91, 92);
const fn lever(key: &'static str, label: &'static str, id: &'static [u8]) -> Item {
    item(
        key,
        "Curve",
        label,
        HANDBRAKE_REGISTER,
        id,
        4,
        percent_float(),
    )
}
static HANDBRAKE_ITEMS: &[Item] = &[
    item(
        "direction",
        "Lever",
        "Direction",
        HANDBRAKE_REGISTER,
        &[1],
        2,
        AXIS_DIRECTION,
    ),
    item(
        "mode",
        "Lever",
        "Acts as",
        HANDBRAKE_REGISTER,
        &[11],
        2,
        Kind::Choice(&[("Axis", 0), ("Button", 1)]),
    ),
    item(
        "threshold",
        "Lever",
        "Button trigger point",
        HANDBRAKE_REGISTER,
        &[10],
        2,
        range(0.0, 100.0, 1.0, "%", 1.0, 0.0),
    ),
    item(
        "min",
        "Lever",
        "Range start",
        HANDBRAKE_REGISTER,
        &[2],
        2,
        range(0.0, 100.0, 1.0, "%", 1.0, 0.0),
    ),
    item(
        "max",
        "Lever",
        "Range end",
        HANDBRAKE_REGISTER,
        &[3],
        2,
        range(0.0, 100.0, 1.0, "%", 1.0, 0.0),
    ),
    lever("y1", "At 20%", &[5]),
    lever("y2", "At 40%", &[6]),
    lever("y3", "At 60%", &[7]),
    lever("y4", "At 80%", &[8]),
    lever("y5", "At 100%", &[9]),
];

static SHIFTER_ITEMS: &[Item] = &[item(
    "direction",
    "Shifter",
    "Direction",
    (81, 82),
    &[5],
    2,
    AXIS_DIRECTION,
)];

fn items(kind: &DeviceKind) -> Vec<&'static Item> {
    match kind {
        DeviceKind::Wheelbase => BASE_ITEMS.iter().collect(),
        DeviceKind::Wheel => WHEEL_ITEMS.iter().collect(),
        DeviceKind::Pedals => THROTTLE
            .iter()
            .chain(&BRAKE)
            .chain(&BRAKE_SENSOR)
            .chain(&CLUTCH)
            .collect(),
        DeviceKind::Handbrake => HANDBRAKE_ITEMS.iter().collect(),
        DeviceKind::Shifter => SHIFTER_ITEMS.iter().collect(),
        _ => Vec::new(),
    }
}

/// What each device can be calibrated for: name, instruction, group, start id, stop id.
type Calibration = (&'static str, &'static str, u8, u8, u8);
fn calibrations(kind: &DeviceKind) -> &'static [Calibration] {
    match kind {
        DeviceKind::Pedals => &[
            (
                "Throttle",
                "Press the throttle all the way down once, then let go.",
                38,
                12,
                16,
            ),
            (
                "Brake",
                "Press the brake as hard as you ever would once, then let go.",
                38,
                13,
                17,
            ),
            (
                "Clutch",
                "Press the clutch all the way down once, then let go.",
                38,
                14,
                18,
            ),
        ],
        DeviceKind::Handbrake => &[(
            "Handbrake",
            "Pull the handbrake fully once, then release it.",
            94,
            3,
            4,
        )],
        DeviceKind::Shifter => &[(
            "Shifter",
            "Shift into reverse, then 7th, then reverse again, then neutral.",
            84,
            3,
            4,
        )],
        _ => &[],
    }
}

/// The number on screen, when the wire bytes make sense for this setting.
fn decode(item: &Item, bytes: &[u8]) -> Option<f64> {
    if bytes.len() != item.size {
        return None;
    }
    let integer = || {
        bytes
            .iter()
            .fold(0u32, |sum, &byte| sum << 8 | u32::from(byte))
    };
    match item.kind {
        Kind::Choice(choices) => {
            let wire = integer();
            choices
                .iter()
                .any(|&(_, value)| value == wire)
                .then_some(f64::from(wire))
        }
        Kind::Range {
            min,
            max,
            mul,
            add,
            float,
            ..
        } => {
            let wire = if float {
                f64::from(f32::from_be_bytes(bytes.try_into().ok()?))
            } else {
                f64::from(integer())
            };
            let shown = (wire - add) / mul;
            (shown >= min - 0.5 && shown <= max + 0.5).then(|| shown.clamp(min, max).round())
        }
    }
}

fn encode(item: &Item, shown: f64) -> Result<Vec<u8>, String> {
    let refused = || format!("{} is outside its supported range.", item.label);
    let wire = match item.kind {
        Kind::Choice(choices) => choices
            .iter()
            .map(|&(_, value)| f64::from(value))
            .find(|&value| value == shown)
            .ok_or_else(refused)?,
        Kind::Range {
            min,
            max,
            mul,
            add,
            float,
            ..
        } => {
            if !(min..=max).contains(&shown) {
                return Err(refused());
            }
            let wire = shown * mul + add;
            if float {
                return Ok((wire as f32).to_be_bytes().to_vec());
            }
            wire.round()
        }
    };
    Ok((wire as u32).to_be_bytes()[4 - item.size..].to_vec())
}

/// The value bytes of a reply. Some firmware pads a one-byte gain to two with a
/// zero on either side.
fn value_in(item: &Item, bytes: &[u8]) -> Option<Vec<u8>> {
    match *bytes {
        _ if bytes.len() == item.size => Some(bytes.to_vec()),
        [0, value] | [value, 0] if item.size == 1 && item.read_id.len() == 2 => Some(vec![value]),
        _ => None,
    }
}

/// Asks for every setting at once and collects whatever answers in time, so one
/// that a device does not have costs no extra waiting.
fn read_all<T: Read + Write>(
    session: &mut Session<T>,
    address: u8,
    wanted: &[&'static Item],
) -> io::Result<Vec<Option<Vec<u8>>>> {
    let mut found: Vec<Option<Vec<u8>>> = vec![None; wanted.len()];
    for item in wanted {
        let mut probe = vec![0; item.size];
        probe[item.size - 1] = 1;
        session.send(
            item.read,
            item.address.unwrap_or(address),
            item.read_id,
            &probe,
        )?;
    }
    let deadline = Instant::now() + ANSWER_WITHIN;
    while Instant::now() < deadline && found.iter().any(Option::is_none) {
        let Some(replies) = session.receive()? else {
            continue;
        };
        for reply in replies {
            let answered = wanted.iter().position(|item| {
                reply.group == item.read | 0x80
                    && reply.device == response_device(item.address.unwrap_or(address))
                    && reply.payload.starts_with(item.read_id)
                    && value_in(item, &reply.payload[item.read_id.len()..]).is_some()
            });
            if let Some(index) = answered {
                let item = wanted[index];
                found[index] = value_in(item, &reply.payload[item.read_id.len()..]);
            }
        }
    }
    Ok(found)
}

struct Target {
    kind: DeviceKind,
    port: String,
    /// Addresses to try, the likeliest first.
    addresses: Vec<u8>,
}

fn target(state: &AppState, id: &str) -> Result<Target, String> {
    let devices = crate::commands::with_rim(state, state.devices.read().clone());
    let device = devices
        .iter()
        .find(|device| device.id == id && device.connected)
        .ok_or("That device is no longer connected.")?;
    if !device.manufacturer.eq_ignore_ascii_case("MOZA") {
        return Err("KimDog can only change settings stored on MOZA hardware.".into());
    }
    let address = match device.kind {
        DeviceKind::Wheelbase => BASE,
        DeviceKind::Wheel => WHEEL,
        DeviceKind::Pedals => PEDALS,
        DeviceKind::Shifter => SHIFTER,
        DeviceKind::Handbrake => HANDBRAKE,
        _ => return Err("This device has no settings KimDog knows.".into()),
    };
    // Gear without its own USB cable is reached through the base.
    let own = device
        .port
        .clone()
        .filter(|_| device.kind != DeviceKind::Wheel);
    let addresses = if own.is_some() && device.kind != DeviceKind::Wheelbase {
        vec![address, MAIN]
    } else {
        vec![address]
    };
    let port = own
        .or_else(|| {
            devices
                .iter()
                .find(|other| {
                    other.connected
                        && other.kind == DeviceKind::Wheelbase
                        && other.manufacturer.eq_ignore_ascii_case("MOZA")
                })
                .and_then(|base| base.port.clone())
        })
        .ok_or("Connect the wheelbase this device plugs into.")?;
    Ok(Target {
        kind: device.kind.clone(),
        port,
        addresses,
    })
}

#[derive(Serialize)]
pub struct Choice {
    label: &'static str,
    value: u32,
}

#[derive(Serialize)]
pub struct Setting {
    key: &'static str,
    group: &'static str,
    label: &'static str,
    min: f64,
    max: f64,
    step: f64,
    unit: &'static str,
    choices: Vec<Choice>,
    /// Missing when the device's answer was not one KimDog understands.
    value: Option<f64>,
    warning: Option<&'static str>,
}

#[derive(Serialize)]
pub struct Found {
    settings: Vec<Setting>,
    calibrations: Vec<(&'static str, &'static str)>,
}

fn view(item: &'static Item, bytes: &[u8]) -> Setting {
    let (min, max, step, unit) = match item.kind {
        Kind::Range {
            min,
            max,
            step,
            unit,
            ..
        } => (min, max, step, unit),
        Kind::Choice(_) => (0.0, 0.0, 0.0, ""),
    };
    let choices = match item.kind {
        Kind::Choice(choices) => choices
            .iter()
            .map(|&(label, value)| Choice { label, value })
            .collect(),
        Kind::Range { .. } => Vec::new(),
    };
    Setting {
        key: item.key,
        group: item.group,
        label: item.label,
        min,
        max,
        step,
        unit,
        choices,
        value: decode(item, bytes),
        warning: item.warning,
    }
}

fn read_settings(state: &AppState, id: &str) -> Result<Found, String> {
    let target = target(state, id)?;
    let wanted = items(&target.kind);
    crate::wheelbase_apply::with_port(state, &target.port, |session| {
        let mut settings = Vec::new();
        for &address in &target.addresses {
            let found = read_all(session, address, &wanted).map_err(|error| error.to_string())?;
            settings = wanted
                .iter()
                .zip(found)
                .filter_map(|(item, bytes)| Some(view(item, &bytes?)))
                .collect();
            if !settings.is_empty() {
                break;
            }
        }
        if settings.is_empty() {
            return Err("The device did not answer any settings questions.".into());
        }
        Ok(Found {
            settings,
            calibrations: calibrations(&target.kind)
                .iter()
                .map(|&(name, how, ..)| (name, how))
                .collect(),
        })
    })
}

fn write_setting(state: &AppState, id: &str, key: &str, value: f64) -> Result<f64, String> {
    let target = target(state, id)?;
    let item = items(&target.kind)
        .into_iter()
        .find(|item| item.key == key)
        .ok_or("Unknown setting.")?;
    let bytes = encode(item, value)?;
    crate::wheelbase_apply::with_port(state, &target.port, |session| {
        let failed = |error: io::Error| error.to_string();
        for &address in &target.addresses {
            let before = read_all(session, address, &[item]).map_err(failed)?;
            // Only write where the current value was understood.
            if before[0]
                .as_deref()
                .and_then(|old| decode(item, old))
                .is_none()
            {
                continue;
            }
            session
                .send(
                    item.write,
                    item.address.unwrap_or(address),
                    item.write_id,
                    &bytes,
                )
                .map_err(failed)?;
            std::thread::sleep(Duration::from_millis(60));
            let after = read_all(session, address, &[item]).map_err(failed)?;
            return after[0]
                .as_deref()
                .and_then(|new| decode(item, new))
                .filter(|&new| (new - value).abs() < 0.5)
                .ok_or_else(|| format!("{} did not keep the new value.", item.label));
        }
        Err(format!(
            "{} could not be read, so it was not changed.",
            item.label
        ))
    })
}

fn run_calibration(state: &AppState, id: &str, name: &str, start: bool) -> Result<(), String> {
    let target = target(state, id)?;
    let &(_, _, group, begin, end) = calibrations(&target.kind)
        .iter()
        .find(|calibration| calibration.0 == name)
        .ok_or("This device cannot be calibrated that way.")?;
    let wanted = items(&target.kind);
    crate::wheelbase_apply::with_port(state, &target.port, |session| {
        let failed = |error: io::Error| error.to_string();
        // Send it only to the address that actually answers.
        for &address in &target.addresses {
            let found = read_all(session, address, &wanted[..1]).map_err(failed)?;
            if found[0].is_some() {
                let command = if start { begin } else { end };
                return session
                    .send(group, address, &[command], &[0, 1])
                    .map_err(failed);
            }
        }
        Err("The device did not answer, so calibration was not started.".into())
    })
}

#[tauri::command]
pub async fn read_device_settings(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<Found, String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || read_settings(&state, &id))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn write_device_setting(
    state: State<'_, Arc<AppState>>,
    id: String,
    key: String,
    value: f64,
) -> Result<f64, String> {
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || write_setting(&state, &id, &key, value))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn calibrate_device(
    state: State<'_, Arc<AppState>>,
    id: String,
    name: String,
    start: bool,
) -> Result<(), String> {
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || run_calibration(&state, &id, &name, start))
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(kind: DeviceKind, key: &str) -> &'static Item {
        items(&kind)
            .into_iter()
            .find(|item| item.key == key)
            .unwrap()
    }

    #[test]
    fn values_convert_both_ways_and_refuse_nonsense() {
        let stiffness = find(DeviceKind::Wheelbase, "softStiffness");
        for shown in 1..=10 {
            let bytes = encode(stiffness, f64::from(shown)).unwrap();
            assert_eq!(decode(stiffness, &bytes), Some(f64::from(shown)));
        }
        assert_eq!(encode(stiffness, 10.0).unwrap(), 500u16.to_be_bytes());
        assert!(encode(stiffness, 11.0).is_err());
        assert_eq!(decode(stiffness, &9000u16.to_be_bytes()), None);

        let strength = find(DeviceKind::Wheelbase, "softStrength");
        assert_eq!(encode(strength, 78.0).unwrap(), [0, 78]);
        assert!(encode(strength, 60.0).is_err());

        let curve = find(DeviceKind::Pedals, "brakeY3");
        assert_eq!(encode(curve, 60.0).unwrap(), 60f32.to_be_bytes());
        assert_eq!(decode(curve, &60f32.to_be_bytes()), Some(60.0));
        assert_eq!(decode(curve, &[0, 60]), None);
    }

    #[test]
    fn game_effect_strengths_use_the_whole_byte() {
        let spring = find(DeviceKind::Wheelbase, "gameSpring");
        assert_eq!(encode(spring, 100.0).unwrap(), [255]);
        for shown in 0..=100 {
            let bytes = encode(spring, f64::from(shown)).unwrap();
            assert_eq!(decode(spring, &bytes), Some(f64::from(shown)));
        }
    }

    #[test]
    fn a_padded_gain_reply_is_still_understood() {
        let spring = find(DeviceKind::Wheelbase, "gameSpring");
        assert_eq!(value_in(spring, &[255]), Some(vec![255]));
        assert_eq!(value_in(spring, &[0, 128]), Some(vec![128]));
        assert_eq!(value_in(spring, &[128, 0]), Some(vec![128]));
        assert_eq!(value_in(spring, &[1, 2]), None);
    }

    #[test]
    fn every_setting_has_its_own_key() {
        for kind in [
            DeviceKind::Wheelbase,
            DeviceKind::Wheel,
            DeviceKind::Pedals,
            DeviceKind::Handbrake,
            DeviceKind::Shifter,
        ] {
            let all = items(&kind);
            let keys: std::collections::BTreeSet<_> = all.iter().map(|item| item.key).collect();
            assert_eq!(keys.len(), all.len());
        }
    }
}
