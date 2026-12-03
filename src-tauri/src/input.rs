use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Binding {
    pub id: String,
    pub device: String,
    pub label: String,
    pub button: usize,
    pub key: String,
    pub mode: String,
    pub milliseconds: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualAxis {
    pub source: String,
    pub invert: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VirtualPedals {
    pub enabled: bool,
    pub axes: [VirtualAxis; 3],
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub game_only: bool,
    pub games: String,
    pub bindings: Vec<Binding>,
    pub virtual_pedals: VirtualPedals,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            game_only: true,
            games: "amtrucks, eurotrucks2".into(),
            bindings: Vec::new(),
            virtual_pedals: VirtualPedals::default(),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct Device {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Serialize)]
pub struct Press {
    pub sequence: u64,
    pub device: String,
    pub label: String,
    pub button: usize,
}

#[derive(Clone, Serialize)]
pub struct Axis {
    pub id: String,
    pub device: String,
    pub name: String,
    pub raw: i32,
    pub min: i32,
    pub max: i32,
}

#[derive(Clone, Serialize)]
pub struct View {
    pub settings: Settings,
    pub devices: Vec<Device>,
    pub last_press: Option<Press>,
    pub axes: Vec<Axis>,
    pub virtual_status: String,
    pub note: String,
}

pub struct Store {
    path: PathBuf,
    pub view: View,
    error: Option<String>,
}

impl Store {
    pub fn open(path: PathBuf, legacy: Option<&Path>) -> Self {
        let mut view = View {
            settings: Settings::default(),
            devices: Vec::new(),
            last_press: None,
            axes: Vec::new(),
            virtual_status: "vJoy output is off".into(),
            note: "Waiting for controller input".into(),
        };
        let mut error = None;
        match crate::migration::load_ini(&path, "Mapping") {
            Ok(Some(settings)) => view.settings = settings,
            Ok(None) => {
                if let Some(raw) = legacy.and_then(|path| crate::migration::read_json(path).ok()) {
                    view.settings = migrate(&raw);
                    if let Err(reason) =
                        crate::migration::save_ini(&path, "Mapping", &view.settings, Some(&raw))
                    {
                        error = Some(reason);
                    }
                }
            }
            Err(reason) => error = Some(reason),
        }
        if let Some(reason) = &error {
            view.note = format!("Input settings are unavailable: {reason}");
        }
        Self { path, view, error }
    }

    pub fn save_mapping(&mut self, mut settings: Settings) -> Result<(), String> {
        settings.virtual_pedals = self.view.settings.virtual_pedals.clone();
        self.save(settings)
    }

    pub fn save_virtual_pedals(&mut self, pedals: VirtualPedals) -> Result<(), String> {
        if pedals.enabled && pedals.axes.iter().all(|axis| axis.source.is_empty()) {
            return Err("Select at least one physical pedal axis to enable vJoy.".into());
        }
        let mut settings = self.view.settings.clone();
        settings.virtual_pedals = pedals;
        self.save(settings)
    }

    fn save(&mut self, settings: Settings) -> Result<(), String> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        if settings.bindings.len() > 1024
            || settings.bindings.iter().any(|item| {
                !(1..=128).contains(&item.button)
                    || item.device.is_empty()
                    || !(25..=1000).contains(&item.milliseconds)
            })
        {
            return Err("Check the controller, button number and pulse duration.".into());
        }
        write(&self.path, &settings)?;
        self.view.settings = settings;
        Ok(())
    }
}

fn write(path: &Path, settings: &Settings) -> Result<(), String> {
    crate::migration::save_ini(path, "Mapping", settings, None)
}

fn migrate(data: &serde_json::Value) -> Settings {
    let text = |key| data[key].as_str().unwrap_or_default().to_owned();
    let bindings = data["Bindings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let button = item["Button"].as_u64()? as usize;
            let device = item["DeviceGuid"]
                .as_str()?
                .trim_matches(['{', '}'])
                .to_ascii_lowercase();
            if device.is_empty() || !(1..=128).contains(&button) {
                return None;
            }
            Some(Binding {
                id: uuid::Uuid::new_v4().to_string(),
                device,
                button,
                label: item["DeviceLabel"]
                    .as_str()
                    .unwrap_or("Imported controller")
                    .into(),
                key: item["Key"].as_str()?.into(),
                mode: item["Mode"].as_str().unwrap_or("Hold").into(),
                milliseconds: item["PulseMilliseconds"]
                    .as_u64()
                    .unwrap_or(90)
                    .clamp(25, 1000),
            })
        })
        .collect();
    Settings {
        enabled: data["Enabled"].as_bool().unwrap_or(false),
        game_only: data["GameOnly"].as_bool().unwrap_or(true),
        games: text("AllowedProcesses"),
        bindings,
        virtual_pedals: VirtualPedals::default(),
    }
}

