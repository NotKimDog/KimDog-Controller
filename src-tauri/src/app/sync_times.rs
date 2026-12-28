//! When each kind of syncing last got through, for Settings > Status. Kept on
//! this PC only.

use std::{collections::BTreeMap, path::Path};

const FILE: &str = "sync-times.json";

pub fn read(root: &Path) -> BTreeMap<String, u64> {
    std::fs::read(root.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Seconds since 1970. A time that cannot be saved is only missing from a page.
pub fn mark(root: &Path, kind: &str) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut times = read(root);
    times.insert(kind.into(), now);
    if let Ok(bytes) = serde_json::to_vec(&times) {
        let _ = crate::presets::atomic_save(&root.join(FILE), &bytes);
    }
}
