//! The games a phone or tablet lists, as the desktop's Games page does: every one KimDog knows,
//! which are installed, which send telemetry and which is running.

use crate::state::AppState;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Looking for installed games reads drives and every process, so it is not done for each request.
const SCAN_KEPT_FOR: Duration = Duration::from_secs(60);

/// When the last look was, and each installed game with whether it can be started.
type Scan = Option<(Instant, HashMap<String, bool>)>;

static INSTALLED: Mutex<Scan> = Mutex::new(None);

fn key(name: &str) -> String {
    name.replace(['®', '™'], "").trim().to_lowercase()
}

fn installed(state: &AppState) -> HashMap<String, bool> {
    let mut kept = INSTALLED.lock();
    if let Some((at, found)) = kept.as_ref() {
        if at.elapsed() < SCAN_KEPT_FOR {
            return found.clone();
        }
    }
    let found: HashMap<String, bool> = crate::games::installations::found(&state.documents)
        .unwrap_or_default()
        .into_iter()
        .map(|(name, can_launch)| (key(&name), can_launch))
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
                "canLaunch": installed.get(&id).copied().unwrap_or(false),
                "running": running.contains(&id),
                "telemetry": integration.is_some(),
                "setup": integration.map(|integration| &integration.setup_mode),
                "notes": integration.map(|integration| &integration.notes),
            })
        })
        .collect();
    json!({ "games": games })
}
