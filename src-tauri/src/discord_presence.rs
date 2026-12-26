use crate::state::AppState;
use crate::telemetry::TelemetryStatus;
use discord_rich_presence::{
    activity::{Activity, Timestamps},
    DiscordIpc, DiscordIpcClient,
};
use std::sync::{atomic::Ordering, Arc, Weak};
use std::time::{Duration, Instant};

const APPLICATION_ID: &str = "1578444012996661476";
const POLL_INTERVAL: Duration = Duration::from_secs(2);
const CHANGE_INTERVAL: Duration = Duration::from_secs(4);
const REFRESH_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Clone, PartialEq, Eq)]
struct Session {
    game: String,
    state: &'static str,
    started_at: i64,
}

impl Session {
    fn activity(&self) -> Activity<'_> {
        Activity::new()
            .details(self.game.as_str())
            .state(self.state)
            .timestamps(Timestamps::new().start(self.started_at))
    }
}

pub(crate) fn start(state: &Arc<AppState>) {
    let state = Arc::downgrade(state);
    crate::spawn_named("discord", move || run(state));
}

fn run(state: Weak<AppState>) {
    let Some(app) = state.upgrade() else { return };
    let settings_root = app.documents.join("KimDog Controller");
    drop(app);
    let mut client = DiscordIpcClient::new(APPLICATION_ID);
    let mut connected = false;
    let mut session: Option<Session> = None;
    let mut sent: Option<Session> = None;
    let mut last_sent = None;

    while let Some(app) = state.upgrade() {
        if app.rgb_stop.load(Ordering::Acquire) {
            break;
        }
        let settings = crate::settings_sync::preferences(&settings_root);
        let next = if settings.discord_rich_presence && !settings.privacy_mode {
            let running = &app.presets.read().running_games;
            let telemetry = app.telemetry.read();
            let (game, activity) =
                activity_context(running, &telemetry, *app.discord_activity.read());
            let started_at = session
                .as_ref()
                .filter(|previous| previous.game == game)
                .map_or_else(
                    || chrono::Utc::now().timestamp(),
                    |previous| previous.started_at,
                );
            Some(Session {
                game: game.into(),
                state: activity,
                started_at,
            })
        } else {
            None
        };
        drop(app);
        session = next;

        if let Some(current) = session.as_ref() {
            if !connected {
                connected = client.connect().is_ok();
                if !connected {
                    let _ = client.close();
                }
            }
            let game_changed = sent
                .as_ref()
                .is_none_or(|previous| previous.game != current.game);
            let due = last_sent.is_none_or(|last: Instant| last.elapsed() >= REFRESH_INTERVAL);
            let state_changed = sent.as_ref() != Some(current)
                && last_sent.is_none_or(|last| last.elapsed() >= CHANGE_INTERVAL);
            if connected && (game_changed || due || state_changed) {
                if client.set_activity(current.activity()).is_ok() {
                    sent = Some(current.clone());
                    last_sent = Some(Instant::now());
                } else {
                    let _ = client.close();
                    connected = false;
                    sent = None;
                    last_sent = None;
                }
            }
        } else if connected {
            let _ = client.clear_activity();
            let _ = client.close();
            connected = false;
            sent = None;
            last_sent = None;
        }

        std::thread::sleep(POLL_INTERVAL);
    }
    if connected {
        let _ = client.clear_activity();
        let _ = client.close();
    }
}

fn choose_game<'a>(running: &'a [String], telemetry: &TelemetryStatus) -> Option<&'a str> {
    telemetry
        .active_game
        .as_ref()
        .and_then(|active| running.iter().find(|game| *game == active))
        .or_else(|| running.first())
        .map(String::as_str)
}

fn activity_context<'a>(
    running: &'a [String],
    telemetry: &TelemetryStatus,
    page: &'static str,
) -> (&'a str, &'static str) {
    choose_game(running, telemetry).map_or(("KimDog Controller", page), |game| {
        (game, describe(game, telemetry))
    })
}

pub(crate) fn page_activity(page: &str) -> &'static str {
    match page {
        "devices" => "Managing devices",
        "wheelbase" => "Tweaking wheelbase settings",
        "pedals" => "Tweaking pedal settings",
        "handbrake" => "Tweaking handbrake settings",
        "shifter" => "Tweaking shifter settings",
        "stalks" => "Tweaking indicator stalks",
        "mapping" => "Mapping controller buttons",
        "profiles" => "Managing presets",
        "steering-wheel" => "Setting up the steering wheel",
        "led-studio" => "Customising wheel lighting",
        "ambient" => "Customising ambient lighting",
        "games" => "Browsing supported games",
        "game-telemetry" => "Checking game telemetry",
        "debug" => "Checking diagnostics",
        "settings" => "Tweaking app settings",
        "setup" => "Setting up KimDog Controller",
        _ => "Idle",
    }
}

fn describe(game: &str, telemetry: &TelemetryStatus) -> &'static str {
    if !telemetry.connected || telemetry.active_game.as_deref() != Some(game) {
        return "In game";
    }
    let moving = telemetry.speed_kmh.is_some_and(|speed| speed >= 3.0);
    match game {
        "American Truck Simulator" | "Euro Truck Simulator 2" => {
            if moving {
                "Driving a truck"
            } else {
                "In the truck cab"
            }
        }
        "Farming Simulator 22" | "Farming Simulator 25" => {
            if moving {
                "Operating a farm vehicle"
            } else if telemetry.extra.get("In vehicle") == Some(&1.0) {
                "In a farm vehicle"
            } else {
                "On the farm"
            }
        }
        "Assetto Corsa Rally" | "DiRT Rally 2.0" => {
            if moving {
                "Driving a rally stage"
            } else {
                "In a rally session"
            }
        }
        _ if moving => "Driving",
        _ => "In a driving session",
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn uses_idle_page_only_when_no_game_is_running() {
        let telemetry = TelemetryStatus::default_status();
        assert_eq!(page_activity("overview"), "Idle");
        let page = page_activity("handbrake");
        assert_eq!(
            activity_context(&[], &telemetry, page),
            ("KimDog Controller", "Tweaking handbrake settings")
        );
        assert_eq!(
            activity_context(&["Assetto Corsa".into()], &telemetry, page),
            ("Assetto Corsa", "In game")
        );
    }

    use super::*;

    #[test]
    fn selects_the_telemetry_game_only_while_it_is_running() {
        let mut feed = TelemetryStatus::default_status();
        feed.active_game = Some("Farming Simulator 25".into());
        let games = vec!["Assetto Corsa".into(), "Farming Simulator 25".into()];
        assert_eq!(choose_game(&games, &feed), Some("Farming Simulator 25"));
        assert_eq!(choose_game(&games[..1], &feed), Some("Assetto Corsa"));
        assert_eq!(choose_game(&[], &feed), None);
    }

    #[test]
    fn exposes_activity_without_using_vehicle_or_location_metadata() {
        let mut feed = TelemetryStatus::default_status();
        feed.active_game = Some("Farming Simulator 25".into());
        feed.connected = true;
        feed.speed_kmh = Some(0.0);
        feed.extra.insert("In vehicle".into(), 1.0);
        feed.metadata.insert("Map".into(), "Private save".into());
        assert_eq!(describe("Farming Simulator 25", &feed), "In a farm vehicle");
        feed.speed_kmh = Some(35.0);
        assert_eq!(
            describe("Farming Simulator 25", &feed),
            "Operating a farm vehicle"
        );
        assert_eq!(describe("Assetto Corsa", &feed), "In game");
    }
}
