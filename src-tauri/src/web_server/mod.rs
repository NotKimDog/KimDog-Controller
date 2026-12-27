mod appearance;
pub mod control;
mod games;
pub mod visitors;

use crate::{state::AppState, telemetry::TelemetryStatus};
use parking_lot::{Condvar, Mutex};
use std::{
    collections::{HashMap, HashSet},
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream, UdpSocket},
    path::PathBuf,
    process::Command,
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ADDRESS: &str = "0.0.0.0:8765";
const MOBILE_DISCOVERY_ADDRESS: &str = "0.0.0.0:8766";
const MOBILE_DISCOVERY_REQUEST: &[u8] = b"KIMDOG_CONTROLLER_DISCOVER_V1";
const MOBILE_DISCOVERY_RESPONSE: &[u8] = b"KIMDOG_CONTROLLER_SERVER_V1:8765";
const MAX_CONNECTIONS: usize = 64;
const EVENT_POLL_INTERVAL: Duration = Duration::from_millis(4);
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(5);
/// With no game running there is nothing to hurry for.
const IDLE_POLL_INTERVAL: Duration = Duration::from_millis(100);
/// The most full snapshots a second any one listener is sent, however fast the game is.
const MOST_FULL_PER_SECOND: u32 = 60;
const CONTROL_PATH: &str = "/api/control/";
const CONTROL_BODY_LIMIT: usize = 1024;
const REQUEST_LINE_LIMIT: usize = 2048;
const REQUEST_HEADER_LIMIT: usize = 8192;
/// The dashboard on the KimDog website, which may read telemetry and nothing else.
const SITE_ORIGIN: &str = "https://kimdog-logistics.com";
const DASHBOARD: &str = include_str!("dashboard.html");
const GAME_ARTWORK: &str = include_str!("game-artwork.json");
const CONTROLLER_ICON: &[u8] = include_bytes!("controller-icon.png");

#[derive(serde::Serialize)]
struct Snapshot<'a> {
    schema_version: u32,
    timestamp_unix_ms: u128,
    telemetry: &'a TelemetryStatus,
    /// The last wheel button pressed, for a tablet that changes pages with one.
    press: Option<&'a crate::input::Press>,
}

/// What a driving dashboard draws and nothing else, a few hundred bytes a time. The full snapshot
/// carries every channel and setup note, which a small tablet cannot decode at game speed.
#[derive(serde::Serialize)]
struct SlimSnapshot<'a> {
    schema_version: u32,
    telemetry: SlimStatus<'a>,
    press: Option<&'a crate::input::Press>,
}

#[derive(serde::Serialize)]
struct SlimStatus<'a> {
    active_game: &'a Option<String>,
    connected: bool,
    feed_state: &'a crate::telemetry::FeedState,
    note: &'a str,
    rpm: Option<u32>,
    max_rpm: Option<u32>,
    speed_kmh: Option<f32>,
    gear: Option<i8>,
    inputs: &'a crate::telemetry::DriverInputs,
    alerts: &'a [String],
    #[cfg(windows)]
    drive: &'a crate::telemetry::DriveAids,
}

/// One update, in both sizes.
#[derive(Clone)]
struct Event {
    full: Arc<[u8]>,
    slim: Arc<[u8]>,
}

/// What a listener asked for in the address: `?slim=1` and `?hz=10`.
#[derive(Default, Debug, PartialEq)]
struct StreamOptions {
    slim: bool,
    /// The least time between updates. The newest one is always the one sent.
    gap: Duration,
}

fn stream_options(path: &str) -> StreamOptions {
    let mut options = StreamOptions::default();
    let query = path.split_once('?').map_or("", |(_, query)| query);
    for pair in query.split('&') {
        match pair.split_once('=') {
            Some(("slim", "1")) => options.slim = true,
            Some(("hz", value)) => {
                if let Ok(hz @ 1..=120) = value.parse::<u32>() {
                    options.gap = Duration::from_secs(1) / hz;
                }
            }
            _ => {}
        }
    }
    if !options.slim {
        options.gap = options
            .gap
            .max(Duration::from_secs(1) / MOST_FULL_PER_SECOND);
    }
    options
}

