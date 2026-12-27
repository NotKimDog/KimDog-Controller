//! Reads which keys the truck games are set to, so buttons can follow them.
//!
//! The games keep this in each profile's `controls.sii`. The driver says which profile is
//! theirs; nothing is followed until they have. Files are only ever read here.

use super::sii;
use crate::input::Binding;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The id used here, the game's folder name, and its Steam number.
const GAMES: [(&str, &str, &str); 2] = [
    ("ats", "American Truck Simulator", "270880"),
    ("ets2", "Euro Truck Simulator 2", "227300"),
];

/// What a profile says about itself, to tell one from another.
#[derive(Clone, Default, PartialEq, Serialize)]
pub struct Profile {
    /// The profile's folder name, which is how it is remembered.
    id: String,
    name: String,
    company: String,
    truck: String,
    distance_km: u64,
    experience: u64,
    /// When the game last saved it, in milliseconds since 1970.
    played: u64,
    /// When their picture last changed, or 0 when the profile has none.
    picture: u64,
    #[serde(skip)]
    picture_file: PathBuf,
    #[serde(skip)]
    controls: PathBuf,
}

#[derive(Default)]
struct Game {
    profiles: Vec<Profile>,
    /// The chosen profile's file, when it is still there.
    file: Option<PathBuf>,
    saved: Option<SystemTime>,
    keys: HashMap<String, String>,
}

/// What the driver has said, kept on this PC.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Choices {
    /// Folders they pointed at, for when a game cannot be found by itself.
    folders: HashMap<String, PathBuf>,
    /// The profile they play, for each game.
    profiles: HashMap<String, String>,
}

#[derive(Default)]
struct Store {
    games: [Game; 2],
    choices: Choices,
    choices_file: PathBuf,
    documents: PathBuf,
}

static STORE: LazyLock<RwLock<Store>> = LazyLock::new(Default::default);

/// Profiles already read, so each is only unlocked again when the game saves it.
type Read = HashMap<PathBuf, (SystemTime, Profile)>;

#[derive(Serialize)]
pub struct GameKeys {
    id: &'static str,
    name: &'static str,
    /// Every profile found, the one played most recently first.
    profiles: Vec<Profile>,
    /// The profile the driver chose, when it is one of those.
    profile: Option<String>,
    file: Option<PathBuf>,
    /// When the game last saved the controls, in milliseconds since 1970.
    saved: Option<u64>,
    chosen_folder: Option<PathBuf>,
    keys: HashMap<String, String>,
}

