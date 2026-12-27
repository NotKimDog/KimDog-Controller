use super::{linux_keyboard::Keyboard, Axis, Device, HandbrakeMode, Press, VirtualAxis};
use crate::state::AppState;
use evdev::{
    uinput::VirtualDevice, AbsInfo, AbsoluteAxisCode, AttributeSet, InputEvent, KeyCode,
    UinputAbsSetup,
};
use std::{
    collections::{BTreeMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{atomic::Ordering, Weak},
    thread,
    time::{Duration, Instant},
};

const OUTPUT_NAME: &str = "KimDog Virtual Controller";
pub(crate) const OUTPUT_BUTTONS: usize = 56;
const AXIS_MAX: i32 = 32767;
const OUTPUT_AXES: [AbsoluteAxisCode; 8] = [
    AbsoluteAxisCode::ABS_X,
    AbsoluteAxisCode::ABS_Y,
    AbsoluteAxisCode::ABS_Z,
    AbsoluteAxisCode::ABS_RX,
    AbsoluteAxisCode::ABS_RY,
    AbsoluteAxisCode::ABS_RZ,
    AbsoluteAxisCode::ABS_THROTTLE,
    AbsoluteAxisCode::ABS_RUDDER,
];

#[derive(Clone, Copy, PartialEq, Eq)]
struct Report {
    buttons: [bool; OUTPUT_BUTTONS],
    axes: [i32; OUTPUT_AXES.len()],
}

impl Report {
    const NEUTRAL: Self = Self {
        buttons: [false; OUTPUT_BUTTONS],
        axes: [0; OUTPUT_AXES.len()],
    };

    fn events(self, previous: Self) -> Vec<InputEvent> {
        let mut events: Vec<_> = output_codes()
            .zip(self.buttons.into_iter().zip(previous.buttons))
            .filter(|(_, (pressed, last))| pressed != last)
            .map(|(code, (pressed, _))| InputEvent::new(1, code.0, i32::from(pressed)))
            .collect();
        events.extend(
            OUTPUT_AXES
                .into_iter()
                .zip(self.axes.into_iter().zip(previous.axes))
                .filter(|(_, (value, last))| value != last)
                .map(|(code, (value, _))| InputEvent::new(3, code.0, value)),
        );
        events
    }
}

fn output_button(button: u8) -> Option<usize> {
    button
        .checked_sub(1)
        .map(usize::from)
        .filter(|index| *index < OUTPUT_BUTTONS)
}

fn output_axis(travel: Option<f64>) -> i32 {
    (travel.unwrap_or(0.) * f64::from(AXIS_MAX)).round() as i32
}

fn controller_name(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    name.trim_start_matches("gudsen ")
        .trim_start_matches("moza ")
        .to_owned()
}

struct Controller {
    input: evdev::Device,
    buttons: Vec<KeyCode>,
    held: [bool; 128],
    path: PathBuf,
}

fn inventory() -> BTreeMap<String, PathBuf> {
    let mut devices = BTreeMap::new();
    let mut seen = HashSet::new();
    for directory in ["/dev/input/by-id", "/dev/input/by-path"] {
        let mut paths: Vec<_> = fs::read_dir(directory)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.to_string_lossy().ends_with("-event-joystick"))
            .collect();
        paths.sort();
        for path in paths {
            if let Ok(target) = fs::canonicalize(&path) {
                if seen.insert(target) {
                    devices.insert(format!("linux:{}", path.display()), path);
                }
            }
        }
    }
    devices
}

fn open_controller(path: &Path) -> io::Result<Controller> {
    let input = evdev::Device::open(path)?;
    let buttons = input
        .supported_keys()
        .into_iter()
        .flat_map(|keys| keys.iter())
        .filter(|code| code.0 >= 0x100)
        .take(128)
        .collect();
    Ok(Controller {
        input,
        buttons,
        held: [false; 128],
        path: fs::canonicalize(path)?,
    })
}

fn output_codes() -> impl Iterator<Item = KeyCode> {
    (0..16)
        .map(|index| KeyCode(KeyCode::BTN_TRIGGER.0 + index))
        .chain((0..40).map(|index| KeyCode(KeyCode::BTN_TRIGGER_HAPPY1.0 + index)))
}

fn create_output() -> io::Result<VirtualDevice> {
    let mut keys = AttributeSet::new();
    for code in output_codes() {
        keys.insert(code);
    }
    let mut builder = VirtualDevice::builder()?
        .name(OUTPUT_NAME)
        .with_keys(&keys)?;
    for code in OUTPUT_AXES {
        builder = builder.with_absolute_axis(&UinputAbsSetup::new(
            code,
            AbsInfo::new(0, 0, AXIS_MAX, 0, 0, 0),
        ))?;
    }
    builder.build()
}

