//! Keeps track of what is plugged into the base while the app runs.
//!
//! An empty socket never answers, and waiting for it would stall the light
//! animations. So questions are sent and the answers collected on later passes.
//!
//! The HGP shifter restarts when it is asked for its name over and over, so it
//! is asked only until it answers. After that the base's own log says when it
//! leaves or arrives.

use crate::{
    devices::{firmware, protocol::response_device},
    state::AppState,
    wheelbase::apply::Session,
};
use std::{
    io,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

/// Steering wheel, shifter, handbrake.
const ADDRESSES: [u8; 3] = [0x17, 0x1a, 0x1b];
const SHIFTER: usize = 1;
const SHIFTER_TRIES: u8 = 3;
/// The wheelbase itself, asked only for its firmware.
const BASE: u8 = 0x13;
/// Where the base answers its general settings.
const MAIN: u8 = 0x12;
const FIRMWARE_TRIES: u8 = 3;
/// How the base's log names the shifter's socket.
const SHIFTER_SOCKET: &str = "dev_id: 10 ";
const ASK_EVERY: Duration = Duration::from_millis(1000);
/// Allows for a couple of lost replies.
const GONE_AFTER: Duration = Duration::from_millis(3500);
/// Longer for a wheel: some rims leave many questions in a row unanswered.
const WHEEL_GONE_AFTER: Duration = Duration::from_secs(8);
/// A wheel is asked its name this many times when it turns up, then only now and
/// then: the previous app asked once, and ran rims that struggle here.
const NAME_TRIES: u8 = 5;
const NAME_AGAIN: Duration = Duration::from_secs(30);
/// Rims that can be picked by hand, for one that will not say which it is.
pub const CHOICES: [&str; 3] = ["CS", "CS V2", "CS V2.1"];
/// A restarting shifter is back well within this.
const UNPLUGGED_AFTER: Duration = Duration::from_secs(6);

/// What the base reports about itself.
#[derive(Default)]
pub struct BaseHealth {
    /// Controller, power stage and motor temperatures in degrees Celsius.
    pub temperatures: [Option<f32>; 3],
    pub error: Option<u16>,
    pub at: Option<Instant>,
    /// Whether the game is using the base's spring, damper, inertia and friction.
    pub effects: [bool; 4],
}

/// The base's ids for those four, in that order.
const EFFECTS: [u8; 4] = [8, 9, 10, 11];
/// The wheel's light mode: a setting it answers for whether or not it gives its name.
pub(super) const LIGHT_MODE: [u8; 2] = [0x1c, 0];
/// What a rim that answers for its settings, but has never given a name, is called.
pub const UNNAMED: &str = "Unnamed";
/// Answers with no name among them before a rim is counted without one.
const UNNAMED_AFTER: u8 = 3;

/// The last rim that did give its name, and its hardware code.
type Known = Option<(String, Option<String>)>;

fn known_file(app: &AppState) -> std::path::PathBuf {
    app.documents
        .join("KimDog Controller")
        .join("last-wheel.txt")
}

fn recall(app: &AppState) -> Known {
    let kept = std::fs::read_to_string(known_file(app))
        .ok()
        .and_then(|text| {
            let mut lines = text.lines();
            let name = lines.next().filter(|name| !name.is_empty())?.to_owned();
            Some((name, lines.next().map(str::to_owned)))
        });
    // Failing that, the one wheel whose lights have been looked after here.
    kept.or_else(|| {
        let originals = app.wheel_lighting_originals.lock();
        let mut names = originals.keys().filter(|name| *name != UNNAMED);
        let only = names.next().cloned()?;
        names.next().is_none().then_some((only, None))
    })
}

/// Which wheel this is, chosen by hand. A wheel that does say takes over.
pub fn pick(app: &AppState, name: &str) -> Result<(), String> {
    if !CHOICES.contains(&name) {
        return Err("That wheel is not one of the choices.".into());
    }
    crate::presets::atomic_save(&known_file(app), name.as_bytes())
        .map_err(|error| format!("Could not save the wheel: {error}"))?;
    // What was noted for it while it had no name belongs to it.
    let moved = {
        let mut originals = app.wheel_lighting_originals.lock();
        originals
            .remove(UNNAMED)
            .map(|kept| originals.entry(name.to_owned()).or_insert(kept).to_owned())
    };
    if moved.is_some() {
        super::wheel_settings::remember(app);
    }
    app.wheel_repick.store(true, Ordering::Release);
    Ok(())
}

impl BaseHealth {
    /// One reply about a game effect: its strength, then whether it is in use.
    fn note_effect(&mut self, payload: &[u8]) {
        let &[79, id, _, used] = payload else { return };
        if let Some(index) = EFFECTS.iter().position(|&effect| effect == id) {
            self.effects[index] = used == 1;
        }
    }

    /// One reply to a status question: which reading, then its value.
    fn note(&mut self, payload: &[u8], now: Instant) {
        let &[id, high, low] = payload else { return };
        let value = u16::from_be_bytes([high, low]);
        match id {
            2 => self.error = Some(value),
            // Sent in hundredths of a degree; anything implausible is ignored.
            4..=6 => {
                let celsius = f32::from(value) / 100.0;
                if !(1.0..150.0).contains(&celsius) {
                    return;
                }
                self.temperatures[usize::from(id - 4)] = Some(celsius);
            }
            _ => return,
        }
        self.at = Some(now);
    }
}

#[derive(Default)]
pub struct Watch {
    asked: Option<Instant>,
    began: Option<Instant>,
    seen: [Option<(String, Instant)>; 3],
    ticked: Option<Instant>,
    shifter_tries: u8,
    shifter_lost: Option<Instant>,
    /// Times each address has been asked for its firmware: the three sockets, then the base.
    firmware_tries: [u8; 4],
    /// Setting answers from a rim that has not been named.
    unnamed: u8,
    known: Known,
    recalled: bool,
    /// When the wheel last gave its name.
    named: Option<Instant>,
    /// When the wheel last answered anything.
    heard: Option<Instant>,
    name_asks: u8,
    name_asked: Option<Instant>,
}

impl Watch {
    fn note(&mut self, device: u8, payload: &[u8], now: Instant) {
        let Some(slot) = ADDRESSES
            .iter()
            .position(|&address| response_device(address) == device)
        else {
            return;
        };
        let text = payload.strip_prefix(&[1]).unwrap_or(payload);
        if text.len() > 32
            || !text
                .iter()
                .all(|byte| *byte == 0 || (32..=126).contains(byte))
        {
            return;
        }
        // A hardware tag such as " # S01" follows the name.
        let text = String::from_utf8_lossy(text);
        let name = text.split(" #").next().unwrap_or_default();
        let name = name.trim_matches(['\0', ' ']);
        if !name.is_empty() {
            if slot == 0 {
                self.unnamed = 0;
                self.named = Some(now);
                self.heard = Some(now);
            }
            self.seen[slot] = Some((name.to_owned(), now));
        }
    }

    /// The wheel answered for one of its settings, so it is on the base. Some
    /// rims go on doing that after they stop giving their name.
    fn still_there(&mut self, device: u8, payload: &[u8], now: Instant) {
        if device == response_device(ADDRESSES[0]) && payload.starts_with(&LIGHT_MODE) {
            self.heard = Some(now);
            if let Some((_, at)) = &mut self.seen[0] {
                *at = now;
                return;
            }
            self.unnamed = self.unnamed.saturating_add(1);
            if self.unnamed >= UNNAMED_AFTER {
                let name = self.known.as_ref().map_or(UNNAMED, |(name, _)| name);
                self.seen[0] = Some((name.to_owned(), now));
            }
        }
    }

    /// Records a firmware code, or asks for it while it is still unknown.
    fn ask_firmware(
        &mut self,
        port: &mut Session<Box<dyn serialport::SerialPort>>,
        app: &AppState,
    ) -> io::Result<()> {
        let sockets = ADDRESSES.into_iter().chain([BASE]);
        for (slot, address) in sockets.enumerate() {
            let key = format!("{address:x}");
            if slot < ADDRESSES.len() && self.seen[slot].is_none() {
                // Gone: whatever comes next gets asked afresh.
                self.firmware_tries[slot] = 0;
                let mut codes = app.firmware.write();
                codes.remove(&key);
                codes.remove(&format!("{key}/hw"));
                continue;
            }
            // Once only for the shifter, which dislikes being asked things.
            let limit = if slot == SHIFTER { 1 } else { FIRMWARE_TRIES };
            let (firmware, hardware) = {
                let codes = app.firmware.read();
                (
                    codes.contains_key(&key),
                    codes.contains_key(&format!("{key}/hw")),
                )
            };
            if self.firmware_tries[slot] < limit && !(firmware && hardware) {
                self.firmware_tries[slot] += 1;
                if !firmware {
                    port.ask_firmware(address)?;
                }
                if !hardware {
                    port.ask_hardware(address)?;
                }
            }
        }
        Ok(())
    }

    /// Notes a named rim for the next time it will not say, and gives a
    /// nameless one the hardware code that goes with the name.
    fn keep_the_name(&mut self, app: &AppState, now: Instant) {
        let name = self.current(0, now).map(str::to_owned);
        let nameless = name.is_some() && self.unnamed >= UNNAMED_AFTER;
        app.wheel_nameless.store(nameless, Ordering::Release);
        let Some(name) = name else {
            return;
        };
        let hardware = app.firmware.read().get("17/hw").cloned();
        let kept = self.known.as_ref().filter(|(known, _)| *known == name);
        let kept_hardware = kept.and_then(|(_, hardware)| hardware.clone());
        if nameless {
            if let (None, Some(code)) = (hardware, kept_hardware) {
                app.firmware.write().insert("17/hw".into(), code);
            }
            return;
        }
        let next = Some((name.clone(), hardware.or(kept_hardware)));
        if name == UNNAMED || next == self.known {
            return;
        }
        self.known = next;
        let text = match &self.known {
            Some((name, Some(hardware))) => format!("{name}\n{hardware}"),
            _ => name,
        };
        if let Err(error) = crate::presets::atomic_save(&known_file(app), text.as_bytes()) {
            tracing::warn!("Could not note the wheel's name: {error}");
        }
    }

    /// A line of the base's log.
    fn hear(&mut self, line: &str, now: Instant) {
        if !line.contains(SHIFTER_SOCKET) {
            return;
        }
        if line.contains("Disconnected") {
            self.shifter_lost.get_or_insert(now);
        } else if line.contains("successful") {
            self.shifter_lost = None;
            if self.seen[SHIFTER].is_none() {
                self.shifter_tries = 0;
            }
        }
    }

    fn current(&self, slot: usize, now: Instant) -> Option<&str> {
        self.seen[slot]
            .as_ref()
            .filter(|(_, at)| {
                if slot == SHIFTER {
                    self.shifter_lost
                        .is_none_or(|lost| now.duration_since(lost) < UNPLUGGED_AFTER)
                } else if slot == 0 {
                    now.duration_since(*at) < WHEEL_GONE_AFTER
                } else {
                    now.duration_since(*at) < GONE_AFTER
                }
            })
            .map(|(name, _)| name.as_str())
    }

    /// No name from the wheel socket for two questions running.
    fn wheel_quiet(&self, now: Instant) -> bool {
        self.named
            .is_none_or(|at| now.duration_since(at) >= ASK_EVERY * 2)
    }

    /// Whether to ask the wheel its name now. A silence means it may have been
    /// swapped, so whatever answers next is asked afresh.
    fn name_due(&mut self, now: Instant) -> bool {
        if self
            .heard
            .is_none_or(|at| now.duration_since(at) >= ASK_EVERY * 2)
        {
            self.name_asks = 0;
        }
        let due = self.name_asks < NAME_TRIES
            || self
                .name_asked
                .is_none_or(|at| now.duration_since(at) >= NAME_AGAIN);
        if due {
            self.name_asks = self.name_asks.saturating_add(1).min(NAME_TRIES);
            self.name_asked = Some(now);
        }
        due
    }

    /// Time spent not listening does not count as silence.
    fn resume(&mut self, now: Instant) {
        if self
            .ticked
            .replace(now)
            .is_some_and(|last| now.duration_since(last) > ASK_EVERY * 2)
        {
            for (_, at) in self.seen.iter_mut().flatten() {
                *at = now;
            }
            self.named = self.named.map(|_| now);
            self.heard = self.heard.map(|_| now);
        }
    }

    /// Collects any answers, asks again when due and publishes the result.
    pub fn tick(
        &mut self,
        port: &mut Session<Box<dyn serialport::SerialPort>>,
        app: &AppState,
    ) -> io::Result<()> {
        let now = Instant::now();
        let began = *self.began.get_or_insert(now);
        self.resume(now);
        if app.wheel_repick.swap(false, Ordering::AcqRel) {
            self.known = recall(app);
            self.recalled = true;
            if self.unnamed >= UNNAMED_AFTER {
                if let (Some((seen, _)), Some((name, _))) = (&mut self.seen[0], &self.known) {
                    seen.clone_from(name);
                    app.firmware.write().remove("17/hw");
                }
            }
        }
        if !self.recalled {
            self.recalled = true;
            self.known = recall(app);
        }
        // Silent long enough to be gone: the next rim starts from nothing.
        if self.seen[0].is_some() && self.current(0, now).is_none() {
            self.seen[0] = None;
            self.unnamed = 0;
        }
        for reply in port.pending()? {
            if reply.group == 7 | 0x80 {
                self.note(reply.device, &reply.payload, now);
            } else if reply.group == 0x40 | 0x80 {
                self.still_there(reply.device, &reply.payload, now);
            } else if reply.group == 15 | 0x80 || reply.group == 8 | 0x80 {
                let from = ADDRESSES
                    .into_iter()
                    .chain([BASE])
                    .find(|&address| response_device(address) == reply.device);
                if let (Some(address), Some(code)) = (from, firmware::decode(&reply.payload)) {
                    let suffix = if reply.group == 8 | 0x80 { "/hw" } else { "" };
                    app.firmware
                        .write()
                        .insert(format!("{address:x}{suffix}"), code);
                }
            } else if reply.group == 43 | 0x80 && reply.device == response_device(BASE) {
                app.base_health.write().note(&reply.payload, now);
            } else if reply.group == 31 | 0x80 && reply.device == response_device(MAIN) {
                app.base_health.write().note_effect(&reply.payload);
            } else if reply.group == 0x0e {
                let line = String::from_utf8_lossy(&reply.payload);
                self.hear(&line, now);
            }
        }
        self.keep_the_name(app, now);
        // Gone for good: forget it, and ask again if something new turns up.
        if self.current(SHIFTER, now).is_none() && self.seen[SHIFTER].is_some() {
            self.seen[SHIFTER] = None;
            self.shifter_lost = None;
        }
        if self
            .asked
            .is_none_or(|at| now.duration_since(at) >= ASK_EVERY)
        {
            for (slot, address) in ADDRESSES.into_iter().enumerate() {
                if slot == SHIFTER {
                    if self.seen[SHIFTER].is_some() || self.shifter_tries >= SHIFTER_TRIES {
                        continue;
                    }
                    self.shifter_tries += 1;
                }
                if slot != 0 {
                    port.ask_identity(address)?;
                    continue;
                }
                if self.name_due(now) {
                    port.ask_identity(address)?;
                    // Some rims, the CS V2 among them, may only answer the longer
                    // question. Never sent to the shifter, which it restarts.
                    if self.wheel_quiet(now) {
                        port.send(7, address, &[1], &[0])?;
                    }
                }
                // Asked every time: an answer shows the wheel is on, named or not.
                port.send(0x40, address, &LIGHT_MODE, &[1])?;
            }
            self.ask_firmware(port, app)?;
            for id in [2, 4, 5, 6] {
                port.send(43, BASE, &[id], &[0, 1])?;
            }
            for id in EFFECTS {
                port.send(31, MAIN, &[79, id], &[1])?;
            }
            self.asked = Some(now);
        }
        // Say nothing until everything has had a chance to answer.
        if now.duration_since(began) >= ASK_EVERY / 4 {
            let settled = now.duration_since(began) >= GONE_AFTER;
            let rim = self.current(0, now).map(str::to_owned);
            if rim.is_some() || settled {
                *app.wheel_rim.write() = rim;
            }
            let found: Vec<String> = [1, 2]
                .into_iter()
                .filter_map(|slot| self.current(slot, now).map(str::to_owned))
                .collect();
            if !found.is_empty() || settled {
                *app.base_accessories.write() = found;
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_who_answered_until_they_fall_silent() {
        let mut watch = Watch::default();
        let now = Instant::now();
        watch.note(response_device(0x17), b"\x01TSW", now);
        watch.note(response_device(0x1b), b"HB # S01\0\0", now);
        watch.note(response_device(0x13), b"R12", now);
        assert_eq!(watch.current(0, now), Some("TSW"));
        assert_eq!(watch.current(1, now), None);
        assert_eq!(watch.current(2, now), Some("HB"));
        assert_eq!(watch.current(0, now + GONE_AFTER), Some("TSW"));
        assert_eq!(watch.current(0, now + WHEEL_GONE_AFTER), None);
    }

    #[test]
    fn asks_the_longer_way_before_giving_a_wheel_up() {
        let mut watch = Watch::default();
        let now = Instant::now();
        assert!(watch.wheel_quiet(now));
        watch.note(response_device(0x17), b"\x01CS", now);
        assert!(!watch.wheel_quiet(now + ASK_EVERY));
        assert!(watch.wheel_quiet(now + ASK_EVERY * 2));
        assert!(watch.current(0, now + ASK_EVERY * 2).is_some());
    }

    #[test]
    fn a_wheel_that_is_answering_is_not_asked_its_name_for_ever() {
        let mut watch = Watch::default();
        let start = Instant::now();
        let wheel = response_device(0x17);
        let mut asked = 0;
        for second in 0..20 {
            let now = start + ASK_EVERY * second;
            asked += u32::from(watch.name_due(now));
            watch.still_there(wheel, &[0x1c, 0, 0], now);
        }
        assert_eq!(asked, u32::from(NAME_TRIES));
        // Taken off and put back: asked again.
        assert!(watch.name_due(start + ASK_EVERY * 40));
    }

    #[test]
    fn a_wheel_that_never_gives_its_name_is_still_counted() {
        let mut watch = Watch::default();
        let now = Instant::now();
        let wheel = response_device(0x17);
        watch.still_there(wheel, &[0x1c, 0, 0], now);
        watch.still_there(wheel, &[0x1c, 0, 0], now);
        assert_eq!(watch.current(0, now), None);
        watch.still_there(wheel, &[0x1c, 0, 0], now);
        assert_eq!(watch.current(0, now), Some(UNNAMED));
        // A name takes over as soon as there is one.
        watch.note(wheel, b"\x01CS", now);
        assert_eq!(watch.current(0, now), Some("CS"));

        // One named on an earlier run keeps that name.
        let mut watch = Watch {
            known: Some(("CS".into(), None)),
            ..Watch::default()
        };
        for _ in 0..UNNAMED_AFTER {
            watch.still_there(wheel, &[0x1c, 0, 0], now);
        }
        assert_eq!(watch.current(0, now), Some("CS"));
    }

    #[test]
    fn a_wheel_that_only_answers_for_its_settings_is_kept() {
        let mut watch = Watch::default();
        let now = Instant::now();
        let wheel = response_device(0x17);
        // One answer is not enough to count a wheel that has not said who it is.
        watch.still_there(wheel, &[0x1c, 0, 1], now);
        assert_eq!(watch.current(0, now), None);
        watch.note(wheel, b"\x01CS", now);
        let later = now + ASK_EVERY * 3;
        watch.still_there(wheel, &[0x1c, 0, 1], later);
        assert_eq!(watch.current(0, later + ASK_EVERY), Some("CS"));
    }

    #[test]
    fn reads_base_temperatures_and_ignores_nonsense() {
        let mut health = BaseHealth::default();
        let now = Instant::now();
        health.note(&[6, 0x0d, 0xac], now);
        health.note(&[4, 0, 0], now);
        health.note(&[5], now);
        assert_eq!(health.temperatures, [None, None, Some(35.0)]);
    }

    #[test]
    fn a_pause_in_listening_drops_nothing() {
        let mut watch = Watch::default();
        let now = Instant::now();
        watch.resume(now);
        watch.note(response_device(0x17), b"\x01TSW", now);
        let later = now + GONE_AFTER * 2;
        watch.resume(later);
        assert_eq!(watch.current(0, later), Some("TSW"));
    }

    #[test]
    fn follows_the_shifter_through_the_base_log() {
        let mut watch = Watch::default();
        let now = Instant::now();
        watch.note(response_device(0x1a), b"\x01H Shifter # S00", now);
        assert_eq!(
            watch.current(SHIFTER, now + GONE_AFTER * 10),
            Some("H Shifter")
        );
        watch.hear("daemon_uartdev.c:199 dev_id: 10  Disconnected", now);
        watch.hear("port[2] dev_id: 10 successful connec", now);
        assert!(watch.current(SHIFTER, now + UNPLUGGED_AFTER).is_some());
        watch.hear("daemon_uartdev.c:199 dev_id: 10  Disconnected", now);
        assert_eq!(watch.current(SHIFTER, now + UNPLUGGED_AFTER), None);
    }
}
