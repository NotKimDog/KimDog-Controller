use crate::{games::config, state::AppState};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

fn executable_key(name: &str) -> String {
    let name = name.trim().trim_matches('"');
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let key = file.trim().to_lowercase();
    key.strip_suffix(".exe").unwrap_or(&key).to_owned()
}

fn game_running(game: &config::Game, processes: &HashSet<String>) -> bool {
    let executable = if game.program.trim().is_empty()
        && game
            .path
            .trim()
            .trim_matches('"')
            .to_ascii_lowercase()
            .ends_with(".exe")
    {
        executable_key(&game.path)
    } else {
        executable_key(&game.program)
    };
    (!executable.is_empty() && processes.contains(&executable))
        || match game.name.as_str() {
            "Assetto Corsa" => processes.contains("acs") || processes.contains("acs_x86"),
            "BeamNG.drive" => {
                processes.contains("beamng.drive.x64") || processes.contains("beamng.drive.x86")
            }
            "RaceRoom Racing Experience" => {
                processes.contains("rrre64") || processes.contains("rrre")
            }
            "Farming Simulator 15" => processes.contains("farmingsimulator2015"),
            "Farming Simulator 17" => processes.contains("farmingsimulator2017"),
            "Farming Simulator 19" => processes.contains("farmingsimulator2019"),
            "Farming Simulator 22" => processes.contains("farmingsimulator2022"),
            "Farming Simulator 25" => processes.contains("farmingsimulator2025"),
            _ => false,
        }
}

pub(crate) fn running_games(
    system: &mut System,
    games: Vec<config::Game>,
    documents: Option<&std::path::Path>,
) -> Vec<String> {
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet),
    );
    let processes: HashSet<_> = system
        .processes()
        .values()
        .flat_map(|process| {
            let name = std::iter::once(executable_key(&process.name().to_string_lossy()));
            let exe = process
                .exe()
                .and_then(|path| path.file_name())
                .map(|name| executable_key(&name.to_string_lossy()));
            // Wine can expose the launcher as the process name and the Windows executable as argv[0].
            let command = process
                .cmd()
                .first()
                .map(|arg| executable_key(&arg.to_string_lossy()));
            name.chain(exe).chain(command)
        })
        .collect();
    let custom = documents
        .map(crate::games::installations::custom_paths)
        .unwrap_or_default();
    let mut running: Vec<String> = games
        .into_iter()
        .filter(|game| {
            game_running(game, &processes)
                || custom
                    .get(&game.name)
                    .filter(|path| path.is_file())
                    .is_some_and(|path| {
                        processes.contains(&executable_key(&path.to_string_lossy()))
                    })
        })
        .map(|game| match game.name.trim() {
            config::CONTENT_MANAGER_NAME => config::ASSETTO_CORSA.to_owned(),
            name => name.to_owned(),
        })
        .collect();
    let mut seen = HashSet::new();
    running.retain(|name| seen.insert(name.clone()));
    running
}

/// The game started most recently comes first: it is the one being played.
fn newest_first(previous: &[String], running: Vec<String>) -> Vec<String> {
    let mut ordered: Vec<String> = running
        .iter()
        .filter(|game| !previous.contains(game))
        .cloned()
        .collect();
    ordered.extend(
        previous
            .iter()
            .filter(|game| running.contains(game))
            .cloned(),
    );
    ordered
}

/// Moves the wheel base to a newly started game's preset.
fn follow_game(app: &AppState, follow: &mut crate::presets::Follow) {
    let devices = app.devices.read().clone();
    let mut store = app.presets.write();
    let games = store.running_games.clone();
    let now = std::time::Instant::now();
    let Some(id) = store.preferences.follow_step(follow, &games, &devices, now) else {
        return;
    };
    let category = crate::presets::Category::Wheelbase;
    if store.preferences.manual_by_category.get(&category) == Some(&id) {
        return;
    }
    if let Err(error) = store.change(|preferences| {
        preferences.manual_by_category.insert(category, id);
        Ok(())
    }) {
        tracing::warn!("Follow game could not switch presets: {error}");
        *follow = Default::default();
    }
}