struct HttpRequest {
    /// Read only for device control, and only when small.
    body: Vec<u8>,
    token: Option<String>,
    method: String,
    path: String,
    origin: Option<String>,
    host: Option<String>,
    agent: String,
    has_body: bool,
}

#[derive(Default)]
struct EventHub {
    next_client_id: AtomicU64,
    inner: Mutex<EventHubInner>,
}

#[derive(Default)]
struct EventHubInner {
    clients: HashMap<u64, Arc<ClientQueue>>,
    latest: Option<Event>,
}

#[derive(Default)]
struct ClientQueue {
    latest: Mutex<Option<Event>>,
    ready: Condvar,
}

impl ClientQueue {
    fn publish(&self, event: Event) {
        *self.latest.lock() = Some(event);
        self.ready.notify_one();
    }

    fn receive(&self, timeout: Duration) -> Option<Event> {
        let mut latest = self.latest.lock();
        if latest.is_none() {
            self.ready.wait_for(&mut latest, timeout);
        }
        latest.take()
    }
}

impl EventHub {
    fn has_clients(&self) -> bool {
        !self.inner.lock().clients.is_empty()
    }

    fn subscribe(&self) -> (u64, Arc<ClientQueue>) {
        let id = self.next_client_id.fetch_add(1, Ordering::Relaxed);
        let client = Arc::new(ClientQueue::default());
        let mut inner = self.inner.lock();
        if let Some(latest) = &inner.latest {
            client.publish(latest.clone());
        }
        inner.clients.insert(id, client.clone());
        (id, client)
    }

    fn unsubscribe(&self, id: u64) {
        self.inner.lock().clients.remove(&id);
    }

    fn publish(&self, full: Vec<u8>, slim: Vec<u8>) {
        let event = Event {
            full: full.into(),
            slim: slim.into(),
        };
        let mut inner = self.inner.lock();
        inner.latest = Some(event.clone());
        for client in inner.clients.values() {
            client.publish(event.clone());
        }
    }
}

struct ConnectionGuard(Arc<AtomicUsize>);

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

fn snapshot_status(
    live: &TelemetryStatus,
    press: Option<&crate::input::Press>,
) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(&Snapshot {
        schema_version: 1,
        timestamp_unix_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
        telemetry: live,
        press,
    })
}

fn slim_status(
    live: &TelemetryStatus,
    press: Option<&crate::input::Press>,
) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(&SlimSnapshot {
        schema_version: 1,
        telemetry: SlimStatus {
            active_game: &live.active_game,
            connected: live.connected,
            feed_state: &live.feed_state,
            note: &live.note,
            rpm: live.rpm,
            max_rpm: live.max_rpm,
            speed_kmh: live.speed_kmh,
            gear: live.gear,
            inputs: &live.inputs,
            alerts: &live.alerts,
            #[cfg(windows)]
            drive: &live.drive,
        },
        press,
    })
}

