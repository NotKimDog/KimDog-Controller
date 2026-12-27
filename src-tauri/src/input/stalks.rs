use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Serialize)]
pub struct Action {
    pub id: &'static str,
    pub label: &'static str,
    pub buttons: &'static str,
    pub default_key: &'static str,
}

pub const ACTIONS: &[Action] = &[
    Action {
        id: "left",
        label: "Left indicator",
        buttons: "10",
        default_key: "[",
    },
    Action {
        id: "right",
        label: "Right indicator",
        buttons: "8",
        default_key: "]",
    },
    Action {
        id: "lights",
        label: "Light selector",
        buttons: "1–3",
        default_key: "L",
    },
    Action {
        id: "highBeam",
        label: "High beam",
        buttons: "4",
        default_key: "K",
    },
    Action {
        id: "flash",
        label: "Flash headlights",
        buttons: "5–6",
        default_key: "J",
    },
    Action {
        id: "display",
        label: "Dashboard display",
        buttons: "7",
        default_key: "I",
    },
    Action {
        id: "airHorn",
        label: "Air horn",
        buttons: "13",
        default_key: "B",
    },
    Action {
        id: "horn",
        label: "Horn",
        buttons: "19",
        default_key: "N",
    },
    Action {
        id: "wiperUp",
        label: "Wipers up / single wipe",
        buttons: "20–24",
        default_key: "P",
    },
    Action {
        id: "wiperDown",
        label: "Wipers down",
        buttons: "21–24",
        default_key: "-",
    },
    Action {
        id: "cruise",
        label: "Cruise control",
        buttons: "25",
        default_key: "C",
    },
    Action {
        id: "cruiseUp",
        label: "Cruise increase",
        buttons: "26",
        default_key: ".",
    },
    Action {
        id: "cruiseDown",
        label: "Cruise decrease",
        buttons: "27",
        default_key: ",",
    },
    Action {
        id: "cruiseResume",
        label: "Cruise resume",
        buttons: "28",
        default_key: "/",
    },
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub lane_change: bool,
    pub lane_change_seconds: f64,
    pub quick_return_seconds: f64,
    pub device: Option<String>,
    pub keys: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            lane_change: true,
            lane_change_seconds: 3.0,
            quick_return_seconds: 0.75,
            device: None,
            keys: ACTIONS
                .iter()
                .map(|a| (a.id.into(), a.default_key.into()))
                .collect(),
        }
    }
}

pub struct Store {
    path: PathBuf,
    pub settings: Settings,
    pub status: String,
    pub device_name: Option<String>,
    load_error: Option<String>,
}

impl Store {
    pub fn open(path: PathBuf, legacy: Option<&Path>) -> Self {
        let mut store = Self {
            path,
            settings: Settings::default(),
            status: "Waiting for a MOZA indicator stalk".into(),
            device_name: None,
            load_error: None,
        };
        match crate::app::migration::load_ini(&store.path, "Stalks") {
            Ok(Some(saved)) => store.settings = saved,
            Ok(None) => {
                if let Some(raw) =
                    legacy.and_then(|source| crate::app::migration::read_json(source).ok())
                {
                    let old = &raw["Stalk"];
                    if !old.is_object() {
                        return store;
                    }
                    store.settings.enabled = old["Enabled"].as_bool().unwrap_or(true);
                    store.settings.lane_change = old["LaneChange"].as_bool().unwrap_or(true);
                    store.settings.lane_change_seconds = old["LaneChangeSeconds"]
                        .as_f64()
                        .unwrap_or(3.)
                        .clamp(1., 10.);
                    store.settings.quick_return_seconds = old["QuickReturnSeconds"]
                        .as_f64()
                        .unwrap_or(0.75)
                        .clamp(0.1, 2.);
                    for action in ACTIONS {
                        if let Some(key) = old["Keys"][action.id]
                            .as_str()
                            .filter(|key| crate::input::keycode(key).is_some())
                        {
                            store.settings.keys.insert(action.id.into(), key.into());
                        }
                    }
                    if let Err(error) = crate::app::migration::save_ini(
                        &store.path,
                        "Stalks",
                        &store.settings,
                        Some(old),
                    ) {
                        store.load_error = Some(error);
                    }
                }
            }
            Err(error) => store.load_error = Some(error),
        }
        store
    }

