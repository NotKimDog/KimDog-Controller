//! Keeps this PC's settings files and the signed-in account's copy in step.
//!
//! The copy on this PC is always the one in use. A newer copy from the cloud is
//! staged and applied at the next start, after the old files are backed up. When
//! both sides have changed, nothing is touched until the user picks one.

use crate::{account::settings_sync, account::Account, state::AppState};
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::Path,
    sync::Arc,
};
use tauri::State;

type Files = BTreeMap<String, String>;

const MEMORY: &str = "cloud-sync.json";
/// Preferences sync on their own, switch by switch.
const PREFERENCES: &str = "app-preferences.ini";
const MAX_FILES: u64 = 32 * 1024 * 1024;

/// What this PC last agreed with the account.
#[derive(Default, Serialize, Deserialize)]
struct Memory {
    account: String,
    revision: u64,
    checksum: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Nothing,
    Upload,
    Download,
    Conflict,
}

/// `cloud` is the revision and checksum held online, if there is a copy.
/// `seen` is what this PC last agreed with it.
fn decide(local: &str, cloud: Option<(u64, &str)>, seen: Option<(u64, &str)>) -> Step {
    let Some((revision, checksum)) = cloud else {
        return Step::Upload;
    };
    if checksum == local {
        return Step::Nothing;
    }
    let Some((seen_revision, seen_checksum)) = seen else {
        return Step::Conflict;
    };
    match (local != seen_checksum, revision != seen_revision) {
        (true, false) => Step::Upload,
        (false, true) => Step::Download,
        (true, true) => Step::Conflict,
        (false, false) => Step::Nothing,
    }
}

fn local_files(root: &Path) -> Result<Files, String> {
    let mut files = settings_sync::collect(root)?;
    files.remove(PREFERENCES);
    Ok(files)
}

fn fingerprint(files: &Files) -> String {
    let bytes = serde_json::to_vec(files).unwrap_or_default();
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn pack(files: &Files) -> Result<String, String> {
    let mut zip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let bytes = serde_json::to_vec(files).map_err(|error| error.to_string())?;
    zip.write_all(&bytes).map_err(|error| error.to_string())?;
    let packed = zip.finish().map_err(|error| error.to_string())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(packed))
}

fn unpack(data: &str) -> Result<Files, String> {
    let packed = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|_| "The cloud copy is damaged.")?;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(packed.as_slice())
        .take(MAX_FILES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "The cloud copy is damaged.")?;
    if bytes.len() as u64 > MAX_FILES {
        return Err("The cloud copy is too large.".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "The cloud copy is damaged.".into())
}

fn remember(root: &Path, account: String, revision: u64, checksum: String) -> Result<(), String> {
    let memory = Memory {
        account,
        revision,
        checksum,
    };
    let bytes = serde_json::to_vec(&memory).map_err(|error| error.to_string())?;
    crate::presets::atomic_save(&root.join(MEMORY), &bytes).map_err(|error| error.to_string())
}

#[derive(Serialize)]
pub struct CloudStatus {
    /// "synced", "restart", "conflict", "signed_out" or "offline".
    status: &'static str,
    message: String,
}

fn status(status: &'static str, message: impl Into<String>) -> CloudStatus {
    CloudStatus {
        status,
        message: message.into(),
    }
}

const RESTART: &str = "Restart KimDog to load the settings from your account.";
const SIGN_IN: &str = "Sign in to keep a cloud copy.";

/// `keep` settles a conflict: "cloud" or "local".
#[tauri::command]
pub async fn cloud_sync(
    state: State<'_, Arc<AppState>>,
    account: State<'_, Account>,
    keep: Option<String>,
) -> Result<CloudStatus, String> {
    let root = state.documents.join("KimDog Controller");
    // A copy waiting to be applied must not be overwritten by the old files.
    if settings_sync::restore_pending(&root) {
        return Ok(status("restart", RESTART));
    }
    let cloud = match account.cloud_backup(false).await {
        Ok(Some(cloud)) => cloud,
        Ok(None) => return Ok(status("signed_out", SIGN_IN)),
        Err(error) => return Ok(status("offline", error)),
    };
    let owner = cloud["account"].as_str().unwrap_or("").to_string();
    let revision = cloud["revision"].as_u64().unwrap_or(0);
    let checksum = cloud["checksum"].as_str().unwrap_or("").to_string();
    let files = local_files(&root)?;
    let local = fingerprint(&files);
    let memory = std::fs::read(root.join(MEMORY))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Memory>(&bytes).ok())
        .filter(|memory| memory.account == owner);
    let step = match keep.as_deref() {
        Some("local") => Step::Upload,
        Some("cloud") if revision > 0 => Step::Download,
        _ => decide(
            &local,
            (revision > 0).then_some((revision, checksum.as_str())),
            memory
                .as_ref()
                .map(|memory| (memory.revision, memory.checksum.as_str())),
        ),
    };
    match step {
        Step::Nothing => remember(&root, owner, revision, local)?,
        Step::Upload => {
            let body = serde_json::json!({
                "data": pack(&files)?,
                "checksum": local,
                "base": revision,
            });
            match account.save_cloud_backup(body).await {
                Ok(saved) => remember(&root, owner, saved, local)?,
                Err(error) => return Ok(status("offline", error)),
            }
        }
        Step::Download => {
            let full = match account.cloud_backup(true).await {
                Ok(Some(full)) => full,
                Ok(None) => return Ok(status("signed_out", SIGN_IN)),
                Err(error) => return Ok(status("offline", error)),
            };
            let mut incoming = unpack(full["data"].as_str().unwrap_or(""))?;
            incoming.remove(PREFERENCES);
            settings_sync::stage(&root, incoming.clone())?;
            // What this PC will hold once it has restarted.
            let mut after = files;
            after.extend(incoming);
            let revision = full["revision"].as_u64().unwrap_or(revision);
            remember(&root, owner, revision, fingerprint(&after))?;
            crate::app::sync_times::mark(&root, "files");
            return Ok(status("restart", RESTART));
        }
        Step::Conflict => {
            return Ok(status(
                "conflict",
                "This PC and your account have different settings. Choose which to keep.",
            ));
        }
    }
    crate::app::sync_times::mark(&root, "files");
    Ok(status("synced", "Your settings are saved to your account."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_side_changing_is_followed_and_both_is_asked_about() {
        let seen = Some((3, "a"));
        assert_eq!(decide("a", None, None), Step::Upload);
        assert_eq!(decide("a", Some((5, "a")), None), Step::Nothing);
        assert_eq!(decide("b", Some((3, "a")), seen), Step::Upload);
        assert_eq!(decide("a", Some((4, "c")), seen), Step::Download);
        assert_eq!(decide("b", Some((4, "c")), seen), Step::Conflict);
        // A PC that has never synced never overwrites either side by itself.
        assert_eq!(decide("b", Some((4, "c")), None), Step::Conflict);
    }

    #[test]
    fn files_survive_the_trip() {
        let files = Files::from([("haptics.json".to_string(), "{\"a\":1}".to_string())]);
        assert_eq!(unpack(&pack(&files).unwrap()).unwrap(), files);
        assert!(unpack("not base64!").is_err());
    }
}
