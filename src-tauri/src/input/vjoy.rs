use crate::state::AppState;
use parking_lot::{Condvar, Mutex};
use std::{
    collections::VecDeque,
    os::windows::ffi::OsStrExt,
    path::PathBuf,
    sync::{atomic::Ordering, Arc, Weak},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows::{
    core::{PCSTR, PCWSTR},
    Win32::{
        System::LibraryLoader::{
            GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        },
        UI::WindowsAndMessaging::{
            DispatchMessageW, PeekMessageW, TranslateMessage, MSG, PM_REMOVE,
        },
    },
};

const ID: u32 = 1;
/// An unchanged report is sent again this often, so a device that has gone is noticed.
const HEARTBEAT: Duration = Duration::from_secs(1);
const USAGES: [u32; 3] = [0x30, 0x31, 0x32];

// Layout of JOYSTICK_POSITION_V2 in the vJoy SDK.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(C)]
struct Report {
    device: u8,
    padding: [u8; 3],
    legacy_axes: [i32; 3],
    pedal_axes: [i32; 3],
    other_axes: [i32; 12],
    buttons: u32,
    hats: [u32; 4],
    extra_buttons: [u32; 3],
}

impl Default for Report {
    fn default() -> Self {
        Self {
            device: ID as u8,
            padding: [0; 3],
            legacy_axes: [0; 3],
            pedal_axes: [0; 3],
            other_axes: [0; 12],
            buttons: 0,
            hats: [u32::MAX; 4],
            extra_buttons: [0; 3],
        }
    }
}

struct Interface {
    acquire: unsafe extern "C" fn(u32) -> i32,
    release: unsafe extern "C" fn(u32),
    update: unsafe extern "C" fn(u32, *const Report) -> i32,
    button_count: unsafe extern "C" fn(u32) -> i32,
    min: unsafe extern "C" fn(u32, u32, *mut i32) -> i32,
    max: unsafe extern "C" fn(u32, u32, *mut i32) -> i32,
    status: unsafe extern "C" fn(u32) -> i32,
    enabled: unsafe extern "C" fn() -> i32,
}

impl Interface {
    fn load() -> Result<Self, &'static str> {
        // Loading a library left behind by a removed vJoy would stop it being replaced.
        if !crate::app::requirements::vjoy_installed() {
            return Err("vJoy is not installed");
        }
        let path = ["ProgramW6432", "ProgramFiles"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(|root| PathBuf::from(root).join("vJoy/x64/vJoyInterface.dll"))
            .find(|path| path.is_file())
            .ok_or("vJoy x64 interface was not found in Program Files")?;
        let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        // The native interface keeps a notification window. Keep the module loaded
        // until process exit, and release only the virtual device between sessions.
        let dll = unsafe {
            LoadLibraryExW(
                PCWSTR(path.as_ptr()),
                None,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        }
        .map_err(|_| "Could not load the installed vJoy interface")?;
        macro_rules! export {
            ($name:literal, $signature:ty) => {{
                let function = unsafe { GetProcAddress(dll, PCSTR(concat!($name, "\0").as_ptr())) }
                    .ok_or("Installed vJoy interface is missing required exports")?;
                unsafe {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $signature>(
                        function,
                    )
                }
            }};
        }
        Ok(Self {
            acquire: export!("AcquireVJD", unsafe extern "C" fn(u32) -> i32),
            release: export!("RelinquishVJD", unsafe extern "C" fn(u32)),
            update: export!("UpdateVJD", unsafe extern "C" fn(u32, *const Report) -> i32),
            button_count: export!("GetVJDButtonNumber", unsafe extern "C" fn(u32) -> i32),
            min: export!(
                "GetVJDAxisMin",
                unsafe extern "C" fn(u32, u32, *mut i32) -> i32
            ),
            max: export!(
                "GetVJDAxisMax",
                unsafe extern "C" fn(u32, u32, *mut i32) -> i32
            ),
            status: export!("GetVJDStatus", unsafe extern "C" fn(u32) -> i32),
            enabled: export!("vJoyEnabled", unsafe extern "C" fn() -> i32),
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Sample {
    pub pedals_enabled: bool,
    pub inputs: [Option<f64>; 3],
    pub buttons_enabled: bool,
    pub buttons: [bool; 128],
    pub handbrake_axis: Option<(usize, Option<f64>)>,
    pub handbrake_button: Option<u8>,
}

#[derive(Default)]
struct Pending {
    latest: Option<Sample>,
    transitions: VecDeque<[bool; 128]>,
    last_buttons: Option<[bool; 128]>,
    stopping: bool,
}

impl Pending {
    fn submit(&mut self, sample: Sample) {
        const MAX_TRANSITIONS: usize = 32;
        if sample.buttons_enabled {
            if self.last_buttons != Some(sample.buttons) {
                if self.transitions.len() == MAX_TRANSITIONS {
                    self.transitions.pop_front();
                }
                self.transitions.push_back(sample.buttons);
                self.last_buttons = Some(sample.buttons);
            }
        } else {
            self.transitions.clear();
            self.last_buttons = None;
        }
        self.latest = Some(sample);
    }

    fn next(&mut self) -> Option<Sample> {
        let mut sample = self.latest.take()?;
        if let Some(buttons) = self.transitions.pop_front() {
            if !self.transitions.is_empty() {
                self.latest = Some(sample);
            }
            sample.buttons = buttons;
        }
        Some(sample)
    }
}

/// The vJoy library puts a hidden window on the thread that loads it. Unless its
/// messages are answered, anything that tells every window about a device change,
/// vJoy's own installer included, waits on it.
fn answer_windows() {
    let mut message = MSG::default();
    // SAFETY: `message` is valid for each call, and only this thread's queue is read.
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

pub(super) struct Worker {
    mailbox: Arc<(Mutex<Pending>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn start(app: Weak<AppState>) -> Self {
        let mailbox = Arc::new((Mutex::new(Pending::default()), Condvar::new()));
        let receiver = mailbox.clone();
        let thread = crate::spawn_named("vjoy", move || {
            let (queue, wake) = &*receiver;
            let mut output = Output::default();
            let mut previous_status = "vJoy output is off";
            let mut previous_capacity = None;
            loop {
                answer_windows();
                let sample = {
                    let mut pending = queue.lock();
                    while pending.latest.is_none() && !pending.stopping {
                        if wake
                            .wait_for(&mut pending, Duration::from_millis(50))
                            .timed_out()
                        {
                            parking_lot::MutexGuard::unlocked(&mut pending, answer_windows);
                        }
                    }
                    if pending.stopping {
                        break;
                    }
                    pending.next().unwrap()
                };
                let started = Instant::now();
                let status = output.update(sample);
                let slow_ms = super::slow_input_ms(started.elapsed());
                let capacity = if output.owned {
                    Some(output.button_count)
                } else {
                    previous_capacity
                };
                if status != previous_status || capacity != previous_capacity || slow_ms.is_some() {
                    previous_status = status;
                    previous_capacity = capacity;
                    if let Some(app) = app.upgrade() {
                        let mut input = app.input.write();
                        input.view.virtual_status = status.into();
                        input.view.virtual_button_capacity = capacity;
                        if let Some(ms) = slow_ms {
                            input.view.timing.vjoy_ms = Some(ms);
                        }
                    }
                }
            }
        });
        Self {
            mailbox,
            thread: Some(thread),
        }
    }

    pub fn submit(&self, sample: Sample) {
        let (queue, wake) = &*self.mailbox;
        // Keep axes current and keep button transitions ordered while the driver is busy.
        queue.lock().submit(sample);
        wake.notify_one();
    }

    pub fn stop(mut self) {
        let (queue, wake) = &*self.mailbox;
        queue.lock().stopping = true;
        wake.notify_one();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Output {
    interface: Option<Result<Interface, &'static str>>,
    owned: bool,
    ranges: Option<[(i32, i32); 3]>,
    button_count: usize,
    extra_ranges: [Option<(i32, i32)>; 5],
    handbrake_axis: Option<usize>,
    neutral: Report,
    last: Option<Report>,
    last_write: Option<Instant>,
    write_failures: u8,
    retry: Option<(Instant, &'static str)>,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            interface: None,
            owned: false,
            ranges: None,
            button_count: 0,
            extra_ranges: [None; 5],
            handbrake_axis: None,
            neutral: Report::default(),
            last: None,
            last_write: None,
            write_failures: 0,
            retry: None,
        }
    }
}

impl Output {
    fn disconnect(&mut self) {
        if self.owned {
            if let Some(Ok(api)) = &self.interface {
                let mut neutral = self.neutral;
                if let Some(ranges) = self.ranges.take() {
                    neutral.pedal_axes = ranges.map(|(min, _)| min);
                }
                if let Some((index, (min, _))) = self
                    .handbrake_axis
                    .and_then(|index| self.extra_ranges[index].map(|range| (index, range)))
                {
                    neutral.other_axes[index] = min;
                }
                unsafe { (api.update)(ID, &neutral) };
                unsafe { (api.release)(ID) };
            }
            self.owned = false;
        }
        self.handbrake_axis = None;
        self.last = None;
        self.last_write = None;
        self.write_failures = 0;
    }

    fn update(&mut self, sample: Sample) -> &'static str {
        let Sample {
            pedals_enabled,
            inputs,
            buttons_enabled,
            buttons,
            handbrake_axis,
            handbrake_button,
        } = sample;
        if crate::app::requirements::SETTING_UP.load(Ordering::Acquire) {
            // The device is about to be made again, so it has to be let go.
            self.disconnect();
            self.retry = None;
            return "Setting up vJoy Device 1";
        }
        if !pedals_enabled && !buttons_enabled && handbrake_axis.is_none() {
            self.disconnect();
            self.retry = None;
            return "vJoy output is off";
        }
        if !buttons_enabled && handbrake_axis.is_none() && inputs.iter().all(Option::is_none) {
            self.disconnect();
            return "vJoy is waiting for the selected physical axes";
        }
        if let Some((when, status)) = self.retry {
            if when.elapsed() < Duration::from_secs(2) {
                return status;
            }
        }
        // A library that would not load is tried again: vJoy can be installed or
        // repaired while KimDog is open.
        if !matches!(self.interface, Some(Ok(_))) {
            self.interface = Some(Interface::load());
        }
        let api = match &self.interface {
            Some(Ok(api)) => api,
            Some(Err(message)) => {
                let message = *message;
                return self.failure(message);
            }
            None => return "vJoy output is off",
        };
        if !self.owned {
            if unsafe { (api.acquire)(ID) } == 0 {
                let message = if unsafe { (api.enabled)() } == 0 {
                    "vJoy is turned off. Set up vJoy Device 1 to turn it back on"
                } else {
                    unavailable(unsafe { (api.status)(ID) })
                };
                return self.failure(message);
            }
            self.owned = true;
            self.button_count = unsafe { (api.button_count)(ID) }.clamp(0, 128) as usize;
        }
        if self.last_write.is_none() {
            self.neutral = Report::default();
            let range = |usage| {
                let mut min = 0;
                let mut max = 0;
                if (unsafe {
                    (api.min)(ID, usage, &mut min) != 0 && (api.max)(ID, usage, &mut max) != 0
                }) && min < max
                {
                    Some((min, max))
                } else {
                    None
                }
            };
            let pedal_ranges = USAGES.map(range);
            if let [Some(x), Some(y), Some(z)] = pedal_ranges {
                self.ranges = Some([x, y, z]);
            }
            // At rest is the bottom of an axis: halfway would be half throttle.
            self.neutral.pedal_axes = pedal_ranges.map(|range| range.map_or(0, lowest));
            for (index, usage) in [0x33, 0x34, 0x35, 0x36, 0x37].into_iter().enumerate() {
                self.extra_ranges[index] = range(usage);
                self.neutral.other_axes[index] = self.extra_ranges[index].map_or(0, lowest);
            }
        }
        let mut report = self.neutral;
        if let Some(ranges) = self.ranges {
            for (index, (min, max)) in ranges.into_iter().enumerate() {
                let position = if pedals_enabled {
                    inputs[index].unwrap_or(0.0)
                } else {
                    0.0
                };
                let value =
                    (f64::from(min) + position * (f64::from(max) - f64::from(min))).round() as i32;
                let noise = ((i64::from(max) - i64::from(min)) / 1000).max(1);
                report.pedal_axes[index] = self.last.map_or(value, |last| {
                    let previous = last.pedal_axes[index];
                    if value != min
                        && value != max
                        && (i64::from(previous) - i64::from(value)).abs() < noise
                    {
                        previous
                    } else {
                        value
                    }
                });
            }
        }
        self.handbrake_axis = handbrake_axis.map(|(index, _)| index);
        if let Some((index, travel)) = handbrake_axis {
            if let Some((min, max)) = self.extra_ranges[index] {
                report.other_axes[index] = (f64::from(min)
                    + travel.unwrap_or(0.) * (f64::from(max) - f64::from(min)))
                .round() as i32;
            }
        }
        if buttons_enabled {
            let mut buttons = buttons;
            super::tablet::add_to(&mut buttons, self.button_count);
            for (index, pressed) in buttons.iter().take(self.button_count).enumerate() {
                if *pressed {
                    let mask = 1 << (index % 32);
                    if index < 32 {
                        report.buttons |= mask;
                    } else {
                        report.extra_buttons[index / 32 - 1] |= mask;
                    }
                }
            }
        }
        let button_change = self.last.is_some_and(|last| {
            last.buttons != report.buttons || last.extra_buttons != report.extra_buttons
        });
        let axis_due = self
            .last_write
            .is_none_or(|time| time.elapsed() >= Duration::from_millis(8));
        let stale = self
            .last_write
            .is_none_or(|time| time.elapsed() >= HEARTBEAT);
        let wanted = self.last != Some(report) || self.write_failures > 0 || stale;
        if (wanted && axis_due) || (button_change && self.write_failures == 0) {
            self.last_write = Some(Instant::now());
            if unsafe { (api.update)(ID, &report) } == 0 {
                self.write_failures += 1;
                if self.write_failures < 3 {
                    return "vJoy report delayed; retrying latest input";
                }
                self.disconnect();
                return self.failure("vJoy report writes failed; reconnecting Device 1");
            }
            self.write_failures = 0;
            self.last = Some(report);
        }
        self.retry = None;
        if handbrake_axis.is_some_and(|(index, _)| self.extra_ranges[index].is_none()) {
            "The selected handbrake axis is not enabled on vJoy Device 1"
        } else if handbrake_button.is_some_and(|button| usize::from(button) > self.button_count) {
            "The selected handbrake button is not enabled on vJoy Device 1"
        } else if handbrake_axis.is_some_and(|(_, travel)| travel.is_none()) {
            "vJoy is waiting for the selected physical handbrake axis"
        } else if handbrake_axis.is_some() {
            "vJoy Device 1 is receiving the handbrake axis"
        } else if pedals_enabled && self.ranges.is_none() {
            "vJoy Device 1 needs X, Y and Z axes enabled for pedal output"
        } else if buttons_enabled && self.button_count == 0 {
            "vJoy Device 1 has no configured buttons"
        } else if pedals_enabled && buttons_enabled {
            "vJoy Device 1 is receiving pedal axes and buttons"
        } else if buttons_enabled {
            "vJoy Device 1 is receiving buttons"
        } else {
            "vJoy Device 1 is receiving pedal axes"
        }
    }

    fn failure(&mut self, message: &'static str) -> &'static str {
        self.retry = Some((Instant::now(), message));
        message
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.disconnect();
    }
}

/// Why Device 1 could not be taken, from vJoy's own `GetVJDStatus`.
fn unavailable(status: i32) -> &'static str {
    match status {
        2 => "vJoy Device 1 is held by another app. Close other controller tools",
        3 => "vJoy Device 1 does not exist. Set it up from Controls",
        _ => "vJoy Device 1 is unavailable",
    }
}

fn lowest((min, _): (i32, i32)) -> i32 {
    min
}

#[cfg(test)]
mod tests {
    use super::Report;
    use std::mem::{offset_of, size_of};

    fn sample(pressed: bool, axis: f64) -> super::Sample {
        let mut buttons = [false; 128];
        buttons[39] = pressed;
        super::Sample {
            pedals_enabled: true,
            inputs: [Some(axis), None, None],
            buttons_enabled: true,
            buttons,
            handbrake_axis: None,
            handbrake_button: None,
        }
    }

    #[test]
    fn stalled_worker_keeps_button_edges_and_coalesces_axis_samples() {
        let mut pending = super::Pending::default();
        pending.submit(sample(false, 0.0));
        pending.next().unwrap();
        pending.submit(sample(true, 0.25));
        pending.submit(sample(false, 0.5));
        pending.submit(sample(false, 0.75));
        let press = pending.next().unwrap();
        let release = pending.next().unwrap();
        assert!(press.buttons[39]);
        assert!(!release.buttons[39]);
        assert_eq!(press.inputs[0], Some(0.75));
        assert_eq!(release.inputs[0], Some(0.75));
        assert!(pending.next().is_none());
    }

    #[test]
    fn disabling_button_output_discards_queued_presses() {
        let mut pending = super::Pending::default();
        pending.submit(sample(true, 0.25));
        let mut disabled = sample(false, 0.75);
        disabled.buttons_enabled = false;
        pending.submit(disabled);
        let report = pending.next().unwrap();
        assert!(!report.buttons_enabled);
        assert!(!report.buttons[39]);
        assert!(pending.next().is_none());
    }

    #[test]
    fn report_matches_vjoy_native_layout() {
        assert_eq!(size_of::<Report>(), 108);
        assert_eq!(offset_of!(Report, pedal_axes), 16);
        assert_eq!(offset_of!(Report, buttons), 76);
        assert_eq!(offset_of!(Report, hats), 80);
        assert_eq!(offset_of!(Report, extra_buttons), 96);
    }
}