    pub fn save(&mut self, mut settings: Settings) -> Result<(), String> {
        if let Some(error) = &self.load_error {
            return Err(error.clone());
        }
        if !(1.0..=10.0).contains(&settings.lane_change_seconds)
            || !(0.1..=2.0).contains(&settings.quick_return_seconds)
        {
            return Err(
                "Lane-change duration must be 1–10 seconds and quick return 0.1–2 seconds.".into(),
            );
        }
        settings
            .keys
            .retain(|id, _| ACTIONS.iter().any(|action| action.id == id));
        for action in ACTIONS {
            let key = settings
                .keys
                .entry(action.id.into())
                .or_insert_with(|| action.default_key.into());
            if crate::input::keycode(key).is_none() {
                return Err(format!(
                    "Choose one supported keyboard key for {}.",
                    action.label
                ));
            }
        }
        if crate::input::keycode(&settings.keys["wiperUp"])
            == crate::input::keycode(&settings.keys["wiperDown"])
        {
            return Err("Wipers up and down need different keys.".into());
        }
        crate::app::migration::save_ini(&self.path, "Stalks", &settings, None)?;
        self.settings = settings;
        Ok(())
    }
}

#[derive(Default)]
pub struct PulseLane {
    queue: VecDeque<&'static str>,
    active: Option<(&'static str, u64)>,
    next: u64,
}
impl PulseLane {
    fn push(&mut self, action: &'static str) {
        if self.queue.len() < 12 {
            self.queue.push_back(action);
        }
    }
    fn advance(&mut self, now: u64) -> Option<&'static str> {
        if self.active.is_some_and(|(_, end)| now >= end) {
            self.active = None;
            self.next = now + 35;
        }
        if self.active.is_none() && now >= self.next {
            if let Some(action) = self.queue.pop_front() {
                self.active = Some((action, now + 70));
            }
        }
        self.active.map(|(action, _)| action)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Direction {
    Left,
    Right,
}
impl Direction {
    fn key(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

#[derive(Default)]
pub struct Runtime {
    indicator: Option<Direction>,
    turned_at: u64,
    cancel_at: Option<u64>,
    baseline: bool,
    lights: Option<u8>,
    wipers: Option<u8>,
    wipers_need_home: bool,
    wipe_at: Option<u64>,
    flash: bool,
    general: PulseLane,
    light_lane: PulseLane,
    wiper_lane: PulseLane,
}

impl Runtime {
    fn turn(&mut self, target: Option<Direction>, now: u64) {
        if self.indicator == target {
            return;
        }
        if let Some(old) = self.indicator {
            self.general.push(old.key());
        }
        if let Some(side) = target {
            self.general.push(side.key());
        }
        self.indicator = target;
        self.turned_at = now;
        self.cancel_at = None;
    }

    pub fn tick(
        &mut self,
        settings: &Settings,
        now: u64,
        pressed: impl Fn(usize) -> bool,
        rising: impl Fn(usize) -> bool,
        overridden: impl Fn(usize) -> bool,
        telemetry: &crate::telemetry::TelemetryStatus,
    ) -> Vec<&'static str> {
        let actual = telemetry
            .turns
            .and_then(|(left, right)| match (left, right) {
                (true, false) => Some(Direction::Left),
                (false, true) => Some(Direction::Right),
                _ => None,
            });
        if !self.baseline {
            self.indicator = actual;
            self.turned_at = now.saturating_sub(3000);
            self.lights = telemetry.truck_lights;
            self.wipers = telemetry.truck_wipers.map(|_| 0);
            self.wipers_need_home = telemetry.truck_wipers.unwrap_or(false);
            self.baseline = true;
        }
        if self.lights.is_none() {
            self.lights = telemetry.truck_lights;
        }
        if self.wipers.is_none() {
            self.wipers = telemetry.truck_wipers.map(|_| 0);
            self.wipers_need_home = telemetry.truck_wipers.unwrap_or(false);
        }
        let edge = |button| rising(button) && !overridden(button);
        if self.cancel_at.is_some_and(|deadline| now >= deadline) {
            if telemetry.turns.is_some() {
                self.indicator = actual;
            }
            self.cancel_at = None;
            self.turn(None, now);
        }
        if edge(8) || edge(10) || edge(9) {
            // Trust truck readback when beginning a new move. Keep the timer's
            // direction during a quick return so delayed readback cannot eat the tap.
            if telemetry.turns.is_some() && now.saturating_sub(self.turned_at) > 250 {
                self.indicator = actual;
            }
            if edge(8) {
                self.turn(Some(Direction::Right), now);
            }
            if edge(10) {
                self.turn(Some(Direction::Left), now);
            }
            if edge(9) && self.indicator.is_some() {
                let age = now.saturating_sub(self.turned_at);
                if settings.lane_change && age <= (settings.quick_return_seconds * 1000.) as u64 {
                    self.cancel_at =
                        Some(self.turned_at + (settings.lane_change_seconds * 1000.) as u64);
                } else {
                    self.turn(None, now);
                }
            }
        }
        for (button, action) in [
            (4, "highBeam"),
            (7, "display"),
            (13, "airHorn"),
            (25, "cruise"),
            (26, "cruiseUp"),
            (27, "cruiseDown"),
            (28, "cruiseResume"),
        ] {
            if edge(button) {
                self.general.push(action);
            }
        }
        if edge(6) {
            self.flash = true;
        }
        if rising(5) {
            self.flash = false;
        }
        if let Some(position) = (1..=3)
            .find(|button| edge(*button))
            .map(|button| button as u8 - 1)
        {
            if let Some(previous) = self.lights {
                for _ in 0..(position + 3 - previous) % 3 {
                    self.light_lane.push("lights");
                }
                self.lights = Some(position);
            }
        }
        if let Some(position) = (21..=24)
            .find(|button| edge(*button))
            .map(|button| button as u8 - 21)
        {
            if let Some(mut previous) = self.wipers {
                if self.wipers_need_home {
                    for _ in 0..3 {
                        self.wiper_lane.push("wiperDown");
                    }
                    previous = 0;
                    self.wipers_need_home = false;
                }
                if self.wipe_at.take().is_some() {
                    previous = 1;
                }
                for _ in 0..position.abs_diff(previous) {
                    self.wiper_lane.push(if position > previous {
                        "wiperUp"
                    } else {
                        "wiperDown"
                    });
                }
                self.wipers = Some(position);
            }
        }
        if self.wipe_at.is_some_and(|deadline| now >= deadline) {
            self.wiper_lane.push("wiperDown");
            self.wipe_at = None;
        }
        if edge(20) && self.wipers == Some(0) && !self.wipers_need_home && self.wipe_at.is_none() {
            self.wiper_lane.push("wiperUp");
            self.wipe_at = Some(now + 1000);
        }

        let mut wanted: Vec<_> = [
            self.general.advance(now),
            self.light_lane.advance(now),
            self.wiper_lane.advance(now),
        ]
        .into_iter()
        .flatten()
        .collect();
        if self.flash && !overridden(6) {
            wanted.push("flash");
        }
        if pressed(19) && !overridden(19) {
            wanted.push("horn");
        }
        wanted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quick_return_uses_configured_duration_but_normal_return_cancels() {
        let settings = Settings::default();
        let mut state = Runtime::default();
        let sample = crate::telemetry::TelemetryStatus::default_status();
        let mut tick = |now, button| {
            state.tick(
                &settings,
                now,
                |_| false,
                |number| number == button,
                |_| false,
                &sample,
            )
        };
        assert_eq!(tick(3000, 10), vec!["left"]);
        assert!(tick(3400, 9).is_empty());
        assert!(tick(5999, 0).is_empty());
        assert_eq!(tick(6000, 0), vec!["left"]);
        tick(6100, 0);
        assert_eq!(tick(7000, 8), vec!["right"]);
        tick(7100, 0);
        assert_eq!(tick(8000, 9), vec!["right"]);
    }
}