/// Finds the games' settings and keeps watching them.
pub fn start(documents: PathBuf, choices_file: PathBuf) {
    {
        let mut store = STORE.write();
        store.choices = std::fs::read_to_string(&choices_file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        store.choices_file = choices_file;
        store.documents = documents;
    }
    crate::spawn_named("game-keys", || {
        let mut homes = Vec::new();
        let mut looked: Option<Instant> = None;
        let mut read = Read::new();
        loop {
            // Where the games live changes rarely; what is in the files can change any time.
            if looked.is_none_or(|at| at.elapsed() > Duration::from_secs(30)) {
                let documents = STORE.read().documents.clone();
                homes = game_folders(&documents);
                looked = Some(Instant::now());
            }
            refresh(&homes, &mut read);
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

fn refresh(homes: &[Vec<PathBuf>], read: &mut Read) {
    for (index, (id, _, _)) in GAMES.iter().enumerate() {
        let (folder, choice) = {
            let store = STORE.read();
            (
                store.choices.folders.get(*id).cloned(),
                store.choices.profiles.get(*id).cloned(),
            )
        };
        let folders = match folder {
            Some(folder) => files_under(&folder)
                .iter()
                .filter_map(|file| file.parent().map(Path::to_owned))
                .collect(),
            None => profile_folders(homes.get(index).map_or(&[][..], Vec::as_slice)),
        };
        let profiles = profiles_in(&folders, read);
        let file = profiles
            .iter()
            .find(|profile| Some(&profile.id) == choice.as_ref())
            .map(|profile| profile.controls.clone());
        let written = file.as_ref().and_then(|file| modified(file));
        {
            let store = STORE.read();
            let game = &store.games[index];
            if game.file == file && game.saved == written && game.profiles == profiles {
                continue;
            }
        }
        let keys = match &file {
            Some(file) => match std::fs::read(file).ok().and_then(|bytes| sii::open(&bytes)) {
                // The game may be writing it: try again on the next look.
                Some(bytes) => parse(&String::from_utf8_lossy(&bytes)),
                None => continue,
            },
            None => HashMap::new(),
        };
        // Half-written files have no keys. Keep what was there.
        if file.is_some() && keys.is_empty() {
            continue;
        }
        STORE.write().games[index] = Game {
            profiles,
            file,
            saved: written,
            keys,
        };
    }
}

pub fn status() -> Vec<GameKeys> {
    let store = STORE.read();
    GAMES
        .iter()
        .zip(&store.games)
        .map(|(&(id, name, _), game)| GameKeys {
            id,
            name,
            profiles: game.profiles.clone(),
            profile: store
                .choices
                .profiles
                .get(id)
                .filter(|choice| game.profiles.iter().any(|p| &p.id == *choice))
                .cloned(),
            file: game.file.clone(),
            saved: game.saved.map(millis),
            chosen_folder: store.choices.folders.get(id).cloned(),
            keys: game.keys.clone(),
        })
        .collect()
}

/// The driver's own picture for a profile, ready to show.
pub fn picture(id: &str, profile: &str) -> Option<String> {
    use base64::Engine;
    let index = GAMES.iter().position(|game| game.0 == id)?;
    let file = STORE.read().games[index]
        .profiles
        .iter()
        .find(|found| found.id == profile && found.picture > 0)?
        .picture_file
        .clone();
    let bytes = std::fs::read(file).ok()?;
    (bytes.len() <= 2 * 1024 * 1024).then(|| {
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        )
    })
}

/// Who the chosen profile drives for, when `name` is one of the truck games.
pub fn company(name: &str) -> Option<String> {
    let index = GAMES.iter().position(|game| game.1 == name)?;
    let store = STORE.read();
    let chosen = store.choices.profiles.get(GAMES[index].0)?;
    store.games[index]
        .profiles
        .iter()
        .find(|profile| &profile.id == chosen)
        .map(|profile| profile.company.trim().to_owned())
        .filter(|company| !company.is_empty())
}

/// Uses `folder` for one game, or goes back to finding it when there is none.
pub fn choose_folder(id: &str, folder: Option<PathBuf>) -> Result<(), String> {
    if let Some(folder) = &folder {
        if files_under(folder).is_empty() {
            return Err("There is no controls.sii in that folder. Choose the game's folder or its profiles folder.".into());
        }
    }
    change(id, |choices| {
        match folder {
            Some(folder) => choices.folders.insert(id.into(), folder),
            None => choices.folders.remove(id),
        };
    })
}

/// Follows this profile's keys for one game.
pub fn choose_profile(id: &str, profile: String) -> Result<(), String> {
    change(id, |choices| {
        choices.profiles.insert(id.into(), profile);
    })
}

fn change(id: &str, apply: impl FnOnce(&mut Choices)) -> Result<(), String> {
    let index = GAMES
        .iter()
        .position(|game| game.0 == id)
        .ok_or("Unknown game.")?;
    {
        let mut store = STORE.write();
        apply(&mut store.choices);
        let text = serde_json::to_string_pretty(&store.choices).map_err(|e| e.to_string())?;
        if let Some(parent) = store.choices_file.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&store.choices_file, text).map_err(|e| e.to_string())?;
        store.games[index] = Game::default();
    }
    let documents = STORE.read().documents.clone();
    refresh(&game_folders(&documents), &mut Read::new());
    Ok(())
}

/// Puts the game's own key on every button that follows it.
pub fn resolve(bindings: &mut [Binding], active: Option<&str>) {
    if bindings.iter().all(|binding| binding.action.is_empty()) {
        return;
    }
    let store = STORE.read();
    let [ats, ets2] = &store.games;
    let newest = if ets2.saved > ats.saved { ets2 } else { ats };
    let game = match active {
        Some(name) if name.contains("Euro Truck") => ets2,
        Some(name) if name.contains("American Truck") => ats,
        _ => newest,
    };
    apply(bindings, &game.keys);
}

fn apply(bindings: &mut [Binding], keys: &HashMap<String, String>) {
    // With no profile chosen, the key saved with the button is the best there is.
    if keys.is_empty() {
        return;
    }
    for binding in bindings {
        if !binding.action.is_empty() {
            // Unbound in the game means this sends nothing, not the old key.
            binding.key = keys.get(&binding.action).cloned().unwrap_or_default();
        }
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|data| data.modified()).ok()
}

fn millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

fn profile_folders(homes: &[PathBuf]) -> Vec<PathBuf> {
    homes
        .iter()
        .flat_map(|home| [home.join("profiles"), home.join("steam_profiles")])
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|folder| folder.is_dir())
        .collect()
}

/// One entry for each profile. The same one can have folders in several places (Steam Cloud
/// keeps the profile apart from its controls), so the newest of each file is taken.
fn profiles_in(folders: &[PathBuf], read: &mut Read) -> Vec<Profile> {
    let mut ids: HashMap<&str, Vec<&PathBuf>> = HashMap::new();
    for folder in folders {
        if let Some(id) = folder.file_name().and_then(|name| name.to_str()) {
            ids.entry(id).or_default().push(folder);
        }
    }
    let newest = |folders: &[&PathBuf], name: &str| {
        folders
            .iter()
            .filter_map(|folder| {
                let file = folder.join(name);
                Some((modified(&file)?, file))
            })
            .max()
    };
    let mut profiles: Vec<Profile> = ids
        .into_iter()
        .filter_map(|(id, folders)| {
            let (controls_saved, controls) = newest(&folders, "controls.sii")?;
            let mut profile = match newest(&folders, "profile.sii") {
                Some((saved, file)) => match read.get(&file) {
                    Some((at, profile)) if *at == saved => profile.clone(),
                    _ => {
                        let mut profile = std::fs::read(&file)
                            .ok()
                            .and_then(|bytes| sii::open(&bytes))
                            .map(|bytes| about(&String::from_utf8_lossy(&bytes)))
                            .unwrap_or_default();
                        if profile.played == 0 {
                            profile.played = millis(saved);
                        }
                        read.insert(file, (saved, profile.clone()));
                        profile
                    }
                },
                None => Profile {
                    played: millis(controls_saved),
                    ..Default::default()
                },
            };
            profile.id = id.into();
            if profile.name.is_empty() {
                profile.name = folder_name(id);
            }
            profile.controls = controls;
            if let Some((saved, file)) = newest(&folders, "online_avatar.png") {
                profile.picture = millis(saved);
                profile.picture_file = file;
            }
            Some(profile)
        })
        .collect();
    profiles.sort_by(|a, b| b.played.cmp(&a.played).then_with(|| a.name.cmp(&b.name)));
    profiles
}

/// Profile folders are the profile's name written in hexadecimal.
fn folder_name(folder: &str) -> String {
    let bytes: Option<Vec<u8>> = (folder.len().is_multiple_of(2) && folder.is_ascii())
        .then(|| {
            (0..folder.len())
                .step_by(2)
                .map(|at| u8::from_str_radix(&folder[at..at + 2], 16).ok())
                .collect()
        })
        .flatten();
    match bytes {
        Some(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        None => folder.into(),
    }
}

/// The parts of a `profile.sii` that tell profiles apart.
fn about(text: &str) -> Profile {
    let mut profile = Profile::default();
    for line in text.lines() {
        let Some((field, value)) = line.trim().split_once(": ") else {
            continue;
        };
        let number = || value.parse().unwrap_or(0);
        match field {
            "profile_name" => profile.name = unquote(value),
            "company_name" => profile.company = unquote(value),
            "brand" => profile.truck = truck_name(&unquote(value)),
            "cached_distance" => profile.distance_km = number(),
            "cached_experience" => profile.experience = number(),
            "save_time" => profile.played = number() * 1000,
            _ => {}
        }
    }
    profile
}

/// Text as the games write it: quoted when it has spaces, with other bytes as `\\xNN`.
fn unquote(value: &str) -> String {
    let inner = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(value);
    let mut bytes = Vec::new();
    let mut rest = inner.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        if first == b'\\' {
            if let Some(byte) = tail
                .strip_prefix(b"x")
                .and_then(|hex| std::str::from_utf8(hex.get(..2)?).ok())
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
            {
                bytes.push(byte);
                rest = &tail[3..];
                continue;
            }
            if let Some((&next, after)) = tail.split_first() {
                bytes.push(next);
                rest = after;
                continue;
            }
        }
        bytes.push(first);
        rest = tail;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `kenworth_t680` as people write it.
fn truck_name(brand: &str) -> String {
    brand
        .split(['_', '.', ' '])
        .filter(|word| !word.is_empty())
        .map(|word| {
            // Short or numbered words are model codes: T680, TGX, VNL.
            if word.len() <= 3 || word.bytes().any(|b| b.is_ascii_digit()) {
                word.to_ascii_uppercase()
            } else {
                word[..1].to_ascii_uppercase() + &word[1..]
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Every `controls.sii` in a folder the driver chose, however far up they pointed.
fn files_under(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut queue = vec![(folder.to_owned(), 0)];
    let mut visited = 0;
    while let Some((folder, depth)) = queue.pop() {
        visited += 1;
        // Someone may choose a whole drive.
        if visited > 400 {
            break;
        }
        let file = folder.join("controls.sii");
        if file.is_file() {
            found.push(file);
        }
        if depth < 3 {
            if let Ok(entries) = std::fs::read_dir(&folder) {
                queue.extend(
                    entries
                        .flatten()
                        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                        .map(|entry| (entry.path(), depth + 1)),
                );
            }
        }
    }
    found
}

/// Every folder each game might keep its profiles in.
fn game_folders(documents: &Path) -> Vec<Vec<PathBuf>> {
    let steam = steam_folder();
    let mut moved: [BTreeSet<PathBuf>; 2] = Default::default();
    let mut users = Vec::new();
    if let Some(steam) = &steam {
        for user in std::fs::read_dir(steam.join("userdata"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if let Ok(text) = std::fs::read_to_string(user.path().join("config/localconfig.vdf")) {
                for (index, (_, _, app)) in GAMES.iter().enumerate() {
                    moved[index]
                        .extend(launch_options(&text, app).iter().filter_map(|o| homedir(o)));
                }
            }
            users.push(user.path());
        }
    }
    GAMES
        .iter()
        .zip(moved)
        .map(|(&(_, name, app), moved)| {
            let mut folders: Vec<PathBuf> = moved.iter().map(|folder| folder.join(name)).collect();
            folders.push(documents.join(name));
            #[cfg(target_os = "linux")]
            if let Some(base) = directories::BaseDirs::new() {
                folders.push(base.data_dir().join(name));
            }
            // Steam Cloud profiles.
            folders.extend(users.iter().map(|user| user.join(app).join("remote")));
            folders
        })
        .collect()
}

#[cfg(windows)]
fn steam_folder() -> Option<PathBuf> {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};

    let mut text = [0u16; 520];
    let mut size = std::mem::size_of_val(&text) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Valve\\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    result.is_ok().then(|| {
        let length = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        PathBuf::from(String::from_utf16_lossy(&text[..length]))
    })
}

#[cfg(not(windows))]
fn steam_folder() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    [".local/share/Steam", ".steam/steam"]
        .iter()
        .map(|path| home.join(path))
        .find(|path| path.is_dir())
}

/// The launch options Steam has for one game. Nothing else in the file is kept.
fn launch_options(vdf: &str, app: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut blocks: Vec<String> = Vec::new();
    let mut key: Option<String> = None;
    let mut chars = vdf.chars();
    while let Some(c) = chars.next() {
        match c {
            '{' => blocks.push(key.take().unwrap_or_default()),
            '}' => {
                blocks.pop();
                key = None;
            }
            '"' => {
                let mut text = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => text.extend(chars.next()),
                        c => text.push(c),
                    }
                }
                match key.take() {
                    Some(name) => {
                        if name == "LaunchOptions" && blocks.last().is_some_and(|b| b == app) {
                            found.push(text);
                        }
                    }
                    None => key = Some(text),
                }
            }
            _ => {}
        }
    }
    found
}

/// The folder after `-homedir`, if the game is told to keep its files elsewhere.
fn homedir(options: &str) -> Option<PathBuf> {
    let after = options.split_once("-homedir")?.1.trim_start();
    let folder = match after.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next()?,
        None => after.split_whitespace().next()?,
    };
    (!folder.is_empty()).then(|| PathBuf::from(folder))
}

/// The keyboard key for each action in a `controls.sii`.
fn parse(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let line = &line[line.find("\"mix ")? + 5..];
            let (action, rest) = line.split_once(' ')?;
            let expression = rest.split('`').nth(1)?;
            Some((action.to_owned(), key_for(expression)?))
        })
        .collect()
}

/// The simplest way the keyboard does it: a key on its own, or else with Ctrl, Shift or Alt.
fn key_for(expression: &str) -> Option<String> {
    let mut held = None;
    let mut depth = 0;
    let mut start = 0;
    let ways = expression
        .char_indices()
        .chain([(expression.len(), '|')])
        .filter_map(|(at, c)| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                '|' if depth == 0 => {
                    let way = expression[start..at].trim();
                    start = at + 1;
                    return (!way.is_empty()).then_some(way);
                }
                _ => {}
            }
            None
        });
    for way in ways {
        if let Some(key) = plain_key(way) {
            return Some(key);
        }
        if let Some((modifier, rest)) = way
            .strip_prefix("modifier(")
            .and_then(|way| way.strip_suffix(')'))
            .and_then(|way| way.split_once(','))
        {
            if let Some(key) = plain_key(rest.trim()) {
                let with = match modifier.trim() {
                    "no_modifier" => return Some(key),
                    "ctrl_only" => "ControlLeft",
                    "shift_only" => "ShiftLeft",
                    "alt_only" => "AltLeft",
                    _ => continue,
                };
                held.get_or_insert(format!("{with}+{key}"));
            }
        }
    }
    held
}

