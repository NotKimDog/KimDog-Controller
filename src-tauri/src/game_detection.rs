use crate::{game_config, state::AppState};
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

fn game_running(game: &game_config::Game, processes: &HashSet<String>) -> bool {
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
            "RaceRoom Racing Experience" => processes.contains("rrre64"),
            "Farming Simulator 22" => processes.contains("farmingsimulator2022"),
            "Farming Simulator 25" => processes.contains("farmingsimulator2025"),
            _ => false,
        }
}

pub(crate) fn running_games(
    system: &mut System,
    games: Vec<game_config::Game>,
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
        .map(crate::game_installations::custom_paths)
        .unwrap_or_default();
    games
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
        .map(|game| game.name)
        .collect()
}

pub fn start(state: &Arc<AppState>, documents: PathBuf) {
    let state = Arc::downgrade(state);
    std::thread::spawn(move || monitor(state, documents));
}

fn monitor(state: Weak<AppState>, documents: PathBuf) {
    let mut system = System::new();
    let mut previous_error = None;
    loop {
        let Some(app) = state.upgrade() else { break };
        *app.devices.write() = crate::devices::scan_devices();
        match game_config::read(&documents) {
            Ok(config) => {
                previous_error = None;
                let running = running_games(&mut system, config.games, Some(&documents));
                app.presets.write().running_games = running;
            }
            Err(error) => {
                if previous_error.as_ref() != Some(&error) {
                    tracing::warn!("game detection: {error}");
                    previous_error = Some(error);
                }
                app.presets.write().running_games.clear();
            }
        }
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
        let games = vec![game_config::Game {
            name: "BeamNG.drive".into(),
            program: executable.to_string_lossy().into_owned(),
            rank: 0,
            path: String::new(),
        }];
        let running = running_games(&mut System::new(), games, None);
        assert_eq!(running, ["BeamNG.drive"]);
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
            assignments: [("BeamNG.drive".into(), profile.id.clone())].into(),
            custom_profiles: vec![profile],
            ..Preferences::default()
        };
        assert_eq!(
            prefs
                .effective_for(Category::Wheelbase, &running, &[wheelbase])
                .as_deref(),
            Some("beamng-base")
        );
    }

    #[test]
    fn matches_configured_executables_and_assetto_corsa_alias() {
        let processes = [
            executable_key(r"C:\Games\Content Manager.EXE"),
            executable_key("/games/acs_x86.exe"),
        ]
        .into_iter()
        .collect();
        let game = |name: &str, program: &str| game_config::Game {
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