pub fn start(
    state: Arc<AppState>,
    account: crate::account::Account,
    control: control::Control,
) -> std::io::Result<SocketAddr> {
    let listener = TcpListener::bind(ADDRESS)?;
    let address = listener.local_addr()?;
    start_mobile_discovery();
    start_adb_reverse_bridge();
    let hub = Arc::new(EventHub::default());
    let active_connections = Arc::new(AtomicUsize::new(0));

    let publisher_state = state.clone();
    let publisher_hub = hub.clone();
    thread::Builder::new()
        .name("telemetry-web-publisher".into())
        .spawn(move || publish_events(publisher_state, publisher_hub))?;

    thread::Builder::new()
        .name("telemetry-web-server".into())
        .spawn(move || {
            tracing::info!("Telemetry dashboard listening on http://{address}");
            for connection in listener.incoming() {
                let stream = match connection {
                    Ok(stream) => stream,
                    Err(error) => {
                        tracing::debug!("Telemetry web connection failed: {error}");
                        continue;
                    }
                };

                if active_connections
                    .try_update(Ordering::AcqRel, Ordering::Acquire, |active| {
                        (active < MAX_CONNECTIONS).then_some(active + 1)
                    })
                    .is_err()
                {
                    respond(
                        &stream,
                        "503 Service Unavailable",
                        "text/plain; charset=utf-8",
                        b"Dashboard is at its connection limit",
                        false,
                    );
                    continue;
                }

                let client_state = state.clone();
                let client_hub = hub.clone();
                let client_account = account.clone();
                let client_control = control.clone();
                let client_count = active_connections.clone();
                if let Err(error) = thread::Builder::new()
                    .name("telemetry-web-client".into())
                    .spawn(move || {
                        let _guard = ConnectionGuard(client_count);
                        serve(
                            stream,
                            client_state,
                            client_hub,
                            client_account,
                            client_control,
                        );
                    })
                {
                    active_connections.fetch_sub(1, Ordering::AcqRel);
                    tracing::debug!("Could not start telemetry web client: {error}");
                }
            }
        })?;

    Ok(address)
}

fn start_mobile_discovery() {
    let socket = match UdpSocket::bind(MOBILE_DISCOVERY_ADDRESS) {
        Ok(socket) => socket,
        Err(error) => {
            tracing::warn!("Mobile Wi-Fi discovery unavailable: {error}");
            return;
        }
    };
    let _ = socket.set_read_timeout(Some(Duration::from_secs(1)));
    let _ = socket.set_broadcast(true);
    thread::Builder::new()
        .name("mobile-wifi-discovery".into())
        .spawn(move || {
            let mut request = [0_u8; 64];
            loop {
                match socket.recv_from(&mut request) {
                    Ok((length, peer)) if &request[..length] == MOBILE_DISCOVERY_REQUEST => {
                        if let Err(error) = socket.send_to(MOBILE_DISCOVERY_RESPONSE, peer) {
                            tracing::debug!("Could not answer mobile discovery request: {error}");
                        }
                    }
                    Ok(_) => {}
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                        ) => {}
                    Err(error) => {
                        tracing::debug!("Mobile discovery receive failed: {error}");
                        thread::sleep(Duration::from_millis(250));
                    }
                }
            }
        })
        .ok();
}

