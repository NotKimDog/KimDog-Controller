use super::{
    key_state::{enqueue, Contact, Pulses},
    keycode, Binding, Settings,
};
use crate::state::AppState;
use evdev::{uinput::VirtualDevice, AttributeSet, InputEvent, KeyCode};
use parking_lot::Mutex;
use std::{
    collections::{BTreeSet, HashMap},
    io,
    sync::{atomic::Ordering, Arc, Weak},
    thread,
    time::{Duration, Instant},
};

const KEYBOARD_NAME: &str = "KimDog Virtual Keyboard";

fn linux_key(code: u16) -> Option<KeyCode> {
    let name = match code {
        0x30..=0x39 | 0x41..=0x5a => {
            return format!("KEY_{}", char::from_u32(code.into())?).parse().ok()
        }
        0x60..=0x69 => return format!("KEY_KP{}", code - 0x60).parse().ok(),
        0x70..=0x87 => return format!("KEY_F{}", code - 0x6f).parse().ok(),
        0x08 => "BACKSPACE",
        0x09 => "TAB",
        0x13 => "PAUSE",
        0x14 => "CAPSLOCK",
        0x0d => "ENTER",
        0x1b => "ESC",
        0x20 => "SPACE",
        0x21 => "PAGEUP",
        0x22 => "PAGEDOWN",
        0x23 => "END",
        0x24 => "HOME",
        0x25 => "LEFT",
        0x26 => "UP",
        0x27 => "RIGHT",
        0x28 => "DOWN",
        0x2d => "INSERT",
        0x2e => "DELETE",
        0x6a => "KPASTERISK",
        0x6b => "KPPLUS",
        0x6d => "KPMINUS",
        0x6e => "KPDOT",
        0x6f => "KPSLASH",
        0x90 => "NUMLOCK",
        0x91 => "SCROLLLOCK",
        0xa0 => "LEFTSHIFT",
        0xa1 => "RIGHTSHIFT",
        0xa2 => "LEFTCTRL",
        0xa3 => "RIGHTCTRL",
        0xa4 => "LEFTALT",
        0xa5 => "RIGHTALT",
        0xba => "SEMICOLON",
        0xbb => "EQUAL",
        0xbc => "COMMA",
        0xbd => "MINUS",
        0xbe => "DOT",
        0xbf => "SLASH",
        0xc0 => "GRAVE",
        0xdb => "LEFTBRACE",
        0xdc => "BACKSLASH",
        0xdd => "RIGHTBRACE",
        0xde => "APOSTROPHE",
        _ => return None,
    };
    format!("KEY_{name}").parse().ok()
}

fn modifier(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::KEY_LEFTSHIFT
            | KeyCode::KEY_RIGHTSHIFT
            | KeyCode::KEY_LEFTCTRL
            | KeyCode::KEY_RIGHTCTRL
            | KeyCode::KEY_LEFTALT
            | KeyCode::KEY_RIGHTALT
    )
}

fn create_keyboard() -> io::Result<VirtualDevice> {
    let mut keys = AttributeSet::new();
    for code in (0..=255).filter_map(linux_key) {
        keys.insert(code);
    }
    VirtualDevice::builder()?
        .name(KEYBOARD_NAME)
        .with_keys(&keys)?
        .build()
}

#[derive(Default)]
struct Focus {
    executable: Option<String>,
    sampled: Option<Instant>,
}

fn watch_focus(app: Weak<AppState>) -> Arc<Mutex<Focus>> {
    let focus = Arc::new(Mutex::new(Focus::default()));
    let output = focus.clone();
    thread::spawn(move || {
        while let Some(app) = app.upgrade() {
            if app.rgb_stop.load(Ordering::Acquire) {
                break;
            }
            let enabled = {
                let input = app.input.read();
                input.view.settings.enabled && input.view.settings.game_only
            };
            drop(app);
            if enabled {
                // x-win uses GNOME Shell for Wayland focus. Other compositors
                // cannot be treated as focused just because a game is running.
                let supported = std::env::var_os("WAYLAND_DISPLAY").is_none()
                    || std::env::var("XDG_CURRENT_DESKTOP")
                        .is_ok_and(|desktop| desktop.to_ascii_lowercase().contains("gnome"));
                let sampled = Instant::now();
                let executable = supported
                    .then(x_win::get_active_window)
                    .and_then(Result::ok)
                    .map(|window| window.info.exec_name)
                    .filter(|name| !name.is_empty());
                *output.lock() = Focus {
                    executable,
                    sampled: Some(sampled),
                };
            } else {
                *output.lock() = Focus::default();
            }
            thread::sleep(Duration::from_millis(125));
        }
    });
    focus
}

struct SwitchState {
    source: (String, usize, String, String),
    down: bool,
    toggled: bool,
    contact: Contact,
    last_press: Option<Instant>,
}

pub(super) struct Keyboard {
    device: Option<VirtualDevice>,
    held: BTreeSet<KeyCode>,
    switches: HashMap<String, SwitchState>,
    pulses: HashMap<u16, Pulses>,
    focus: Arc<Mutex<Focus>>,
    retry: Instant,
    error: Option<String>,
}

impl Keyboard {
    pub(super) fn new(app: Weak<AppState>) -> Self {
        Self {
            device: None,
            held: BTreeSet::new(),
            switches: HashMap::new(),
            pulses: HashMap::new(),
            focus: watch_focus(app),
            retry: Instant::now(),
            error: None,
        }
    }

