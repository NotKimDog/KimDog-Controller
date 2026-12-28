//! Reads controllers and keys on Windows and feeds the virtual output.

use super::{
    key_state::{enqueue, Contact, Pulses},
    *,
};
use std::{
    collections::{HashMap, HashSet},
    ffi::c_void,
    mem::size_of,
    sync::Weak,
    time::{Duration, Instant},
};
use windows::{
    core::Interface,
    Win32::{
        Devices::HumanInterfaceDevice as di,
        Foundation::{HINSTANCE, HWND},
        System::LibraryLoader::GetModuleHandleW,
    },
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::{
        Input::KeyboardAndMouse as keyboard,
        WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
};

struct Stick {
    info: Device,
    handle: di::IDirectInputDevice8W,
    buffered: bool,
    axes: Vec<(u32, Option<char>, String, i32, i32)>,
}

fn binding_device<'a>(devices: &'a HashMap<String, Stick>, binding: &Binding) -> Option<&'a Stick> {
    if let Some(device) = devices.get(&binding.device) {
        return Some(device);
    }
    let mut matches = devices
        .values()
        .filter(|stick| stick.info.name.eq_ignore_ascii_case(&binding.label));
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

unsafe extern "system" fn enumerate(
    device: *mut di::DIDEVICEINSTANCEW,
    list: *mut c_void,
) -> windows::core::BOOL {
    unsafe {
        (*list.cast::<Vec<di::DIDEVICEINSTANCEW>>()).push(*device);
    }
    windows::core::BOOL(1)
}

unsafe extern "system" fn enumerate_axis(
    object: *mut di::DIDEVICEOBJECTINSTANCEW,
    list: *mut c_void,
) -> windows::core::BOOL {
    unsafe { (*list.cast::<Vec<di::DIDEVICEOBJECTINSTANCEW>>()).push(*object) };
    windows::core::BOOL(1)
}

fn joystick_api() -> windows::core::Result<di::IDirectInput8W> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let mut pointer = std::ptr::null_mut();
        di::DirectInput8Create(
            HINSTANCE(instance.0),
            0x0800,
            &di::IDirectInput8W::IID,
            &mut pointer,
            None,
        )?;
        Ok(di::IDirectInput8W::from_raw(pointer))
    }
}

fn discover(api: &di::IDirectInput8W) -> windows::core::Result<Vec<di::DIDEVICEINSTANCEW>> {
    let mut attached = Vec::<di::DIDEVICEINSTANCEW>::new();
    unsafe {
        api.EnumDevices(
            di::DI8DEVCLASS_GAMECTRL,
            Some(enumerate),
            (&mut attached as *mut Vec<_>).cast(),
            di::DIEDFL_ATTACHEDONLY,
        )?;
    }
    Ok(attached)
}

/// Thrustmaster and Logitech entries for the device list.
fn racing_gear(attached: &[di::DIDEVICEINSTANCEW]) -> Vec<crate::devices::DeviceSummary> {
    attached
        .iter()
        .flat_map(|entry| {
            let name = String::from_utf16_lossy(&entry.tszProductName);
            crate::devices::racing::describe(
                &format!("{:?}", entry.guidInstance),
                // The product GUID starts with the USB product and vendor numbers.
                (entry.guidProduct.data1 & 0xffff) as u16,
                (entry.guidProduct.data1 >> 16) as u16,
                entry.dwDevType,
                name.trim_end_matches('\0'),
            )
        })
        .collect()
}

