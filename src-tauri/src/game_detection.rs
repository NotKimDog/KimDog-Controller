use crate::{game_config, state::AppState};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

fn executable_key(name: &str) -> String {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let key = file.trim().to_lowercase();
    key.strip_suffix(".exe").unwrap_or(&key).to_owned()
}

fn game_running(game: &game_config::Game, processes: &HashSet<String>) -> bool {
    let executable = executable_key(&game.program);
    (!executable.is_empty() && processes.contains(&executable))
        || match game.name.as_str() {
            "Assetto Corsa" => processes.contains("acs") || processes.contains("acs_x86"),
            "RaceRoom Racing Experience" => processes.contains("rrre64"),
            "Farming Simulator 22" => processes.contains("farmingsimulator2022"),
            "Farming Simulator 25" => processes.contains("farmingsimulator2025"),
            _ => false,
        }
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
                        let name =
                            std::iter::once(executable_key(&process.name().to_string_lossy()));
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
                let running = config
                    .games
                    .into_iter()
                    .filter(|game| game_running(game, &processes))
                    .map(|game| game.name)
                    .collect();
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