    pub(super) fn update(
        &mut self,
        settings: &Settings,
        now: Instant,
        mut button: impl FnMut(&Binding) -> Option<bool>,
    ) -> String {
        let blocked = if !settings.enabled {
            Some("Keyboard output is off")
        } else if settings.game_only {
            let focus = self.focus.lock();
            let executable = focus
                .sampled
                .filter(|sample| {
                    now.saturating_duration_since(*sample) < Duration::from_millis(400)
                })
                .and(focus.executable.as_deref());
            match executable {
                Some(name) if settings.games.split([',', ';', '\n']).any(|game| {
                    game.trim().trim_end_matches(".exe").eq_ignore_ascii_case(name.trim_end_matches(".exe"))
                }) => None,
                Some(_) => Some("Waiting for a configured game in the foreground"),
                None => Some("Cannot confirm game focus on this desktop. Turn off foreground-only mode to allow keyboard output in any active app."),
            }
        } else {
            None
        };

        let mut wanted = BTreeSet::new();
        if let Some(message) = blocked {
            self.switches.clear();
            self.pulses.clear();
            self.write(&wanted, now, false);
            return message.into();
        }

        // Forget edges and queued pulses when a mapped device disconnects.
        let previous_count = self.switches.len();
        self.switches.retain(|id, _| {
            settings.bindings.iter().any(|binding| {
                &binding.id == id && !binding.key.is_empty() && button(binding).is_some()
            })
        });
        if self.switches.len() != previous_count {
            self.pulses.clear();
        }

        for binding in &settings.bindings {
            let keys: Vec<_> = binding
                .key
                .split('+')
                .filter_map(keycode)
                .filter_map(linux_key)
                .collect();
            if keys.is_empty() {
                continue;
            }
            let Some(down) = button(binding) else {
                continue;
            };
            let source = (&binding.device, binding.button, &binding.key, &binding.mode);
            let switch = self
                .switches
                .entry(binding.id.clone())
                .or_insert_with(|| Self::switch_state(binding, down, now));
            if (
                &switch.source.0,
                switch.source.1,
                &switch.source.2,
                &switch.source.3,
            ) != source
            {
                *switch = Self::switch_state(binding, down, now);
                self.pulses.clear();
            }
            let rose = down && !switch.down;
            let fell = !down && switch.down;
            switch.down = down;
            let length = Duration::from_millis(binding.milliseconds.clamp(25, 1000));
            let duration = match binding.mode.as_str() {
                "Hold" if down => {
                    wanted.extend(keys.iter().copied());
                    None
                }
                "Toggle" => {
                    switch.toggled ^= rose;
                    if switch.toggled {
                        wanted.extend(keys.iter().copied());
                    }
                    None
                }
                "Pulse" if rose => Some(length),
                "PulseBoth" if rose || fell => Some(length),
                "Switch" if switch.contact.settled_change(down, now) => {
                    Some(length.max(Duration::from_millis(150)))
                }
                "Press"
                    if rose
                        && switch.last_press.is_none_or(|last| {
                            now.duration_since(last) >= Duration::from_millis(60)
                        }) =>
                {
                    switch.last_press = Some(now);
                    Some(length.max(Duration::from_millis(150)))
                }
                _ => None,
            };
            if let Some(duration) = duration {
                enqueue(
                    &mut self.pulses,
                    keys.into_iter().map(|code| code.0),
                    duration,
                    1,
                );
            }
        }
        self.pulses.retain(|code, queue| {
            let active = queue.advance(now);
            if active {
                wanted.insert(KeyCode(*code));
            }
            active || !queue.pending.is_empty() || queue.after.is_some_and(|after| now < after)
        });
        self.write(&wanted, now, !self.switches.is_empty());

        if let Some(error) = &self.error {
            return error.clone();
        }
        if self.switches.is_empty() {
            return "Add a keyboard mapping for a connected controller".into();
        }
        if settings.game_only {
            "Keyboard output active for the foreground game".into()
        } else {
            "Keyboard output active in any focused app".into()
        }
    }

    fn switch_state(binding: &Binding, down: bool, now: Instant) -> SwitchState {
        SwitchState {
            source: (
                binding.device.clone(),
                binding.button,
                binding.key.clone(),
                binding.mode.clone(),
            ),
            down,
            toggled: false,
            contact: Contact {
                candidate: down,
                settled: down,
                changed: now,
            },
            last_press: None,
        }
    }

    fn write(&mut self, wanted: &BTreeSet<KeyCode>, now: Instant, prepare: bool) {
        let needs_device = prepare && self.device.is_none();
        if (!needs_device && self.held == *wanted) || now < self.retry {
            return;
        }
        let result = (|| {
            if self.device.is_none() {
                self.device = Some(create_keyboard()?);
            }
            let mut releases: Vec<_> = self.held.difference(wanted).copied().collect();
            let mut presses: Vec<_> = wanted.difference(&self.held).copied().collect();
            releases.sort_by_key(|key| (modifier(*key), *key));
            presses.sort_by_key(|key| (!modifier(*key), *key));
            let events: Vec<_> = releases
                .into_iter()
                .map(|key| InputEvent::new(1, key.0, 0))
                .chain(presses.into_iter().map(|key| InputEvent::new(1, key.0, 1)))
                .collect();
            self.device.as_mut().unwrap().emit(&events)
        })();
        match result {
            Ok(()) => {
                self.held.clone_from(wanted);
                self.error = None;
            }
            Err(error) => {
                self.device = None;
                self.held.clear();
                self.retry = now + Duration::from_secs(1);
                self.error = Some(format!(
                    "Virtual keyboard unavailable via /dev/uinput: {error}"
                ));
            }
        }
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        self.retry = Instant::now();
        self.write(&BTreeSet::new(), Instant::now(), false);
    }
}
