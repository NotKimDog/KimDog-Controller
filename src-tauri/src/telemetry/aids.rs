//! The flag being shown, the forces on the car and what a lap costs in fuel. Worked out here
//! so a phone or tablet only has to draw them. Only what a game really sends is used.

use super::NativeChannel;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const GRAVITY: f32 = 9.80665;
/// Laps averaged for fuel use.
const LAPS_KEPT: usize = 3;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DriveAids {
    /// "Yellow", "Blue" and so on, when one is out.
    pub flag: Option<String>,
    /// Sideways and forwards, in g.
    pub g_force: Option<[f32; 2]>,
    pub fuel: Option<FuelUse>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuelUse {
    pub per_lap: f32,
    /// "L", "kg" or "%" of a tank.
    pub unit: String,
    pub laps_left: f32,
}

/// Fuel at the start of this lap and what the last few cost.
#[derive(Default)]
struct Tracker {
    game: String,
    lap: Option<i64>,
    at_line: Option<f32>,
    last: f32,
    used: Vec<f32>,
}

static TRACKER: Mutex<Option<Tracker>> = parking_lot::const_mutex(None);

/// A value by its name without the unit, with the unit beside it.
type Values = BTreeMap<String, (f32, String)>;

pub(super) fn check(
    game: &str,
    extra: &BTreeMap<String, f32>,
    native: &[NativeChannel],
    metadata: &BTreeMap<String, String>,
) -> DriveAids {
    let values = values(extra, native);
    DriveAids {
        flag: flag(game, &values, metadata),
        g_force: g_force(game, &values),
        fuel: TRACKER
            .lock()
            .get_or_insert_with(Tracker::default)
            .fuel(game, &values),
    }
}

fn values(extra: &BTreeMap<String, f32>, native: &[NativeChannel]) -> Values {
    let split = |name: &str| {
        let name = name.to_lowercase();
        match name.rsplit_once(" (") {
            Some((plain, unit)) if unit.ends_with(')') => {
                (plain.to_string(), unit.trim_end_matches(')').to_string())
            }
            _ => (name, String::new()),
        }
    };
    let mut values = Values::new();
    for (name, value) in extra {
        let (plain, unit) = split(name);
        // Raw copies of a reading are in no known unit.
        if unit != "raw" && unit != "graphics" {
            values.insert(plain, (*value, unit));
        }
    }
    for channel in native {
        let (plain, unit) = split(&channel.label);
        let unit = if channel.unit.is_empty() {
            unit
        } else {
            channel.unit.to_lowercase()
        };
        if unit != "raw" && unit != "graphics" {
            values.insert(plain, (channel.value as f32, unit));
        }
    }
    values
}

fn number(values: &Values, name: &str) -> Option<f32> {
    values
        .get(name)
        .map(|(value, _)| *value)
        .filter(|value| value.is_finite())
}

/// Each game numbers its flags its own way, so only the ones whose meaning is known are read.
fn flag(game: &str, values: &Values, metadata: &BTreeMap<String, String>) -> Option<String> {
    let named = metadata.get("Flag name").map(String::as_str);
    let shown = if let Some(name) = named {
        [
            "Yellow",
            "Blue",
            "Black",
            "White",
            "Chequered",
            "Red",
            "Penalty",
        ]
        .into_iter()
        .find(|known| *known == name)
    } else if game == "Assetto Corsa" {
        match number(values, "flag")? as i32 {
            1 => Some("Blue"),
            2 => Some("Yellow"),
            3 => Some("Black"),
            4 => Some("White"),
            5 => Some("Chequered"),
            6 => Some("Penalty"),
            _ => None,
        }
    } else if let Some(fia) = number(values, "fia flag") {
        match fia as i32 {
            2 => Some("Blue"),
            3 => Some("Yellow"),
            _ => None,
        }
    } else {
        [
            ("black flag", "Black"),
            ("yellow flag", "Yellow"),
            ("blue flag", "Blue"),
            ("white flag", "White"),
        ]
        .into_iter()
        .find(|(name, _)| number(values, name) == Some(1.0))
        .map(|(_, shown)| shown)
    };
    shown.map(String::from)
}

fn g_force(game: &str, values: &Values) -> Option<[f32; 2]> {
    // BeamNG has up as its third axis; the others have it as their second.
    let ahead = if game.contains("BeamNG") { "y" } else { "z" };
    let pairs = [
        ("lateral g".to_string(), "longitudinal g".to_string()),
        (
            "lateral acceleration".into(),
            "longitudinal acceleration".into(),
        ),
        ("g-force x".into(), "g-force z".into()),
        ("local g-force x".into(), "local g-force z".into()),
        (
            "local acceleration x".into(),
            format!("local acceleration {ahead}"),
        ),
        ("acceleration x".into(), format!("acceleration {ahead}")),
    ];
    pairs.iter().find_map(|(side, forward)| {
        let read = |name: &str| {
            let (value, unit) = values.get(name)?;
            let value = if unit == "m/s²" {
                value / GRAVITY
            } else {
                *value
            };
            value.is_finite().then_some(value)
        };
        Some([read(side)?, read(forward)?])
    })
}

impl Tracker {
    fn fuel(&mut self, game: &str, values: &Values) -> Option<FuelUse> {
        if self.game != game {
            *self = Self {
                game: game.into(),
                ..Self::default()
            };
        }
        let (fuel, unit) = fuel_left(values)?;
        let lap = ["laps completed", "lap number", "current lap"]
            .iter()
            .find_map(|name| number(values, name))
            .map(|lap| lap as i64);
        // Filling up part-way round leaves nothing to measure until the next time past the line.
        if fuel > self.last + 0.5 {
            self.at_line = None;
        }
        self.last = fuel;
        if let Some(lap) = lap {
            match self.lap {
                Some(before) if lap == before + 1 => {
                    if let Some(used) = self.at_line.map(|start| start - fuel) {
                        if used > 0.01 {
                            self.used.push(used);
                            if self.used.len() > LAPS_KEPT {
                                self.used.remove(0);
                            }
                        }
                    }
                    self.at_line = Some(fuel);
                }
                Some(before) if lap == before => {}
                // A restart, a new session or joining part-way through a lap.
                Some(before) => {
                    if lap < before {
                        self.used.clear();
                    }
                    self.at_line = None;
                }
                None => {}
            }
            self.lap = Some(lap);
        }
        // The game's own figure is better than ours where it has one.
        let own = ["fuel per lap", "fuel use per lap"]
            .iter()
            .find_map(|name| {
                let (value, unit) = values.get(*name)?;
                (unit == "l" && *value > 0.0).then_some(*value)
            });
        let per_lap = match own {
            Some(own) if unit == "L" => own,
            _ if self.used.is_empty() => return None,
            _ => self.used.iter().sum::<f32>() / self.used.len() as f32,
        };
        Some(FuelUse {
            per_lap,
            unit: unit.into(),
            laps_left: fuel / per_lap,
        })
    }
}

fn fuel_left(values: &Values) -> Option<(f32, &'static str)> {
    let found = ["fuel", "fuel level", "fuel in tank"]
        .iter()
        .find_map(|name| values.get(*name))?;
    let (value, unit) = (found.0, found.1.as_str());
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    Some(match unit {
        "0–1" => match number(values, "fuel capacity") {
            Some(capacity) if capacity > 0.0 => (value * capacity, "L"),
            _ => (value * 100.0, "%"),
        },
        "kg" => (value, "kg"),
        _ => (value, "L"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extra(all: &[(&str, f32)]) -> Values {
        let all = all
            .iter()
            .map(|(name, value)| ((*name).into(), *value))
            .collect();
        values(&all, &[])
    }

    #[test]
    fn flags_are_read_only_where_their_meaning_is_known() {
        let none = BTreeMap::new();
        let ac = extra(&[("Flag", 2.0)]);
        assert_eq!(flag("Assetto Corsa", &ac, &none).as_deref(), Some("Yellow"));
        assert_eq!(flag("Assetto Corsa Evo", &ac, &none), None);
        let f1 = extra(&[("FIA flag", 2.0)]);
        assert_eq!(flag("F1 24", &f1, &none).as_deref(), Some("Blue"));
        let named = BTreeMap::from([("Flag name".to_string(), "Green".to_string())]);
        assert_eq!(flag("any", &extra(&[]), &named), None);
    }

    #[test]
    fn forces_come_out_in_g() {
        let forza = extra(&[
            ("Acceleration X (m/s²)", GRAVITY),
            ("Acceleration Z (m/s²)", -GRAVITY * 2.0),
        ]);
        assert_eq!(g_force("Forza Horizon 4", &forza), Some([1.0, -2.0]));
        assert_eq!(g_force("game", &extra(&[])), None);
    }

    #[test]
    fn fuel_per_lap_comes_from_whole_laps() {
        let mut tracker = Tracker::default();
        let mut at = |lap: f32, fuel: f32| {
            tracker.fuel(
                "game",
                &extra(&[("Laps completed", lap), ("Fuel (L)", fuel)]),
            )
        };
        assert!(at(0.0, 40.0).is_none());
        // The first time past the line only starts the measuring.
        assert!(at(1.0, 38.0).is_none());
        let used = at(2.0, 35.5).expect("one whole lap");
        assert_eq!((used.per_lap, used.laps_left), (2.5, 35.5 / 2.5));
        // Filled up in the pits: the average stays, that lap is not counted.
        assert_eq!(at(2.0, 50.0).unwrap().per_lap, 2.5);
        assert_eq!(at(3.0, 49.0).unwrap().per_lap, 2.5);
    }
}
