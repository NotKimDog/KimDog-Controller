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

/// File transfer (every Windows Portable Device), then Android USB debugging,
/// which is there even when the cable is set to charge only.
#[cfg(windows)]
const INTERFACES: [&str; 2] = [
    "{6AC27878-A6FA-4155-BA85-F98F491D4F33}",
    "{F72FE0D4-CBCB-407D-8814-9ED673D0DD6B}",
];

#[cfg(windows)]
pub async fn connected() -> Vec<Portable> {
    let find = async {
        let mut devices = Vec::new();
        let mut seen = Vec::new();
        for class in INTERFACES {
            // One kind failing must not hide what the other finds.
            let _ = add(class, &mut devices, &mut seen).await;
        }
        devices
    };
    tokio::time::timeout(std::time::Duration::from_secs(4), find)
        .await
        .unwrap_or_default()
}

/// Adds what offers this interface, once per physical device.
#[cfg(windows)]
async fn add(
    class: &str,
    devices: &mut Vec<Portable>,
    seen: &mut Vec<windows::core::GUID>,
) -> windows::core::Result<()> {
    use windows::{
        core::{Interface, HSTRING},
        Devices::Enumeration::{DeviceInformation, DeviceInformationKind},
        Foundation::IPropertyValue,
    };
    use windows_collections::IIterable;
    let selector = HSTRING::from(format!(
        "System.Devices.InterfaceClassGuid:=\"{class}\" AND \
         System.Devices.InterfaceEnabled:=System.StructuredQueryType.Boolean#True"
    ));
    let container = HSTRING::from("System.Devices.ContainerId");
    // Windows' list types cannot be held while waiting, so it is gone first.
    let asked = {
        let wanted: IIterable<HSTRING> = vec![container.clone()].into();
        DeviceInformation::FindAllAsyncAqsFilterAndAdditionalProperties(&selector, &wanted)?
    };
    let found = asked.await?;
    for index in 0..found.Size()?.min(64) {
        let device = found.GetAt(index)?;
        let id = device.Id()?.to_string_lossy();
        if !is_handset(&id) {
            continue;
        }
        let holder = device
            .Properties()?
            .Lookup(&container)
            .and_then(|value| value.cast::<IPropertyValue>()?.GetGuid())
            .ok();
        let mut name = device.Name()?.to_string_lossy();
        if let Some(holder) = holder {
            if seen.contains(&holder) {
                continue;
            }
            seen.push(holder);
            // The whole device has the product's name; an interface may only
            // be called "ADB Interface".
            let asked = DeviceInformation::CreateFromIdAsyncWithKindAndAdditionalProperties(
                &HSTRING::from(format!("{{{holder:?}}}")),
                None,
                DeviceInformationKind::DeviceContainer,
            );
            if let Ok(asked) = asked {
                if let Ok(whole) = asked.await {
                    let product = whole.Name()?.to_string_lossy();
                    if !product.is_empty() {
                        name = product;
                    }
                }
            }
        }
        devices.push(Portable {
            apple: id.to_ascii_uppercase().contains("VID_05AC"),
            name,
            id,
        });
    }
    Ok(())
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
