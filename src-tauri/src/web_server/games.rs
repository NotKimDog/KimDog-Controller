//! The games a phone or tablet lists, as the desktop's Games page does: every one KimDog knows,
//! which are installed, which send telemetry and which is running.

use crate::state::AppState;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Looking for installed games reads drives and every process, so it is not done for each request.
const SCAN_KEPT_FOR: Duration = Duration::from_secs(60);

/// Each installed game: whether it can be started, and the store it came from.
type Found = HashMap<String, (bool, Option<&'static str>)>;

/// When the last look was, and what it found.
type Scan = Option<(Instant, Found)>;

static INSTALLED: Mutex<Scan> = Mutex::new(None);

fn key(name: &str) -> String {
    name.replace(['®', '™'], "").trim().to_lowercase()
}

fn installed(state: &AppState) -> Found {
    let mut kept = INSTALLED.lock();
    if let Some((at, found)) = kept.as_ref() {
        if at.elapsed() < SCAN_KEPT_FOR {
            return found.clone();
        }
    }
    let found: Found = crate::games::installations::found(&state.documents)
        .unwrap_or_default()
        .into_iter()
        .map(|game| (key(&game.name), (game.can_launch, game.store)))
        .collect();
    *kept = Some((Instant::now(), found.clone()));
    found
}

pub(super) fn list(state: &AppState) -> Value {
    let installed = installed(state);
    let running: Vec<String> = state
        .presets
        .read()
        .running_games
        .iter()
        .map(|name| key(name))
        .collect();
    let supported: HashMap<String, _> = crate::telemetry::supported_games()
        .into_iter()
        .map(|game| (key(&game.name), game))
        .collect();
    let games: Vec<Value> = crate::games::config::read(&state.documents)
        .map(|config| config.games)
        .unwrap_or_default()
        .into_iter()
        .filter(|game| game.name.trim() != crate::games::config::CONTENT_MANAGER_NAME)
        .map(|game| {
            let id = key(&game.name);
            let integration = supported
                .get(&id)
                .filter(|integration| integration.status == "available");
            json!({
                "name": game.name.trim(),
                // The exact name, which is what starting it asks for.
                "id": game.name,
                "installed": installed.contains_key(&id),
                "canLaunch": installed.get(&id).is_some_and(|found| found.0),
                "store": installed.get(&id).and_then(|found| found.1),
                "running": running.contains(&id),
                "telemetry": integration.is_some(),
                "setup": integration.map(|integration| &integration.setup_mode),
                "notes": integration.map(|integration| &integration.notes),
            })
        })
        .collect();
    json!({ "games": games })
}
