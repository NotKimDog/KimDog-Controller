//! Settings for Logitech and Thrustmaster wheels, sent as USB HID output reports.
//!
//! These wheels answer nothing back, so what KimDog shows is what it last sent,
//! and a wheel forgets it when unplugged. Untested on real hardware: the report
//! bytes are the ones the Linux drivers new-lg4ff and hid-tmff2 send, and the
//! maker's own Windows software can override them.

use crate::devices::{logitech, thrustmaster};
use crate::{
    state::AppState,
    telemetry::{FeedState, TelemetryStatus},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tauri::State;

pub struct Model {
    pub product: u16,
    pub min_range: u16,
    pub max_range: u16,
    /// Whether overall strength is held by the wheel itself.
    pub strength: bool,
    pub rev_lights: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Control {
    Range,
    Strength,
    Centring,
    RevLights,
}

/// What was last sent. Nothing is sent for a value never chosen.
#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Values {
    pub range: Option<u16>,
    pub strength: Option<u16>,
    pub centring: Option<u16>,
    /// Light the rev LEDs from the running game.
    pub rev_lights: bool,
}

/// An output report, without its leading report number.
pub type Report = Vec<u8>;

fn model(vendor: u16, product: u16) -> Option<&'static Model> {
    let models = match vendor {
        logitech::VENDOR => logitech::MODELS,
        thrustmaster::VENDOR => thrustmaster::MODELS,
        _ => return None,
    };
    models.iter().find(|model| model.product == product)
}

fn reports(
    vendor: u16,
    model: &Model,
    control: Control,
    value: u16,
) -> Result<Vec<Report>, String> {
    let (low, high) = match control {
        Control::Range => (model.min_range, model.max_range),
        Control::Strength if model.strength => (0, 100),
        Control::Centring => (0, 100),
        Control::RevLights if model.rev_lights => (0, 1),
        _ => return Err("This wheel does not have that setting.".into()),
    };
    if !(low..=high).contains(&value) {
        return Err(format!("Choose a value from {low} to {high}."));
    }
    Ok(if vendor == logitech::VENDOR {
        logitech::reports(control, value)
    } else {
        thrustmaster::reports(control, value)
    })
}

pub struct Store {
    /// By "vendor:product" in hex.
    wheels: BTreeMap<String, Values>,
    path: PathBuf,
}

impl Store {
    pub fn open(path: PathBuf) -> Self {
        let wheels = std::fs::read(&path)
            .ok()
            .and_then(|file| serde_json::from_slice(&file).ok())
            .unwrap_or_default();
        Self { wheels, path }
    }
}

fn key(vendor: u16, product: u16) -> String {
    format!("{vendor:04x}:{product:04x}")
}

#[cfg(windows)]
pub(crate) mod hid {
    use windows::{
        core::PCWSTR,
        Win32::{
            Devices::{
                DeviceAndDriverInstallation::{
                    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces,
                    SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE,
                    DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
                },
                HumanInterfaceDevice::{
                    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid,
                    HidD_GetPreparsedData, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS,
                    PHIDP_PREPARSED_DATA,
                },
            },
            Foundation::{CloseHandle, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE},
            Storage::FileSystem::{
                CreateFileW, ReadFile, WriteFile, FILE_FLAGS_AND_ATTRIBUTES, FILE_FLAG_OVERLAPPED,
                FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
            },
            System::IO::{CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED},
        },
    };

