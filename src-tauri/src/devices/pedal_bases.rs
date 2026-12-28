//! A second wheel base kept only for the pedals plugged into it. Only the user
//! marks one, and until then every base is left as it is.

use super::{DeviceKind, DeviceSummary};
use std::{collections::BTreeSet, path::PathBuf, sync::Mutex};

static MARKED: Mutex<(Option<PathBuf>, BTreeSet<String>)> = Mutex::new((None, BTreeSet::new()));

fn marked() -> std::sync::MutexGuard<'static, (Option<PathBuf>, BTreeSet<String>)> {
    MARKED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn load(path: PathBuf) {
    let ids = std::fs::read(&path)
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default();
    *marked() = (Some(path), ids);
}

pub fn ids() -> Vec<String> {
    marked().1.iter().cloned().collect()
}

pub fn contains(id: &str) -> bool {
    marked().1.contains(id)
}

pub fn set(id: &str, pedals_only: bool) -> Result<(), String> {
    let mut held = marked();
    if pedals_only {
        held.1.insert(id.to_owned());
    } else {
        held.1.remove(id);
    }
    let Some(path) = &held.0 else { return Ok(()) };
    let data = serde_json::to_vec(&held.1).map_err(|error| error.to_string())?;
    std::fs::write(path, data).map_err(|error| format!("Could not save that: {error}"))
}

/// Turns each marked base into its pedals, so nothing treats it as a base.
pub fn apply(devices: &mut Vec<DeviceSummary>) {
    let marked = marked().1.clone();
    apply_marks(devices, &marked);
}

fn apply_marks(devices: &mut Vec<DeviceSummary>, marked: &BTreeSet<String>) {
    let is_base = |device: &DeviceSummary| {
        device.kind == DeviceKind::Wheelbase && marked.contains(&device.id)
    };
    // Logitech and Thrustmaster bases already list their pedals beside them.
    let listed: BTreeSet<String> = devices
        .iter()
        .filter(|device| device.kind == DeviceKind::Pedals)
        .map(|device| device.id.clone())
        .collect();
    devices.retain(|device| !is_base(device) || !listed.contains(&format!("{}:pedals", device.id)));
    for device in devices.iter_mut().filter(|device| is_base(device)) {
        device.kind = DeviceKind::Pedals;
        device.name = format!("{} Base Pedals", device.manufacturer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(id: &str, kind: DeviceKind, maker: &str) -> DeviceSummary {
        DeviceSummary {
            id: id.into(),
            name: format!("{maker} thing"),
            kind,
            connected: true,
            manufacturer: maker.into(),
            model: String::new(),
            firmware: None,
            port: None,
        }
    }

    #[test]
    fn only_a_marked_base_becomes_pedals() {
        let rig = vec![
            device("serial:COM3", DeviceKind::Wheelbase, "MOZA"),
            device("serial:COM4", DeviceKind::Wheelbase, "MOZA"),
            device("game:t248", DeviceKind::Wheelbase, "Thrustmaster"),
            device("game:t248:pedals", DeviceKind::Pedals, "Thrustmaster"),
        ];
        let mut untouched = rig.clone();
        apply_marks(&mut untouched, &BTreeSet::new());
        assert_eq!(untouched.len(), 4);
        assert_eq!(untouched[2].kind, DeviceKind::Wheelbase);

        let mut marked = rig;
        let ids = ["serial:COM4", "game:t248"].map(String::from);
        apply_marks(&mut marked, &ids.into());
        // The T248 leaves only the pedals it already listed.
        assert_eq!(marked.len(), 3);
        assert_eq!(marked[0].kind, DeviceKind::Wheelbase);
        assert_eq!(marked[1].kind, DeviceKind::Pedals);
        assert_eq!(marked[1].name, "MOZA Base Pedals");
    }
}
