use base64::Engine;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::State;

const ROOT: &str = "https://kimdog-logistics.com/api/controller/v1/account/";
const LINK: &str = "https://kimdog-logistics.com/controller/link";

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    name: String,
    has_picture: bool,
    #[serde(default)]
    picture: Option<String>,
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

#[derive(Default)]
struct Session {
    token: Option<String>,
    challenge: Option<String>,
}

pub struct Account {
    client: reqwest::Client,
    path: PathBuf,
    state: tokio::sync::Mutex<Session>,
}

impl Account {
    pub fn new(path: PathBuf) -> Result<Self, reqwest::Error> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let token = read_token(&path);
        Ok(Self {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
                .user_agent(concat!("KimDogController/", env!("CARGO_PKG_VERSION")))
                .build()?,
            path,
            state: tokio::sync::Mutex::new(Session {
                token,
                challenge: None,
            }),
        })
    }

    async fn request(&self, request: reqwest::RequestBuilder) -> Result<reqwest::Response, String> {
        request
            .send()
            .await
            .map_err(|_| "Could not reach the KimDog website.".into())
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

async fn decode<T: serde::de::DeserializeOwned>(response: reqwest::Response) -> Result<T, String> {
    if !response.status().is_success() {
        return Err(format!(
            "KimDog account request failed (HTTP {}).",
            response.status().as_u16()
        ));
    }
    serde_json::from_slice(&bounded_body(response, 16 * 1024).await?)
        .map_err(|_| "The website returned an invalid account response.".into())
}

#[tauri::command]
pub async fn account_profile(account: State<'_, Account>) -> Result<Option<Profile>, String> {
    let mut state = account.state.lock().await;
    let Some(token) = &state.token else {
        return Ok(None);
    };
    let profile = account.fetch_profile(token).await?;
    if profile.is_none() {
        clear_token(&account.path)?;
        state.token = None;
    }
    Ok(profile)
}

#[tauri::command]
pub async fn start_account_sign_in(account: State<'_, Account>) -> Result<ChallengeView, String> {
    let mut state = account.state.lock().await;
    if state.token.is_some() {
        return Err("Sign out before linking a different account.".into());
    }
    if let Some(code) = state.challenge.take() {
        let _ = account
            .request(
                account
                    .post("cancel")
                    .json(&serde_json::json!({"deviceCode":code})),
            )
            .await;
    }
    let request = account.post("start").json(&serde_json::json!({"deviceName":format!("KimDog Controller for {}", std::env::consts::OS)}));
    let challenge: Challenge = decode(account.request(request).await?).await?;
    if !challenge
        .user_code
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        || challenge.user_code.len() != 9
    {
        return Err("The website returned an invalid approval code.".into());
    }
    state.challenge = Some(challenge.device_code);
    Ok(ChallengeView {
        verification_url: format!("{LINK}?code={}", challenge.user_code),
        user_code: challenge.user_code,
        expires_in: challenge.expires_in.clamp(1, 600),
        interval: challenge.interval.clamp(3, 30),
    })
}

#[tauri::command]
pub async fn poll_account_sign_in(account: State<'_, Account>) -> Result<PollView, String> {
    let mut state = account.state.lock().await;
    let Some(code) = &state.challenge else {
        return Ok(PollView::Expired);
    };
    let request = account
        .post("poll")
        .json(&serde_json::json!({"deviceCode":code}));
    let poll: Poll = decode(account.request(request).await?).await?;
    Ok(match poll {
        Poll::Pending => PollView::Pending,
        Poll::SlowDown { interval } => PollView::SlowDown {
            interval: interval.clamp(3, 30),
        },
        Poll::Denied => {
            state.challenge = None;
            PollView::Denied
        }
        Poll::Expired => {
            state.challenge = None;
            PollView::Expired
        }
        Poll::Approved { token } => {
            state.challenge = None;
            if !token.starts_with("kdc_") || token.len() > 256 {
                return Err("The website returned an invalid account session.".into());
            }
            save_token(&account.path, &token)?;
            state.token = Some(token.clone());
            let profile = account
                .fetch_profile(&token)
                .await?
                .ok_or("The approved session expired. Sign out and try again.")?;
            PollView::Approved { profile }
        }
    })
}

#[tauri::command]
pub async fn sign_out_account(account: State<'_, Account>) -> Result<(), String> {
    let mut state = account.state.lock().await;
    clear_token(&account.path)?;
    let revoke = if let Some(token) = state.token.take() {
        Some(
            account
                .client
                .delete(format!("{ROOT}me"))
                .bearer_auth(token),
        )
    } else {
        state.challenge.take().map(|code| {
            account
                .post("cancel")
                .json(&serde_json::json!({"deviceCode":code}))
        })
    };
    if let Some(request) = revoke {
        match account.request(request).await {
            Ok(response) if response.status().is_success() || response.status() == 401 => {}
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
            },
        };
        assert!(serde_json::to_value(view).unwrap().get("token").is_none());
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
