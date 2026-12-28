//! Passes each UDP telemetry packet on to other programs, so one game can feed
//! KimDog, Pit House and a dashboard at once.
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The ports KimDog itself listens on: copying to one of these on this PC
/// would send the packet round in circles.
const OWN_PORTS: [u16; 9] = [4444, 4445, 4446, 5301, 5310, 9998, 20777, 20778, 29998];
const LIMIT: usize = 8;

/// Where the running game's packets are copied to.
static ACTIVE: parking_lot::Mutex<(String, Vec<SocketAddr>)> =
    parking_lot::const_mutex((String::new(), Vec::new()));

fn file(documents: &Path) -> PathBuf {
    documents.join("KimDog Controller/telemetry-forward.json")
}

fn load(documents: &Path) -> BTreeMap<String, Vec<String>> {
    std::fs::read(file(documents))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// A program that commonly wants the same telemetry.
#[derive(Debug, serde::Serialize)]
pub struct Program {
    pub name: &'static str,
    pub port: u16,
    /// What to set in that program.
    pub hint: String,
}

/// Every one gets a copy until you untick it: a packet sent to a program that
/// is not there goes nowhere.
pub fn programs(game: &str) -> Vec<Program> {
    let mut programs = Vec::new();
    // MOZA's published ports for the DiRT games.
    let pit_house = match game {
        "DiRT Rally 2.0" => Some(10790),
        "DiRT 4" => Some(10800),
        _ => None,
    };
    if let Some(port) = pit_house {
        programs.push(Program {
            name: "Moza Pit House",
            port,
            hint: "Already uses this port.".into(),
        });
    }
    // These two normally listen on the game's own port, which KimDog takes.
    for (name, port, setting) in [
        ("SimHub", 20779, "Game config > Game telemetry UDP port"),
        ("SIM Dashboard", 20780, "the server's listening port"),
    ] {
        programs.push(Program {
            name,
            port,
            hint: format!("Set {setting} to {port}."),
        });
    }
    programs
}

pub fn list(documents: &Path, game: &str) -> Vec<String> {
    load(documents).remove(game).unwrap_or_else(|| {
        programs(game)
            .iter()
            .map(|program| program.port.to_string())
            .collect()
    })
}

/// A port on this PC ("10790"), or an address and port on your network.
fn parse(entry: &str) -> Result<SocketAddr, String> {
    let entry = entry.trim();
    let address = entry
        .parse::<u16>()
        .map(|port| SocketAddrV4::new(Ipv4Addr::LOCALHOST, port))
        .or_else(|_| entry.parse::<SocketAddrV4>())
        .map_err(|_| format!("\"{entry}\" is not a port or an address like 192.168.1.20:4000."))?;
    let ip = *address.ip();
    if address.port() == 0 || !(ip.is_loopback() || ip.is_private() || ip.is_link_local()) {
        return Err(format!(
            "\"{entry}\" must be a port on this PC or your network."
        ));
    }
    // Only this PC can bind to its own addresses.
    let this_pc = ip.is_loopback() || UdpSocket::bind((IpAddr::V4(ip), 0)).is_ok();
    if this_pc && OWN_PORTS.contains(&address.port()) {
        return Err(format!(
            "KimDog Controller listens on port {} itself. Choose the other program's port.",
            address.port()
        ));
    }
    Ok(address.into())
}

pub fn save(documents: &Path, game: &str, entries: Vec<String>) -> Result<Vec<String>, String> {
    let mut kept: Vec<String> = Vec::new();
    let mut addresses = Vec::new();
    for entry in entries.iter().map(|entry| entry.trim()) {
        if entry.is_empty() {
            continue;
        }
        let address = parse(entry)?;
        if !addresses.contains(&address) {
            addresses.push(address);
            kept.push(entry.to_owned());
        }
    }
    if kept.len() > LIMIT {
        return Err(format!("Use no more than {LIMIT} destinations."));
    }
    let mut games = load(documents);
    // An empty list is remembered too, or the defaults would come back.
    games.insert(game.to_owned(), kept.clone());
    let bytes = serde_json::to_vec_pretty(&games).map_err(|error| error.to_string())?;
    crate::presets::atomic_save(&file(documents), &bytes).map_err(|error| error.to_string())?;
    let mut active = ACTIVE.lock();
    if active.0 == game {
        active.1 = addresses;
    }
    Ok(kept)
}

/// Keeps another program's port working when a game is moved to KimDog's.
pub fn add_port(documents: &Path, game: &str, port: u16) -> Result<(), String> {
    let mut entries = list(documents, game);
    entries.push(port.to_string());
    save(documents, game, entries).map(|_| ())
}

/// Loads the destinations for the game now being listened to.
pub fn activate(documents: &Path, game: Option<&str>) {
    let addresses = game.map_or_else(Vec::new, |game| {
        list(documents, game)
            .iter()
            .filter_map(|entry| parse(entry).ok())
            .collect()
    });
    *ACTIVE.lock() = (game.unwrap_or_default().to_owned(), addresses);
}

pub fn send(packet: &[u8]) {
    static SOCKET: OnceLock<Option<UdpSocket>> = OnceLock::new();
    let active = ACTIVE.lock();
    if active.1.is_empty() {
        return;
    }
    let socket = SOCKET.get_or_init(|| {
        UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
            .ok()
            .filter(|socket| socket.set_nonblocking(true).is_ok())
    });
    if let Some(socket) = socket {
        for address in &active.1 {
            // A program that is not listening is not our concern.
            let _ = socket.send_to(packet, address);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_packets_to_each_port_and_refuses_loops() {
        let folder = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let listener = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let port = listener.local_addr().unwrap().port().to_string();
        for bad in ["20777", "127.0.0.1:20777", "8.8.8.8:4000", "0", "moza"] {
            assert!(save(&folder, "Game", vec![bad.into()]).is_err(), "{bad}");
        }
        let saved = save(
            &folder,
            "Game",
            vec![port.clone(), port.clone(), "  ".into()],
        );
        assert_eq!(saved.unwrap(), [port.clone()]);
        activate(&folder, Some("Game"));
        send(b"packet");
        let mut buffer = [0; 16];
        let (length, _) = listener.recv_from(&mut buffer).unwrap();
        assert_eq!(&buffer[..length], b"packet");
        activate(&folder, None);
        assert!(ACTIVE.lock().1.is_empty());

        // Common programs are on until unticked, and stay off after that.
        assert_eq!(list(&folder, "DiRT Rally 2.0"), ["10790", "20779", "20780"]);
        add_port(&folder, "DiRT Rally 2.0", 10790).unwrap();
        assert_eq!(list(&folder, "DiRT Rally 2.0").len(), 3);
        save(&folder, "DiRT Rally 2.0", Vec::new()).unwrap();
        assert!(list(&folder, "DiRT Rally 2.0").is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
