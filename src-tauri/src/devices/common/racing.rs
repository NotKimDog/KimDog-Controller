//! Gear with no serial port, found among Windows' game controllers. Which
//! device is what is decided in each maker's own file.

use crate::devices::{brands, logitech, thrustmaster, DeviceKind, DeviceSummary};

/// The low byte of DirectInput's device type for steering controls.
const DRIVING: u32 = 0x16;

/// What one game controller adds to the device list. A base brings its pedals
/// with it, since they plug into it rather than into the PC.
pub fn describe(
    id: &str,
    vendor: u16,
    product: u16,
    device_type: u32,
    name: &str,
) -> Vec<DeviceSummary> {
    let lower = name.to_ascii_lowercase();
    let driving = device_type & 0xff == DRIVING;
    let (maker, kind) = match vendor {
        logitech::VENDOR => (logitech::NAME, logitech::kind(&lower, driving)),
        thrustmaster::VENDOR => (thrustmaster::NAME, thrustmaster::kind(&lower, driving)),
        _ => {
            return brands::find(vendor, product, name, driving)
                .map(|(maker, model, kind)| vec![summary(format!("game:{id}"), kind, maker, model)])
                .unwrap_or_default();
        }
    };
    let Some(kind) = kind else {
        return Vec::new();
    };
    // A base is named after its model, which is also how its picture is found.
    let known = (vendor == thrustmaster::VENDOR && kind == DeviceKind::Wheelbase)
        .then(|| thrustmaster::model_name(product))
        .flatten()
        .filter(|known| !lower.contains(&known.to_ascii_lowercase()));
    let model = if let Some(known) = known {
        format!("{maker} {known}")
    } else if lower.starts_with(&maker.to_ascii_lowercase()) {
        name.to_owned()
    } else {
        format!("{maker} {name}")
    };
    let base = kind == DeviceKind::Wheelbase;
    let mut found = vec![summary(format!("game:{id}"), kind, maker, model)];
    if base {
        found.push(summary(
            format!("game:{id}:pedals"),
            DeviceKind::Pedals,
            maker,
            format!("{maker} Base Pedals"),
        ));
    }
    found
}

fn summary(id: String, kind: DeviceKind, maker: &str, model: String) -> DeviceSummary {
    DeviceSummary {
        id,
        name: model.clone(),
        kind,
        connected: true,
        manufacturer: maker.into(),
        model,
        firmware: None,
        port: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(vendor: u16, device_type: u32, name: &str) -> Vec<DeviceKind> {
        describe("a", vendor, 0, device_type, name)
            .into_iter()
            .map(|device| device.kind)
            .collect()
    }

    #[test]
    fn a_base_brings_its_pedals() {
        let base = vec![DeviceKind::Wheelbase, DeviceKind::Pedals];
        assert_eq!(kinds(0x044f, 0x0001_0216, "T300RS Racing wheel"), base);
        assert_eq!(kinds(0x046d, 0x16, "Logitech G29 Racing Wheel"), base);
        assert_eq!(kinds(0x046d, 0x18, "PRO Racing Wheel"), base);
    }

    #[test]
    fn separate_gear_is_listed_on_its_own() {
        assert_eq!(kinds(0x044f, 0x14, "T-LCM Pedals"), [DeviceKind::Pedals]);
        assert_eq!(kinds(0x044f, 0x14, "TH8A Shifter"), [DeviceKind::Shifter]);
    }

    #[test]
    fn another_makers_base_brings_no_pedals() {
        let found = describe("a", 0x16d0, 0x0d60, 0x16, "Simucube 2 Pro");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].manufacturer, "Simucube");
    }

    #[test]
    fn other_controllers_are_left_alone() {
        assert!(kinds(0x046d, 0x15, "Logitech F310 Gamepad").is_empty());
        assert!(kinds(0x044f, 0x14, "TFRP Rudder Pedals").is_empty());
        assert!(kinds(0x346e, 0x16, "MOZA R12 Base").is_empty());
    }
}