/// Run adb without flashing a console window on Windows.
fn adb_command(adb: &std::path::Path) -> Command {
    let mut command = Command::new(adb);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn start_adb_reverse_bridge() {
    thread::Builder::new()
        .name("mobile-usb-bridge".into())
        .spawn(|| {
            let adb = find_adb_executable();
            let mut bridged = HashSet::new();
            loop {
                if let Some(adb) = &adb {
                    if let Ok(output) = adb_command(adb).args(["devices", "-l"]).output() {
                        if output.status.success() {
                            let mut connected = HashSet::new();
                            for line in String::from_utf8_lossy(&output.stdout).lines().skip(1) {
                                let mut fields = line.split_whitespace();
                                let Some(serial) = fields.next() else { continue };
                                if fields.next() != Some("device") {
                                    continue;
                                }
                                connected.insert(serial.to_owned());
                                if !bridged.contains(serial) {
                                    let result = adb_command(adb)
                                        .args(["-s", serial, "reverse", "tcp:8765", "tcp:8765"])
                                        .output();
                                    if result.as_ref().is_ok_and(|output| output.status.success())
                                        && bridged.insert(serial.to_owned())
                                    {
                                        tracing::info!("USB telemetry tunnel ready for Android device {serial}");
                                    }
                                }
                            }
                            bridged.retain(|serial| connected.contains(serial));
                        }
                    }
                }
                thread::sleep(Duration::from_secs(5));
            }
        })
        .ok();
}

fn find_adb_executable() -> Option<PathBuf> {
    let executable = if cfg!(windows) { "adb.exe" } else { "adb" };
    for variable in ["ANDROID_SDK_ROOT", "ANDROID_HOME"] {
        if let Some(sdk) = std::env::var_os(variable) {
            let candidate = PathBuf::from(sdk).join("platform-tools").join(executable);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        let candidate = PathBuf::from(local_app_data)
            .join("Android")
            .join("Sdk")
            .join("platform-tools")
            .join(executable);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Some(home) = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        let candidate = PathBuf::from(home)
            .join("Android")
            .join("Sdk")
            .join("platform-tools")
            .join(executable);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|path| path.join(executable))
        .find(|candidate| candidate.is_file())
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<Option<HttpRequest>> {
    let mut reader = BufReader::new(stream);
    let mut line = Vec::with_capacity(128);
    let mut total = 0;
    let mut method = String::new();
    let mut path = String::new();
    let mut origin = None;
    let mut host = None;
    let mut agent = String::new();
    let mut has_body = false;
    let mut length = 0;
    let mut token = None;
    let mut first_line = true;
    loop {
        line.clear();
        let count = reader.read_until(b'\n', &mut line)?;
        if count == 0 {
            return if first_line {
                Ok(None)
            } else {
                Err(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "Incomplete HTTP headers",
                ))
            };
        }
        total += count;
        if total > REQUEST_HEADER_LIMIT || (first_line && count > REQUEST_LINE_LIMIT) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "HTTP request headers are too large",
            ));
        }
        if first_line {
            let request_line = String::from_utf8_lossy(&line);
            let mut parts = request_line.split_whitespace();
            method = parts.next().unwrap_or_default().to_owned();
            path = parts.next().unwrap_or("/").to_owned();
            if method.is_empty() || parts.next().is_none() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "Malformed HTTP request line",
                ));
            }
            first_line = false;
            continue;
        }
        if line == b"\r\n" || line == b"\n" {
            break;
        }
        let header = String::from_utf8_lossy(&line);
        if let Some((name, value)) = header.split_once(':') {
            let value = value.trim();
            if name.eq_ignore_ascii_case("origin") {
                origin = Some(value.to_owned());
            } else if name.eq_ignore_ascii_case("host") {
                host = Some(value.to_owned());
            } else if name.eq_ignore_ascii_case("user-agent") {
                agent = value.to_owned();
            } else if name.eq_ignore_ascii_case("authorization") {
                token = value.strip_prefix("Bearer ").map(str::to_owned);
            } else if name.eq_ignore_ascii_case("content-length") {
                length = value.parse::<usize>().unwrap_or(1);
                has_body = length > 0;
            } else if name.eq_ignore_ascii_case("transfer-encoding") {
                has_body = true;
            }
        }
    }
    let mut body = Vec::new();
    if path.starts_with(CONTROL_PATH) && (1..=CONTROL_BODY_LIMIT).contains(&length) {
        body.resize(length, 0);
        std::io::Read::read_exact(&mut reader, &mut body)?;
    }
    Ok(Some(HttpRequest {
        body,
        token,
        method,
        path,
        origin,
        host,
        agent,
        has_body,
    }))
}

/// The account belongs to this PC, so only this PC (or a device on its USB cable, which arrives as
/// this PC) may sign it in or out. Phones on the network can still read the telemetry.
fn is_this_pc(peer: Option<std::net::SocketAddr>) -> bool {
    peer.is_some_and(|address| address.ip().is_loopback())
}

fn is_local_host(host: &str) -> bool {
    let host = if let Some(end) = host.find(']') {
        host.get(1..end).unwrap_or_default()
    } else if let Some((name, port)) = host.rsplit_once(':') {
        if port.bytes().all(|byte| byte.is_ascii_digit()) {
            name
        } else {
            host
        }
    } else {
        host
    };
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(std::net::IpAddr::V6(ip)) => {
            let first = ip.segments()[0];
            ip.is_loopback() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
        }
        Err(_) => false,
    }
}

