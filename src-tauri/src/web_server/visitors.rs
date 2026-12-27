//! Phones and tablets that have the dashboard open over Wi-Fi. They are known
//! by what their browser says, for as long as the page stays open.

use parking_lot::Mutex;
use std::net::{IpAddr, UdpSocket};

#[derive(Clone, Debug, serde::Serialize)]
pub struct Visitor {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub system: String,
    pub browser: &'static str,
    pub address: String,
}

/// One entry per open page.
static OPEN: Mutex<Vec<(u64, Visitor)>> = Mutex::new(Vec::new());

pub(super) fn arrived(page: u64, visitor: Visitor) {
    OPEN.lock().push((page, visitor));
}

pub(super) fn left(page: u64) {
    OPEN.lock().retain(|(open, _)| *open != page);
}

/// Each device once, however many pages it has open.
pub fn connected() -> Vec<Visitor> {
    let mut visitors: Vec<Visitor> = Vec::new();
    for (_, visitor) in OPEN.lock().iter() {
        if !visitors.iter().any(|known| known.id == visitor.id) {
            visitors.push(visitor.clone());
        }
    }
    visitors
}

/// The address to type into a phone on the same network.
pub fn lan_address() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    // Only picks the network card that would be used; nothing is sent.
    socket.connect("192.168.255.255:9").ok().or_else(|| {
        socket.set_broadcast(true).ok()?;
        socket.connect("255.255.255.255:9").ok()
    })?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then(|| format!("http://{ip}:8765"))
}

/// What opened the page, if it was a phone or tablet elsewhere on the network.
pub(super) fn describe(peer: IpAddr, agent: &str, path: &str) -> Option<Visitor> {
    // This PC, and a USB tunnel that looks like it, are not visitors.
    let IpAddr::V4(ip) = peer else {
        return None;
    };
    if !(ip.is_private() || ip.is_link_local()) {
        return None;
    }
    let query = path.split_once('?').map_or("", |(_, query)| query);
    let value = |name: &str| {
        query
            .split('&')
            .find_map(|part| part.strip_prefix(name)?.strip_prefix('='))
    };
    let touch = value("touch")
        .and_then(|points| points.parse::<u32>().ok())
        .unwrap_or(0);
    // The shorter side in CSS pixels; tablets start at 600.
    let narrow = value("screen")
        .and_then(|size| size.split_once('x'))
        .and_then(|(w, h)| Some(w.parse::<u32>().ok()?.min(h.parse().ok()?)));

    let android = agent.contains("Android");
    let iphone = agent.contains("iPhone");
    // An iPad says it is a Mac, but a Mac has no touch screen.
    let ipad = agent.contains("iPad") || (agent.contains("Macintosh") && touch > 1);
    if !(android || iphone || ipad) {
        return None;
    }

    let mut model = None;
    let mut system = if ipad { "iPadOS" } else { "iOS" }.to_string();
    if android {
        system = "Android".into();
        let inside = agent
            .split_once('(')
            .and_then(|(_, rest)| rest.split_once(')'))
            .map_or("", |(inside, _)| inside);
        let mut parts = inside.split(';').map(str::trim);
        let version = parts
            .find_map(|part| part.strip_prefix("Android "))
            .unwrap_or_default();
        let named = parts
            .next()
            .map(|part| part.split(" Build").next().unwrap_or(part))
            .filter(|part| {
                !part.is_empty()
                    && !matches!(*part, "Mobile" | "Tablet")
                    && !part.starts_with("rv:")
            });
        // "K" is Chrome hiding the model, and then the version is made up too.
        if named != Some("K") {
            model = named.map(str::to_string);
            if !version.is_empty() {
                system = format!("Android {version}");
            }
        }
    }
    let tablet =
        ipad || (android && narrow.map_or(!agent.contains("Mobile"), |narrow| narrow >= 600));
    let kind = if tablet { "Tablet" } else { "Phone" };
    let name = model.unwrap_or_else(|| match (ipad, iphone) {
        (true, _) => "iPad".into(),
        (_, true) => "iPhone".into(),
        _ => format!("Android {kind}"),
    });
    let browser = [
        ("SamsungBrowser", "Samsung Internet"),
        ("Edg", "Edge"),
        ("Firefox", "Firefox"),
        ("FxiOS", "Firefox"),
        ("Chrome", "Chrome"),
        ("CriOS", "Chrome"),
        ("Safari", "Safari"),
    ]
    .iter()
    .find(|(tag, _)| agent.contains(tag))
    .map_or("Unknown", |(_, name)| name);
    Some(Visitor {
        id: format!("wifi-{ip}"),
        name,
        kind,
        system,
        browser,
        address: ip.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "192.168.0.50";
    const CHROME: &str =
        "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 Chrome/140.0 Safari/537.36";

    fn seen(peer: &str, agent: &str, query: &str) -> Option<Visitor> {
        describe(
            peer.parse().unwrap(),
            agent,
            &format!("/api/telemetry/events?{query}"),
        )
    }

    #[test]
    fn phones_and_tablets_are_told_apart() {
        let tablet = seen(HOME, CHROME, "screen=1280x800&touch=5").unwrap();
        assert_eq!(
            (tablet.kind, tablet.name.as_str()),
            ("Tablet", "Android Tablet")
        );
        // Chrome's stand-in version is not repeated.
        assert_eq!(tablet.system, "Android");

        let phone = "Mozilla/5.0 (Linux; Android 14; SM-S918B) Chrome/140.0 Mobile Safari/537.36";
        let phone = seen(HOME, phone, "screen=360x780&touch=5").unwrap();
        assert_eq!((phone.kind, phone.name.as_str()), ("Phone", "SM-S918B"));
        assert_eq!(phone.system, "Android 14");

        let mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Version/17.0 Safari/605.1.15";
        assert_eq!(
            seen(HOME, mac, "screen=1024x1366&touch=5").unwrap().name,
            "iPad"
        );
        assert!(seen(HOME, mac, "screen=1512x982&touch=0").is_none());
    }

    #[test]
    fn this_pc_and_outsiders_are_not_listed() {
        assert!(seen("127.0.0.1", CHROME, "").is_none());
        assert!(seen("8.8.8.8", CHROME, "").is_none());
        assert!(seen(
            HOME,
            "Mozilla/5.0 (Windows NT 10.0) Chrome/140.0",
            "touch=10"
        )
        .is_none());
    }
}
