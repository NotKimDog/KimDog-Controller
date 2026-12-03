use super::{Axis, VirtualPedals};
use std::{
    os::windows::ffi::OsStrExt,
    path::PathBuf,
    time::{Duration, Instant},
};
use windows::{
    core::{PCSTR, PCWSTR},
    Win32::System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
        LOAD_LIBRARY_SEARCH_SYSTEM32,
    },
};

const ID: u32 = 1;
const USAGES: [u32; 3] = [0x30, 0x31, 0x32];

struct Interface {
    acquire: unsafe extern "C" fn(u32) -> i32,
    release: unsafe extern "C" fn(u32),
    set_axis: unsafe extern "C" fn(i32, u32, u32) -> i32,
    min: unsafe extern "C" fn(u32, u32, *mut i32) -> i32,
    max: unsafe extern "C" fn(u32, u32, *mut i32) -> i32,
}

impl Interface {
    fn load() -> Result<Self, &'static str> {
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
            set_axis: export!("SetAxis", unsafe extern "C" fn(i32, u32, u32) -> i32),
            min: export!(
                "GetVJDAxisMin",
                unsafe extern "C" fn(u32, u32, *mut i32) -> i32
            ),
            max: export!(
                "GetVJDAxisMax",
                unsafe extern "C" fn(u32, u32, *mut i32) -> i32
            ),
        })
    }
}

#[derive(Default)]
pub(super) struct Output {
    interface: Option<Result<Interface, &'static str>>,
    ranges: Option<[(i32, i32); 3]>,
    last: [Option<i32>; 3],
    retry: Option<(Instant, &'static str)>,
}

impl Output {
    fn disconnect(&mut self) {
        if let (Some(ranges), Some(Ok(api))) = (self.ranges.take(), &self.interface) {
            for (usage, (min, _)) in USAGES.into_iter().zip(ranges) {
                unsafe { (api.set_axis)(min, ID, usage) };
            }
            unsafe { (api.release)(ID) };
        }
        self.last = [None; 3];
    }

    pub fn update(&mut self, settings: &VirtualPedals, axes: &[Axis]) -> &'static str {
        if !settings.enabled {
            self.disconnect();
            self.retry = None;
            return "vJoy output is off";
        }
        let inputs = settings.axes.each_ref().map(|binding| {
            let axis = axes
                .iter()
                .find(|axis| axis.id == binding.source && axis.max > axis.min)?;
            let ratio = (f64::from(axis.raw) - f64::from(axis.min))
                / (f64::from(axis.max) - f64::from(axis.min));
            Some(if binding.invert {
                1.0 - ratio.clamp(0.0, 1.0)
            } else {
                ratio.clamp(0.0, 1.0)
            })
        });
        if inputs.iter().all(Option::is_none) {
            self.disconnect();
            return "vJoy is waiting for the selected physical axes";
        }
        if let Some((when, status)) = self.retry {
            if when.elapsed() < Duration::from_secs(2) {
                return status;
            }
        }
        let api = match self.interface.get_or_insert_with(Interface::load) {
            Ok(api) => api,
            Err(message) => return message,
        };
        if self.ranges.is_none() {
            if unsafe { (api.acquire)(ID) } == 0 {
                return self.failure("vJoy Device 1 is unavailable or held by another app");
            }
            let mut ranges = [(0, 0); 3];
            for (usage, (min, max)) in USAGES.into_iter().zip(&mut ranges) {
                if unsafe { (api.min)(ID, usage, min) == 0 || (api.max)(ID, usage, max) == 0 }
                    || min >= max
                {
                    unsafe { (api.release)(ID) };
                    return self.failure("vJoy Device 1 needs X, Y and Z axes enabled");
                }
            }
            self.ranges = Some(ranges);
        }
        for (index, (min, max)) in self.ranges.unwrap().into_iter().enumerate() {
            let value = (f64::from(min)
                + inputs[index].unwrap_or(0.0) * (f64::from(max) - f64::from(min)))
            .round() as i32;
            if self.last[index] != Some(value) {
                if unsafe { (api.set_axis)(value, ID, USAGES[index]) } == 0 {
                    self.disconnect();
                    return self.failure("vJoy axis write failed; retrying Device 1");
                }
                self.last[index] = Some(value);
            }
        }
        self.retry = None;
        "vJoy Device 1 is receiving pedal axes"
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