/// The settings with only the running game's buttons, on the keys the game is set to.
fn keys_in_force(settings: &super::Settings, game: Option<&str>) -> super::Settings {
    let mut settings = settings.clone();
    settings.bindings = super::settings::for_game(&settings.bindings, game);
    crate::games::game_keys::resolve(&mut settings.bindings, game);
    settings
}

pub(super) fn run(weak: Weak<AppState>) {
    let mut devices = BTreeMap::<String, Controller>::new();
    let mut keyboard = Keyboard::new(weak.clone());
    let mut output = None;
    let mut sent = Report::NEUTRAL;
    let mut previous_handbrake = None;
    let mut handbrake_pressed = false;
    let mut last_axis_sample = Instant::now();
    let mut filters: [AxisFilter; 3] = Default::default();
    let mut monitor = super::health::Monitor::default();
    let mut sequence = 0;
    let mut next_scan = Instant::now();
    let mut next_retry = Instant::now();
    while let Some(state) = weak.upgrade() {
        if state.rgb_stop.load(Ordering::Acquire) {
            break;
        }
        let now = Instant::now();
        if now >= next_scan {
            next_scan = now + Duration::from_secs(1);
            let attached = inventory();
            devices.retain(|id, device| {
                attached
                    .get(id)
                    .and_then(|path| fs::canonicalize(path).ok())
                    == Some(device.path.clone())
            });
            let mut inaccessible = 0;
            for (id, path) in attached {
                if devices.contains_key(&id) {
                    continue;
                }
                match open_controller(&path) {
                    Ok(device) if device.input.name() != Some(OUTPUT_NAME) => {
                        devices.insert(id, device);
                    }
                    Err(_) => inaccessible += 1,
                    _ => {}
                }
            }
            let mut input = state.input.write();
            input.view.devices = devices
                .iter()
                .map(|(id, device)| Device {
                    id: id.clone(),
                    name: device.input.name().unwrap_or("Controller").into(),
                    button_count: device.buttons.len(),
                })
                .collect();
            input.view.virtual_button_capacity = Some(OUTPUT_BUTTONS);
            input.view.note = format!("{} Linux controllers connected", devices.len());
            if inaccessible > 0 {
                input
                    .view
                    .note
                    .push_str(&format!(" · {inaccessible} could not be opened"));
            }
        }

        let mut last_press = None;
        let mut axes = Vec::new();
        devices.retain(|id, device| {
            let Ok(keys) = device.input.get_key_state() else {
                return false;
            };
            for (index, code) in device.buttons.iter().enumerate() {
                let pressed = keys.contains(*code);
                if pressed && !device.held[index] {
                    sequence += 1;
                    last_press = Some(Press {
                        sequence,
                        device: id.clone(),
                        label: device.input.name().unwrap_or("Controller").into(),
                        button: index + 1,
                    });
                }
                device.held[index] = pressed;
            }
            if let Ok(values) = device.input.get_absinfo() {
                for (code, value) in values {
                    if code.0 > AbsoluteAxisCode::ABS_BRAKE.0 || value.minimum() >= value.maximum()
                    {
                        continue;
                    }
                    let name = format!("{code:?}");
                    let name = name.strip_prefix("ABS_").unwrap_or(&name);
                    axes.push(Axis {
                        id: format!("{id}:{}", code.0),
                        device_id: id.clone(),
                        standard_axis: match code {
                            AbsoluteAxisCode::ABS_X => Some('x'),
                            AbsoluteAxisCode::ABS_Y => Some('y'),
                            AbsoluteAxisCode::ABS_Z => Some('z'),
                            _ => None,
                        },
                        device: device.input.name().unwrap_or("Controller").into(),
                        name: name.into(),
                        raw: value.value(),
                        min: value.minimum(),
                        max: value.maximum(),
                    });
                }
            }
            true
        });

        let mut wanted = Report::NEUTRAL;
        let mut pedal_trace = [None; 3];
        let mut alerts = Vec::new();
        let game = state.telemetry.read().active_game.clone();
        let (enabled, gear, conflict, keyboard_status) = {
            let store = state.input.read();
            let settings = &store.view.settings;
            if settings.virtual_buttons_enabled {
                for binding in &super::settings::for_game(&settings.bindings, game.as_deref()) {
                    let (Some(source), Some(target)) = (
                        binding.button.checked_sub(1),
                        binding.virtual_button.and_then(output_button),
                    ) else {
                        continue;
                    };
                    if let Some(button) = wanted.buttons.get_mut(target) {
                        *button |= devices
                            .get(&binding.device)
                            .and_then(|device| device.held.get(source))
                            .copied()
                            .unwrap_or(false);
                    }
                }
            }
            let shifter = &settings.shifter;
            let device = devices.get(&shifter.device).or_else(|| {
                if shifter.device_name.is_empty() {
                    return None;
                }
                let name = controller_name(&shifter.device_name);
                let mut matches = devices.values().filter(|device| {
                    device
                        .input
                        .name()
                        .is_some_and(|candidate| controller_name(candidate) == name)
                });
                let device = matches.next()?;
                matches.next().is_none().then_some(device)
            });
            let mut engaged =
                shifter
                    .source_buttons
                    .iter()
                    .enumerate()
                    .filter_map(|(gear, button)| {
                        let index = usize::from(button.checked_sub(1)?);
                        device?
                            .held
                            .get(index)
                            .copied()
                            .unwrap_or(false)
                            .then_some(gear)
                    });
            let gear = engaged.next();
            let conflict = engaged.next().is_some();
            if shifter.enabled {
                for button in shifter.output_buttons.into_iter().filter_map(output_button) {
                    wanted.buttons[button] = false;
                }
                if let Some(button) = gear
                    .filter(|_| !conflict)
                    .and_then(|gear| output_button(shifter.output_buttons[gear]))
                {
                    wanted.buttons[button] = true;
                }
            }

            let pedals = &settings.virtual_pedals;
            let seconds = now.duration_since(last_axis_sample).as_secs_f64().min(0.1);
            for (index, binding) in pedals.axes.iter().enumerate() {
                pedal_trace[index] = filters[index].step(binding, &axes, seconds);
                if pedals.enabled {
                    wanted.axes[index] =
                        output_axis(pedal_trace[index].map(|sample| sample.output));
                }
            }
            alerts = super::check_health(&mut monitor, settings, &axes, now);

            let handbrake = &settings.handbrake;
            if previous_handbrake.as_ref() != Some(handbrake) {
                previous_handbrake = Some(handbrake.clone());
                handbrake_pressed = false;
            }
            if handbrake.enabled {
                let binding = VirtualAxis {
                    invert: handbrake.invert,
                    ..VirtualAxis::default()
                };
                let travel = axes
                    .iter()
                    .find(|axis| axis.id == handbrake.source)
                    .and_then(|axis| binding.output_fraction(axis));
                match handbrake.mode {
                    HandbrakeMode::Axis => {
                        if let Some(value) = wanted.axes[3..].get_mut(handbrake.virtual_axis) {
                            *value = output_axis(travel);
                        }
                    }
                    HandbrakeMode::Button => {
                        if let Some(button) = output_button(handbrake.virtual_button) {
                            handbrake_pressed = handbrake.button_pressed(travel, handbrake_pressed);
                            wanted.buttons[button] = handbrake_pressed;
                        }
                    }
                }
            }
            (
                settings.virtual_buttons_enabled
                    || shifter.enabled
                    || pedals.enabled
                    || handbrake.enabled,
                gear.filter(|_| !conflict),
                conflict,
                keyboard.update(&keys_in_force(settings, game.as_deref()), now, |binding| {
                    let source = binding.button.checked_sub(1)?;
                    devices.get(&binding.device)?.held.get(source).copied()
                }),
            )
        };
        let mut status = None;
        if !enabled {
            output = None;
            next_retry = now;
            if state.input.read().view.virtual_status != "Virtual controller output is off" {
                status = Some("Virtual controller output is off".into());
            }
        } else if output.is_none() && now >= next_retry {
            sent = Report::NEUTRAL;
            match create_output() {
                Ok(device) => {
                    output = Some(device);
                    status = Some("KimDog Virtual Controller ready · 56 buttons, 8 axes".into());
                }
                Err(error) => {
                    next_retry = now + Duration::from_secs(2);
                    status = Some(format!(
                        "Could not create virtual controller via /dev/uinput: {error}"
                    ));
                }
            }
        }
        if let Some(device) = &mut output {
            if wanted != sent {
                let events = wanted.events(sent);
                if let Err(error) = device.emit(&events) {
                    output = None;
                    next_retry = now + Duration::from_secs(2);
                    status = Some(format!("Virtual controller write failed: {error}"));
                } else {
                    sent = wanted;
                }
            }
        }
        {
            let mut store = state.input.write();
            if let Some(status) = status {
                store.view.virtual_status = status;
            }
            if last_press.is_some() {
                store.view.last_press = last_press;
            }
            let gap = now.duration_since(last_axis_sample).as_millis();
            if !store.view.axes.is_empty() && gap >= 100 {
                store.view.axis_sample_gap_ms = Some(gap.min(u32::MAX as u128) as u32);
            }
            store.view.axes = axes;
            store.view.pedal_trace = pedal_trace;
            store.view.alerts = alerts;
            store.view.shifter_gear = gear;
            store.view.shifter_conflict = conflict;
            store.view.handbrake_pressed = handbrake_pressed;
            store.view.keyboard_status = keyboard_status;
        }
        last_axis_sample = now;
        drop(state);
        thread::sleep(Duration::from_millis(8));
    }
}