    /// Every present HID interface, as a path that can be opened.
    fn paths() -> Vec<Vec<u16>> {
        let mut paths = Vec::new();
        // SAFETY: the list is destroyed before returning, and the detail buffer
        // is as large as Windows asked for and aligned for its header.
        unsafe {
            let guid = HidD_GetHidGuid();
            let flags = DIGCF_PRESENT | DIGCF_DEVICEINTERFACE;
            let Ok(set) = SetupDiGetClassDevsW(Some(&guid), None, None, flags) else {
                return paths;
            };
            for index in 0.. {
                let mut interface = SP_DEVICE_INTERFACE_DATA {
                    cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                    ..Default::default()
                };
                if SetupDiEnumDeviceInterfaces(set, None, &guid, index, &mut interface).is_err() {
                    break;
                }
                let mut needed = 0;
                let _ = SetupDiGetDeviceInterfaceDetailW(
                    set,
                    &interface,
                    None,
                    0,
                    Some(&mut needed),
                    None,
                );
                if needed == 0 {
                    continue;
                }
                let mut buffer = vec![0u32; (needed as usize).div_ceil(4)];
                let detail = buffer
                    .as_mut_ptr()
                    .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
                (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                if SetupDiGetDeviceInterfaceDetailW(
                    set,
                    &interface,
                    Some(detail),
                    needed,
                    None,
                    None,
                )
                .is_err()
                {
                    continue;
                }
                let start = std::ptr::addr_of!((*detail).DevicePath).cast::<u16>();
                let mut path = Vec::new();
                loop {
                    let unit = *start.add(path.len());
                    path.push(unit);
                    if unit == 0 {
                        break;
                    }
                }
                paths.push(path);
            }
            let _ = SetupDiDestroyDeviceInfoList(set);
        }
        paths
    }

    struct Open(HANDLE);
    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: the handle was opened by us and is closed once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// The handle's vendor, product and output report length.
    fn describe(open: &Open) -> Option<(u16, u16, usize)> {
        // SAFETY: the structures are the sizes these calls expect, and the
        // preparsed data is freed after use.
        unsafe {
            let mut attributes = HIDD_ATTRIBUTES {
                Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
                ..Default::default()
            };
            if !HidD_GetAttributes(open.0, &mut attributes) {
                return None;
            }
            let mut data = PHIDP_PREPARSED_DATA::default();
            if !HidD_GetPreparsedData(open.0, &mut data) {
                return None;
            }
            let mut caps = HIDP_CAPS::default();
            let status = HidP_GetCaps(data, &mut caps);
            let _ = HidD_FreePreparsedData(data);
            status.is_ok().then_some((
                attributes.VendorID,
                attributes.ProductID,
                usize::from(caps.OutputReportByteLength),
            ))
        }
    }

    /// The way to a receiver's HID++ reports: long ones, and the short ones
    /// its own registers are asked with.
    pub struct Channel {
        long: Open,
        short: Option<Open>,
    }

    /// The length of a HID++ long report.
    const LONG: usize = 20;

    impl Channel {
        /// Starts a transfer and waits a short while for it to finish.
        fn transfer(
            handle: HANDLE,
            start: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>,
            wait: u32,
        ) -> Option<u32> {
            let mut pending = OVERLAPPED::default();
            if let Err(error) = start(&mut pending) {
                if error.code() != ERROR_IO_PENDING.to_hresult() {
                    return None;
                }
            }
            let mut moved = 0;
            // SAFETY: `pending` and its buffer outlive the transfer: a late one
            // is cancelled and waited for before returning.
            unsafe {
                if GetOverlappedResultEx(handle, &pending, &mut moved, wait, false).is_err() {
                    let _ = CancelIoEx(handle, Some(&pending));
                    let _ = GetOverlappedResult(handle, &pending, &mut moved, true);
                    return None;
                }
            }
            Some(moved)
        }

        fn write(handle: HANDLE, report: &[u8]) -> Option<u32> {
            Self::transfer(
                handle,
                // SAFETY: the buffer outlives the transfer, as above.
                |pending| unsafe { WriteFile(handle, Some(report), None, Some(pending)) },
                200,
            )
        }

        /// The next long reports, until nothing more comes in time.
        fn replies(&self, wait: u32) -> impl Iterator<Item = [u8; LONG]> + '_ {
            let handle = self.long.0;
            // Other traffic may arrive first, so more than one is looked at.
            std::iter::from_fn(move || {
                let mut reply = [0u8; LONG];
                Self::transfer(
                    handle,
                    // SAFETY: the buffer outlives the transfer, as above.
                    |pending| unsafe { ReadFile(handle, Some(&mut reply), None, Some(pending)) },
                    wait,
                )?;
                Some(reply)
            })
            .take(8)
        }

        /// Sends one question to a device and gives back its answer's data.
        pub fn ask(&self, device: u8, feature: u8, function: u8, data: &[u8]) -> Option<[u8; 16]> {
            // The low nibble marks the replies meant for us.
            let tag = function << 4 | 0x0a;
            let mut report = [0u8; LONG];
            report[..4].copy_from_slice(&[0x11, device, feature, tag]);
            report[4..4 + data.len()].copy_from_slice(data);
            Self::write(self.long.0, &report)?;
            // A keyboard that has been idle takes a moment to wake its radio.
            self.replies(1000)
                .find(|reply| reply[1..4] == [device, feature, tag])
                .and_then(|reply| reply[4..].try_into().ok())
        }

        /// Reads what the receiver has stored about a pairing. It answers this
        /// itself, so it works while the device sleeps.
        pub fn pairing(&self, entry: u8) -> Option<[u8; 16]> {
            let short = self.short.as_ref()?;
            Self::write(short.0, &[0x10, 0xff, 0x83, 0xb5, entry, 0, 0])?;
            self.replies(150)
                .find(|reply| reply[1..5] == [0xff, 0x83, 0xb5, entry])
                .and_then(|reply| reply[4..].try_into().ok())
        }
    }

