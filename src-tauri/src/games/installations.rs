use crate::{games::config, state::AppState};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
    process::Command,
    sync::Arc,
};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tauri::State;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogueEntry {
    steam_app_id: Option<u32>,
}

#[derive(Serialize)]
pub struct Installed {
    pub(crate) name: String,
    pub(crate) executable: PathBuf,
    pub(crate) folder: PathBuf,
    pub(crate) can_launch: bool,
    custom_path: bool,
    /// The store it came from: "steam", "epic" or "xbox", where that can be told.
    pub(crate) store: Option<&'static str>,
    #[serde(skip)]
    steam: Option<(PathBuf, u32)>,
}

fn key(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

fn clean_path(value: &str) -> PathBuf {
    PathBuf::from(value.trim().trim_matches('"'))
}

fn executable_name(path: &Path) -> Option<String> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(key)
        .filter(|name| !name.is_empty())
}

fn find_executable(root: &Path, program: &Path) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    if !root.is_dir() {
        return None;
    }
    let is_target = |path: &Path| -> Option<PathBuf> {
        let canonical = path.canonicalize().ok()?;
        (canonical.starts_with(&root) && canonical.is_file()).then_some(canonical)
    };
    if program.is_relative()
        && program
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
    {
        if let Some(path) = is_target(&root.join(program)) {
            return Some(path);
        }
    }
    let name = executable_name(program)?;
    let mut pending = vec![(root.clone(), 0)];
    let mut inspected = 0;
    while let Some((folder, depth)) = pending.pop() {
        let Ok(entries) = fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            inspected += 1;
            if inspected > 8_000 {
                return None;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_file() && executable_name(&path).as_deref() == Some(&name) {
                if let Some(path) = is_target(&path) {
                    return Some(path);
                }
            } else if kind.is_dir() && depth < 5 {
                if let Ok(canonical) = path.canonicalize() {
                    if canonical == path && canonical.starts_with(&root) {
                        pending.push((canonical, depth + 1));
                    }
                }
            }
        }
    }
    None
}

// Steam stores the requested values as quoted KeyValues pairs.
fn vdf_values<'a>(text: &'a str, wanted: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |line| {
        let mut parts = line.trim().strip_prefix('"')?.splitn(4, '"');
        let field = parts.next()?;
        parts.next()?;
        let value = parts.next()?;
        field
            .eq_ignore_ascii_case(wanted)
            .then(|| value.replace("\\\\", "\\"))
    })
}

fn steam_roots(process_paths: &[PathBuf]) -> BTreeSet<PathBuf> {
    let mut roots: BTreeSet<_> = process_paths
        .iter()
        .filter(|path| {
            matches!(
                executable_name(path).as_deref(),
                Some("steam.exe" | "steam")
            )
        })
        .filter_map(|path| path.parent().map(Path::to_owned))
        .collect();
    #[cfg(windows)]
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(value) = std::env::var_os(var) {
            roots.insert(PathBuf::from(value).join("Steam"));
        }
    }
    #[cfg(target_os = "linux")]
    if let Some(home) = directories::BaseDirs::new() {
        roots.insert(home.home_dir().join(".local/share/Steam"));
        roots.insert(home.home_dir().join(".steam/steam"));
    }
    roots
}

fn steam_libraries(roots: &BTreeSet<PathBuf>) -> BTreeMap<PathBuf, PathBuf> {
    let mut libraries = BTreeMap::new();
    for root in roots {
        let client = if cfg!(windows) {
            root.join("steam.exe")
        } else {
            PathBuf::from("steam")
        };
        if cfg!(windows) && !client.is_file() {
            continue;
        }
        let folder = root.join("steamapps");
        if folder.is_dir() {
            libraries.insert(folder.clone(), client.clone());
        }
        if let Ok(vdf) = fs::read_to_string(folder.join("libraryfolders.vdf")) {
            libraries.extend(
                vdf_values(&vdf, "path")
                    .map(PathBuf::from)
                    .filter(|path| path.is_absolute())
                    .map(|path| (path.join("steamapps"), client.clone())),
            );
        }
    }
    libraries
}