pub fn keycode(name: &str) -> Option<u16> {
    let upper = name.trim().to_ascii_uppercase();
    let single = upper
        .strip_prefix("KEY")
        .or_else(|| upper.strip_prefix("DIGIT"))
        .or_else(|| {
            upper
                .strip_prefix('D')
                .filter(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
        })
        .unwrap_or(&upper);
    if single.len() == 1 && single.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(single.as_bytes()[0] as u16);
    }
    if let Some(n) = upper
        .strip_prefix('F')
        .and_then(|n| n.parse::<u16>().ok())
        .filter(|n| (1..=24).contains(n))
    {
        return Some(0x6f + n);
    }
    Some(match upper.as_str() {
        "SPACE" => 0x20,
        "ENTER" | "RETURN" => 0x0d,
        "ESCAPE" => 0x1b,
        "TAB" => 9,
        "ARROWLEFT" | "LEFT" => 0x25,
        "ARROWUP" | "UP" => 0x26,
        "ARROWRIGHT" | "RIGHT" => 0x27,
        "ARROWDOWN" | "DOWN" => 0x28,
        "ALTLEFT" | "LEFTALT" => 0xa4,
        "ALTRIGHT" | "RIGHTALT" => 0xa5,
        "CONTROLLEFT" | "LEFTCTRL" => 0xa2,
        "SHIFTLEFT" | "LEFTSHIFT" => 0xa0,
        "BACKSLASH" | "\\" | "OEM5" => 0xdc,
        "SEMICOLON" | "OEM1" => 0xba,
        "QUOTE" | "OEM7" => 0xde,
        "NUMPADDIVIDE" | "DIVIDE" => 0x6f,
        "NUMPADMULTIPLY" | "MULTIPLY" => 0x6a,
        "BACKSPACE" => 8,
        "BRACKETLEFT" | "[" | "OEM4" => 0xdb,
        "BRACKETRIGHT" | "]" | "OEM6" => 0xdd,
        "MINUS" | "-" | "OEMMINUS" => 0xbd,
        "PERIOD" | "." | "OEMPERIOD" => 0xbe,
        "COMMA" | "," | "OEMCOMMA" => 0xbc,
        "SLASH" | "/" | "OEM2" => 0xbf,
        _ => return None,
    })
}

pub fn start(app: &Arc<crate::state::AppState>, window: isize) {
    #[cfg(windows)]
    {
        let state = Arc::downgrade(app);
        std::thread::spawn(move || {
            windows_input::run(state.clone(), window);
            if let Some(app) = state.upgrade() {
                app.input_stopped
                    .store(true, std::sync::atomic::Ordering::Release);
            }
        });
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        let mut input = app.input.write();
        input.view.note = "Controller mapping is currently available on Windows".into();
        input.view.virtual_status = "vJoy is available on Windows".into();
    }
}

#[cfg(windows)]
mod windows_input {
    use super::*;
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
        axes: Vec<(u32, String, i32, i32)>,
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

