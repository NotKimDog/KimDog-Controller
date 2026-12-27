use crate::state::AppState;
use crate::telemetry::TelemetryStatus;
use discord_rich_presence::{
    activity::{Activity, Assets, Button, Timestamps},
    DiscordIpc, DiscordIpcClient,
};
use std::sync::{atomic::Ordering, Arc, Weak};
use std::time::{Duration, Instant};

const APPLICATION_ID: &str = "1578444012996661476";
const POLL_INTERVAL: Duration = Duration::from_secs(2);
const CHANGE_INTERVAL: Duration = Duration::from_secs(4);
const REFRESH_INTERVAL: Duration = Duration::from_secs(30);
const WEBSITE: &str = "https://kimdog-logistics.com/controller";
const COVERS: &str = include_str!("../web_server/game-artwork.json");

/// The picture of a game, from the same list the app shows covers from.
fn cover(game: &str) -> Option<String> {
    static LIST: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    LIST.get_or_init(|| serde_json::from_str(COVERS).unwrap_or_default())[game]["source"]
        .as_str()
        .map(str::to_owned)
}

#[derive(Clone, PartialEq, Eq)]
struct Session {
    game: String,
    details: String,
    /// The second line, when there is something to add.
    state: Option<String>,
    cover: Option<String>,
    started_at: i64,
}

impl Session {
    fn activity(&self) -> Activity<'_> {
        let mut activity = Activity::new()
            .details(self.details.as_str())
            .timestamps(Timestamps::new().start(self.started_at))
            .buttons(vec![Button::new("Get KimDog Controller", WEBSITE)]);
        if let Some(state) = &self.state {
            activity = activity.state(state.as_str());
        }
        match &self.cover {
            Some(cover) => activity.assets(
                Assets::new()
                    .large_image(cover.as_str())
                    .large_text(self.game.as_str()),
            ),
            None => activity,
        }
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
        let settings = crate::account::settings_sync::preferences(&settings_root);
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
            // In a truck game, who the chosen profile drives for.
            let company = crate::games::game_keys::company(game);
            let (details, state) = lines(game, activity, company);
            Some(Session {
                game: game.into(),
                details,
                state,
                cover: cover(game),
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

/// The lines under the app's name, which Discord already shows as the title. Out of a game
/// that is what is being done; in one, the game and how it is going.
fn lines(game: &str, activity: &str, company: Option<String>) -> (String, Option<String>) {
    if game == "KimDog Controller" {
        return (activity.into(), None);
    }
    let state = match company {
        Some(company) => format!("Driving for {company}"),
        None => activity.into(),
    };
    (game.into(), Some(state.chars().take(128).collect()))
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
        "ambient" => "Customising ambient lighting",
        "games" => "Browsing supported games",
        "game-telemetry" => "Checking game telemetry",
        "debug" => "Checking diagnostics",
        "settings" => "Tweaking app settings",
        "setup" => "Setting up KimDog Controller",
        _ => "At the rig",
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
        assert_eq!(page_activity("overview"), "At the rig");
        assert_eq!(
            lines("KimDog Controller", "At the rig", None),
            ("At the rig".into(), None)
        );
        assert_eq!(
            lines(
                "American Truck Simulator",
                "In game",
                Some("Armstrong Haulage".into())
            ),
            (
                "American Truck Simulator".into(),
                Some("Driving for Armstrong Haulage".into())
            )
        );
        assert_eq!(
            lines("Assetto Corsa", "Driving", None),
            ("Assetto Corsa".into(), Some("Driving".into()))
        );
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
    fn shows_a_game_cover_and_none_for_the_app_itself() {
        assert!(cover("Assetto Corsa").is_some_and(|url| url.starts_with("https://")));
        assert_eq!(cover("KimDog Controller"), None);
    }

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