fn plain_key(text: &str) -> Option<String> {
    key_code(text.strip_prefix("keyboard.")?.strip_suffix("?0")?)
}

/// The game's name for a key, as the code KimDog sends.
fn key_code(name: &str) -> Option<String> {
    let numbered = |prefix: &str, max: u8| {
        name.strip_prefix(prefix)
            .and_then(|n| n.parse::<u8>().ok())
            .filter(|n| *n <= max)
    };
    if name.len() == 1 && name.as_bytes()[0].is_ascii_lowercase() {
        return Some(format!("Key{}", name.to_ascii_uppercase()));
    }
    if let Some(n) = numbered("key", 9) {
        return Some(format!("Digit{n}"));
    }
    if let Some(n) = numbered("num", 9) {
        return Some(format!("Numpad{n}"));
    }
    if let Some(n) = numbered("f", 24) {
        return Some(format!("F{n}"));
    }
    Some(
        match name {
            "space" => "Space",
            "enter" => "Enter",
            "esc" => "Escape",
            "tab" => "Tab",
            "backspace" => "Backspace",
            "larrow" => "ArrowLeft",
            "rarrow" => "ArrowRight",
            "uarrow" => "ArrowUp",
            "darrow" => "ArrowDown",
            "lshift" => "ShiftLeft",
            "rshift" => "ShiftRight",
            "lctrl" => "ControlLeft",
            "rctrl" => "ControlRight",
            "lalt" => "AltLeft",
            "ralt" => "AltRight",
            "ins" => "Insert",
            "del" => "Delete",
            "home" => "Home",
            "end" => "End",
            "pgup" => "PageUp",
            "pgdn" => "PageDown",
            "numlock" => "NumLock",
            "numslash" => "NumpadDivide",
            "nummultiply" => "NumpadMultiply",
            "numperiod" => "NumpadDecimal",
            "numplus" => "NumpadAdd",
            "numminus" => "NumpadSubtract",
            "grave" => "Backquote",
            "semicolon" => "Semicolon",
            "apostrophe" => "Quote",
            "lbracket" => "BracketLeft",
            "rbracket" => "BracketRight",
            "bslash" => "Backslash",
            "slash" => "Slash",
            "comma" => "Comma",
            "period" => "Period",
            "equal" => "Equal",
            "minus" => "Minus",
            "caps" => "CapsLock",
            "scrollock" => "ScrollLock",
            "pause" => "Pause",
            _ => return None,
        }
        .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reads this PC's own game folders"]
    fn shows_what_is_found_on_this_pc() {
        let documents = PathBuf::from(std::env::var("USERPROFILE").unwrap()).join("Documents");
        refresh(&game_folders(&documents), &mut Read::new());
        for game in status() {
            println!("{}:", game.name);
            for p in &game.profiles {
                println!(
                    "  {} | {} | {} | {} km",
                    p.name, p.company, p.truck, p.distance_km
                );
            }
        }
    }

    #[test]
    fn reads_the_keys_a_truck_game_is_set_to() {
        let keys = parse(concat!(
            " config_lines[1]: \"mix horn `keyboard.h?0 | joy.b9?0 | semantical.horn?0`\"\n",
            " config_lines[2]: \"mix engine `keyboard.e?0 || long_press(joy.pov1_right?0) | semantical.engine?0`\"\n",
            " config_lines[3]: \"mix copy `modifier(ctrl_only, keyboard.c?0) || modifier(ctrl_only, keyboard.ins?0)`\"\n",
            " config_lines[4]: \"mix nxt_ctrl `modifier(no_modifier, keyboard.tab?0)`\"\n",
            " config_lines[5]: \"mix drive `semantical.drive?0`\"\n",
            " config_lines[6]: \"mix flasher4way `keyboard.f?0 || modifier(no_cstm_mod?0, long_press(joy.b11?0))`\"\n",
            " config_lines[7]: \"mix lookleft `keyboard.numslash?0`\"\n",
        ));
        assert_eq!(keys["horn"], "KeyH");
        assert_eq!(keys["engine"], "KeyE");
        assert_eq!(keys["copy"], "ControlLeft+KeyC");
        assert_eq!(keys["nxt_ctrl"], "Tab");
        assert_eq!(keys["flasher4way"], "KeyF");
        assert_eq!(keys["lookleft"], "NumpadDivide");
        assert!(!keys.contains_key("drive"));
        // Everything read must be something KimDog can press.
        for key in keys.values() {
            assert!(
                key.split('+').all(|k| crate::input::keycode(k).is_some()),
                "{key}"
            );
        }
    }

    #[test]
    fn finds_where_steam_was_told_to_keep_the_games_files() {
        let vdf = r#""Store" { "apps" {
            "270880" { "LastPlayed" "1" "LaunchOptions" "-homedir \"E:\\Trucking\" -nointro" }
            "227300" { "LaunchOptions" "-nointro -homedir D:\\Haul" }
            "10" { "LaunchOptions" "-homedir C:\\Other" }
        } }"#;
        let folder = |app| launch_options(vdf, app).iter().find_map(|o| homedir(o));
        assert_eq!(folder("270880"), Some(PathBuf::from("E:\\Trucking")));
        assert_eq!(folder("227300"), Some(PathBuf::from("D:\\Haul")));
        assert_eq!(launch_options(vdf, "400"), Vec::<String>::new());
    }

    #[test]
    fn a_following_button_takes_the_games_key() {
        let button = |action: &str| Binding {
            id: "1".into(),
            device: "d".into(),
            label: "Wheel".into(),
            button: 1,
            key: "KeyH".into(),
            mode: "Hold".into(),
            milliseconds: 90,
            virtual_button: None,
            name: String::new(),
            game: "trucks".into(),
            action: action.into(),
        };
        let profile = about(concat!(
            " company_name: \"Caf\\xc3\\xa9 Haulage\"\n brand: kenworth_t680\n",
            " profile_name: PROMODS\n cached_distance: 148804\n save_time: 5\n",
        ));
        assert_eq!(profile.name, "PROMODS");
        assert_eq!(profile.company, "Café Haulage");
        assert_eq!(profile.truck, "Kenworth T680");
        assert_eq!((profile.distance_km, profile.played), (148_804, 5000));
        let mut all = [button("horn"), button("airhorn"), button("")];
        let keys = HashMap::from([("horn".to_owned(), "KeyG".to_owned())]);
        apply(&mut all, &keys);
        assert_eq!(all.map(|b| b.key), ["KeyG", "", "KeyH"]);
        assert_eq!(folder_name("4D61726B"), "Mark");
    }
}
