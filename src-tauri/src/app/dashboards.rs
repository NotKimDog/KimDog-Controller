//! Tablet dashboards drawn on the PC. Each is a set of tiles on a grid of 12 by 8, kept here
//! so a paired phone or tablet shows them beside its own layouts.

use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

const FILE: &str = "tablet-dashboards.json";
pub const COLUMNS: u8 = 12;
pub const ROWS: u8 = 8;
const MOST_DASHBOARDS: usize = 6;
const MOST_TILES: usize = 32;
/// Layouts the tablet already has, whose names a new one cannot take.
const TAKEN: &[&str] = &[
    "race", "tyres", "timing", "engine", "map", "strategy", "truck", "custom", "buttons",
];
/// What a tile can show. The tablet draws each of these.
const KINDS: &[&str] = &[
    "speed",
    "gear",
    "rpm",
    "revs",
    "pedals",
    "gforce",
    "flag",
    "fuel",
    "fuel_per_lap",
    "laps_left",
    "current_lap",
    "last_lap",
    "best_lap",
    "delta",
    "position",
    "lap",
    "water",
    "oil",
    "boost",
    "tyre_fl",
    "tyre_fr",
    "tyre_rl",
    "tyre_rr",
    "map",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tile {
    pub kind: String,
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dashboard {
    pub name: String,
    pub tiles: Vec<Tile>,
}

fn check(all: &[Dashboard]) -> Result<(), String> {
    if all.len() > MOST_DASHBOARDS {
        return Err(format!("You can keep up to {MOST_DASHBOARDS} dashboards."));
    }
    let mut names = Vec::new();
    for dashboard in all {
        let name = dashboard.name.trim().to_lowercase();
        if name.is_empty() || name.chars().count() > 20 {
            return Err("Give each dashboard a name of up to 20 letters.".into());
        }
        if TAKEN.contains(&name.as_str()) || names.contains(&name) {
            return Err(format!(
                "The name \"{}\" is already used.",
                dashboard.name.trim()
            ));
        }
        names.push(name);
        if dashboard.tiles.len() > MOST_TILES {
            return Err(format!("A dashboard holds up to {MOST_TILES} tiles."));
        }
        let fits = |tile: &Tile| {
            KINDS.contains(&tile.kind.as_str())
                && tile.w > 0
                && tile.h > 0
                && tile.x.checked_add(tile.w).is_some_and(|end| end <= COLUMNS)
                && tile.y.checked_add(tile.h).is_some_and(|end| end <= ROWS)
        };
        if !dashboard.tiles.iter().all(fits) {
            return Err("That dashboard has a tile this version cannot show.".into());
        }
    }
    Ok(())
}

pub fn read(root: &Path) -> Vec<Dashboard> {
    fs::read(root.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<Dashboard>>(&bytes).ok())
        .filter(|all| check(all).is_ok())
        .unwrap_or_default()
}

pub fn save(root: &Path, all: &[Dashboard]) -> Result<(), String> {
    check(all)?;
    fs::create_dir_all(root).map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec_pretty(all).map_err(|error| error.to_string())?;
    fs::write(root.join(FILE), bytes).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_dashboards_that_fit_and_refuses_the_rest() {
        let root = std::env::temp_dir().join(format!("kimdog-boards-{}", std::process::id()));
        let tile = |kind: &str, x, w| Tile {
            kind: kind.into(),
            x,
            y: 0,
            w,
            h: 2,
        };
        let board = |name: &str, tile| Dashboard {
            name: name.into(),
            tiles: vec![tile],
        };
        let good = vec![board("Rally", tile("speed", 8, 4))];
        save(&root, &good).unwrap();
        assert!(save(&root, &[board("Race", tile("speed", 0, 4))]).is_err());
        assert!(save(&root, &[board("Off", tile("speed", 10, 4))]).is_err());
        assert!(save(&root, &[board("New", tile("toaster", 0, 4))]).is_err());
        assert_eq!(read(&root), good);
        fs::remove_dir_all(root).unwrap();
    }
}
