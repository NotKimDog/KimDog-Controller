//! Keyboards and mice on a Logitech receiver, asked for their name and battery
//! over HID++. Nothing on them is changed.

use super::battery::{self, Left};
use serde::Serialize;
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Serialize)]
pub struct Peripheral {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    /// Percent, where the device reports one.
    pub battery: Option<u8>,
    pub charging: bool,
    /// Roughly how long the battery has left, where that can be told.
    pub days_left: Option<u32>,
    /// The same in hours of use, where the rating is given that way.
    pub hours_left: Option<u32>,
    /// Told from this device's own use, not the maker's rating.
    pub measured: bool,
    /// Keyboards sleep; one seen earlier stays listed while its receiver is in.
    pub connected: bool,
    /// On its cable, which is how it charges.
    pub wired: bool,
    /// The receiver's USB product number.
    pub receiver: u16,
}

/// HID++ device types.
fn kind(code: u8) -> &'static str {
    match code {
        0 => "Keyboard",
        2 => "Number Pad",
        3 => "Mouse",
        4 => "Touchpad",
        5 => "Trackball",
        6 => "Presenter",
        8 => "Gamepad",
        _ => "Wireless Device",
    }
}

#[cfg(windows)]
mod windows_hid {
    use super::{cabled, kind, Peripheral};
    use crate::devices::common::wheels::hid::{open_receivers, Channel};

    const LOGITECH: u16 = 0x046d;
    /// The number a device on its own cable answers to.
    const ITSELF: u8 = 0xff;
    const NAME: u16 = 0x0005;
    const BATTERY: u16 = 0x1000;
    const UNIFIED_BATTERY: u16 = 0x1004;

    /// Where a feature sits on this device, if it has it.
    fn feature(channel: &Channel, device: u8, id: u16) -> Option<u8> {
        let [high, low] = id.to_be_bytes();
        let reply = channel.ask(device, 0, 0, &[high, low])?;
        (reply[0] != 0).then_some(reply[0])
    }

    fn name(channel: &Channel, device: u8, at: u8) -> Option<String> {
        let length = usize::from(channel.ask(device, at, 0, &[])?[0]).min(64);
        let mut name = Vec::new();
        while name.len() < length {
            let part = channel.ask(device, at, 1, &[name.len() as u8])?;
            name.extend(part.iter().take(length - name.len()));
        }
        Some(
            String::from_utf8_lossy(&name)
                .trim_matches('\0')
                .to_string(),
        )
    }

    fn battery(channel: &Channel, device: u8) -> (Option<u8>, bool) {
        let read = |id, function, status: usize| {
            let at = feature(channel, device, id)?;
            let reply = channel.ask(device, at, function, &[])?;
            // 1 to 3 are the charging states.
            Some((
                (1..=100).contains(&reply[0]).then_some(reply[0]),
                (1..=3).contains(&reply[status]),
            ))
        };
        read(UNIFIED_BATTERY, 1, 2)
            .or_else(|| read(BATTERY, 0, 2))
            .unwrap_or((None, false))
    }

    /// The receiver's older numbering of device types.
    fn paired_kind(code: u8) -> &'static str {
        match code {
            1 => "Keyboard",
            2 => "Mouse",
            3 => "Number Pad",
            4 => "Presenter",
            8 => "Trackball",
            9 => "Touchpad",
            _ => "Wireless Device",
        }
    }

    /// The name the receiver stored for a slot, if anything is paired there.
    fn paired_name(channel: &Channel, device: u8) -> Option<String> {
        let entry = channel.pairing(0x40 + device - 1)?;
        let length = usize::from(entry[1]).min(entry.len() - 2);
        let name = String::from_utf8_lossy(&entry[2..2 + length]).into_owned();
        (!name.is_empty()).then_some(name)
    }

    pub fn scan() -> (Vec<u16>, Vec<Peripheral>) {
        let mut receivers = Vec::new();
        let mut found = Vec::new();
        // Receivers are all numbered C5xx; wheels and headsets are left alone.
        for (channel, product) in open_receivers(LOGITECH, |product| product >> 8 == 0xc5) {
            receivers.push(product);
            let mut slots: Vec<(u8, Option<String>)> = (1..=6)
                .filter_map(|device| Some((device, Some(paired_name(&channel, device)?))))
                .collect();
            // Some receivers keep no such list: ask every slot instead.
            if slots.is_empty() {
                slots = (1..=6).map(|device| (device, None)).collect();
            }
            for (device, paired) in slots {
                let id = format!("hidpp-{product:04x}-{device}");
                let at = feature(&channel, device, NAME);
                let Some(at) = at else {
                    // Asleep or switched off.
                    if let Some(name) = paired {
                        let kind = channel
                            .pairing(0x20 + device - 1)
                            .map_or("Wireless Device", |entry| paired_kind(entry[7] & 0x0f));
                        found.push(Peripheral {
                            id,
                            name,
                            kind,
                            battery: None,
                            charging: false,
                            days_left: None,
                            hours_left: None,
                            measured: false,
                            connected: false,
                            wired: false,
                            receiver: product,
                        });
                    }
                    continue;
                };
                let Some(name) = paired.or_else(|| name(&channel, device, at)) else {
                    continue;
                };
                let kind = channel
                    .ask(device, at, 2, &[])
                    .map_or("Wireless Device", |reply| kind(reply[0]));
                let (battery, charging) = battery(&channel, device);
                found.push(Peripheral {
                    id,
                    name,
                    kind,
                    battery,
                    charging,
                    days_left: None,
                    hours_left: None,
                    measured: false,
                    connected: true,
                    wired: false,
                    receiver: product,
                });
            }
        }
        // A mouse on its cable leaves the receiver and answers for itself.
        for (channel, product) in open_receivers(LOGITECH, |product| product >> 8 == 0xc0) {
            let Some(at) = feature(&channel, ITSELF, NAME) else {
                continue;
            };
            let Some(name) = name(&channel, ITSELF, at) else {
                continue;
            };
            let (battery, charging) = battery(&channel, ITSELF);
            // One that only ever runs from its cable has no battery to show.
            if battery.is_none() {
                continue;
            }
            let kind = channel
                .ask(ITSELF, at, 2, &[])
                .map_or("Wireless Device", |reply| kind(reply[0]));
            receivers.push(product);
            cabled(
                &mut found,
                Peripheral {
                    id: format!("hidpp-{product:04x}-usb"),
                    name,
                    kind,
                    battery,
                    charging,
                    days_left: None,
                    hours_left: None,
                    measured: false,
                    connected: true,
                    wired: true,
                    receiver: product,
                },
            );
        }
        (receivers, found)
    }
}

