//! The names USB hardware gives itself. Windows often labels a serial device
//! only "USB Serial Device (COM4)".

use std::collections::HashMap;
use windows::Win32::Devices::{
    DeviceAndDriverInstallation::{
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
        SetupDiGetDevicePropertyW, SetupDiGetDeviceRegistryPropertyW, DIGCF_PRESENT,
        GUID_DEVCLASS_PORTS, SPDRP_FRIENDLYNAME, SP_DEVINFO_DATA,
    },
    Properties::{DEVPKEY_Device_BusReportedDeviceDesc, DEVPROPTYPE},
};

fn wide_text(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16_lossy(&units).trim().to_owned()
}

/// COM port name to the name the attached hardware reports.
pub fn by_port() -> HashMap<String, String> {
    let mut names = HashMap::new();
    // SAFETY: the list is only used here and destroyed before returning, and
    // every buffer is passed with its own length.
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(Some(&GUID_DEVCLASS_PORTS), None, None, DIGCF_PRESENT)
        else {
            return names;
        };
        for index in 0.. {
            let mut device = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInfo(set, index, &mut device).is_err() {
                break;
            }
            let mut friendly = [0u8; 512];
            if SetupDiGetDeviceRegistryPropertyW(
                set,
                &device,
                SPDRP_FRIENDLYNAME,
                None,
                Some(&mut friendly),
                None,
            )
            .is_err()
            {
                continue;
            }
            let mut reported = [0u8; 512];
            let mut kind = DEVPROPTYPE::default();
            if SetupDiGetDevicePropertyW(
                set,
                &device,
                &DEVPKEY_Device_BusReportedDeviceDesc,
                &mut kind,
                Some(&mut reported),
                None,
                0,
            )
            .is_err()
            {
                continue;
            }
            let friendly = wide_text(&friendly);
            let port = friendly
                .rsplit_once('(')
                .and_then(|(_, rest)| rest.strip_suffix(')'));
            let reported = wide_text(&reported);
            if let Some(port) = port.filter(|_| !reported.is_empty()) {
                names.insert(port.to_owned(), reported);
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    names
}
