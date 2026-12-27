//! What a driver should be told at once: little fuel, an engine running hot, a truck's own
//! warning lamps and new damage. Worked out here so a phone or tablet only has to show it.

use super::NativeChannel;
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const DAMAGE_SHOWN_FOR: Duration = Duration::from_secs(5);
/// Water and oil hotter than this, in °C, are too hot.
const WATER_HOT: f64 = 115.0;
const OIL_HOT: f64 = 140.0;

/// Damage already seen, so that only new damage is called out.
#[derive(Default)]
struct Tracker {
    game: String,
    damage: BTreeMap<String, f64>,
    until: Option<Instant>,
}

static TRACKER: Mutex<Option<Tracker>> = parking_lot::const_mutex(None);

pub(super) fn check(
    game: &str,
    extra: &BTreeMap<String, f32>,
    native: &[NativeChannel],
) -> Vec<String> {
    TRACKER
        .lock()
        .get_or_insert_with(Tracker::default)
        .check(game, extra, native, Instant::now())
}

impl Tracker {
    fn check(
        &mut self,
        game: &str,
        extra: &BTreeMap<String, f32>,
        native: &[NativeChannel],
        now: Instant,
    ) -> Vec<String> {
        if self.game != game {
            *self = Self {
                game: game.into(),
                ..Self::default()
            };
        }
        let values: BTreeMap<String, f64> = extra
            .iter()
            .map(|(name, value)| (name.as_str(), f64::from(*value)))
            .chain(
                native
                    .iter()
                    .map(|channel| (channel.label.as_str(), channel.value)),
            )
            .filter_map(|(name, value)| Some((plain(name)?, value)))
            .collect();
        let find = |names: &[&str]| names.iter().find_map(|name| values.get(*name).copied());
        let lit = |name: &str| find(&[name]).is_some_and(|value| value > 0.5);

        let mut alerts = Vec::new();
        let share = find(&["fuel (0–1)"]).or_else(|| {
            let capacity = find(&["fuel capacity"]).filter(|capacity| *capacity > 0.0)?;
            Some(find(&["fuel"])? / capacity)
        });
        // Nothing at all is a car without a fuel tank, or one not yet loaded.
        if lit("low fuel") || share.is_some_and(|share| share > 0.0 && share < 0.1) {
            alerts.push("Low Fuel");
        }
        let water = find(&[
            "water temperature",
            "coolant temperature",
            "engine water temperature",
        ]);
        if lit("coolant temperature warning") || water.is_some_and(|value| value >= WATER_HOT) {
            alerts.push("Engine Hot");
        }
        if find(&["oil temperature", "engine oil temperature"])
            .is_some_and(|value| value >= OIL_HOT)
        {
            alerts.push("Oil Hot");
        }
        for (name, alert) in [
            ("low air pressure", "Low Air Pressure"),
            ("low oil pressure", "Low Oil Pressure"),
            ("battery voltage warning", "Battery"),
            ("low adblue", "Low AdBlue"),
        ] {
            if lit(name) {
                alerts.push(alert);
            }
        }

        for (name, value) in values.iter().filter(|(name, _)| name.contains("damage")) {
            let before = self.damage.insert(name.clone(), *value);
            if before.is_some_and(|before| *value > before + 0.02) {
                self.until = Some(now + DAMAGE_SHOWN_FOR);
            }
        }
        if self.until.is_some_and(|until| now < until) {
            alerts.push("Damage");
        }
        alerts.into_iter().map(String::from).collect()
    }
}

/// A value's name in lower case without its unit, except where the unit says what it is.
/// Raw copies of a reading are in no known unit, so they are left alone.
fn plain(name: &str) -> Option<String> {
    let name = name.to_lowercase();
    if name.ends_with("(raw)") || name.ends_with("(k)") {
        return None;
    }
    if name.ends_with("(0–1)") {
        return Some(name);
    }
    Some(match name.rsplit_once(" (") {
        Some((plain, unit)) if unit.ends_with(')') => plain.into(),
        _ => name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(all: &[(&str, f32)]) -> BTreeMap<String, f32> {
        all.iter()
            .map(|(name, value)| ((*name).into(), *value))
            .collect()
    }

    #[test]
    fn warns_of_fuel_heat_lamps_and_new_damage() {
        let mut tracker = Tracker::default();
        let now = Instant::now();
        let fine = values(&[
            ("Fuel (L)", 30.0),
            ("Fuel capacity (L)", 51.0),
            ("Water temperature (°C)", 80.0),
            ("Front damage", 0.2),
        ]);
        assert!(tracker.check("game", &fine, &[], now).is_empty());

        let bad = values(&[
            ("Fuel (L)", 4.0),
            ("Fuel capacity (L)", 51.0),
            ("Water temperature (°C)", 120.0),
            ("Low air pressure", 1.0),
            ("Front damage", 0.5),
        ]);
        assert_eq!(
            tracker.check("game", &bad, &[], now),
            ["Low Fuel", "Engine Hot", "Low Air Pressure", "Damage"]
        );
        let later = now + DAMAGE_SHOWN_FOR;
        assert!(!tracker
            .check("game", &bad, &[], later)
            .contains(&"Damage".to_string()));
        // An empty reading is not a warning, and another game starts afresh.
        let empty = values(&[("Fuel (0–1)", 0.0), ("Front damage", 0.9)]);
        assert!(tracker.check("other", &empty, &[], later).is_empty());
    }
}