fn apply_inventory(
    api: &di::IDirectInput8W,
    hwnd: HWND,
    devices: &mut HashMap<String, Stick>,
    attached: Vec<di::DIDEVICEINSTANCEW>,
) {
    let mut seen = HashSet::new();
    for entry in attached {
        let id = format!("{:?}", entry.guidInstance)
            .trim_matches(['{', '}'])
            .to_ascii_lowercase();
        seen.insert(id.clone());
        if devices.contains_key(&id) {
            continue;
        }
        let result = (|| -> windows::core::Result<Stick> {
            let mut joystick = None;
            unsafe {
                api.CreateDevice(&entry.guidInstance, &mut joystick, None)?;
            }
            let handle = joystick.ok_or(windows::core::Error::from_hresult(
                windows::core::HRESULT(0x80004005_u32 as i32),
            ))?;
            let mut capabilities = di::DIDEVCAPS {
                dwSize: size_of::<di::DIDEVCAPS>() as u32,
                ..Default::default()
            };
            let button_count = unsafe { handle.GetCapabilities(&mut capabilities) }
                .map_or(0, |_| capabilities.dwButtons.min(128) as usize);
            let mut objects: Vec<di::DIOBJECTDATAFORMAT> = (0..128)
                .map(|i| di::DIOBJECTDATAFORMAT {
                    pguid: &di::GUID_Button,
                    dwOfs: i,
                    dwType: di::DIDFT_BUTTON | (i << 8) | 0x8000_0000,
                    dwFlags: 0,
                })
                .collect();
            let mut axis_objects = Vec::<di::DIDEVICEOBJECTINSTANCEW>::new();
            unsafe {
                let _ = handle.EnumObjects(
                    Some(enumerate_axis),
                    (&mut axis_objects as *mut Vec<_>).cast(),
                    di::DIDFT_ABSAXIS,
                );
            }
            // Leave the existing 128 button offsets intact for buffered button events.
            objects.extend(axis_objects.iter().enumerate().map(|(index, axis)| {
                di::DIOBJECTDATAFORMAT {
                    pguid: &axis.guidType,
                    dwOfs: 128 + index as u32 * 4,
                    dwType: axis.dwType & 0x00ff_ffff,
                    dwFlags: 0,
                }
            }));
            let mut format = di::DIDATAFORMAT {
                dwSize: size_of::<di::DIDATAFORMAT>() as u32,
                dwObjSize: size_of::<di::DIOBJECTDATAFORMAT>() as u32,
                dwFlags: di::DIDF_ABSAXIS,
                dwDataSize: 128 + axis_objects.len() as u32 * 4,
                dwNumObjs: objects.len() as u32,
                rgodf: objects.as_mut_ptr(),
            };
            let buffered;
            let mut ranges = Vec::new();
            unsafe {
                if handle.SetDataFormat(&mut format).is_err() {
                    // Preserve button mapping on drivers that reject a combined format.
                    format.dwFlags = 0;
                    format.dwDataSize = 128;
                    format.dwNumObjs = 128;
                    axis_objects.clear();
                    handle.SetDataFormat(&mut format)?;
                }
                for axis in &axis_objects {
                    let mut range = di::DIPROPRANGE {
                        diph: di::DIPROPHEADER {
                            dwSize: size_of::<di::DIPROPRANGE>() as u32,
                            dwHeaderSize: size_of::<di::DIPROPHEADER>() as u32,
                            dwObj: axis.dwType,
                            dwHow: di::DIPH_BYID,
                        },
                        lMin: 0,
                        lMax: 0,
                    };
                    let _ =
                        handle.GetProperty(4usize as *const windows::core::GUID, &mut range.diph);
                    let name = String::from_utf16_lossy(&axis.tszName)
                        .trim_end_matches('\0')
                        .to_owned();
                    let standard_axis = match axis.guidType {
                        di::GUID_XAxis => Some('x'),
                        di::GUID_YAxis => Some('y'),
                        di::GUID_ZAxis => Some('z'),
                        _ => None,
                    };
                    ranges.push((axis.dwType, standard_axis, name, range.lMin, range.lMax));
                }
                handle.SetCooperativeLevel(hwnd, di::DISCL_NONEXCLUSIVE | di::DISCL_BACKGROUND)?;
                let mut buffer = di::DIPROPDWORD {
                    diph: di::DIPROPHEADER {
                        dwSize: size_of::<di::DIPROPDWORD>() as u32,
                        dwHeaderSize: size_of::<di::DIPROPHEADER>() as u32,
                        dwObj: 0,
                        dwHow: di::DIPH_DEVICE,
                    },
                    dwData: 256,
                };
                // DirectInput encodes predefined properties as pointer-sized IDs.
                buffered = handle
                    .SetProperty(1usize as *const windows::core::GUID, &mut buffer.diph)
                    .is_ok();
                handle.Acquire()?;
            }
            let name = String::from_utf16_lossy(&entry.tszProductName)
                .trim_end_matches('\0')
                .to_owned();
            Ok(Stick {
                info: Device {
                    id: id.clone(),
                    name,
                    button_count,
                },
                handle,
                buffered,
                axes: ranges,
            })
        })();
        if let Ok(stick) = result {
            devices.insert(id, stick);
        }
    }
    devices.retain(|id, _| seen.contains(id));
}

