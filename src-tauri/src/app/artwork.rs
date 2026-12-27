//! Pictures from the CDN, kept on this PC so they show without the internet.
//!
//! The interface asks for them as `art://`. A saved copy answers straight away
//! and is fetched again once it is old; otherwise the picture is downloaded,
//! saved and passed on.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::{
    http::{header, Response, StatusCode},
    AppHandle, Manager,
};

const CDN: &str = "https://cdn.kimdog-logistics.com/KimDog_Controller/";
const LARGEST: usize = 8 * 1024 * 1024;
const STALE_AFTER: Duration = Duration::from_secs(3 * 24 * 60 * 60);

/// The content type, for a path that stays inside the artwork folder.
fn kind(path: &str) -> Option<&'static str> {
    let safe = path.split('/').all(|part| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    });
    match safe.then(|| path.rsplit_once('.'))??.1 {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

#[allow(deprecated)] // The same TLS provider as the rest of the app.
pub(crate) async fn download(path: &str) -> Option<Vec<u8>> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let client = reqwest::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(10))
        .user_agent("KimDogController")
        .build()
        .ok()?;
    let mut response = client
        .get(format!("{CDN}{path}"))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > LARGEST {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    (!bytes.is_empty()).then_some(bytes)
}

async fn fetch_and_keep(path: &str, file: &Path) -> Option<Vec<u8>> {
    let bytes = download(&format!("artwork/{path}")).await?;
    if let Err(error) = crate::presets::atomic_save(file, &bytes) {
        tracing::warn!("Could not keep a picture: {error}");
    }
    Some(bytes)
}

fn stale(file: &Path) -> bool {
    std::fs::metadata(file)
        .and_then(|data| data.modified())
        .ok()
        .and_then(|at| at.elapsed().ok())
        .is_some_and(|age| age > STALE_AFTER)
}

async fn picture(folder: PathBuf, path: String) -> Option<Vec<u8>> {
    let file = folder.join(&path);
    let Ok(kept) = std::fs::read(&file) else {
        return fetch_and_keep(&path, &file).await;
    };
    if stale(&file) {
        tauri::async_runtime::spawn(async move {
            fetch_and_keep(&path, &file).await;
        });
    }
    Some(kept)
}

/// Answers one `art://` request. `requested` is the path, starting with a slash.
pub async fn serve(app: &AppHandle, requested: &str) -> Response<Vec<u8>> {
    let path = requested.trim_start_matches('/').to_owned();
    let folder = app
        .path()
        .app_local_data_dir()
        .map(|dir| dir.join("artwork"));
    let found = match (kind(&path), folder) {
        (Some(kind), Ok(folder)) => picture(folder, path).await.map(|bytes| (kind, bytes)),
        _ => None,
    };
    let response = Response::builder().header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
    match found {
        Some((kind, bytes)) => response
            .header(header::CONTENT_TYPE, kind)
            .header(header::CACHE_CONTROL, "no-cache")
            .body(bytes),
        None => response.status(StatusCode::NOT_FOUND).body(Vec::new()),
    }
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_inside_the_artwork_folder_are_served() {
        assert_eq!(kind("games/steam-1.jpg"), Some("image/jpeg"));
        assert_eq!(kind("devices/Moza/large/r5-base.png"), Some("image/png"));
        for bad in [
            "../account.dpapi",
            "games/../../x.png",
            "games//x.png",
            "games/x.exe",
            "games/%2e%2e/x.png",
            "c:/x.png",
            "",
        ] {
            assert_eq!(kind(bad), None, "{bad}");
        }
    }
}
