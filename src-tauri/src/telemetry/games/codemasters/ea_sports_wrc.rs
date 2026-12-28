use crate::telemetry::{gear, rpm, speed, NativeChannel, Sample, SetupGuide};
use serde_json::Value;
use std::collections::HashMap;
use std::net::{Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(in crate::telemetry) const NAME: &str = "EA SPORTS™ WRC";
pub(in crate::telemetry) const ID: &str = "ea-sports-wrc";
const TARGET: &str = include_str!("../../../../resources/telemetry/ea-sports-wrc/udp-target.json");

pub(in crate::telemetry) fn configured(documents: &Path) -> bool {
    json(&directory(documents).join("config.json")).is_ok_and(|config| {
        config["udp"]["packets"].as_array().is_some_and(|entries| {
            entries.iter().any(|entry| {
                entry["ip"] == "127.0.0.1"
                    && entry["port"] == 20778
                    && entry["structure"] == "wrc"
                    && entry["packet"] == "session_update"
                    && entry["bEnabled"] == true
                    && entry["frequencyHz"].as_i64().is_some_and(|rate| rate != 0)
            })
        })
    })
}

pub(in crate::telemetry) fn setup() -> SetupGuide {
    SetupGuide {
        game: NAME.into(),
        steps: vec![
            "Launch EA SPORTS WRC once to generate its telemetry configuration, then close the game.".into(),
            "On Windows, use Configure in KimDog Controller to add its UDP target.".into(),
            "For manual setup, add an enabled wrc / session_update target to udp.packets in Documents/My Games/WRC/telemetry/config.json. Use 127.0.0.1, port 20778, and frequencyHz 60.".into(),
            "Reopen the game and enter a rally stage.".into(),
        ],
    }
}

fn directory(documents: &Path) -> PathBuf {
    documents.join("My Games/WRC/telemetry")
}

fn json(path: &Path) -> Result<Value, String> {
    let source = std::fs::read_to_string(path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    serde_json::from_str(source.trim_start_matches('\u{feff}'))
        .map_err(|error| format!("Invalid JSON in {}: {error}", path.display()))
}

pub(in crate::telemetry) fn configure(documents: &Path) -> Result<PathBuf, String> {
    let path = directory(documents).join("config.json");
    let mut config = json(&path)?;
    let entries = config["udp"]["packets"]
        .as_array_mut()
        .ok_or("WRC config has no UDP packet list.")?;
    let target: Value = serde_json::from_str(TARGET).map_err(|error| error.to_string())?;
    let matches_port = |item: &Value| item["ip"] == target["ip"] && item["port"] == target["port"];
    if let Some(existing) = entries.iter_mut().find(|entry| matches_port(entry)) {
        if existing["structure"] != target["structure"] || existing["packet"] != target["packet"] {
            return Err("WRC UDP port 20778 is already assigned to a different packet.".into());
        }
        if existing["bEnabled"] == true
            && existing["frequencyHz"]
                .as_i64()
                .is_some_and(|rate| rate != 0)
        {
            return Ok(path);
        }
        existing["bEnabled"] = true.into();
        existing["frequencyHz"] = target["frequencyHz"].clone();
    } else {
        entries.push(target.clone());
    }
    let bytes = serde_json::to_vec_pretty(&config).map_err(|error| error.to_string())?;
    crate::presets::atomic_save(&path, &bytes).map_err(|error| error.to_string())?;
    Ok(path)
}

struct Channel {
    id: String,
    kind: String,
    offset: usize,
    width: usize,
    unit: String,
}

struct Layout {
    channels: Vec<Channel>,
    length: usize,
    packet_uid: String,
}

impl Layout {
    fn load(directory: &Path) -> Result<Self, String> {
        let reference = directory.join("readme");
        Self::from_json(
            &json(&reference.join("channels.json"))?,
            &json(&reference.join("packets.json"))?,
            &json(&reference.join("udp/wrc.json"))?,
        )
    }

    fn from_json(catalog: &Value, packets: &Value, layout: &Value) -> Result<Self, String> {
        if [catalog, packets, layout]
            .iter()
            .any(|file| file["versions"]["schema"] != 1)
        {
            return Err("Unsupported WRC telemetry schema version.".into());
        }
        let channels: HashMap<_, _> = catalog["channels"]
            .as_array()
            .ok_or("Missing WRC channels.")?
            .iter()
            .filter_map(|item| Some((item["id"].as_str()?, item)))
            .collect();
        let update = |items: &Value| {
            items
                .as_array()?
                .iter()
                .find(|item| item["id"] == "session_update")
                .cloned()
        };
        let packet = update(&layout["packets"]).ok_or("Missing WRC session layout.")?;
        let uid = update(&packets["packets"]).ok_or("Missing WRC session packet identifier.")?;
        let packet_uid = uid["fourCC"]
            .as_str()
            .filter(|value| value.len() == 4)
            .ok_or("Invalid WRC packet identifier.")?
            .to_owned();
        let headers = layout["header"]["channels"]
            .as_array()
            .ok_or("Missing WRC packet header.")?;
        let fields = packet["channels"]
            .as_array()
            .ok_or("Missing WRC packet fields.")?;
        let mut length = 0;
        let mut parsed = Vec::new();
        for id in headers.iter().chain(fields) {
            let id = id.as_str().ok_or("Invalid WRC channel identifier.")?;
            let channel = channels
                .get(id)
                .ok_or_else(|| format!("Unknown WRC channel {id}."))?;
            let kind = channel["type"].as_str().unwrap_or_default();
            let width = match kind {
                "boolean" | "int8" | "uint8" => 1,
                "int16" | "uint16" => 2,
                "int32" | "uint32" | "float32" | "fourcc" => 4,
                "int64" | "uint64" | "float64" => 8,
                _ => return Err(format!("Unknown WRC channel type {kind}.")),
            };
            parsed.push(Channel {
                id: id.into(),
                kind: kind.into(),
                offset: length,
                width,
                unit: channel["units"].as_str().unwrap_or_default().into(),
            });
            length += width;
        }
        if !parsed
            .iter()
            .any(|field| field.id == "packet_uid" && field.width == 4)
            || length > 8192
        {
            return Err("Unsupported WRC packet layout.".into());
        }
        Ok(Self {
            channels: parsed,
            length,
            packet_uid,
        })
    }

    fn decode(&self, packet: &[u8]) -> Option<Sample> {
        if packet.len() != self.length {
            return None;
        }
        let mut sample = Sample::default();
        let mut gear_indices = [None; 3];
        for channel in &self.channels {
            let bytes = &packet[channel.offset..channel.offset + channel.width];
            if channel.id == "packet_uid" && bytes != self.packet_uid.as_bytes() {
                return None;
            }
            if channel.kind == "fourcc" {
                if let Ok(value) = std::str::from_utf8(bytes) {
                    sample.metadata.insert(channel.id.clone(), value.into());
                }
                continue;
            }
            let value = match channel.kind.as_str() {
                "boolean" => f64::from(u8::from(bytes[0] != 0)),
                "int8" => f64::from(bytes[0] as i8),
                "uint8" => f64::from(bytes[0]),
                "int16" => f64::from(i16::from_le_bytes(bytes.try_into().ok()?)),
                "uint16" => f64::from(u16::from_le_bytes(bytes.try_into().ok()?)),
                "int32" => f64::from(i32::from_le_bytes(bytes.try_into().ok()?)),
                "uint32" => f64::from(u32::from_le_bytes(bytes.try_into().ok()?)),
                "int64" => i64::from_le_bytes(bytes.try_into().ok()?) as f64,
                "uint64" => u64::from_le_bytes(bytes.try_into().ok()?) as f64,
                "float32" => f64::from(f32::from_le_bytes(bytes.try_into().ok()?)),
                "float64" => f64::from_le_bytes(bytes.try_into().ok()?),
                _ => continue,
            };
            if !value.is_finite() {
                continue;
            }
            let input = value as f32;
            match channel.id.as_str() {
                "game_frame_count" => sample.sequence = value as u64,
                "vehicle_speed" => sample.speed_kmh = speed(input),
                "vehicle_engine_rpm_current" => sample.rpm = rpm(input),
                "vehicle_engine_rpm_max" => {
                    sample.max_rpm = rpm(input).filter(|value| *value >= 500)
                }
                "vehicle_gear_index" => gear_indices[0] = Some(value as i32),
                "vehicle_gear_index_neutral" => gear_indices[1] = Some(value as i32),
                "vehicle_gear_index_reverse" => gear_indices[2] = Some(value as i32),
                "vehicle_throttle" => {
                    sample.inputs.throttle = (0.0..=1.0).contains(&input).then_some(input)
                }
                "vehicle_brake" => {
                    sample.inputs.brake = (0.0..=1.0).contains(&input).then_some(input)
                }
                "vehicle_clutch" => {
                    sample.inputs.clutch = (0.0..=1.0).contains(&input).then_some(input)
                }
                "vehicle_steering" => {
                    sample.inputs.steering = (-1.0..=1.0).contains(&input).then_some(input)
                }
                "stage_current_time" => {
                    sample.extra.insert("Stage time (s)".into(), input);
                }
                "stage_current_distance" => {
                    sample.extra.insert("Stage distance (m)".into(), input);
                }
                "stage_length" => {
                    sample.extra.insert("Stage length (m)".into(), input);
                }
                _ => {}
            }
            sample.native_channels.push(NativeChannel {
                id: format!("wrc.{}", channel.id),
                label: channel.id.replace('_', " "),
                unit: channel.unit.clone(),
                value,
            });
        }
        if let [Some(current), Some(neutral), Some(reverse)] = gear_indices {
            sample.gear = if current == reverse {
                Some(-1)
            } else {
                gear(current - neutral)
            };
        }
        Some(sample)
    }
}

pub(in crate::telemetry) struct Receiver {
    directory: PathBuf,
    feed: Option<(Layout, UdpSocket)>,
    retry: Instant,
    error: String,
}

impl Receiver {
    pub(in crate::telemetry) fn new(documents: &Path) -> Self {
        Self {
            directory: directory(documents),
            feed: None,
            retry: Instant::now(),
            error: String::new(),
        }
    }

    pub(in crate::telemetry) fn read(&mut self, now: Instant) -> Result<Option<Sample>, &str> {
        if self.feed.is_none() && now >= self.retry {
            self.retry = now + Duration::from_secs(2);
            let open = || {
                let layout = Layout::load(&self.directory)?;
                let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 20778))
                    .map_err(|error| error.to_string())?;
                socket
                    .set_nonblocking(true)
                    .map_err(|error| error.to_string())?;
                Ok::<_, String>((layout, socket))
            };
            match open() {
                Ok(feed) => self.feed = Some(feed),
                Err(error) => self.error = error,
            }
        }
        let (layout, socket) = self.feed.as_ref().ok_or(self.error.as_str())?;
        let mut buffer = [0; 8193];
        let mut latest = None;
        for _ in 0..128 {
            let Ok((length, _)) = socket.recv_from(&mut buffer) else {
                break;
            };
            crate::telemetry::forward::send(&buffer[..length]);
            latest = layout.decode(&buffer[..length]).or(latest);
        }
        Ok(latest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn game_catalogue_controls_offsets_and_rejects_unknown_packet_ids() {
        let channels = json!({"versions":{"schema":1},"channels":[
            {"id":"vehicle_speed","type":"float32","units":"m/s"},
            {"id":"packet_uid","type":"fourcc"},
            {"id":"vehicle_engine_rpm_current","type":"float32","units":"RPM"},
            {"id":"vehicle_throttle","type":"float32"}
        ]});
        let packets =
            json!({"versions":{"schema":1},"packets":[{"id":"session_update","fourCC":"test"}]});
        let structure = json!({"versions":{"schema":1},"header":{"channels":["packet_uid"]},
            "packets":[{"id":"session_update","channels":["vehicle_throttle","vehicle_engine_rpm_current","vehicle_speed"]}]});
        let layout = Layout::from_json(&channels, &packets, &structure).unwrap();
        let mut packet = b"test".to_vec();
        for value in [0.5f32, 5400.0, 25.0] {
            packet.extend(value.to_le_bytes());
        }
        let sample = layout.decode(&packet).unwrap();
        assert_eq!(
            (sample.speed_kmh, sample.rpm, sample.inputs.throttle),
            (Some(90.0), Some(5400), Some(0.5))
        );
        assert_eq!(sample.native_channels.len(), 3);
        packet[0] = b'x';
        assert!(layout.decode(&packet).is_none());
    }

    #[test]
    fn setup_keeps_other_udp_targets_and_can_be_rerun() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let existing = json!({"structure":"app","ip":"127.0.0.1","port":3000});
        let path = directory(&root).join("config.json");
        crate::presets::atomic_save(
            &path,
            &serde_json::to_vec(&json!({"udp":{"packets":[existing.clone()]}})).unwrap(),
        )
        .unwrap();
        assert_eq!(configure(&root).unwrap(), path);
        assert!(configured(&root));
        assert_eq!(configure(&root).unwrap(), path);
        let settings = super::json(&path).unwrap();
        let entries = settings["udp"]["packets"].as_array().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0], existing);
        std::fs::remove_dir_all(root).unwrap();
    }
}