/// Puts a device on its cable in place of its own entry on the receiver.
fn cabled(found: &mut Vec<Peripheral>, mut device: Peripheral) {
    match found.iter_mut().find(|other| other.name == device.name) {
        Some(other) => {
            // The same identity, so its battery history carries on.
            device.id = std::mem::take(&mut other.id);
            *other = device;
        }
        None => found.push(device),
    }
}

/// What is there now, plus what was there and has only gone to sleep.
pub fn connected(history: &Path) -> Vec<Peripheral> {
    // One scan at a time, so one cannot read the other's replies.
    static SCANNING: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
    let _scanning = SCANNING.lock();
    static SEEN: parking_lot::Mutex<Vec<Peripheral>> = parking_lot::Mutex::new(Vec::new());
    #[cfg(windows)]
    let (receivers, found) = windows_hid::scan();
    #[cfg(not(windows))]
    let (receivers, found): (Vec<u16>, Vec<Peripheral>) = (Vec::new(), Vec::new());
    let mut seen = SEEN.lock();
    remember(&mut seen, &receivers, found);
    estimate(&mut seen, history);
    seen.clone()
}

/// Notes each fresh reading and says how long is left.
fn estimate(seen: &mut [Peripheral], file: &Path) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut history = battery::load(file);
    let mut news = false;
    for item in seen {
        // The name too: another device may take the same receiver slot.
        let key = format!("{} {}", item.id, item.name);
        let Some(level) = item.battery.filter(|_| !item.charging) else {
            (item.days_left, item.hours_left, item.measured) = (None, None, false);
            continue;
        };
        if item.connected {
            news |= battery::note(&mut history, &key, level, now);
        }
        let left = battery::left(&history, &key, &item.name, level, now);
        (item.days_left, item.hours_left, item.measured) = match left {
            Some(Left::Measured { days }) => (Some(days), None, true),
            Some(Left::RatedDays(days)) => (Some(days), None, false),
            Some(Left::RatedHours(hours)) => (None, Some(hours), false),
            None => (None, None, false),
        };
    }
    if news {
        battery::save(file, &history);
    }
}

fn remember(seen: &mut Vec<Peripheral>, receivers: &[u16], found: Vec<Peripheral>) {
    seen.retain(|old| receivers.contains(&old.receiver));
    for old in seen.iter_mut() {
        old.connected = false;
    }
    for new in found {
        match seen.iter_mut().find(|old| old.id == new.id) {
            Some(old) if new.connected => *old = new,
            // Asleep: the last reading is better than none.
            Some(old) => old.charging = false,
            None => seen.push(new),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    #[ignore = "asks whatever receivers are plugged into this PC"]
    fn list_keyboards_and_mice() {
        let (receivers, found) = windows_hid::scan();
        println!("receivers {receivers:04x?}");
        println!("{found:#?}");
    }

    #[test]
    fn a_mouse_on_its_cable_replaces_its_sleeping_self() {
        let mouse = |id: &str, wired: bool| Peripheral {
            id: id.into(),
            name: "PRO X 2".into(),
            kind: "Mouse",
            battery: Some(48),
            charging: wired,
            days_left: None,
            hours_left: None,
            measured: false,
            connected: wired,
            wired,
            receiver: 1,
        };
        let mut found = vec![mouse("receiver", false)];
        cabled(&mut found, mouse("cable", true));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "receiver");
        assert!(found[0].charging);
    }

    #[test]
    fn a_sleeping_keyboard_stays_until_its_receiver_goes() {
        let keyboard = Peripheral {
            id: "a".into(),
            name: "K400".into(),
            kind: "Keyboard",
            battery: Some(50),
            charging: false,
            days_left: None,
            hours_left: None,
            measured: false,
            connected: true,
            wired: false,
            receiver: 1,
        };
        let mut seen = Vec::new();
        remember(&mut seen, &[1], vec![keyboard]);
        let asleep = Peripheral {
            battery: None,
            connected: false,
            wired: false,
            ..seen[0].clone()
        };
        remember(&mut seen, &[1], vec![asleep]);
        assert!(!seen[0].connected);
        assert_eq!(seen[0].battery, Some(50));
        remember(&mut seen, &[], Vec::new());
        assert!(seen.is_empty());
    }
}