fn watch_devices(
    weak: Weak<crate::state::AppState>,
) -> std::sync::mpsc::Receiver<Vec<di::DIDEVICEINSTANCEW>> {
    use std::sync::{
        atomic::Ordering,
        mpsc::{sync_channel, TrySendError},
    };
    let (sender, receiver) = sync_channel(1);
    /// The controllers Windows has right now. Cheap, unlike asking DirectInput.
    fn plugged() -> Vec<usize> {
        use windows_sys::Win32::UI::Input::{
            GetRawInputDeviceList, RAWINPUTDEVICELIST, RIM_TYPEHID,
        };
        let size = size_of::<RAWINPUTDEVICELIST>() as u32;
        let mut count = 0;
        // SAFETY: a null list only asks for the count, and the second call is
        // given exactly that much room.
        unsafe {
            GetRawInputDeviceList(std::ptr::null_mut(), &mut count, size);
            let mut list: Vec<RAWINPUTDEVICELIST> = vec![std::mem::zeroed(); count as usize];
            let found = GetRawInputDeviceList(list.as_mut_ptr(), &mut count, size);
            if found == u32::MAX {
                return Vec::new();
            }
            let mut ids: Vec<usize> = list
                .iter()
                .take(found as usize)
                .filter(|device| device.dwType == RIM_TYPEHID)
                .map(|device| device.hDevice as usize)
                .collect();
            ids.sort_unstable();
            ids
        }
    }
    crate::spawn_named("input-joystick", move || {
        let Ok(api) = joystick_api() else {
            return;
        };
        // Listing controllers is slow, so it is only done when one comes or goes,
        // once more while it settles, and now and then in case that was missed.
        let mut seen = Vec::new();
        let mut scanned: Option<Instant> = None;
        let mut again = false;
        while let Some(app) = weak.upgrade() {
            if app.rgb_stop.load(Ordering::Acquire) {
                break;
            }
            drop(app);
            let now = plugged();
            let changed = now != seen;
            if changed || again || scanned.is_none_or(|at| at.elapsed().as_secs() >= 30) {
                match discover(&api) {
                    Ok(attached) => match sender.try_send(attached) {
                        Ok(()) => {
                            again = changed;
                            seen = now;
                            scanned = Some(Instant::now());
                        }
                        // Not taken yet: offer it again on the next look.
                        Err(TrySendError::Full(_)) => {}
                        Err(TrySendError::Disconnected(_)) => break,
                    },
                    Err(error) => tracing::warn!("DirectInput inventory scan: {error}"),
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
    receiver
}

fn key_input(code: u16, down: bool) -> keyboard::INPUT {
    let scan = unsafe { keyboard::MapVirtualKeyW(u32::from(code), keyboard::MAPVK_VK_TO_VSC_EX) };
    let extended =
        scan >> 8 == 0xe0 || matches!(code, 0x21..=0x28 | 0x2d | 0x2e | 0x6f | 0x90 | 0xa3 | 0xa5);
    let flags = (if down { 0 } else { keyboard::KEYEVENTF_KEYUP })
        | (if scan != 0 {
            keyboard::KEYEVENTF_SCANCODE
        } else {
            0
        })
        | (if extended {
            keyboard::KEYEVENTF_EXTENDEDKEY
        } else {
            0
        });
    keyboard::INPUT {
        r#type: keyboard::INPUT_KEYBOARD,
        Anonymous: keyboard::INPUT_0 {
            ki: keyboard::KEYBDINPUT {
                wVk: if scan == 0 { code } else { 0 },
                wScan: (scan & 0xff) as u16,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send_batch(events: &[(u16, bool)]) -> usize {
    let inputs: Vec<_> = events
        .iter()
        .map(|&(key, down)| key_input(key, down))
        .collect();
    if inputs.is_empty() {
        return 0;
    }
    unsafe {
        keyboard::SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<keyboard::INPUT>() as i32,
        ) as usize
    }
}

fn is_modifier(code: u16) -> bool {
    matches!(code, 0xa0..=0xa5 | 0x5b | 0x5c)
}

fn foreground_game() -> Option<String> {
    let mut pid = 0;
    let mut name = [0u16; 1024];
    let mut size = name.len() as u32;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let ok = QueryFullProcessImageNameW(handle, 0, name.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        if ok == 0 {
            return None;
        }
    }
    let executable = String::from_utf16_lossy(&name[..size as usize]).to_ascii_lowercase();
    let file = executable
        .rsplit('\\')
        .next()
        .unwrap_or(&executable)
        .trim_end_matches(".exe");
    Some(file.to_owned())
}

pub fn run(weak: Weak<crate::state::AppState>, window: isize) {
    let Ok(api) = joystick_api() else {
        if let Some(state) = weak.upgrade() {
            state.input.write().view.note = "DirectInput could not start".into();
        }
        return;
    };
    let mut devices = HashMap::new();
    let inventory = watch_devices(weak.clone());
    let mut previous = HashSet::new();
    let mut held = HashSet::new();
    let mut toggles = HashSet::new();
    let mut contacts = HashMap::<String, Contact>::new();
    let mut momentary = HashMap::<String, Instant>::new();
    let mut pulses = HashMap::<u16, Pulses>::new();
    let mut virtual_pulse_until = [None::<Instant>; 128];
    let mut selectors = HashMap::<String, (bool, Instant)>::new();
    let mut last_allowed = false;
    let mut next_key_attempt = Instant::now();
    let mut last_output_error = Instant::now() - Duration::from_secs(2);
    let mut sequence = 0;
    let mut last_focus = Instant::now() - Duration::from_secs(1);
    let mut allowed = false;
    let mut foreground = None;
    let started = Instant::now();
    let mut stalk_runtime = crate::input::stalks::Runtime::default();
    let mut last_stalk = None;
    let mut stalk_status = "";
    let mut last_stalk_scan = Instant::now() - Duration::from_secs(1);
    let mut device_data = Vec::<i32>::new();
    let virtual_output = super::vjoy::Worker::start(weak.clone());
    let mut virtual_was_enabled = false;
    let mut filters: [AxisFilter; 3] = Default::default();
    let mut pedal_trace = [None; 3];
    let mut last_filtered = Instant::now();
    let mut monitor = health::Monitor::default();
    let mut held_handbrake = false;
    let mut blip = Blip::default();
    let mut previous_handbrake: Option<(String, bool, u8, u8)> = None;
    let mut last_axes = Instant::now() - Duration::from_millis(16);
    while let Some(state) = weak.upgrade() {
        if state.rgb_stop.load(std::sync::atomic::Ordering::Acquire) {
            break;
        }
        if let Ok(attached) = inventory.try_recv() {
            let racing = racing_gear(&attached);
            let usb = attached
                .iter()
                .map(|entry| {
                    let id = format!("{:?}", entry.guidInstance)
                        .trim_matches(['{', '}'])
                        .to_ascii_lowercase();
                    let product = entry.guidProduct.data1;
                    (id, ((product & 0xffff) as u16, (product >> 16) as u16))
                })
                .collect();
            apply_inventory(&api, HWND(window as *mut c_void), &mut devices, attached);
            let mut store = state.input.write();
            store.racing = racing;
            store.usb = usb;
            store.view.devices = devices.values().map(|stick| stick.info.clone()).collect();
            store.view.devices.sort_by(|a, b| a.name.cmp(&b.name));
            store.view.note = format!("{} DirectInput devices connected", devices.len());
        }
        let mut pressed = HashSet::new();
        let mut pressed_edges = HashMap::<_, usize>::new();
        let mut released_edges = HashMap::<_, usize>::new();
        let mut settings = state.input.read().view.settings.clone();
        // Only the running game's buttons, so the same one can differ between games.
        let game = state.telemetry.read().active_game.clone();
        settings.bindings = super::settings::for_game(&settings.bindings, game.as_deref());
        crate::games::game_keys::resolve(&mut settings.bindings, game.as_deref());
        let virtual_pedals = &settings.virtual_pedals;
        let handbrake = &settings.handbrake;
        let handbrake_button = (handbrake.enabled
            && handbrake.mode == HandbrakeMode::Button
            && (1..=128).contains(&handbrake.virtual_button))
        .then_some(handbrake.virtual_button);
        let digital_enabled = settings.virtual_buttons_enabled
            || settings.shifter.enabled
            || handbrake_button.is_some()
            || super::tablet::in_use();
        let virtual_enabled = virtual_pedals.enabled || digital_enabled || handbrake.enabled;
        let publish_axes = last_axes.elapsed() >= Duration::from_millis(16);
        let mut axes = Vec::new();
        for (id, stick) in &devices {
            // Avoid polling the virtual device while feeding it. Some vJoy
            // driver versions can block clients waiting on the same device.
            if virtual_enabled && stick.info.name.to_ascii_lowercase().contains("vjoy") {
                continue;
            }
            device_data.resize(32 + stick.axes.len(), 0);
            device_data.fill(0);
            let read_started = Instant::now();
            let read = unsafe {
                let _ = stick.handle.Poll();
                if stick.buffered {
                    let mut data = [di::DIDEVICEOBJECTDATA::default(); 256];
                    let mut count = data.len() as u32;
                    if stick
                        .handle
                        .GetDeviceData(
                            size_of::<di::DIDEVICEOBJECTDATA>() as u32,
                            data.as_mut_ptr(),
                            &mut count,
                            0,
                        )
                        .is_ok()
                    {
                        for edge in data
                            .iter()
                            .take(count as usize)
                            .filter(|edge| edge.dwOfs < 128)
                        {
                            let control = (id.clone(), edge.dwOfs as usize + 1);
                            if edge.dwData & 0x80 != 0 {
                                *pressed_edges.entry(control).or_default() += 1;
                            } else {
                                *released_edges.entry(control).or_default() += 1;
                            }
                        }
                    }
                }
                stick.handle.GetDeviceState(
                    (device_data.len() * 4) as u32,
                    device_data.as_mut_ptr().cast(),
                )
            };
            if read.is_err() {
                unsafe {
                    let _ = stick.handle.Acquire();
                }
            }
            if let Some(ms) = super::slow_input_ms(read_started.elapsed()) {
                let mut store = state.input.write();
                store.view.timing.direct_input_ms = Some(ms);
                store.view.timing.direct_input_device = Some(stick.info.name.clone());
            }
            if read.is_err() {
                continue;
            }
            if (publish_axes || virtual_pedals.enabled || handbrake.enabled)
                && !stick.info.name.to_ascii_lowercase().contains("vjoy")
            {
                for ((object, standard_axis, name, min, max), raw) in
                    stick.axes.iter().zip(&device_data[32..])
                {
                    axes.push(Axis {
                        id: format!("{id}:{object}"),
                        device_id: id.clone(),
                        standard_axis: *standard_axis,
                        device: stick.info.name.clone(),
                        name: name.clone(),
                        raw: *raw,
                        min: *min,
                        max: *max,
                    });
                }
            }
            for (index, value) in device_data[..32]
                .iter()
                .flat_map(|word| word.to_ne_bytes())
                .enumerate()
            {
                if value & 0x80 != 0 {
                    pressed.insert((id.clone(), index + 1));
                }
            }
        }
        if let Some((id, button)) = pressed_edges
            .keys()
            .next()
            .or_else(|| pressed.difference(&previous).next())
        {
            sequence += 1;
            state.input.write().view.last_press = Some(Press {
                sequence,
                device: id.clone(),
                label: devices[id].info.name.clone(),
                button: *button,
            });
        }
        if last_focus.elapsed() >= Duration::from_millis(20) {
            foreground = foreground_game();
            allowed = !settings.game_only
                || foreground.as_ref().is_some_and(|file| {
                    settings
                        .games
                        .split([',', ';', '\n'])
                        .map(str::trim)
                        .any(|game| game.trim_end_matches(".exe").eq_ignore_ascii_case(file))
                });
            last_focus = Instant::now();
        }
        let mut virtual_buttons = [false; 128];
        if settings.virtual_buttons_enabled {
            for binding in &settings.bindings {
                let Some(target) = binding
                    .virtual_button
                    .filter(|button| (1..=128).contains(button))
                else {
                    continue;
                };
                if let Some(stick) = binding_device(&devices, binding)
                    .filter(|stick| !stick.info.name.to_ascii_lowercase().contains("vjoy"))
                {
                    let source = (stick.info.id.clone(), binding.button);
                    let index = usize::from(target - 1);
                    if pressed_edges.contains_key(&source) {
                        virtual_pulse_until[index] =
                            Some(Instant::now() + Duration::from_millis(45));
                    }
                    virtual_buttons[index] |= pressed.contains(&source);
                }
            }
            let now = Instant::now();
            for (button, deadline) in virtual_buttons.iter_mut().zip(virtual_pulse_until) {
                *button |= deadline.is_some_and(|until| until > now);
            }
        } else {
            virtual_pulse_until = [None; 128];
        }

        let shifter = &settings.shifter;
        let device = devices
            .get(&shifter.device)
            .or_else(|| {
                let mut matches = devices.values().filter(|stick| {
                    !shifter.device_name.is_empty()
                        && stick.info.name.eq_ignore_ascii_case(&shifter.device_name)
                });
                let first = matches.next()?;
                matches.next().is_none().then_some(first)
            })
            .filter(|stick| !stick.info.name.to_ascii_lowercase().contains("vjoy"));
        let mut active =
            shifter
                .source_buttons
                .iter()
                .enumerate()
                .filter_map(|(index, &button)| {
                    (button != 0
                        && device.is_some_and(|stick| {
                            pressed.contains(&(stick.info.id.clone(), usize::from(button)))
                        }))
                    .then_some(index)
                });
        let gear = active.next();
        let conflict = active.next().is_some();
        if shifter.enabled {
            for &button in &shifter.output_buttons {
                if (1..=128).contains(&button) {
                    virtual_buttons[usize::from(button - 1)] = false;
                }
            }
            if let Some(button) = gear
                .filter(|_| !conflict)
                .map(|index| shifter.output_buttons[index])
                .filter(|button| (1..=128).contains(button))
            {
                virtual_buttons[usize::from(button - 1)] = true;
            }
        }
        let handbrake_travel = if handbrake.enabled {
            axes.iter()
                .find(|axis| axis.id == handbrake.source)
                .and_then(|axis| {
                    if axis.max <= axis.min {
                        return None;
                    }
                    let travel = ((f64::from(axis.raw) - f64::from(axis.min))
                        / (f64::from(axis.max) - f64::from(axis.min)))
                    .clamp(0., 1.);
                    Some(if handbrake.invert {
                        1. - travel
                    } else {
                        travel
                    })
                })
        } else {
            None
        };
        if let Some(button) = handbrake_button {
            let changed = previous_handbrake.as_ref().is_none_or(|previous| {
                previous.0 != handbrake.source
                    || previous.1 != handbrake.invert
                    || previous.2 != handbrake.threshold
                    || previous.3 != button
            });
            if changed {
                held_handbrake = false;
                previous_handbrake = Some((
                    handbrake.source.clone(),
                    handbrake.invert,
                    handbrake.threshold,
                    button,
                ));
            }
            held_handbrake = handbrake.button_pressed(handbrake_travel, held_handbrake);
            virtual_buttons[usize::from(button - 1)] = held_handbrake;
        } else {
            held_handbrake = false;
            previous_handbrake = None;
        }
        let handbrake_axis = (handbrake.enabled
            && handbrake.mode == HandbrakeMode::Axis
            && handbrake.virtual_axis < 5)
            .then_some((handbrake.virtual_axis, handbrake_travel));
        let filtered_at = Instant::now();
        let seconds = filtered_at
            .duration_since(last_filtered)
            .as_secs_f64()
            .min(0.1);
        // Axes are only collected on publish ticks unless output is live.
        if publish_axes || virtual_pedals.enabled || handbrake.enabled {
            for ((filter, sample), binding) in filters
                .iter_mut()
                .zip(pedal_trace.iter_mut())
                .zip(&virtual_pedals.axes)
            {
                *sample = filter.step(binding, &axes, seconds);
            }
            last_filtered = filtered_at;
        }
        if virtual_enabled || virtual_was_enabled {
            let mut inputs = pedal_trace.map(|sample| sample.map(|sample| sample.output));
            // Only ever adds to the driver's own throttle.
            let gear = gear.filter(|_| !conflict);
            if let Some(level) = blip.step(gear, shifter, Instant::now()) {
                inputs[0] = inputs[0].map(|throttle| throttle.max(level));
            }
            virtual_output.submit(super::vjoy::Sample {
                pedals_enabled: virtual_pedals.enabled,
                inputs,
                buttons_enabled: digital_enabled,
                buttons: virtual_buttons,
                handbrake_axis,
                handbrake_button,
            });
            virtual_was_enabled = virtual_enabled;
        }
        if publish_axes {
            let alerts = check_health(&mut monitor, &settings, &axes, Instant::now());
            axes.sort_by(|a, b| (&a.device, &a.name).cmp(&(&b.device, &b.name)));
            let mut store = state.input.write();
            let now = Instant::now();
            let gap = now.duration_since(last_axes);
            if !store.view.axes.is_empty() && gap >= Duration::from_millis(100) {
                store.view.axis_sample_gap_ms = Some(gap.as_millis().min(u32::MAX as u128) as u32);
            }
            store.view.axes = axes;
            store.held = pressed.iter().cloned().collect();
            store.view.pedal_trace = pedal_trace;
            store.view.alerts = alerts;
            store.view.shifter_gear = gear.filter(|_| !conflict);
            store.view.shifter_conflict = conflict;
            store.view.handbrake_pressed = held_handbrake;
            last_axes = now;
        }
        let mut wanted = HashSet::new();
        let stalk_settings = state.stalks.read().settings.clone();
        let truck_focused = foreground
            .as_deref()
            .is_some_and(|name| matches!(name, "amtrucks" | "eurotrucks2"));
        let stalk = if let Some(id) = &stalk_settings.device {
            devices.get(id)
        } else {
            devices
                .values()
                .find(|stick| {
                    stick
                        .info
                        .name
                        .to_ascii_lowercase()
                        .contains("multi-function stalk")
                })
                .or_else(|| {
                    settings
                        .bindings
                        .iter()
                        .find(|binding| binding.label.to_ascii_lowercase().contains("stalk"))
                        .and_then(|binding| devices.get(&binding.device))
                })
        };
        let stalk_status_now = if !stalk_settings.enabled {
            "Stalk assistance is off"
        } else if stalk.is_none() {
            "Waiting for a MOZA indicator stalk"
        } else if !settings.enabled {
            "Enable keyboard output in Button mapping"
        } else if !truck_focused || !allowed {
            "Waiting for ATS or ETS2 in the foreground"
        } else {
            "Stalk assistance active"
        };
        if stalk_status != stalk_status_now || last_stalk_scan.elapsed() > Duration::from_secs(1) {
            let mut store = state.stalks.write();
            store.status = stalk_status_now.into();
            store.device_name = stalk.map(|stick| stick.info.name.clone());
            stalk_status = stalk_status_now;
            last_stalk_scan = Instant::now();
        }
        if settings.enabled && allowed {
            if let Some(stick) = stalk.filter(|_| stalk_settings.enabled && truck_focused) {
                let id = &stick.info.id;
                if last_stalk.as_ref() != Some(id) {
                    stalk_runtime = crate::input::stalks::Runtime::default();
                }
                let actual = |button| pressed.contains(&(id.clone(), button));
                let rising = |button| {
                    last_stalk.as_ref() == Some(id)
                        && (pressed_edges.contains_key(&(id.clone(), button))
                            || actual(button) && !previous.contains(&(id.clone(), button)))
                };
                let overridden = |button| {
                    settings.bindings.iter().any(|binding| {
                        binding.button == button
                            && binding
                                .key
                                .split('+')
                                .any(|key| keycode(key.trim()).is_some())
                            && binding_device(&devices, binding)
                                .is_some_and(|device| device.info.id == *id)
                    })
                };
                let telemetry = state.telemetry.read();
                wanted.extend(
                    stalk_runtime
                        .tick(
                            &stalk_settings,
                            started.elapsed().as_millis() as u64,
                            actual,
                            rising,
                            overridden,
                            &telemetry,
                        )
                        .into_iter()
                        .filter_map(|action| {
                            stalk_settings.keys.get(action).and_then(|key| keycode(key))
                        }),
                );
                last_stalk = Some(id.clone());
            } else {
                last_stalk = None;
            }
            let selector_status = state.telemetry.read().selectors;
            for binding in &settings.bindings {
                let codes = || binding.key.split('+').filter_map(|key| keycode(key.trim()));
                if codes().next().is_none() {
                    continue;
                }
                let Some(device) = binding_device(&devices, binding) else {
                    continue;
                };
                let guid = &device.info.id;
                let control = (guid.clone(), binding.button);
                let now = pressed.contains(&control);
                let was = previous.contains(&control);
                let rises = pressed_edges
                    .get(&control)
                    .copied()
                    .unwrap_or(usize::from(now && !was));
                let falls = released_edges
                    .get(&control)
                    .copied()
                    .unwrap_or(usize::from(!now && was));
                let rose = rises > 0;
                if let Some(index) = binding
                    .mode
                    .strip_prefix("Selector ")
                    .and_then(|text| text.chars().next())
                    .and_then(|c| c.to_digit(10))
                    .filter(|index| (1..=2).contains(index))
                {
                    if !truck_focused || !devices.contains_key(guid) {
                        selectors.remove(&binding.id);
                        continue;
                    }
                    let desired = now ^ binding.mode.to_ascii_lowercase().ends_with("inverted");
                    if now != was || !last_allowed {
                        selectors.insert(binding.id.clone(), (desired, Instant::now()));
                    }
                    if let Some((wanted, started)) = selectors.get(&binding.id).copied() {
                        if started.elapsed() > Duration::from_secs(1) {
                            selectors.remove(&binding.id);
                        } else if let Some(actual) = selector_status[(index - 1) as usize] {
                            selectors.remove(&binding.id);
                            if actual != wanted {
                                enqueue(
                                    &mut pulses,
                                    codes(),
                                    Duration::from_millis(binding.milliseconds),
                                    1,
                                );
                            }
                        }
                    }
                    continue;
                }
                let timestamp = Instant::now();
                let press = binding.mode == "Press"
                    && rose
                    && (last_allowed || pressed_edges.contains_key(&control))
                    && momentary.get(&binding.id).is_none_or(|last| {
                        timestamp.duration_since(*last) >= Duration::from_millis(60)
                    });
                let switched = binding.mode == "Switch"
                    && contacts
                        .entry(binding.id.clone())
                        .or_insert(Contact {
                            candidate: now,
                            settled: now,
                            changed: timestamp,
                        })
                        .settled_change(now, timestamp);
                if press {
                    momentary.insert(binding.id.clone(), timestamp);
                }
                let duration = Duration::from_millis(binding.milliseconds);
                match binding.mode.as_str() {
                    "Hold" if now => wanted.extend(codes()),
                    "Hold" if rose => enqueue(&mut pulses, codes(), duration, rises),
                    "Toggle" if rises % 2 == 1 => {
                        if !toggles.remove(&binding.id) {
                            toggles.insert(binding.id.clone());
                        }
                    }
                    "Pulse" => enqueue(&mut pulses, codes(), duration, rises),
                    "PulseBoth" => enqueue(&mut pulses, codes(), duration, rises + falls),
                    "Press" if press => enqueue(
                        &mut pulses,
                        codes(),
                        duration.max(Duration::from_millis(150)),
                        1,
                    ),
                    "Switch" if switched => enqueue(
                        &mut pulses,
                        codes(),
                        duration.max(Duration::from_millis(150)),
                        1,
                    ),
                    _ => {}
                }
                if binding.mode == "Toggle"
                    && toggles.contains(&binding.id)
                    && devices.contains_key(guid)
                {
                    wanted.extend(codes());
                }
            }
            let now = Instant::now();
            pulses.retain(|code, queue| {
                let active = queue.advance(now);
                if active {
                    wanted.insert(*code);
                }
                active || !queue.pending.is_empty() || queue.after.is_some_and(|after| now < after)
            });
        } else {
            toggles.clear();
            contacts.clear();
            momentary.clear();
            pulses.clear();
            selectors.clear();
            last_stalk = None;
        }
        if held != wanted && Instant::now() >= next_key_attempt {
            let mut releases: Vec<_> = held.difference(&wanted).copied().collect();
            let mut presses: Vec<_> = wanted.difference(&held).copied().collect();
            releases.sort_by_key(|key| (is_modifier(*key), *key));
            presses.sort_by_key(|key| (!is_modifier(*key), *key));
            let events: Vec<_> = releases
                .into_iter()
                .map(|key| (key, false))
                .chain(presses.into_iter().map(|key| (key, true)))
                .collect();
            let sent = send_batch(&events).min(events.len());
            for &(key, down) in &events[..sent] {
                if down {
                    held.insert(key);
                } else {
                    held.remove(&key);
                }
            }
            if sent < events.len() {
                next_key_attempt = Instant::now() + Duration::from_millis(70);
                if last_output_error.elapsed() >= Duration::from_secs(2) {
                    let message = "Windows rejected a mapped key. If the game is elevated, run KimDog Controller at the same privilege level.";
                    tracing::warn!("{message}");
                    state.input.write().view.note = message.into();
                    last_output_error = Instant::now();
                }
            }
        }
        last_allowed = settings.enabled && allowed;
        previous = pressed;
        drop(state);
        std::thread::sleep(Duration::from_millis(4));
    }
    let mut releases: Vec<_> = held.into_iter().map(|key| (key, false)).collect();
    releases.sort_by_key(|(key, _)| (is_modifier(*key), *key));
    send_batch(&releases);
    virtual_output.stop();
}