fn manifest_install(library: &Path, id: u32) -> Option<PathBuf> {
    let manifest = fs::read_to_string(library.join(format!("appmanifest_{id}.acf"))).ok()?;
    let manifest_id: u32 = vdf_values(&manifest, "appid").next()?.parse().ok()?;
    let folder = PathBuf::from(vdf_values(&manifest, "installdir").next()?);
    if manifest_id != id
        || folder.components().count() != 1
        || !matches!(folder.components().next(), Some(Component::Normal(_)))
    {
        return None;
    }
    Some(library.join("common").join(folder))
}

fn make_entry(game: &str, executable: PathBuf, steam: Option<(PathBuf, u32)>) -> Option<Installed> {
    let folder = executable.parent()?.to_owned();
    let windows_exe = executable
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
    Some(Installed {
        name: game.into(),
        executable,
        folder,
        can_launch: cfg!(windows) || !windows_exe || steam.is_some(),
        custom_path: false,
        store: None,
        steam,
    })
}

/// A game Epic's launcher says it installed, from the launcher's own records.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EpicManifest {
    #[serde(default)]
    display_name: String,
    install_location: PathBuf,
    #[serde(default)]
    launch_executable: PathBuf,
}

fn epic_games() -> Vec<EpicManifest> {
    let Some(data) = std::env::var_os("ProgramData") else {
        return Vec::new();
    };
    let folder = PathBuf::from(data).join("Epic/EpicGamesLauncher/Data/Manifests");
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "item"))
        .filter_map(|entry| {
            serde_json::from_slice::<EpicManifest>(&fs::read(entry.path()).ok()?).ok()
        })
        .filter_map(|mut game| {
            game.install_location = game.install_location.canonicalize().ok()?;
            Some(game)
        })
        .collect()
}

/// A title as it can be compared with a folder's: letters and numbers only.
fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The folders the Xbox app has put games in, on whichever drives it uses.
fn xbox_games() -> Vec<PathBuf> {
    if !cfg!(windows) {
        return Vec::new();
    }
    ('C'..='Z')
        .filter_map(|drive| fs::read_dir(format!("{drive}:\\XboxGames")).ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect()
}

fn store_of(executable: &Path, epic: &[EpicManifest]) -> Option<&'static str> {
    let inside = |folder: &str| {
        executable.components().any(|part| {
            part.as_os_str()
                .to_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(folder))
        })
    };
    if inside("steamapps") {
        Some("steam")
    } else if inside("XboxGames") || inside("WindowsApps") {
        Some("xbox")
    } else if epic
        .iter()
        .any(|game| executable.starts_with(&game.install_location))
    {
        Some("epic")
    } else {
        None
    }
}

const PATHS_FILE: &str = "KimDog Controller/game-launch-paths.json";

