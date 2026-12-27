//! The units readings are shown in, kept on this PC so a paired phone or tablet shows the same.
//! Everything is recorded and sent in metric; these only change what is on screen.

use std::{collections::BTreeMap, fs, path::Path};

pub type Units = BTreeMap<String, String>;

const FILE: &str = "units.json";

const CHOICES: &[(&str, &[&str])] = &[
    ("distance", &["mi", "km"]),
    ("temperature", &["C", "F"]),
    ("weight", &["kg", "lb", "t"]),
    ("pressure", &["psi", "bar"]),
    ("power", &["bhp", "kW", "PS"]),
    ("torque", &["Nm", "lbft"]),
    ("fuel", &["L", "gal", "usgal"]),
    ("time", &["12", "24"]),
];

fn offered(key: &str, value: &str) -> bool {
    CHOICES
        .iter()
        .any(|(name, all)| *name == key && all.contains(&value))
}

/// What has been chosen. Nothing for a unit that has not been.
pub fn read(root: &Path) -> Units {
    let mut saved: Units = fs::read(root.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    saved.retain(|key, value| offered(key, value));
    saved
}

/// Changes the units named, leaving the rest as they were.
pub fn save(root: &Path, changes: &Units) -> Result<(), String> {
    if !changes.iter().all(|(key, value)| offered(key, value)) {
        return Err("Your PC does not offer that choice.".into());
    }
    let mut all = read(root);
    all.extend(changes.clone());
    fs::create_dir_all(root).map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec_pretty(&all).map_err(|error| error.to_string())?;
    fs::write(root.join(FILE), bytes).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_offered_units_and_refuses_the_rest() {
        let root = std::env::temp_dir().join(format!("kimdog-units-{}", std::process::id()));
        let one = |key: &str, value: &str| Units::from([(key.to_owned(), value.to_owned())]);
        save(&root, &one("power", "kW")).unwrap();
        save(&root, &one("fuel", "gal")).unwrap();
        assert!(save(&root, &one("power", "watts")).is_err());
        assert!(save(&root, &one("theme", "dark")).is_err());
        let kept = read(&root);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept["power"], "kW");
        fs::remove_dir_all(root).unwrap();
    }
}
