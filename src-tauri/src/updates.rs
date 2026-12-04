use crate::onboarding::UpdateChannel;
use semver::Version;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct Release {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    prerelease: bool,
    draft: bool,
}

#[tauri::command]
pub fn select_update(channel: UpdateChannel, releases: Vec<Release>) -> Option<Release> {
    let installed = Version::parse(env!("CARGO_PKG_VERSION")).ok()?;
    newest(channel, &installed, releases)
}

fn newest(channel: UpdateChannel, installed: &Version, releases: Vec<Release>) -> Option<Release> {
    releases
        .into_iter()
        .filter_map(|release| {
            let tag = release.tag_name.trim();
            let version = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
            let stable = !release.prerelease && version.pre.is_empty();
            (!release.draft
                && (matches!(channel, UpdateChannel::EarlyAccess) || stable)
                && version.cmp_precedence(installed).is_gt())
            .then_some((version, release))
        })
        .max_by(|(left, _), (right, _)| left.cmp_precedence(right))
        .map(|(_, release)| release)
}

#[derive(Default)]
pub(crate) struct Staging(tokio::sync::Mutex<Option<Downloaded>>);

pub(crate) struct Downloaded {
    update: tauri_plugin_updater::Update,
    bytes: Vec<u8>,
    channel: UpdateChannel,
}

impl Downloaded {
    pub(crate) fn install(self) -> Result<(), String> {
        self.update
            .install(self.bytes)
            .map_err(|error| error.to_string())
    }
}

#[tauri::command]
pub fn signed_updates_enabled(app: tauri::AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|config| config.get("pubkey"))
        .and_then(serde_json::Value::as_str)
        .is_some_and(|key| !key.trim().is_empty())
}

pub(crate) fn ensure_no_game(documents: &std::path::Path) -> Result<(), String> {
    let config = crate::game_config::read(documents)?;
    let running = crate::game_detection::running_games(
        &mut sysinfo::System::new(),
        config.games,
        Some(documents),
    );
    if running.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Close {} before installing the update.",
            running.join(", ")
        ))
    }
}

#[tauri::command]
pub async fn download_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, std::sync::Arc<crate::state::AppState>>,
    staging: tauri::State<'_, Staging>,
    tag: String,
) -> Result<String, String> {
    use std::time::Duration;
    use tauri_plugin_updater::UpdaterExt;

    if !signed_updates_enabled(app.clone()) {
        return Err("Signed downloads are unavailable in this build.".into());
    }
    let mut staged = staging
        .0
        .try_lock()
        .map_err(|_| "An update is already being prepared.")?;
    let channel = state.onboarding.read().view().update_channel;
    let version = Version::parse(tag.strip_prefix('v').unwrap_or(&tag))
        .map_err(|_| "The release tag is invalid.")?;
    if matches!(channel, UpdateChannel::Stable) && !version.pre.is_empty() {
        return Err("Join Early Access to download this release.".into());
    }
    let mut endpoint =
        tauri::Url::parse("https://github.com/NotKimDog/KimDog-Controller/releases/download")
            .expect("fixed GitHub repository URL");
    endpoint
        .path_segments_mut()
        .expect("GitHub URL accepts path segments")
        .push(&tag)
        .push("latest.json");
    let updater = app
        .updater_builder()
        .endpoints(vec![endpoint])
        .map_err(|error| error.to_string())?
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|error| error.to_string())?;
    let mut update = updater
        .check()
        .await
        .map_err(|error| format!("Could not check the signed release. {error}"))?
        .ok_or("The signed manifest does not offer a newer update.")?;
    if update.version != version.to_string() {
        return Err("The signed manifest version does not match the selected release.".into());
    }
    update.timeout = Some(Duration::from_secs(600));
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|error| format!("Could not download or verify the update. {error}"))?;
    *staged = Some(Downloaded {
        update,
        bytes,
        channel,
    });
    Ok(tag)
}

#[tauri::command]
pub async fn install_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, std::sync::Arc<crate::state::AppState>>,
    staging: tauri::State<'_, Staging>,
    tag: String,
) -> Result<(), String> {
    let mut staged = staging
        .0
        .try_lock()
        .map_err(|_| "An update is already being prepared.")?;
    let download = staged.as_ref().ok_or("Download the update first.")?;
    if tag.strip_prefix('v').unwrap_or(&tag) != download.update.version
        || download.channel != state.onboarding.read().view().update_channel
    {
        return Err("Download the selected update again.".into());
    }
    let documents = state.documents.clone();
    tauri::async_runtime::spawn_blocking(move || ensure_no_game(&documents))
        .await
        .map_err(|error| error.to_string())??;
    crate::request_shutdown_with_update(&app, 0, staged.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_newer_releases_for_the_requested_channel() {
        let make = || {
            [
                "v1.1.0",
                "v1.2.0",
                "v1.3.0-beta.2",
                "v1.3.0-beta.10",
                "v9.0.0",
            ]
            .into_iter()
            .map(|tag| Release {
                tag_name: tag.into(),
                name: None,
                body: None,
                draft: tag == "v9.0.0",
                prerelease: tag == "v1.2.0",
            })
            .collect()
        };
        let installed = Version::parse("1.0.0").unwrap();
        assert_eq!(
            newest(UpdateChannel::Stable, &installed, make())
                .unwrap()
                .tag_name,
            "v1.1.0"
        );
        assert_eq!(
            newest(UpdateChannel::EarlyAccess, &installed, make())
                .unwrap()
                .tag_name,
            "v1.3.0-beta.10"
        );
        assert!(newest(
            UpdateChannel::EarlyAccess,
            &Version::parse("2.0.0").unwrap(),
            make()
        )
        .is_none());
    }
}