    /// Opens the report channels of each matching product.
    pub fn open_receivers(vendor: u16, wanted: impl Fn(u16) -> bool) -> Vec<(Channel, u16)> {
        let mut long = Vec::new();
        let mut short = Vec::new();
        for path in paths() {
            // SAFETY: `path` ends in a zero and outlives the call.
            let Ok(handle) = (unsafe {
                CreateFileW(
                    PCWSTR(path.as_ptr()),
                    (GENERIC_READ | GENERIC_WRITE).0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED,
                    None,
                )
            }) else {
                continue;
            };
            let open = Open(handle);
            // SAFETY: the structures are the sizes these calls expect, and the
            // preparsed data is freed after use.
            let (product, usage) = unsafe {
                let mut attributes = HIDD_ATTRIBUTES {
                    Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
                    ..Default::default()
                };
                let mut data = PHIDP_PREPARSED_DATA::default();
                if !HidD_GetAttributes(open.0, &mut attributes)
                    || attributes.VendorID != vendor
                    || !wanted(attributes.ProductID)
                    || !HidD_GetPreparsedData(open.0, &mut data)
                {
                    continue;
                }
                let mut caps = HIDP_CAPS::default();
                let status = HidP_GetCaps(data, &mut caps);
                let _ = HidD_FreePreparsedData(data);
                if status.is_err() || caps.UsagePage != 0xff00 {
                    continue;
                }
                (attributes.ProductID, caps.Usage)
            };
            match usage {
                1 => short.push((open, product)),
                2 => long.push((open, product)),
                _ => {}
            }
        }
        long.into_iter()
            .map(|(long, product)| {
                let short = short
                    .iter()
                    .position(|(_, other)| *other == product)
                    .map(|at| short.remove(at).0);
                (Channel { long, short }, product)
            })
            .collect()
    }

    pub fn send(vendor: u16, product: u16, id: u8, reports: &[Vec<u8>]) -> Result<(), String> {
        let longest = reports.iter().map(Vec::len).max().unwrap_or(0);
        for path in paths() {
            // SAFETY: `path` ends in a zero and outlives the call.
            let Ok(handle) = (unsafe {
                CreateFileW(
                    PCWSTR(path.as_ptr()),
                    (GENERIC_READ | GENERIC_WRITE).0,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAGS_AND_ATTRIBUTES(0),
                    None,
                )
            }) else {
                continue;
            };
            let open = Open(handle);
            let Some((found_vendor, found_product, length)) = describe(&open) else {
                continue;
            };
            if (found_vendor, found_product) != (vendor, product) || length <= longest {
                continue;
            }
            for report in reports {
                let mut bytes = vec![0; length];
                bytes[0] = id;
                bytes[1..=report.len()].copy_from_slice(report);
                // SAFETY: the buffer is passed with its own length.
                unsafe { WriteFile(open.0, Some(&bytes), None, None) }
                    .map_err(|error| format!("The wheel refused the setting: {error}"))?;
            }
            return Ok(());
        }
        Err(
            "Windows offers no way to send this to the wheel. Check the maker's driver is installed."
                .into(),
        )
    }
}