fn serve(
    mut stream: TcpStream,
    state: Arc<AppState>,
    hub: Arc<EventHub>,
    account: crate::account::Account,
    control: control::Control,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_nodelay(true);

    let request = match read_request(&mut stream) {
        Ok(Some(request)) => request,
        Ok(None) => return,
        Err(_) => {
            respond(
                &stream,
                "400 Bad Request",
                "text/plain; charset=utf-8",
                b"Bad request",
                false,
            );
            return;
        }
    };
    let method = request.method.as_str();
    let requested_path = request.path.as_str();
    // A paired device says who it is on the requests it makes while in view.
    if let Some(token) = request.token.as_deref() {
        control.seen(token, &request.agent, is_this_pc(stream.peer_addr().ok()));
    }
    let cors = site_cors(&request);
    if method == "OPTIONS" && !cors.is_empty() {
        // Browsers ask first before a public page reaches a server on this PC.
        let header = format!(
            "HTTP/1.1 204 No Content\r\n{cors}Access-Control-Allow-Methods: GET\r\nAccess-Control-Allow-Private-Network: true\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let _ = stream.write_all(header.as_bytes());
        return;
    }
    if !matches!(method, "GET" | "HEAD" | "POST") {
        respond(
            &stream,
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            b"Read only",
            method == "HEAD",
        );
        return;
    }
    if requested_path.starts_with(CONTROL_PATH) {
        serve_control(&stream, &request, &state, &control);
        return;
    }
    if method == "POST" {
        let expected_origin = request.host.as_deref().map(|host| format!("http://{host}"));
        let same_origin = request
            .origin
            .as_deref()
            .zip(expected_origin.as_deref())
            .is_some_and(|(origin, expected)| origin.eq_ignore_ascii_case(expected));
        let local_host = request.host.as_deref().is_some_and(is_local_host);
        // Every POST here changes the account.
        let this_pc = is_this_pc(stream.peer_addr().ok());
        if !same_origin || !local_host || !this_pc || request.has_body {
            respond(
                &stream,
                "403 Forbidden",
                "text/plain; charset=utf-8",
                b"Request origin or body was rejected",
                false,
            );
            return;
        }
    }
    let head_only = method == "HEAD";
    let path = requested_path.split('?').next().unwrap_or("/");

    match path {
        "/" | "/index.html" => respond(
            &stream,
            "200 OK",
            "text/html; charset=utf-8",
            DASHBOARD.as_bytes(),
            head_only,
        ),
        "/game-artwork.json" => respond(
            &stream,
            "200 OK",
            "application/json; charset=utf-8",
            GAME_ARTWORK.as_bytes(),
            head_only,
        ),
        "/controller-icon.png" => {
            respond(&stream, "200 OK", "image/png", CONTROLLER_ICON, head_only)
        }
        "/api/telemetry" => match snapshot_status(&state.telemetry.read(), None) {
            Ok(body) => respond_with(
                &stream,
                "200 OK",
                "application/json; charset=utf-8",
                cors,
                &body,
                head_only,
            ),
            Err(error) => respond(
                &stream,
                "500 Internal Server Error",
                "text/plain; charset=utf-8",
                error.to_string().as_bytes(),
                head_only,
            ),
        },
        "/api/dashboards" if method == "GET" => respond(
            &stream,
            "200 OK",
            "application/json; charset=utf-8",
            &serde_json::to_vec(&crate::app::dashboards::read(
                &state.documents.join("KimDog Controller"),
            ))
            .unwrap_or_else(|_| b"[]".to_vec()),
            head_only,
        ),
        "/api/appearance" if method == "GET" => respond(
            &stream,
            "200 OK",
            "application/json; charset=utf-8",
            appearance::snapshot(&state).to_string().as_bytes(),
            false,
        ),
        "/api/devices" if method == "GET" => respond(
            &stream,
            "200 OK",
            "application/json; charset=utf-8",
            serde_json::json!({"devices": control::connected(&state)})
                .to_string()
                .as_bytes(),
            false,
        ),
        "/api/games" if method == "GET" => respond(
            &stream,
            "200 OK",
            "application/json; charset=utf-8",
            games::list(&state).to_string().as_bytes(),
            false,
        ),
        "/api/account/profile" if method == "GET" => {
            match tauri::async_runtime::block_on(account.profile()) {
                Ok(profile) => match serde_json::to_vec(&profile.map(|p| p.without_email())) {
                    Ok(body) => respond(
                        &stream,
                        "200 OK",
                        "application/json; charset=utf-8",
                        &body,
                        false,
                    ),
                    Err(_) => respond(
                        &stream,
                        "500 Internal Server Error",
                        "text/plain; charset=utf-8",
                        b"Could not encode account profile",
                        false,
                    ),
                },
                Err(error) => respond(
                    &stream,
                    "502 Bad Gateway",
                    "application/json; charset=utf-8",
                    &serde_json::json!({"error":error}).to_string().into_bytes(),
                    false,
                ),
            }
        }
        "/api/account/sign-in/start" if method == "POST" => match tauri::async_runtime::block_on(
            account.start_sign_in("web", "KimDog Controller Web Dashboard"),
        ) {
            Ok(challenge) => match serde_json::to_vec(&challenge) {
                Ok(body) => respond(
                    &stream,
                    "200 OK",
                    "application/json; charset=utf-8",
                    &body,
                    false,
                ),
                Err(_) => respond(
                    &stream,
                    "500 Internal Server Error",
                    "text/plain; charset=utf-8",
                    b"Could not encode sign-in challenge",
                    false,
                ),
            },
            Err(error) => respond(
                &stream,
                "400 Bad Request",
                "application/json; charset=utf-8",
                &serde_json::json!({"error":error}).to_string().into_bytes(),
                false,
            ),
        },
        "/api/account/sign-in/poll" if method == "POST" => {
            match tauri::async_runtime::block_on(account.poll_sign_in("web")) {
                Ok(poll) => match serde_json::to_vec(&poll.without_email()) {
                    Ok(body) => respond(
                        &stream,
                        "200 OK",
                        "application/json; charset=utf-8",
                        &body,
                        false,
                    ),
                    Err(_) => respond(
                        &stream,
                        "500 Internal Server Error",
                        "text/plain; charset=utf-8",
                        b"Could not encode sign-in status",
                        false,
                    ),
                },
                Err(error) => respond(
                    &stream,
                    "502 Bad Gateway",
                    "application/json; charset=utf-8",
                    &serde_json::json!({"error":error}).to_string().into_bytes(),
                    false,
                ),
            }
        }
        "/api/account/sign-in/cancel" if method == "POST" => {
            match tauri::async_runtime::block_on(account.cancel_sign_in("web")) {
                Ok(()) => respond(
                    &stream,
                    "204 No Content",
                    "application/json; charset=utf-8",
                    b"",
                    false,
                ),
                Err(error) => respond(
                    &stream,
                    "502 Bad Gateway",
                    "application/json; charset=utf-8",
                    &serde_json::json!({"error":error}).to_string().into_bytes(),
                    false,
                ),
            }
        }
        "/api/account/sign-out" if method == "POST" => {
            match tauri::async_runtime::block_on(account.sign_out()) {
                Ok(()) => respond(
                    &stream,
                    "204 No Content",
                    "application/json; charset=utf-8",
                    b"",
                    false,
                ),
                Err(error) => respond(
                    &stream,
                    "502 Bad Gateway",
                    "application/json; charset=utf-8",
                    &serde_json::json!({"error":error}).to_string().into_bytes(),
                    false,
                ),
            }
        }
        "/api/telemetry/events" if !head_only => {
            let visitor = stream
                .peer_addr()
                .ok()
                .and_then(|peer| visitors::describe(peer.ip(), &request.agent, requested_path));
            stream_events(stream, hub, cors, visitor, stream_options(requested_path))
        }
        "/api/telemetry/events" => respond(
            &stream,
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            b"Use GET for the telemetry event stream",
            true,
        ),
        _ => respond(
            &stream,
            "404 Not Found",
            "text/plain; charset=utf-8",
            b"Not found",
            head_only,
        ),
    }
}

/// The extra headers that let the website's page read a telemetry reply.
fn site_cors(request: &HttpRequest) -> &'static str {
    let telemetry = matches!(
        request.path.split('?').next(),
        Some("/api/telemetry" | "/api/telemetry/events")
    );
    let ours = request.origin.as_deref() == Some(SITE_ORIGIN)
        && request.host.as_deref().is_some_and(is_local_host);
    if telemetry && ours {
        "Access-Control-Allow-Origin: https://kimdog-logistics.com\r\nVary: Origin\r\n"
    } else {
        ""
    }
}

