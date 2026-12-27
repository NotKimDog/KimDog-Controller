//! Phones and tablets on a USB cable, as Windows lists them.

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Portable {
    id: String,
    name: String,
    apple: bool,
}

/// Memory sticks and card readers turn up in the same list, but not as USB
/// devices of their own.
fn is_handset(id: &str) -> bool {
    let id = id.to_ascii_uppercase();
    id.contains("USB#VID_") && !id.contains("USBSTOR")
}

#[cfg(windows)]
pub async fn connected() -> Vec<Portable> {
    use windows::{core::HSTRING, Devices::Enumeration::DeviceInformation};
    // The interface class every Windows Portable Device offers.
    let selector = HSTRING::from(
        "System.Devices.InterfaceClassGuid:=\"{6AC27878-A6FA-4155-BA85-F98F491D4F33}\" \
         AND System.Devices.InterfaceEnabled:=System.StructuredQueryType.Boolean#True",
    );
    let find = async {
        let found = DeviceInformation::FindAllAsyncAqsFilter(&selector)?.await?;
        let mut devices = Vec::new();
        for index in 0..found.Size()?.min(64) {
            let device = found.GetAt(index)?;
            let id = device.Id()?.to_string_lossy();
            if is_handset(&id) {
                devices.push(Portable {
                    apple: id.to_ascii_uppercase().contains("VID_05AC"),
                    name: device.Name()?.to_string_lossy(),
                    id,
                });
            }
        }
        Ok::<_, windows::core::Error>(devices)
    };
    tokio::time::timeout(std::time::Duration::from_secs(4), find)
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or_default()
}

#[cfg(not(windows))]
pub async fn connected() -> Vec<Portable> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "lists whatever is plugged into this PC"]
    async fn list_what_is_plugged_in() {
        println!("{:#?}", connected().await);
    }

    #[test]
    fn a_phone_counts_and_a_memory_stick_does_not() {
        assert!(is_handset(r"\\?\USB#VID_18D1&PID_4EE1#abc#{6ac27878}"));
        assert!(!is_handset(
            r"\\?\SWD#WPDBUSENUM#_??_USBSTOR#Disk&Ven_Kingston#1"
        ));
    }
}