#[cfg(not(windows))]
mod hid {
    pub fn send(_: u16, _: u16, _: u8, _: &[Vec<u8>]) -> Result<(), String> {
        Err("Wheel settings are only available on Windows.".into())
    }
}

fn send(vendor: u16, product: u16, reports: &[Report]) -> Result<(), String> {
    let id = if vendor == thrustmaster::VENDOR {
        thrustmaster::REPORT_ID
    } else {
        0
    };
    hid::send(vendor, product, id, reports)
}

/// The connected wheel behind a Device Manager entry.
fn wheel(state: &AppState, id: &str) -> Option<(u16, u16, &'static Model)> {
    let devices = state.devices.read().clone();
    if !devices
        .iter()
        .any(|device| device.id == id && device.connected)
    {
        return None;
    }
    let (vendor, product) = super::details::details(state, &devices, id)?.usb_ids()?;
    Some((vendor, product, model(vendor, product)?))
}

#[derive(Serialize)]
pub struct Controls {
    min_range: u16,
    max_range: u16,
    strength: bool,
    rev_lights: bool,
    values: Values,
}

/// `None` for a wheel KimDog has no commands for.
#[tauri::command]
pub fn get_wheel_controls(state: State<'_, Arc<AppState>>, id: String) -> Option<Controls> {
    let (vendor, product, model) = wheel(&state, &id)?;
    let values = state
        .wheels
        .read()
        .wheels
        .get(&key(vendor, product))
        .copied()
        .unwrap_or_default();
    Some(Controls {
        min_range: model.min_range,
        max_range: model.max_range,
        strength: model.strength,
        rev_lights: model.rev_lights,
        values,
    })
}

