//! Room lights reached through the KimDog RGB Bridge: a small server on another
//! computer on the home network, for a gaming PC with no Bluetooth.

use serde::{Deserialize, Serialize};
use std::{net::Ipv4Addr, path::PathBuf, time::Duration};

const PORT: u16 = 8765;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Config {
    pub address: String,
    pub token: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Light {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub enabled: bool,
}

/// Your own names for the lights and the order an effect runs along them.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub names: std::collections::BTreeMap<String, String>,
    pub order: Vec<String>,
}

impl Prefs {
    /// Puts the lights in your order; new ones stay at the end as they were.
    pub fn sort(&self, ids: &mut [String]) {
        ids.sort_by_key(|id| {
            self.order
                .iter()
                .position(|known| known == id)
                .unwrap_or(usize::MAX)
        });
    }
}

/// An address as the bridge server writes it: "BE:67:00:6E:05:C1".
pub fn address_text(address: u64) -> String {
    let bytes = address.to_be_bytes();
    bytes[2..]
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Kept apart from the lighting settings, so the token is never copied into a
/// preset, a share or a cloud snapshot.
#[derive(Default)]
pub struct Bridge {
    path: Option<PathBuf>,
    pub prefs: Prefs,
    pub config: Option<Config>,
    pub lights: Vec<Light>,
    pub online: bool,
    pub problem: String,
}

impl Bridge {
    pub fn load(&mut self, path: PathBuf) {
        self.config = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        self.prefs = std::fs::read(path.with_file_name("room-lights.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        self.path = Some(path);
    }

    pub fn save_prefs(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        let bytes = serde_json::to_vec(&self.prefs).map_err(|error| error.to_string())?;
        std::fs::write(path.with_file_name("room-lights.json"), bytes)
            .map_err(|error| error.to_string())
    }

    pub fn save(&mut self, config: Option<Config>) -> Result<(), String> {
        if let Some(path) = &self.path {
            match &config {
                Some(config) => {
                    if let Some(folder) = path.parent() {
                        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
                    }
                    let bytes = serde_json::to_vec(config).map_err(|error| error.to_string())?;
                    std::fs::write(path, bytes).map_err(|error| error.to_string())?;
                }
                None => match std::fs::remove_file(path) {
                    Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                        return Err(error.to_string());
                    }
                    _ => {}
                },
            }
        }
        self.config = config;
        self.lights.clear();
        self.online = false;
        self.problem.clear();
        Ok(())
    }

    /// The lights a frame can be sent to now.
    pub fn ready(&self) -> Vec<String> {
        if !self.online {
            return Vec::new();
        }
        self.lights
            .iter()
            .filter(|light| light.connected)
            .map(|light| light.id.clone())
            .collect()
    }
}

/// "192.168.0.70", "SERVER-PC" or "http://server:9000/" as `host:port`.
pub fn address(text: &str) -> Result<String, String> {
    let text = text.trim();
    let text = text.strip_prefix("http://").unwrap_or(text);
    let text = text.trim_end_matches('/');
    let (host, port) = match text.split_once(':') {
        Some((host, port)) => (
            host,
            port.parse::<u16>()
                .map_err(|_| "That port is not a number.")?,
        ),
        None => (text, PORT),
    };
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
    {
        return Err("Type the server’s name or IP address, such as 192.168.0.70.".into());
    }
    Ok(format!("{host}:{port}"))
}

#[allow(deprecated)]
pub fn client() -> reqwest::Client {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder()
        // It is on the home network, so a system proxy must not get in the way.
        .no_proxy()
        .connect_timeout(Duration::from_secs(2))
        .build()
        .unwrap_or_default()
}

async fn answer(request: reqwest::RequestBuilder) -> Result<reqwest::Response, String> {
    let response = request.send().await.map_err(|error| {
        if error.is_timeout() || error.is_connect() {
            "The server is not answering. Check it is running.".to_string()
        } else {
            error.to_string()
        }
    })?;
    match response.status().as_u16() {
        200 => Ok(response),
        401 => Err("The server did not accept that token.".into()),
        code => {
            let said = response
                .json::<serde_json::Value>()
                .await
                .ok()
                .and_then(|body| body["error"].as_str().map(str::to_owned));
            Err(said.unwrap_or_else(|| format!("The server answered with error {code}.")))
        }
    }
}

pub async fn status(client: &reqwest::Client, config: &Config) -> Result<Vec<Light>, String> {
    #[derive(Deserialize)]
    struct Status {
        devices: Vec<Light>,
    }
    let response = answer(
        client
            .get(format!("http://{}/status", config.address))
            .header("X-KimDog-Token", &config.token)
            .timeout(Duration::from_secs(4)),
    )
    .await?;
    let status: Status = response
        .json()
        .await
        .map_err(|_| "That is not a KimDog RGB Bridge.".to_string())?;
    Ok(status.devices)
}

/// Asks the server to look for Bluetooth lights, which takes a few seconds.
pub async fn scan(client: &reqwest::Client, config: &Config) -> Result<(), String> {
    answer(
        client
            .get(format!("http://{}/scan", config.address))
            .header("X-KimDog-Token", &config.token)
            .timeout(Duration::from_secs(40)),
    )
    .await
    .map(drop)
}

/// Has the server hold on to a light, or let it go.
pub async fn enable(
    client: &reqwest::Client,
    config: &Config,
    id: &str,
    on: bool,
) -> Result<(), String> {
    answer(
        client
            .post(format!("http://{}/device/enable", config.address))
            .header("X-KimDog-Token", &config.token)
            .json(&serde_json::json!({ "id": id, "enabled": on }))
            .timeout(Duration::from_secs(40)),
    )
    .await
    .map(drop)
}

pub async fn colour(
    client: &reqwest::Client,
    config: &Config,
    id: &str,
    [r, g, b]: [u8; 3],
) -> Result<(), String> {
    answer(
        client
            .post(format!("http://{}/color", config.address))
            .header("X-KimDog-Token", &config.token)
            // Not worth the server writing to disk for every frame.
            .json(&serde_json::json!({ "id": id, "r": r, "g": g, "b": b, "persist": false }))
            .timeout(Duration::from_secs(3)),
    )
    .await
    .map(drop)
}

/// Looks along this PC's own network for a bridge, known by how it turns away a
/// request that has no token.
pub async fn find(client: &reqwest::Client) -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    // No packet is sent: this only picks the network card that would be used.
    socket.connect("192.0.2.1:9").ok()?;
    let std::net::IpAddr::V4(own) = socket.local_addr().ok()?.ip() else {
        return None;
    };
    if !own.is_private() {
        return None;
    }
    let [a, b, c, _] = own.octets();
    let mut asked = tokio::task::JoinSet::new();
    for last in 1..=254 {
        let client = client.clone();
        let ip = Ipv4Addr::new(a, b, c, last);
        asked.spawn(async move {
            let response = client
                .get(format!("http://{ip}:{PORT}/status"))
                .timeout(Duration::from_millis(1200))
                .send()
                .await
                .ok()?;
            let turned_away = response.status().as_u16() == 401
                && response.text().await.ok()?.contains("X-KimDog-Token");
            turned_away.then(|| format!("{ip}:{PORT}"))
        });
    }
    while let Some(found) = asked.join_next().await {
        if let Ok(Some(address)) = found {
            return Some(address);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_gains_the_usual_port() {
        assert_eq!(address(" SERVER-PC ").unwrap(), "SERVER-PC:8765");
        assert_eq!(
            address("http://192.168.0.70:9000/").unwrap(),
            "192.168.0.70:9000"
        );
        assert!(address("").is_err());
        assert!(address("server/path").is_err());
        assert!(address("server:port").is_err());
    }

    #[test]
    fn lights_run_in_your_order_and_new_ones_go_last() {
        let prefs = Prefs {
            order: vec!["b".into(), "a".into()],
            ..Default::default()
        };
        let mut ids = ["c".to_string(), "a".into(), "b".into()];
        prefs.sort(&mut ids);
        assert_eq!(ids, ["b", "a", "c"]);
        assert_eq!(address_text(0xBE67_006E_05C1), "BE:67:00:6E:05:C1");
    }

    #[test]
    fn only_connected_lights_of_a_live_server_take_frames() {
        let light = |id: &str, connected| Light {
            id: id.into(),
            name: None,
            connected,
            enabled: true,
        };
        let mut bridge = Bridge {
            lights: vec![light("a", true), light("b", false)],
            ..Default::default()
        };
        assert!(bridge.ready().is_empty());
        bridge.online = true;
        assert_eq!(bridge.ready(), ["a"]);
    }
}