fn respond(stream: &TcpStream, status: &str, content_type: &str, body: &[u8], head_only: bool) {
    respond_with(stream, status, content_type, "", body, head_only);
}

fn respond_with(
    stream: &TcpStream,
    status: &str,
    content_type: &str,
    extra: &str,
    body: &[u8],
    head_only: bool,
) {
    let header = format!(
        "HTTP/1.1 {status}\r\n{extra}Content-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let mut stream = stream;
    let _ = stream.write_all(header.as_bytes());
    if !head_only {
        let _ = stream.write_all(body);
    }
}

/// The routes a paired device uses. A web page cannot reach them: it cannot send the token, and a
/// request from another site names that site as its origin.
fn serve_control(
    stream: &TcpStream,
    request: &HttpRequest,
    state: &AppState,
    control: &control::Control,
) {
    let answer = |status: &str, value: serde_json::Value| {
        respond(
            stream,
            status,
            "application/json; charset=utf-8",
            value.to_string().as_bytes(),
            false,
        );
    };
    let refuse = |(status, message): control::Refusal| {
        answer(status, serde_json::json!({ "error": message }));
    };
    let host = request.host.as_deref();
    let foreign = request.origin.as_deref().is_some_and(|origin| {
        host.is_none_or(|host| !origin.eq_ignore_ascii_case(&format!("http://{host}")))
    });
    if foreign || !host.is_some_and(is_local_host) {
        refuse(("403 Forbidden", "Request origin was rejected".into()));
        return;
    }
    let path = request.path.split('?').next().unwrap_or_default();
    let route = (request.method.as_str(), &path[CONTROL_PATH.len()..]);
    match route {
        ("GET", "status") => answer("200 OK", serde_json::json!({"enabled": control.enabled()})),
        ("POST", "pair") => {
            let code = serde_json::from_slice::<serde_json::Value>(&request.body)
                .ok()
                .and_then(|body| body["code"].as_str().map(str::to_owned))
                .unwrap_or_default();
            match control.pair(&code, &request.agent) {
                Ok(token) => answer("200 OK", serde_json::json!({ "token": token })),
                Err(refusal) => refuse(refusal),
            }
        }
        _ if !control.allows(request.token.as_deref()) => refuse((
            "401 Unauthorized",
            "Pair this device with your PC first.".into(),
        )),
        ("GET", "rig") => answer("200 OK", control::rig(state)),
        ("GET", "presets") => answer("200 OK", control::presets(state)),
        ("POST", "do") => match serde_json::from_slice(&request.body) {
            Ok(action) => match control::act(state, action) {
                Ok(()) => {
                    control.changed();
                    answer("200 OK", control::rig(state))
                }
                Err(refusal) => refuse(refusal),
            },
            Err(_) => refuse(("400 Bad Request", "That is not something to do.".into())),
        },
        _ => refuse(("404 Not Found", "Not found".into())),
    }
}

fn publish_events(state: Arc<AppState>, hub: Arc<EventHub>) {
    let mut last_key = None;
    let mut last_without_sequence: Option<Vec<u8>> = None;
    let mut last_fallback_check = Instant::now();

    loop {
        if !hub.has_clients() {
            thread::sleep(Duration::from_millis(100));
            continue;
        }

        let mut in_game = false;
        // Taken before the telemetry lock, so the two are never held together.
        let press = state.input.read().view.last_press.clone();
        let changed = {
            let live = state.telemetry.read();
            in_game |= live.connected;
            let key = (
                live.active_game.clone(),
                live.source_sequence,
                live.connected,
                live.feed_state,
                live.note.clone(),
                press.as_ref().map(|press| press.sequence),
            );
            let should_check_fallback = live.source_sequence.is_none()
                && last_fallback_check.elapsed() >= Duration::from_millis(16);
            let fallback = if should_check_fallback {
                last_fallback_check = Instant::now();
                match serde_json::to_vec(&*live) {
                    Ok(value) => Some(value),
                    Err(error) => {
                        tracing::debug!(
                            "Could not serialize telemetry for change detection: {error}"
                        );
                        None
                    }
                }
            } else {
                None
            };
            let changed = last_key.as_ref() != Some(&key)
                || fallback
                    .as_ref()
                    .is_some_and(|value| last_without_sequence.as_ref() != Some(value));
            if changed {
                last_key = Some(key);
                last_without_sequence = fallback;
                match snapshot_status(&live, press.as_ref())
                    .and_then(|full| Ok((full, slim_status(&live, press.as_ref())?)))
                {
                    Ok(bodies) => Some(bodies),
                    Err(error) => {
                        tracing::debug!("Could not serialize telemetry event: {error}");
                        None
                    }
                }
            } else {
                None
            }
        };

        if let Some((full, slim)) = changed {
            hub.publish(full, slim);
        }
        thread::sleep(if in_game {
            EVENT_POLL_INTERVAL
        } else {
            IDLE_POLL_INTERVAL
        });
    }
}

fn stream_events(
    mut stream: TcpStream,
    hub: Arc<EventHub>,
    cors: &str,
    visitor: Option<visitors::Visitor>,
    options: StreamOptions,
) {
    let _ = stream.set_read_timeout(None);
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_nodelay(true);
    let header = format!(
        "HTTP/1.1 200 OK\r\n{cors}Content-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-cache, no-transform\r\nX-Content-Type-Options: nosniff\r\nConnection: keep-alive\r\n\r\n"
    );
    if stream.write_all(header.as_bytes()).is_err() {
        return;
    }

    let (client_id, events) = hub.subscribe();
    if let Some(visitor) = visitor {
        visitors::arrived(client_id, visitor);
    }
    loop {
        match events.receive(HEARTBEAT_INTERVAL) {
            Some(update) => {
                let body = if options.slim {
                    update.slim
                } else {
                    update.full
                };
                let mut event = Vec::with_capacity(body.len() + 8);
                event.extend_from_slice(b"data: ");
                event.extend_from_slice(&body);
                event.extend_from_slice(b"\n\n");
                if stream.write_all(&event).is_err() {
                    break;
                }
                if !options.gap.is_zero() {
                    thread::sleep(options.gap);
                }
            }
            None => {
                if stream.write_all(b": keep-alive\n\n").is_err() {
                    break;
                }
            }
        }
    }
    hub.unsubscribe(client_id);
    visitors::left(client_id);
}

#[cfg(test)]
mod tests {
    use super::{is_this_pc, stream_options};
    use std::time::Duration;

    #[test]
    fn a_listener_can_ask_for_less() {
        let asked = stream_options("/api/telemetry/events?slim=1&hz=10");
        assert!(asked.slim);
        assert_eq!(asked.gap, Duration::from_millis(100));
        // Full snapshots are limited however they are asked for.
        let limit = Duration::from_secs(1) / 60;
        for path in [
            "/api/telemetry/events",
            "/api/telemetry/events?hz=0&slim=no",
            "/api/telemetry/events?hz=120",
        ] {
            let asked = stream_options(path);
            assert!(!asked.slim);
            assert_eq!(asked.gap, limit);
        }
        // The dashboard's few hundred bytes are not.
        assert_eq!(
            stream_options("/api/telemetry/events?slim=1").gap,
            Duration::ZERO
        );
    }

    #[test]
    fn only_this_pc_may_change_the_account() {
        assert!(is_this_pc("127.0.0.1:50000".parse().ok()));
        assert!(!is_this_pc("192.168.1.20:50000".parse().ok()));
        assert!(!is_this_pc(None));
    }
}