    fn scan(
        api: &di::IDirectInput8W,
        hwnd: HWND,
        devices: &mut HashMap<String, Stick>,
    ) -> windows::core::Result<()> {
        let mut attached = Vec::<di::DIDEVICEINSTANCEW>::new();
        unsafe {
            api.EnumDevices(
                di::DI8DEVCLASS_GAMECTRL,
                Some(enumerate),
                (&mut attached as *mut Vec<_>).cast(),
                di::DIEDFL_ATTACHEDONLY,
            )?;
        }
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
                        let _ = handle
                            .GetProperty(4usize as *const windows::core::GUID, &mut range.diph);
                        let name = String::from_utf16_lossy(&axis.tszName)
                            .trim_end_matches('\0')
                            .to_owned();
                        ranges.push((axis.dwType, name, range.lMin, range.lMax));
                    }
                    handle
                        .SetCooperativeLevel(hwnd, di::DISCL_NONEXCLUSIVE | di::DISCL_BACKGROUND)?;
                    let mut buffer = di::DIPROPDWORD {
                        diph: di::DIPROPHEADER {
                            dwSize: size_of::<di::DIPROPDWORD>() as u32,
                            dwHeaderSize: size_of::<di::DIPROPHEADER>() as u32,
                            dwObj: 0,
                            dwHow: di::DIPH_DEVICE,
                        },
                        dwData: 64,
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
        Ok(())
    }