pub fn start(state: &Arc<AppState>, documents: PathBuf) {
    let state = Arc::downgrade(state);
    crate::spawn_named("game-detect", move || monitor(state, documents));
}

fn monitor(state: Weak<AppState>, documents: PathBuf) {
    let mut system = System::new();
    let mut previous_error = None;
    let mut follow = Default::default();
    loop {
        let Some(app) = state.upgrade() else { break };
        *app.devices.write() = crate::devices::scan_devices();
        crate::devices::settings::base_defaults_once(&app);
        match config::read(&documents) {
            Ok(config) => {
                previous_error = None;
                let running = running_games(&mut system, config.games, Some(&documents));
                let mut store = app.presets.write();
                store.running_games = newest_first(&store.running_games, running);
            }
            Err(error) => {
                if previous_error.as_ref() != Some(&error) {
                    tracing::warn!("game detection: {error}");
                    previous_error = Some(error);
                }
                app.presets.write().running_games.clear();
            }
        }
        follow_game(&app, &mut follow);
        drop(app);
        std::thread::sleep(Duration::from_secs(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_scan_detects_a_configured_running_executable() {
        let executable = std::env::current_exe().unwrap();
        let games = vec![config::Game {
            name: "Bus Bound".into(),
            program: executable.to_string_lossy().into_owned(),
            rank: 0,
            path: String::new(),
        }];
        let running = running_games(&mut System::new(), games, None);
        assert_eq!(running, ["Bus Bound"]);
        assert!(!crate::telemetry::supports_game(&running[0]));

        use crate::devices::{DeviceKind, DeviceSummary};
        use crate::presets::{Category, Preferences};
        let wheelbase = DeviceSummary {
            id: "test-r5".into(),
            name: "MOZA R5".into(),
            model: "R5".into(),
            manufacturer: "MOZA".into(),
            kind: DeviceKind::Wheelbase,
            connected: true,
            firmware: None,
            port: None,
        };
        let mut profile = crate::lighting::default_profiles().remove(0);
        profile.category = Category::Wheelbase;
        profile.id = "beamng-base".into();
        let prefs = Preferences {
            follow_game: true,
            assignments: [("Bus Bound".into(), profile.id.clone())].into(),
            custom_profiles: vec![profile],
            ..Preferences::default()
        };
        let followed = prefs.followed(Category::Wheelbase, &running, &[wheelbase]);
        assert_eq!(followed.unwrap().id, "beamng-base");
    }

    #[test]
    fn the_newest_game_is_listed_first_and_stays_there() {
        let list = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        let running: Vec<String> = list(&["ATS", "Assetto Corsa"]);
        let first = newest_first(&[], list(&["Assetto Corsa"]));
        let both = newest_first(&first, running.clone());
        assert_eq!(both, ["ATS", "Assetto Corsa"]);
        assert_eq!(newest_first(&both, running), both);
    }

    #[test]
    fn matches_configured_executables_and_assetto_corsa_alias() {
        let processes = [
            executable_key(r"C:\Games\Content Manager.EXE"),
            executable_key("/games/acs_x86.exe"),
        ]
        .into_iter()
        .collect();
        let game = |name: &str, program: &str| config::Game {
            name: name.into(),
            program: program.into(),
            rank: 0,
            path: String::new(),
        };
        assert!(game_running(
            &game("Assetto Corsa(CM)", "Content Manager.exe"),
            &processes
        ));
        assert!(game_running(
            &game("Assetto Corsa", "AssettoCorsa.exe"),
            &processes
        ));
        assert!(!game_running(
            &game("Euro Truck Simulator 2", "eurotrucks2.exe"),
            &processes
        ));
    }
}