#[tauri::command]
pub async fn set_wheel_control(
    state: State<'_, Arc<AppState>>,
    id: String,
    control: Control,
    value: u16,
) -> Result<(), String> {
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (vendor, product, model) =
            wheel(&state, &id).ok_or("That wheel is no longer connected.")?;
        send(vendor, product, &reports(vendor, model, control, value)?)?;
        let mut store = state.wheels.write();
        let values = store.wheels.entry(key(vendor, product)).or_default();
        match control {
            Control::Range => values.range = Some(value),
            Control::Strength => values.strength = Some(value),
            Control::Centring => values.centring = Some(value),
            Control::RevLights => values.rev_lights = value == 1,
        }
        let bytes = serde_json::to_vec_pretty(&store.wheels).map_err(|error| error.to_string())?;
        crate::presets::atomic_save(&store.path, &bytes)
            .map_err(|error| format!("Sent to the wheel, but could not be saved: {error}"))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Sweeps the rev lights up once, then turns them off.
#[tauri::command]
pub async fn test_rev_lights(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    state.onboarding.read().require_complete()?;
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (vendor, product, model) =
            wheel(&state, &id).ok_or("That wheel is no longer connected.")?;
        if !model.rev_lights {
            return Err("This wheel has no rev lights KimDog Controller can drive.".into());
        }
        for mask in [0x01, 0x03, 0x07, 0x0f, 0x1f] {
            send(vendor, product, &[logitech::lights(mask)])?;
            std::thread::sleep(Duration::from_millis(250));
        }
        std::thread::sleep(Duration::from_millis(400));
        send(vendor, product, &[logitech::lights(0)])
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Which of the five rev lights belong on for these revs.
fn light_mask(sample: &TelemetryStatus) -> u8 {
    let live = sample.connected && sample.feed_state == FeedState::Connected;
    let (Some(rpm), Some(limit), true) = (sample.rpm, sample.max_rpm, live) else {
        return 0;
    };
    let share = f64::from(rpm) / f64::from(limit.max(1));
    [0.60, 0.70, 0.80, 0.87, 0.93]
        .iter()
        .enumerate()
        .filter(|(_, &at)| share >= at)
        .fold(0, |mask, (light, _)| mask | 1 << light)
}

/// Follows the running game on wheels with rev lights turned on.
pub fn start(state: &Arc<AppState>) {
    let state = Arc::downgrade(state);
    crate::spawn_named("wheels", move || {
        let mut sent = BTreeMap::<(u16, u16), u8>::new();
        let mut retry = Instant::now();
        while let Some(app) = state.upgrade() {
            let stopping = app.rgb_stop.load(std::sync::atomic::Ordering::Acquire);
            let wanted: Vec<(u16, u16)> = app
                .wheels
                .read()
                .wheels
                .iter()
                .filter(|(_, values)| values.rev_lights)
                .filter_map(|(key, _)| {
                    let (vendor, product) = key.split_once(':')?;
                    Some((
                        u16::from_str_radix(vendor, 16).ok()?,
                        u16::from_str_radix(product, 16).ok()?,
                    ))
                })
                .collect();
            let mask = if stopping {
                0
            } else {
                light_mask(&app.telemetry.read())
            };
            // A wheel that was turned off or is stopping goes dark once.
            let mut targets = wanted.clone();
            targets.extend(sent.keys().filter(|wheel| !wanted.contains(wheel)));
            for wheel in targets {
                let mask = if wanted.contains(&wheel) { mask } else { 0 };
                let before = sent.get(&wheel).copied().unwrap_or(0);
                if mask == before || Instant::now() < retry {
                    continue;
                }
                match send(wheel.0, wheel.1, &[logitech::lights(mask)]) {
                    Ok(()) => {
                        sent.insert(wheel, mask);
                    }
                    // Unplugged, or held by other software: try again shortly.
                    Err(_) => {
                        sent.remove(&wheel);
                        retry = Instant::now() + Duration::from_secs(3);
                    }
                }
            }
            drop(app);
            if stopping {
                return;
            }
            std::thread::sleep(Duration::from_millis(33));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built(vendor: u16, product: u16, control: Control, value: u16) -> Vec<Report> {
        reports(vendor, model(vendor, product).unwrap(), control, value).unwrap()
    }

    #[test]
    fn logitech_reports_match_the_linux_driver() {
        let g29 = |control, value| built(logitech::VENDOR, 0xc24f, control, value);
        assert_eq!(
            g29(Control::Range, 900),
            [[0xf8, 0x81, 0x84, 0x03, 0, 0, 0]]
        );
        assert_eq!(g29(Control::Centring, 0), [[0xf5, 0, 0, 0, 0, 0, 0]]);
        assert_eq!(
            g29(Control::Centring, 100),
            [
                [0xfe, 0x0d, 0x07, 0x07, 0xff, 0, 0],
                [0x14, 0, 0, 0, 0, 0, 0]
            ]
        );
    }

    #[test]
    fn thrustmaster_reports_match_the_linux_driver() {
        let t300 = |control, value| built(thrustmaster::VENDOR, 0xb66e, control, value);
        assert_eq!(t300(Control::Range, 900), [[0x08, 0x11, 0xf0, 0xd2]]);
        assert_eq!(t300(Control::Strength, 100), [[0x02, 0xff]]);
        assert_eq!(
            t300(Control::Centring, 100),
            [[0x08, 0x04, 0x01, 0x00], [0x08, 0x03, 0xff, 0xff]]
        );
    }

    #[test]
    fn refuses_what_a_wheel_cannot_do() {
        let g29 = model(logitech::VENDOR, 0xc24f).unwrap();
        assert!(reports(logitech::VENDOR, g29, Control::Strength, 50).is_err());
        assert!(reports(logitech::VENDOR, g29, Control::Range, 1080).is_err());
        let t248 = model(thrustmaster::VENDOR, 0xb696).unwrap();
        assert!(reports(thrustmaster::VENDOR, t248, Control::Range, 1080).is_err());
        assert!(model(logitech::VENDOR, 0xc262).is_none());
    }

    #[test]
    fn rev_lights_fill_with_the_revs() {
        let mut sample = TelemetryStatus::default_status();
        sample.connected = true;
        sample.feed_state = FeedState::Connected;
        sample.max_rpm = Some(1000);
        for (rpm, mask) in [(100, 0), (600, 1), (700, 3), (800, 7), (870, 15), (999, 31)] {
            sample.rpm = Some(rpm);
            assert_eq!(light_mask(&sample), mask);
        }
        sample.connected = false;
        assert_eq!(light_mask(&sample), 0);
    }
}