    fn send(code: u16, down: bool) {
        let extended = matches!(code, 0x25..=0x28 | 0x6f | 0xa5);
        let flags = (if down { 0 } else { keyboard::KEYEVENTF_KEYUP })
            | (if extended {
                keyboard::KEYEVENTF_EXTENDEDKEY
            } else {
                0
            });
        let input = keyboard::INPUT {
            r#type: keyboard::INPUT_KEYBOARD,
            Anonymous: keyboard::INPUT_0 {
                ki: keyboard::KEYBDINPUT {
                    wVk: code,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe {
            keyboard::SendInput(1, &input, size_of::<keyboard::INPUT>() as i32);
        }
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
        let mut last_scan = Instant::now() - Duration::from_secs(5);
        let mut previous = HashSet::new();
        let mut held = HashSet::new();
        let mut toggles = HashSet::new();
        let mut pulses = HashMap::<u16, Instant>::new();
        let mut selectors = HashMap::<String, (bool, Instant)>::new();
        let mut last_allowed = false;
        let mut sequence = 0;
        let mut last_focus = Instant::now() - Duration::from_secs(1);
        let mut allowed = false;
        let mut foreground = None;
        let started = Instant::now();
        let mut stalk_runtime = crate::stalks::Runtime::default();
        let mut last_stalk = None;
        let mut stalk_status = "";
        let mut last_stalk_scan = Instant::now() - Duration::from_secs(1);
        let mut device_data = Vec::<i32>::new();
        let mut virtual_output = super::vjoy::Output::default();
        let mut last_axes = Instant::now() - Duration::from_millis(33);
        while let Some(state) = weak.upgrade() {
            if state.rgb_stop.load(std::sync::atomic::Ordering::Acquire) {
                break;
            }
            if last_scan.elapsed() >= Duration::from_secs(2) {
                let scan_result = scan(&api, HWND(window as *mut c_void), &mut devices);
                last_scan = Instant::now();
                let mut store = state.input.write();
                store.view.devices = devices.values().map(|s| s.info.clone()).collect();
                store.view.devices.sort_by(|a, b| a.name.cmp(&b.name));
                if scan_result.is_ok() {
                    store.view.note = format!("{} DirectInput devices connected", devices.len());
                }
            }
            let mut pressed = HashSet::new();
            let mut pressed_edges = HashSet::new();
            let mut released_edges = HashSet::new();
            let virtual_pedals = state.input.read().view.settings.virtual_pedals.clone();
            let publish_axes = last_axes.elapsed() >= Duration::from_millis(33);
            let mut axes = Vec::new();
            for (id, stick) in &devices {
                device_data.resize(32 + stick.axes.len(), 0);
                device_data.fill(0);
                let read = unsafe {
                    let _ = stick.handle.Poll();
                    if stick.buffered {
                        let mut data = [di::DIDEVICEOBJECTDATA::default(); 64];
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
                                    pressed_edges.insert(control);
                                } else {
                                    released_edges.insert(control);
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
                    continue;
                }
                if (publish_axes || virtual_pedals.enabled)
                    && !stick.info.name.to_ascii_lowercase().contains("vjoy")
                {
                    for ((object, name, min, max), raw) in stick.axes.iter().zip(&device_data[32..])
                    {
                        axes.push(Axis {
                            id: format!("{id}:{object}"),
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
            let virtual_status = virtual_output.update(&virtual_pedals, &axes);
            if publish_axes {
                axes.sort_by(|a, b| (&a.device, &a.name).cmp(&(&b.device, &b.name)));
                let mut store = state.input.write();
                store.view.axes = axes;
                store.view.virtual_status = virtual_status.into();
                last_axes = Instant::now();
            }
            if let Some((id, button)) = pressed_edges
                .iter()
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
            let settings = state.input.read().view.settings.clone();
            if last_focus.elapsed() >= Duration::from_millis(20) {
                foreground = foreground_game();
                allowed =
                    !settings.game_only
                        || foreground.as_ref().is_some_and(|file| {
                            settings.games.split([',', ';']).map(str::trim).any(|game| {
                                game.trim_end_matches(".exe").eq_ignore_ascii_case(file)
                            })
                        });
                last_focus = Instant::now();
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
            if stalk_status != stalk_status_now
                || last_stalk_scan.elapsed() > Duration::from_secs(1)
            {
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
                        stalk_runtime = crate::stalks::Runtime::default();
                    }
                    let actual = |button| pressed.contains(&(id.clone(), button));
                    let rising = |button| {
                        last_stalk.as_ref() == Some(id)
                            && (pressed_edges.contains(&(id.clone(), button))
                                || actual(button) && !previous.contains(&(id.clone(), button)))
                    };
                    let overridden = |button| {
                        settings
                            .bindings
                            .iter()
                            .any(|binding| binding.device == *id && binding.button == button)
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
                    let Some(code) = keycode(&binding.key) else {
                        continue;
                    };
                    let guid = if devices.contains_key(&binding.device) {
                        &binding.device
                    } else {
                        let mut candidates = devices
                            .values()
                            .filter(|stick| stick.info.name.eq_ignore_ascii_case(&binding.label));
                        let Some(candidate) = candidates.next() else {
                            continue;
                        };
                        if candidates.next().is_some() {
                            continue;
                        }
                        &candidate.info.id
                    };
                    let control = (guid.clone(), binding.button);
                    let now = pressed.contains(&control);
                    let was = previous.contains(&control);
                    let rose = (now && !was) || pressed_edges.contains(&control);
                    let fell = (!now && was) || released_edges.contains(&control);
                    if let Some(index) = binding
                        .mode
                        .strip_prefix("Selector ")
                        .and_then(|text| text.chars().next())
                        .and_then(|c| c.to_digit(10))
                        .filter(|index| (1..=2).contains(index))
                    {
                        if !devices.contains_key(guid) {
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
                                    pulses.insert(
                                        code,
                                        Instant::now()
                                            + Duration::from_millis(binding.milliseconds),
                                    );
                                }
                            }
                        }
                        continue;
                    }
                    match binding.mode.as_str() {
                        "Hold" if now => {
                            wanted.insert(code);
                        }
                        "Hold" if rose => {
                            pulses.insert(code, Instant::now() + Duration::from_millis(35));
                        }
                        "Toggle" if rose => {
                            if !toggles.remove(&binding.id) {
                                toggles.insert(binding.id.clone());
                            }
                        }
                        "Pulse" | "Press" if rose => {
                            pulses.insert(
                                code,
                                Instant::now() + Duration::from_millis(binding.milliseconds),
                            );
                        }
                        "PulseBoth" | "Switch" if (rose || fell) && devices.contains_key(guid) => {
                            pulses.insert(
                                code,
                                Instant::now() + Duration::from_millis(binding.milliseconds),
                            );
                        }
                        _ => {}
                    }
                    if binding.mode == "Toggle"
                        && toggles.contains(&binding.id)
                        && devices.contains_key(guid)
                    {
                        wanted.insert(code);
                    }
                }
                pulses.retain(|_, deadline| *deadline > Instant::now());
                wanted.extend(pulses.keys().copied());
            } else {
                toggles.clear();
                pulses.clear();
                selectors.clear();
                last_stalk = None;
            }
            for key in held.difference(&wanted) {
                send(*key, false);
            }
            for key in wanted.difference(&held) {
                send(*key, true);
            }
            held = wanted;
            last_allowed = settings.enabled && allowed;
            previous = pressed;
            drop(state);
            std::thread::sleep(Duration::from_millis(4));
        }
        for key in held {
            send(key, false);
        }
    }
}

#[cfg(windows)]
mod vjoy;