pub(crate) fn custom_paths(documents: &Path) -> BTreeMap<String, PathBuf> {
    fs::read(documents.join(PATHS_FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn change_custom_path(documents: &Path, game: &str, path: Option<PathBuf>) -> Result<(), String> {
    static PATHS_LOCK: parking_lot::Mutex<()> = parking_lot::const_mutex(());
    let _lock = PATHS_LOCK.lock();
    if !config::read(documents)?
        .games
        .iter()
        .any(|entry| entry.name == game)
    {
        return Err("That game is missing from GameConfigInfo.xml.".into());
    }
    let mut paths = custom_paths(documents);
    if let Some(path) = path {
        let path = path
            .canonicalize()
            .map_err(|_| "The selected executable no longer exists.")?;
        if !path.is_file()
            || (cfg!(windows)
                && !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe")))
        {
            return Err("Choose the game's executable file.".into());
        }
        paths.insert(game.into(), path);
    } else {
        paths.remove(game);
    }
    let bytes = serde_json::to_vec_pretty(&paths).map_err(|error| error.to_string())?;
    crate::presets::atomic_save(&documents.join(PATHS_FILE), &bytes)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn pick_game_path(
    app: tauri::AppHandle,
    state: State<'_, Arc<AppState>>,
    game: String,
) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let documents = state.documents.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let picker = app
            .dialog()
            .file()
            .set_title(format!("Choose the executable for {}", game.trim()));
        let picker = if cfg!(windows) {
            picker.add_filter("Executable", &["exe"])
        } else {
            picker
        };
        let Some(chosen) = picker.blocking_pick_file() else {
            return Ok(false);
        };
        let path = chosen
            .into_path()
            .map_err(|_| "Choose a local game executable.")?;
        change_custom_path(&documents, &game, Some(path))?;
        Ok(true)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn clear_game_path(state: State<'_, Arc<AppState>>, game: String) -> Result<(), String> {
    let documents = state.documents.clone();
    tauri::async_runtime::spawn_blocking(move || change_custom_path(&documents, &game, None))
        .await
        .map_err(|error| error.to_string())?
}

pub(crate) fn discover(documents: &Path, only: Option<&str>) -> Result<Vec<Installed>, String> {
    let config = config::read(documents)?;
    let metadata: BTreeMap<String, CatalogueEntry> =
        serde_json::from_str(include_str!("../../../src/lib/game-artwork.json"))
            .map_err(|error| error.to_string())?;
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    let process_paths: Vec<_> = system
        .processes()
        .values()
        .filter_map(|process| process.exe().map(Path::to_owned))
        .collect();
    let libraries = steam_libraries(&steam_roots(&process_paths));
    let overrides = custom_paths(documents);
    let epic = epic_games();
    let xbox = xbox_games();

    let mut installed = Vec::new();
    for game in config
        .games
        .iter()
        .filter(|game| only.is_none_or(|name| name == game.name))
    {
        if let Some(path) = overrides.get(&game.name) {
            if let Some(mut custom) = make_entry(&game.name, path.clone(), None) {
                custom.custom_path = true;
                custom.can_launch &= path.is_file();
                installed.push(custom);
                continue;
            }
        }
        let program = clean_path(&game.program.replace('\\', "/"));
        let configured = clean_path(&game.path);
        let expected = executable_name(&program);
        let exact_path = |path: &Path| {
            (path.is_absolute() && path.is_file() && executable_name(path) == expected)
                .then(|| path.canonicalize().ok())
                .flatten()
        };
        let mut found = None;
        if let Some(path) = exact_path(&program)
            .or_else(|| exact_path(&configured))
            .or_else(|| {
                configured
                    .is_absolute()
                    .then(|| find_executable(&configured, &program))
                    .flatten()
            })
        {
            found = make_entry(&game.name, path, None);
        }
        if found.is_none() {
            if let Some(id) = metadata
                .get(game.name.trim())
                .and_then(|entry| entry.steam_app_id)
            {
                found = libraries.iter().find_map(|(library, client)| {
                    let location = manifest_install(library, id)?;
                    let path = find_executable(&location, &program)?;
                    make_entry(&game.name, path, Some((client.clone(), id)))
                });
            }
        }
        if found.is_none() && expected.is_some() {
            let title = plain(&game.name);
            // Only a folder that is plainly this game's is searched, so one look stays quick.
            found = epic
                .iter()
                .filter(|entry| {
                    plain(&entry.display_name) == title
                        || executable_name(&entry.launch_executable) == expected
                })
                .map(|entry| &entry.install_location)
                .chain(xbox.iter().filter(|folder| {
                    folder
                        .file_name()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| plain(name) == title)
                }))
                .find_map(|folder| {
                    make_entry(&game.name, find_executable(folder, &program)?, None)
                });
        }
        if found.is_none() && expected.is_some() {
            found = process_paths
                .iter()
                .find_map(|path| make_entry(&game.name, exact_path(path)?, None));
        }
        installed.extend(found);
    }
    for entry in &mut installed {
        entry.store = store_of(&entry.executable, &epic);
    }
    Ok(installed)
}

#[tauri::command]
pub async fn scan_installed_games(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<Installed>, String> {
    let documents = state.documents.clone();
    tauri::async_runtime::spawn_blocking(move || discover(&documents, None).map(as_one_game))
        .await
        .map_err(|error| error.to_string())?
}

/// Content Manager is a way into Assetto Corsa, not a second game.
fn as_one_game(mut installed: Vec<Installed>) -> Vec<Installed> {
    let has_game = installed
        .iter()
        .any(|entry| entry.name == config::ASSETTO_CORSA);
    installed.retain_mut(|entry| {
        if entry.name != config::CONTENT_MANAGER_NAME {
            return true;
        }
        entry.name = config::ASSETTO_CORSA.into();
        !has_game
    });
    installed
}

/// Assetto Corsa starts through Content Manager when that is installed, unless
/// you picked the game's file yourself.
fn launch_target(documents: &Path, game: &str) -> Result<Option<Installed>, String> {
    let own = discover(documents, Some(game))?.into_iter().next();
    if game != config::ASSETTO_CORSA || own.as_ref().is_some_and(|entry| entry.custom_path) {
        return Ok(own);
    }
    let manager = discover(documents, Some(config::CONTENT_MANAGER_NAME))?;
    Ok(manager.into_iter().next().or(own))
}

#[tauri::command]
pub async fn launch_installed_game(
    state: State<'_, Arc<AppState>>,
    game: String,
) -> Result<(), String> {
    if state
        .presets
        .read()
        .running_games
        .iter()
        .any(|running| running == game.trim())
    {
        return Err("This game is already running.".into());
    }
    let documents = state.documents.clone();
    tauri::async_runtime::spawn_blocking(move || launch(&documents, &game))
        .await
        .map_err(|error| error.to_string())?
}

/// Each installed game, and whether it can be started from here.
pub(crate) fn found(documents: &Path) -> Result<Vec<Installed>, String> {
    Ok(as_one_game(discover(documents, None)?))
}

pub(crate) fn launch(documents: &Path, game: &str) -> Result<(), String> {
    let target = launch_target(documents, game)?
        .ok_or("The game executable could not be found. Scan installed games again.")?;
    if !target.can_launch {
        return Err(
            "This Windows executable needs a detected Steam installation to launch on Linux."
                .into(),
        );
    }
    let mut command = if let Some((client, app_id)) = target.steam {
        let mut command = Command::new(client);
        command.arg("-applaunch").arg(app_id.to_string());
        command
    } else {
        let mut command = Command::new(&target.executable);
        command.current_dir(&target.folder);
        command
    };
    let mut child = command
        .spawn()
        .map_err(|error| format!("Could not launch {game}: {error}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_custom_executable_is_discovered_detected_and_cleared() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let config_dir = root.join("KimDog Controller");
        fs::create_dir_all(&config_dir).unwrap();
        let name = "KimDog executable fixture";
        fs::write(
            config_dir.join("GameConfigInfo.xml"),
            format!("<Game_Config><Game><name>{name}</name><rank>0</rank><program>kimdog-test-missing.exe</program></Game></Game_Config>"),
        )
        .unwrap();
        let executable = std::env::current_exe().unwrap();
        change_custom_path(&root, name, Some(executable.clone())).unwrap();
        let entry = discover(&root, Some(name)).unwrap().remove(0);
        assert_eq!(entry.executable, executable.canonicalize().unwrap());
        assert!(entry.can_launch && entry.custom_path);
        let running = |system: &mut System| {
            crate::games::detection::running_games(
                system,
                config::read(&root).unwrap().games,
                Some(&root),
            )
        };
        let mut system = System::new();
        assert_eq!(running(&mut system), [name]);
        change_custom_path(&root, name, None).unwrap();
        assert!(discover(&root, Some(name)).unwrap().is_empty());
        assert!(running(&mut system).is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn tells_which_store_a_game_came_from() {
        let epic = [EpicManifest {
            display_name: "Rally".into(),
            install_location: PathBuf::from("D:/Epic/Rally"),
            launch_executable: PathBuf::from("rally.exe"),
        }];
        for (path, store) in [
            ("E:/Library/SteamApps/common/Forza/forza.exe", Some("steam")),
            ("C:/XboxGames/Forza/Content/forza.exe", Some("xbox")),
            ("D:/Epic/Rally/rally.exe", Some("epic")),
            ("D:/Games/Rally/rally.exe", None),
        ] {
            assert_eq!(store_of(Path::new(path), &epic), store, "{path}");
        }
    }

    #[test]
    fn finds_a_nested_executable_in_steam_library_without_accepting_path_escape() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let game = root.join("common/Rally");
        let binary = game.join("acr/Binaries/Win64");
        fs::create_dir_all(&binary).unwrap();
        fs::write(binary.join("acr.exe"), b"fixture").unwrap();
        fs::write(
            root.join("appmanifest_3917090.acf"),
            "\"appid\" \"3917090\"\n\"installdir\" \"Rally\"",
        )
        .unwrap();
        assert_eq!(
            manifest_install(&root, 3917090).as_deref(),
            Some(game.as_path())
        );
        assert_eq!(
            find_executable(&game, Path::new("acr.exe")).unwrap(),
            binary.join("acr.exe").canonicalize().unwrap()
        );
        fs::write(
            root.join("appmanifest_3917090.acf"),
            "\"appid\" \"3917090\"\n\"installdir\" \"../Rally\"",
        )
        .unwrap();
        assert!(manifest_install(&root, 3917090).is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
