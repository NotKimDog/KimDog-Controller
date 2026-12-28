pub mod cloud_sync;
pub mod settings_sync;
pub mod share;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tauri::State;

const ROOT: &str = "https://kimdog-logistics.com/api/controller/v1/account/";
const SETUPS: &str = "https://kimdog-logistics.com/api/controller/v1/setups";
const SHARED: &str = "https://kimdog-logistics.com/api/controller/v1/shared/";
/// A little over the largest setup the website keeps.
const MAX_SETUP: usize = 300 * 1024;
const BACKUP: &str = "https://kimdog-logistics.com/api/controller/v1/backup";
const MAX_BACKUP: usize = 3 * 1024 * 1024;
const SETTINGS: &str = "https://kimdog-logistics.com/api/controller/v1/settings";
const DRIVES: &str = "https://kimdog-logistics.com/api/controller/v1/drives";
const PRESENCE: &str = "https://kimdog-logistics.com/api/controller/v1/presence";
const LINK: &str = "https://kimdog-logistics.com/controller/link";

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    name: String,
    has_picture: bool,
    #[serde(default)]
    picture: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    email: Option<String>,
    /// The address with most of it hidden, enough to tell accounts apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    email_hint: Option<String>,
}

impl Profile {
    /// For the web dashboard, which anyone on the home network can open.
    pub fn without_email(mut self) -> Self {
        self.email_hint = self.email.take().and_then(|email| {
            let (name, domain) = email.split_once('@')?;
            Some(format!("{}***@{domain}", name.chars().next()?))
        });
        self
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeView {
    user_code: String,
    verification_url: String,
    interval: u64,
    expires_in: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Challenge {
    user_code: String,
    device_code: String,
    interval: u64,
    expires_in: u64,
}

#[derive(Deserialize)]
struct Identity {
    profile: Profile,
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Poll {
    Pending,
    SlowDown { interval: u64 },
    Approved { token: String },
    Expired,
    Denied,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PollView {
    Pending,
    SlowDown { interval: u64 },
    Approved { profile: Profile },
    Expired,
    Denied,
}

impl PollView {
    /// As Profile::without_email.
    pub fn without_email(self) -> Self {
        match self {
            Self::Approved { profile } => Self::Approved {
                profile: profile.without_email(),
            },
            other => other,
        }
    }
}

#[derive(Default)]
struct Session {
    token: Option<String>,
    challenges: HashMap<String, String>,
}

#[derive(Clone)]
pub struct Account {
    client: reqwest::Client,
    path: PathBuf,
    state: Arc<tokio::sync::Mutex<Session>>,
}

impl Account {
    pub fn new(path: PathBuf) -> Result<Self, reqwest::Error> {
        // ring has no post-quantum suites; moving to aws-lc-rs would add C build tools.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let token = read_token(&path);
        Ok(Self {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
                .user_agent(concat!("KimDogController/", env!("CARGO_PKG_VERSION")))
                .build()?,
            path,
            state: Arc::new(tokio::sync::Mutex::new(Session {
                token,
                challenges: HashMap::new(),
            })),
        })
    }

    async fn request(&self, request: reqwest::RequestBuilder) -> Result<reqwest::Response, String> {
        request
            .send()
            .await
            .map_err(|_| "Could not reach the KimDog Studios website.".into())
    }

    fn post(&self, endpoint: &str) -> reqwest::RequestBuilder {
        self.client.post(format!("{ROOT}{endpoint}"))
    }

    async fn fetch_profile(&self, token: &str) -> Result<Option<Profile>, String> {
        let response = self
            .request(self.client.get(format!("{ROOT}me")).bearer_auth(token))
            .await?;
        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Ok(None);
        }
        let mut identity: Identity = decode(response).await?;
        if identity.profile.has_picture {
            let resource = self.client.get(format!("{ROOT}avatar")).bearer_auth(token);
            if let Ok(response) = self.request(resource).await {
                if response.status() == reqwest::StatusCode::OK {
                    if let Ok(bytes) = bounded_body(response, 128 * 1024).await {
                        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                            identity.profile.picture = Some(format!(
                                "data:image/png;base64,{}",
                                base64::engine::general_purpose::STANDARD.encode(bytes)
                            ));
                        }
                    }
                }
            }
        }
        Ok(Some(identity.profile))
    }

    pub async fn profile(&self) -> Result<Option<Profile>, String> {
        let mut state = self.state.lock().await;
        let Some(token) = &state.token else {
            return Ok(None);
        };
        let profile = self.fetch_profile(token).await?;
        if profile.is_none() {
            clear_token(&self.path)?;
            state.token = None;
        }
        Ok(profile)
    }

    pub async fn start_sign_in(
        &self,
        channel: &str,
        device_name: &str,
    ) -> Result<ChallengeView, String> {
        let mut state = self.state.lock().await;
        if state.token.is_some() {
            return Err("This KimDog Controller is already linked to an account.".into());
        }
        if let Some(code) = state.challenges.remove(channel) {
            let _ = self
                .request(
                    self.post("cancel")
                        .json(&serde_json::json!({"deviceCode":code})),
                )
                .await;
        }
        let challenge: Challenge = decode(
            self.request(
                self.post("start")
                    .json(&serde_json::json!({"deviceName":device_name})),
            )
            .await?,
        )
        .await?;
        if !challenge
            .user_code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            || challenge.user_code.len() != 9
        {
            return Err("The website returned an invalid approval code.".into());
        }
        state
            .challenges
            .insert(channel.to_owned(), challenge.device_code);
        Ok(ChallengeView {
            verification_url: format!("{LINK}?code={}", challenge.user_code),
            user_code: challenge.user_code,
            expires_in: challenge.expires_in.clamp(1, 600),
            interval: challenge.interval.clamp(3, 30),
        })
    }

    pub async fn poll_sign_in(&self, channel: &str) -> Result<PollView, String> {
        let mut state = self.state.lock().await;
        let Some(code) = state.challenges.get(channel) else {
            // Approved on an earlier poll whose profile request failed.
            if let Some(token) = state.token.clone() {
                if let Some(profile) = self.fetch_profile(&token).await? {
                    return Ok(PollView::Approved { profile });
                }
            }
            return Ok(PollView::Expired);
        };
        let poll: Poll = decode(
            self.request(
                self.post("poll")
                    .json(&serde_json::json!({"deviceCode":code})),
            )
            .await?,
        )
        .await?;
        Ok(match poll {
            Poll::Pending => PollView::Pending,
            Poll::SlowDown { interval } => PollView::SlowDown {
                interval: interval.clamp(3, 30),
            },
            Poll::Denied => {
                state.challenges.remove(channel);
                PollView::Denied
            }
            Poll::Expired => {
                state.challenges.remove(channel);
                PollView::Expired
            }
            Poll::Approved { token } => {
                state.challenges.remove(channel);
                if !token.starts_with("kdc_") || token.len() > 256 {
                    return Err("The website returned an invalid account session.".into());
                }
                save_token(&self.path, &token)?;
                state.token = Some(token.clone());
                let profile = self
                    .fetch_profile(&token)
                    .await?
                    .ok_or("The approved session expired. Sign out and try again.")?;
                PollView::Approved { profile }
            }
        })
    }

    pub async fn sign_out(&self) -> Result<(), String> {
        let mut state = self.state.lock().await;
        clear_token(&self.path)?;
        let token = state.token.take();
        let challenges = std::mem::take(&mut state.challenges);
        let mut requests = Vec::new();
        if let Some(token) = token {
            requests.push(self.client.delete(format!("{ROOT}me")).bearer_auth(token));
        }
        requests.extend(challenges.into_values().map(|code| {
            self.post("cancel")
                .json(&serde_json::json!({"deviceCode":code}))
        }));
        for request in requests {
            match self.request(request).await {
                Ok(response)
                    if response.status().is_success()
                        || response.status() == reqwest::StatusCode::UNAUTHORIZED => {}
                _ => {
                    return Err(
                        "Cleared on this PC. Manage the website session under Controller devices."
                            .into(),
                    )
                }
            }
        }
        Ok(())
    }

    /// Saves a setup to the signed-in account. Returns the share link, if asked for.
    pub async fn save_setup(
        &self,
        name: &str,
        setup: serde_json::Value,
        share: bool,
    ) -> Result<Option<String>, String> {
        let token = self
            .state
            .lock()
            .await
            .token
            .clone()
            .ok_or("Sign in to your KimDog Studios account first.")?;
        let request = self
            .client
            .post(SETUPS)
            .bearer_auth(token)
            .json(&serde_json::json!({"name": name, "setup": setup, "share": share}));
        let reply = setup_reply(self.request(request).await?).await?;
        Ok(reply["link"].as_str().map(str::to_owned))
    }

    /// The setup behind a share link. No sign-in needed.
    pub async fn shared_setup(&self, code: &str) -> Result<serde_json::Value, String> {
        setup_reply(
            self.request(self.client.get(format!("{SHARED}{code}")))
                .await?,
        )
        .await
    }

    async fn token(&self) -> Option<String> {
        self.state.lock().await.token.clone()
    }

    /// Says this copy is open. Nothing waits on it, so a failure is let go.
    pub async fn check_in(&self, body: serde_json::Value) {
        let mut request = self.client.post(PRESENCE).json(&body);
        if let Some(token) = self.token().await {
            request = request.bearer_auth(token);
        }
        let _ = request.send().await;
    }

    /// The preferences kept with the account, and when they were saved.
    /// `None` when signed out.
    pub async fn cloud_settings(&self) -> Result<Option<serde_json::Value>, String> {
        let Some(token) = self.token().await else {
            return Ok(None);
        };
        let request = self.client.get(SETTINGS).bearer_auth(token);
        setup_reply(self.request(request).await?).await.map(Some)
    }

    pub async fn save_cloud_settings(
        &self,
        settings: serde_json::Value,
        saved: u64,
    ) -> Result<(), String> {
        let Some(token) = self.token().await else {
            return Ok(());
        };
        let request = self
            .client
            .put(SETTINGS)
            .bearer_auth(token)
            .json(&serde_json::json!({"settings": settings, "savedAt": saved}));
        setup_reply(self.request(request).await?).await.map(|_| ())
    }

    /// The settings files kept with the account: their revision and checksum,
    /// with the files themselves when `data` is set. `None` when signed out.
    pub async fn cloud_backup(&self, data: bool) -> Result<Option<serde_json::Value>, String> {
        let Some(token) = self.token().await else {
            return Ok(None);
        };
        let url = if data {
            format!("{BACKUP}?data=1")
        } else {
            BACKUP.into()
        };
        let request = self.client.get(url).bearer_auth(token);
        backup_reply(self.request(request).await?).await.map(Some)
    }

    /// Returns the new revision.
    pub async fn save_cloud_backup(&self, body: serde_json::Value) -> Result<u64, String> {
        let token = self.token().await.ok_or("Sign in first.")?;
        let request = self.client.put(BACKUP).bearer_auth(token).json(&body);
        let reply = backup_reply(self.request(request).await?).await?;
        reply["revision"]
            .as_u64()
            .ok_or_else(|| "The website returned an invalid reply.".into())
    }

    /// The drive history kept with the account. `None` when signed out.
    pub async fn cloud_drives(&self) -> Result<Option<serde_json::Value>, String> {
        let Some(token) = self.token().await else {
            return Ok(None);
        };
        let request = self.client.get(DRIVES).bearer_auth(token);
        backup_reply(self.request(request).await?).await.map(Some)
    }

    /// Adds drives to the account and marks the deleted ones.
    pub async fn save_cloud_drives(&self, body: serde_json::Value) -> Result<(), String> {
        let token = self.token().await.ok_or("Sign in first.")?;
        let request = self.client.put(DRIVES).bearer_auth(token).json(&body);
        backup_reply(self.request(request).await?).await.map(|_| ())
    }

    /// One drive's graphs, lap times and job. `None` when signed out.
    pub async fn cloud_drive_details(
        &self,
        started: i64,
    ) -> Result<Option<serde_json::Value>, String> {
        let Some(token) = self.token().await else {
            return Ok(None);
        };
        let request = self
            .client
            .get(format!("{DRIVES}/{started}"))
            .bearer_auth(token);
        backup_reply(self.request(request).await?).await.map(Some)
    }

    pub async fn save_cloud_drive_details(
        &self,
        started: i64,
        body: serde_json::Value,
    ) -> Result<(), String> {
        let token = self.token().await.ok_or("Sign in first.")?;
        let request = self
            .client
            .put(format!("{DRIVES}/{started}"))
            .bearer_auth(token)
            .json(&body);
        backup_reply(self.request(request).await?).await.map(|_| ())
    }

    pub async fn cancel_sign_in(&self, channel: &str) -> Result<(), String> {
        let mut state = self.state.lock().await;
        let Some(code) = state.challenges.remove(channel) else {
            return Ok(());
        };
        match self
            .request(
                self.post("cancel")
                    .json(&serde_json::json!({"deviceCode":code})),
            )
            .await
        {
            Ok(response) if response.status().is_success() || response.status() == 401 => Ok(()),
            _ => Err("The sign-in request could not be cancelled on the website.".into()),
        }
    }
}

async fn bounded_body(mut response: reqwest::Response, limit: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Could not read the website response.")?
    {
        if chunk.len() > limit.saturating_sub(bytes.len()) {
            return Err("The website response was too large.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// A setup reply, or the website's own explanation of why not.
async fn backup_reply(response: reqwest::Response) -> Result<serde_json::Value, String> {
    let status = response.status();
    let body: serde_json::Value =
        serde_json::from_slice(&bounded_body(response, MAX_BACKUP).await?).unwrap_or_default();
    if status.is_success() && body.is_object() {
        return Ok(body);
    }
    Err(body["error"].as_str().map_or_else(
        || format!("Cloud sync is not available (HTTP {}).", status.as_u16()),
        str::to_owned,
    ))
}

async fn setup_reply(response: reqwest::Response) -> Result<serde_json::Value, String> {
    let status = response.status();
    let body: serde_json::Value =
        serde_json::from_slice(&bounded_body(response, MAX_SETUP).await?).unwrap_or_default();
    if status.is_success() {
        return Ok(body);
    }
    Err(body["error"].as_str().map_or_else(
        || format!("The website could not do that (HTTP {}).", status.as_u16()),
        str::to_owned,
    ))
}

async fn decode<T: serde::de::DeserializeOwned>(response: reqwest::Response) -> Result<T, String> {
    if !response.status().is_success() {
        return Err(format!(
            "KimDog Studios account request failed (HTTP {}).",
            response.status().as_u16()
        ));
    }
    serde_json::from_slice(&bounded_body(response, 16 * 1024).await?)
        .map_err(|_| "The website returned an invalid account response.".into())
}

#[tauri::command]
pub async fn account_profile(account: State<'_, Account>) -> Result<Option<Profile>, String> {
    account.profile().await
}

#[tauri::command]
pub async fn start_account_sign_in(account: State<'_, Account>) -> Result<ChallengeView, String> {
    account
        .start_sign_in(
            "desktop",
            &format!("KimDog Controller for {}", std::env::consts::OS),
        )
        .await
}

#[tauri::command]
pub async fn poll_account_sign_in(account: State<'_, Account>) -> Result<PollView, String> {
    account.poll_sign_in("desktop").await
}

#[tauri::command]
pub async fn sign_out_account(account: State<'_, Account>) -> Result<(), String> {
    account.sign_out().await
}

fn clear_token(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Could not remove the saved account session.".into()),
    }
}

#[cfg(windows)]
fn protect(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>, String> {
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{LocalFree, HLOCAL},
            Security::Cryptography::{
                CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
            },
        },
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes
            .len()
            .try_into()
            .map_err(|_| "Invalid session size.")?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                PCWSTR::null(),
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
        .map_err(|_| "Windows could not protect or read the account session.")?;
        if output.pbData.is_null() {
            return Err("Windows returned an empty account session.".into());
        }
        let bytes = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(bytes)
    }
}

#[cfg(windows)]
fn read_token(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let token = String::from_utf8(protect(&bytes, false).ok()?).ok()?;
    token.starts_with("kdc_").then_some(token)
}

#[cfg(windows)]
fn save_token(path: &Path, token: &str) -> Result<(), String> {
    crate::presets::atomic_save(path, &protect(token.as_bytes(), true)?)
        .map_err(|_| "Could not save the protected account session.".into())
}

#[cfg(not(windows))]
fn read_token(_: &Path) -> Option<String> {
    None
}

#[cfg(not(windows))]
fn save_token(_: &Path, _: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approved_poll_keeps_the_token_out_of_the_frontend_payload() {
        let wire = r#"{"status":"approved","token":"kdc_test"}"#;
        assert!(matches!(
            serde_json::from_str::<Poll>(wire).unwrap(),
            Poll::Approved { token } if token == "kdc_test"
        ));
        let view = PollView::Approved {
            profile: Profile {
                name: "Driver".into(),
                has_picture: false,
                picture: None,
                email: None,
                email_hint: None,
            },
        };
        assert!(serde_json::to_value(view).unwrap().get("token").is_none());
    }

    #[test]
    fn email_is_left_out_of_the_web_dashboard_profile() {
        let profile: Profile = serde_json::from_str(
            r#"{"name":"Driver","hasPicture":false,"email":"driver@example.com"}"#,
        )
        .unwrap();
        assert_eq!(profile.email.as_deref(), Some("driver@example.com"));
        let shared = serde_json::to_value(profile.without_email()).unwrap();
        assert!(shared.get("email").is_none());
        assert_eq!(shared["emailHint"], "d***@example.com");
    }

    #[cfg(windows)]
    #[test]
    fn windows_account_credential_round_trips_through_dpapi() {
        let clear = b"kdc_synthetic_test_credential";
        let protected = protect(clear, true).unwrap();
        assert!(!protected.windows(clear.len()).any(|window| window == clear));
        assert_eq!(protect(&protected, false).unwrap(), clear);
    }
}
