//! Which of the services KimDog calls are answering, for Settings > Status.
//!
//! Each check is a plain GET with no sign-in and nothing about this PC.

use crate::{lighting::bridge, state::AppState};
use serde::Serialize;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Group, name, what it is for, address, and what it means for you when down.
type Entry = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

const SERVICES: &[Entry] = &[
    (
        "KimDog Studios",
        "Website",
        "Support, shared setups and your account pages",
        "https://kimdog-logistics.com/controller",
        "The website's pages will not open. The app carries on as usual.",
    ),
    (
        "KimDog Studios",
        "API",
        "What the app talks to for your account",
        "https://kimdog-logistics.com/api/controller/v1/status",
        "Anything to do with your account waits. Everything stays on this PC.",
    ),
    (
        "KimDog Studios",
        "Database",
        "Where setups, settings and drives are stored",
        "https://kimdog-logistics.com/api/controller/v1/status?database=1",
        "Your account cannot be read or saved right now. Nothing on this PC is lost.",
    ),
    (
        "KimDog Studios",
        "Account",
        "Signing in and your profile",
        "https://kimdog-logistics.com/api/controller/v1/account/me",
        "Signing in will not work for now. Your rig and presets work as usual.",
    ),
    (
        "KimDog Studios",
        "Settings sync",
        "Keeping your app preferences with your account",
        "https://kimdog-logistics.com/api/controller/v1/settings",
        "Changes are saved on this PC and go to your account later.",
    ),
    (
        "KimDog Studios",
        "Cloud sync",
        "Presets and lighting saved to your account",
        "https://kimdog-logistics.com/api/controller/v1/backup",
        "Your presets are safe on this PC and upload later.",
    ),
    (
        "KimDog Studios",
        "Shared setups",
        "My setups and share links",
        "https://kimdog-logistics.com/api/controller/v1/setups",
        "Share links and My Setups will not load for now.",
    ),
    (
        "KimDog Studios",
        "Drive history",
        "Your drives, kept with your account",
        "https://kimdog-logistics.com/api/controller/v1/drives",
        "Drives are still recorded here and upload later.",
    ),
    (
        "KimDog Studios",
        "Downloads",
        "Updates, game pictures and device artwork",
        "https://cdn.kimdog-logistics.com/KimDog_Controller/releases/latest.json",
        "Updates and some pictures cannot be fetched for now.",
    ),
    (
        "Other",
        "GitHub",
        "vJoy and game add-on downloads",
        "https://github.com",
        "vJoy cannot be downloaded for now. If it is installed, nothing changes.",
    ),
    (
        "Other",
        "Game add-ons",
        "Telemetry add-ons fetched while setting up a game",
        "https://raw.githubusercontent.com/ErinSteph/ErinsMod/4655213954666a5e9e809c4cb016b860b8eb1b1c/ErinsMod.ksm",
        "Setting up some games may fail until it is back.",
    ),
    (
        "Other",
        "Steam",
        "Game cover pictures",
        "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/1307710/header.jpg",
        "Some game covers may not load.",
    ),
    (
        "Your Network",
        "Web dashboard",
        "Live telemetry for phones and tablets on your network",
        "http://127.0.0.1:8765/",
        "Phones and tablets cannot connect. Restart KimDog.",
    ),
];

#[derive(Serialize)]
pub struct Service {
    group: &'static str,
    name: &'static str,
    purpose: &'static str,
    /// "online", "problem" or "offline".
    state: &'static str,
    /// How long the answer took, when there was one.
    ping_ms: Option<u64>,
    detail: String,
    means: &'static str,
    /// When syncing this last got through, in seconds since 1970.
    synced: Option<u64>,
}

/// Turning away a caller who is not signed in, or a GET it does not take, still
/// shows the service is up.
fn verdict(status: u16) -> &'static str {
    match status {
        200..=399 | 401 | 403 | 405 => "online",
        _ => "problem",
    }
}

async fn check(client: reqwest::Client, (group, name, purpose, url, means): Entry) -> Service {
    let started = Instant::now();
    let (state, ping_ms, detail) = match client.get(url).send().await {
        Ok(response) => {
            let status = response.status().as_u16();
            let state = verdict(status);
            let detail = if state == "online" {
                String::new()
            } else {
                format!("Answered with HTTP {status}.")
            };
            (state, Some(started.elapsed().as_millis() as u64), detail)
        }
        Err(error) => {
            let detail = if error.is_timeout() {
                "No answer within 6 seconds."
            } else {
                "Could not connect."
            };
            ("offline", None, detail.into())
        }
    };
    Service {
        group,
        name,
        purpose,
        state,
        ping_ms,
        detail,
        means,
        synced: None,
    }
}

/// The lighting server on the home network, for those who have one set up. Its
/// address and token stay here.
async fn check_bridge(config: bridge::Config) -> Service {
    let started = Instant::now();
    let (state, ping_ms, detail) = match bridge::status(&bridge::client(), &config).await {
        Ok(_) => (
            "online",
            Some(started.elapsed().as_millis() as u64),
            String::new(),
        ),
        Err(_) => (
            "offline",
            None,
            "Could not reach it. Check that the computer it runs on is on.".into(),
        ),
    };
    Service {
        group: "Your Network",
        name: "Lighting server",
        purpose: "Room lights run through another computer at home",
        state,
        ping_ms,
        detail,
        means: "Room lights run there will not respond. Check that computer is on.",
        synced: None,
    }
}

#[tauri::command]
pub async fn check_services(app: tauri::State<'_, Arc<AppState>>) -> Result<Vec<Service>, String> {
    let lighting = app.rgb_bridge.read().config.clone();
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .user_agent(concat!("KimDogController/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| error.to_string())?;
    // All at once, so one that is down does not hold up the rest.
    let checks: Vec<_> = SERVICES
        .iter()
        .map(|&service| tokio::spawn(check(client.clone(), service)))
        .collect();
    let lighting = lighting.map(|config| tokio::spawn(check_bridge(config)));
    let times = crate::app::sync_times::read(&app.documents.join("KimDog Controller"));
    let mut results = Vec::new();
    for task in checks.into_iter().chain(lighting) {
        let mut service = task.await.map_err(|error| error.to_string())?;
        // A website not yet updated has no health check, which says nothing.
        if matches!(service.name, "API" | "Database") && service.detail.contains("404") {
            continue;
        }
        let kind = match service.name {
            "Settings sync" => "settings",
            "Cloud sync" => "files",
            "Drive history" => "drives",
            _ => "",
        };
        service.synced = times.get(kind).copied();
        results.push(service);
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_still_means_it_is_up() {
        assert_eq!(verdict(200), "online");
        assert_eq!(verdict(401), "online");
        assert_eq!(verdict(404), "problem");
        assert_eq!(verdict(503), "problem");
    }
}
