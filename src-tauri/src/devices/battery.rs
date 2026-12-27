//! How long a keyboard or mouse battery has left: from how fast it has actually
//! gone down once that has been seen, and from the maker's rating until then.

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

const DAY: u64 = 86_400;

#[derive(Default, Deserialize, Serialize)]
pub struct Record {
    /// When each level was first seen since the battery was last filled.
    levels: Vec<(u64, u8)>,
    /// Seconds one percent lasted, last time it could be told.
    pace: Option<u64>,
}

pub type History = BTreeMap<String, Record>;

/// What a maker says a full battery lasts.
enum Rating {
    /// Sitting on a desk, for cells that last months.
    Days(u64),
    /// Of actual use.
    Hours(u64),
}

/// Matched against the name a device gives itself.
const RATINGS: &[(&str, Rating)] = &[
    ("K400", Rating::Days(548)),
    ("K270", Rating::Days(730)),
    ("M185", Rating::Days(365)),
    ("MX Master 3", Rating::Days(70)),
    ("PRO X 2", Rating::Hours(95)),
    ("G305", Rating::Hours(250)),
];

#[derive(Debug, PartialEq)]
pub enum Left {
    /// From how fast this one has been going down.
    Measured {
        days: u32,
    },
    RatedDays(u32),
    RatedHours(u32),
}

pub fn load(file: &Path) -> History {
    std::fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save(file: &Path, history: &History) {
    if let Ok(bytes) = serde_json::to_vec(history) {
        if let Err(error) = crate::presets::atomic_save(file, &bytes) {
            tracing::debug!("Could not save the battery history: {error}");
        }
    }
}

/// Adds a reading; true when it was news.
pub fn note(history: &mut History, device: &str, level: u8, now: u64) -> bool {
    let record = history.entry(device.to_string()).or_default();
    match record.levels.last() {
        Some(&(_, last)) if level == last => return false,
        // Readings wobble by a point or two; a real rise is a charge or new cells.
        Some(&(_, last)) if level > last && level - last < 5 => return false,
        Some(&(_, last)) if level > last => record.levels.clear(),
        _ => {}
    }
    record.levels.push((now, level));
    // The first level was met part way through, so timing starts at the first
    // drop from it.
    if let [_, (from_time, from), .., (to_time, to)] = *record.levels {
        let seconds = to_time.saturating_sub(from_time);
        let used = u64::from(from.saturating_sub(to));
        if seconds >= DAY && used >= 5 {
            record.pace = Some(seconds / used);
        }
    }
    true
}

pub fn left(history: &History, device: &str, name: &str, level: u8, now: u64) -> Option<Left> {
    let record = history.get(device);
    if let Some((record, pace)) = record.and_then(|record| Some((record, record.pace?))) {
        let since = record
            .levels
            .last()
            .map_or(0, |&(at, _)| now.saturating_sub(at));
        let days = (u64::from(level) * pace).saturating_sub(since) / DAY;
        return Some(Left::Measured {
            days: days.max(1) as u32,
        });
    }
    let (_, rating) = RATINGS.iter().find(|(model, _)| name.contains(model))?;
    let share = |full: u64| (full * u64::from(level) / 100) as u32;
    Some(match *rating {
        Rating::Days(full) => Left::RatedDays(share(full)),
        Rating::Hours(full) => Left::RatedHours(share(full)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rating_gives_way_to_real_use() {
        let mut history = History::new();
        note(&mut history, "k", 90, 0);
        assert_eq!(
            left(&history, "k", "K400 Plus", 90, 0),
            Some(Left::RatedDays(493))
        );
        assert_eq!(
            left(&history, "k", "PRO X 2", 48, 0),
            Some(Left::RatedHours(45))
        );
        assert_eq!(left(&history, "k", "Something Else", 90, 0), None);
        note(&mut history, "k", 50, 100 * DAY);
        note(&mut history, "k", 20, 160 * DAY);
        // 30 points in 60 days, so 20 points last 40 more.
        assert_eq!(
            left(&history, "k", "K400 Plus", 20, 170 * DAY),
            Some(Left::Measured { days: 30 })
        );
    }

    #[test]
    fn the_pace_is_kept_after_a_charge() {
        let mut history = History::new();
        note(&mut history, "m", 80, 0);
        note(&mut history, "m", 70, DAY);
        note(&mut history, "m", 50, 3 * DAY);
        note(&mut history, "m", 100, 4 * DAY);
        // 20 points took 2 days.
        assert_eq!(
            left(&history, "m", "PRO X 2", 100, 4 * DAY),
            Some(Left::Measured { days: 10 })
        );
    }

    #[test]
    fn new_batteries_start_again_but_a_wobble_does_not() {
        let mut history = History::new();
        note(&mut history, "k", 50, 0);
        assert!(!note(&mut history, "k", 52, DAY));
        assert!(note(&mut history, "k", 100, DAY));
        assert_eq!(history["k"].levels, [(DAY, 100)]);
    }
}
