pub mod compatibility;
pub mod import;
pub mod moza;
use crate::lighting::{self, LightingProfile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Wheelbase,
    #[default]
    SteeringWheel,
    Pedals,
    Lighting,
    Meter,
    FarmingControlPanel,
    VibrationModule,
}

impl Category {
    pub const ALL: [Self; 7] = [
        Self::Wheelbase,
        Self::SteeringWheel,
        Self::Pedals,
        Self::Lighting,
        Self::Meter,
        Self::FarmingControlPanel,
        Self::VibrationModule,
    ];

    pub fn folder(self) -> &'static str {
        match self {
            Self::Wheelbase => "Wheel Base",
            Self::SteeringWheel => "Steering Wheel",
            Self::Pedals => "Pedals",
            Self::Lighting => "Lighting",
            Self::Meter => "Meter",
            Self::FarmingControlPanel => "Farming Control Panel",
            Self::VibrationModule => "Vibration Module",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub manual_profile: String,
    pub manual_by_category: BTreeMap<Category, String>,
    pub follow_game: bool,
    pub assignments: BTreeMap<String, String>,
    pub assignments_by_category: BTreeMap<Category, BTreeMap<String, String>>,
    pub custom_profiles: Vec<LightingProfile>,
    pub hidden_imports: std::collections::BTreeSet<String>,
    /// Starred preset names, so Follow game can prefer them.
    pub favourites: std::collections::BTreeSet<String>,
}

/// Why Follow game chose a preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Binding,
    Favourite,
    Moza,
}

#[derive(Debug, Serialize)]
pub struct Followed {
    pub id: String,
    pub game: String,
    pub reason: Reason,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            manual_profile: "default".into(),
            manual_by_category: BTreeMap::new(),
            follow_game: false,
            assignments: BTreeMap::new(),
            assignments_by_category: BTreeMap::new(),
            custom_profiles: Vec::new(),
            hidden_imports: Default::default(),
            favourites: Default::default(),
        }
    }
}

/// How long a game must be gone before Follow game treats it as closed.
const CLOSED_AFTER: Duration = Duration::from_secs(10);

/// What Follow game last switched the wheel base for.
#[derive(Default)]
pub struct Follow {
    last: Option<(String, String)>,
    missing_since: Option<Instant>,
}

impl Preferences {
    /// The preset to move the wheel base to, or nothing to leave it alone. It
    /// answers once when a game starts (or when what you bound or starred for
    /// it changes), so a preset you pick by hand stays, closing a game changes
    /// nothing, and a game that drops out for a moment is ignored.
    pub fn follow_step(
        &self,
        follow: &mut Follow,
        running_games: &[String],
        devices: &[crate::devices::DeviceSummary],
        now: Instant,
    ) -> Option<String> {
        if !self.follow_game {
            *follow = Follow::default();
            return None;
        }
        if let Some((game, _)) = &follow.last {
            if running_games.contains(game) {
                follow.missing_since = None;
            } else if now.duration_since(*follow.missing_since.get_or_insert(now)) < CLOSED_AFTER {
                return None;
            } else {
                *follow = Follow::default();
            }
        }
        // Compared without the preset in use, so a manual pick is not a change.
        let wanted = self.followed_with(Category::Wheelbase, running_games, devices, None)?;
        let seen = (wanted.game, wanted.id);
        if follow.last.as_ref() == Some(&seen) {
            return None;
        }
        follow.last = Some(seen);
        self.followed(Category::Wheelbase, running_games, devices)
            .map(|followed| followed.id)
    }

    pub fn profiles(&self) -> impl Iterator<Item = LightingProfile> + '_ {
        lighting::default_profiles()
            .into_iter()
            .chain(self.custom_profiles.iter().cloned())
    }

    pub fn contains(&self, id: &str) -> bool {
        matches!(id, "default" | "race" | "night" | "off")
            || self.custom_profiles.iter().any(|profile| profile.id == id)
    }

    pub fn is_available(&self, id: &str, devices: &[crate::devices::DeviceSummary]) -> bool {
        matches!(id, "default" | "race" | "night" | "off")
            || self.custom_profiles.iter().any(|profile| {
                profile.id == id && crate::presets::compatibility::matches(profile, devices)
            })
    }

    fn category_of(&self, id: &str) -> Option<Category> {
        if matches!(id, "default" | "race" | "night" | "off") {
            return Some(Category::SteeringWheel);
        }
        self.custom_profiles
            .iter()
            .find(|profile| profile.id == id)
            .map(|profile| profile.category)
    }

    pub fn select_manual(&mut self, id: String) {
        // Keep a pre-upgrade selection when selecting a preset from another category.
        if let Some(category) = self.category_of(&self.manual_profile) {
            self.manual_by_category
                .entry(category)
                .or_insert_with(|| self.manual_profile.clone());
        }
        if let Some(category) = self.category_of(&id) {
            self.manual_by_category.insert(category, id.clone());
        }
        self.manual_profile = id;
    }

    pub fn game_default(&self, category: Category, game: &str) -> Option<&String> {
        self.assignments_by_category
            .get(&category)
            .and_then(|assignments| assignments.get(game))
            .or_else(|| {
                self.assignments
                    .get(game)
                    .filter(|id| self.category_of(id) == Some(category))
            })
    }

    pub fn game_defaults(&self) -> BTreeMap<Category, BTreeMap<String, String>> {
        let mut categories = self.assignments_by_category.clone();
        for (game, id) in &self.assignments {
            if let Some(category) = self.category_of(id) {
                categories
                    .entry(category)
                    .or_default()
                    .entry(game.clone())
                    .or_insert_with(|| id.clone());
            }
        }
        categories
    }

    pub fn set_game_default(&mut self, category: Category, game: String, id: String) {
        if self
            .assignments
            .get(&game)
            .is_some_and(|previous| self.category_of(previous) == Some(category))
        {
            self.assignments.remove(&game);
        }
        self.assignments_by_category
            .entry(category)
            .or_default()
            .insert(game, id);
    }

    pub fn clear_game_defaults_for(&mut self, id: &str) {
        self.assignments.retain(|_, assigned| assigned != id);
        self.assignments_by_category.retain(|_, assignments| {
            assignments.retain(|_, assigned| assigned != id);
            !assignments.is_empty()
        });
    }

    pub fn effective_for(
        &self,
        category: Category,
        running_games: &[String],
        devices: &[crate::devices::DeviceSummary],
    ) -> Option<String> {
        let compatible =
            |id: &str| self.category_of(id) == Some(category) && self.is_available(id, devices);
        // The wheel base is switched once by `follow_step` instead, which
        // records the choice here.
        if category != Category::Wheelbase {
            if let Some(followed) = self.followed(category, running_games, devices) {
                return Some(followed.id);
            }
        }
        self.manual_by_category
            .get(&category)
            .filter(|id| compatible(id))
            .cloned()
            .or_else(|| compatible(&self.manual_profile).then(|| self.manual_profile.clone()))
    }

    /// The preset Follow game picks for a running game: your binding first. A
    /// wheel base also falls back to a favourite made for that game, then to
    /// Moza Racing's.
    pub fn followed(
        &self,
        category: Category,
        running_games: &[String],
        devices: &[crate::devices::DeviceSummary],
    ) -> Option<Followed> {
        let current = self.manual_by_category.get(&category);
        self.followed_with(category, running_games, devices, current)
    }

    fn followed_with(
        &self,
        category: Category,
        running_games: &[String],
        devices: &[crate::devices::DeviceSummary],
        current: Option<&String>,
    ) -> Option<Followed> {
        if !self.follow_game {
            return None;
        }
        let found = |id: &str, game: &str, reason| {
            Some(Followed {
                id: id.to_owned(),
                game: game.to_owned(),
                reason,
            })
        };
        for game in running_games {
            if let Some(id) = self.game_default(category, game).filter(|id| {
                self.category_of(id) == Some(category) && self.is_available(id, devices)
            }) {
                return found(id, game, Reason::Binding);
            }
        }
        if category != Category::Wheelbase {
            return None;
        }
        for game in running_games {
            let made: Vec<&LightingProfile> = self
                .custom_profiles
                .iter()
                .filter(|profile| {
                    profile.category == category
                        && profile
                            .moza
                            .as_ref()
                            .is_some_and(|preset| preset.made_for(game))
                        && crate::presets::compatibility::matches(profile, devices)
                })
                .collect();
            let official = |profile: &LightingProfile| {
                profile.automatic_import
                    && profile
                        .moza
                        .as_ref()
                        .is_some_and(|preset| !preset.unofficial())
            };
            // The one already in use wins, then your own, then by name.
            if let Some(profile) = made
                .iter()
                .filter(|profile| self.favourites.contains(profile.name.trim()))
                .min_by_key(|profile| {
                    (
                        current != Some(&profile.id),
                        official(profile),
                        profile.name.to_lowercase(),
                    )
                })
            {
                return found(&profile.id, game, Reason::Favourite);
            }
            // Several exist for popular games: prefer the one Moza calls
            // official, then the newest.
            if let Some(profile) =
                made.iter()
                    .filter(|profile| official(profile))
                    .max_by_key(|profile| {
                        (
                            profile.name.to_lowercase().contains("official"),
                            profile
                                .moza
                                .as_ref()
                                .map(|preset| preset.last_modified().to_owned()),
                            std::cmp::Reverse(profile.name.to_lowercase()),
                        )
                    })
            {
                return found(&profile.id, game, Reason::Moza);
            }
        }
        None
    }

    pub fn remember_active(
        &mut self,
        running_games: &[String],
        devices: &[crate::devices::DeviceSummary],
    ) {
        let active = self.effective_profile(running_games, devices);
        let by_category = Category::ALL
            .into_iter()
            .filter_map(|category| {
                self.effective_for(category, running_games, devices)
                    .map(|id| (category, id))
            })
            .collect::<Vec<_>>();
        if active != "default" {
            self.select_manual(active);
        }
        self.manual_by_category.extend(by_category);
    }

    pub fn effective_profile(
        &self,
        running_games: &[String],
        devices: &[crate::devices::DeviceSummary],
    ) -> String {
        if self.follow_game {
            let preferred = self.category_of(&self.manual_profile).unwrap_or_default();
            for game in running_games {
                let categories = std::iter::once(preferred).chain(
                    Category::ALL
                        .into_iter()
                        .filter(|category| *category != preferred),
                );
                if let Some(id) = categories
                    .filter_map(|category| self.game_default(category, game))
                    .find(|id| self.is_available(id, devices))
                {
                    return id.clone();
                }
            }
        }
        if self.is_available(&self.manual_profile, devices) {
            self.manual_profile.clone()
        } else {
            "default".into()
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let mut ids = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for profile in lighting::default_profiles()
            .iter()
            .chain(&self.custom_profiles)
        {
            if !ids.insert(profile.id.clone()) {
                return Err("Duplicate preset ID.".into());
            }
            if profile.name.trim().is_empty() || profile.name.chars().count() > 128 {
                return Err("Enter a preset name between 1 and 128 characters.".into());
            }
            if !names.insert(profile.name.trim().to_lowercase()) {
                return Err("A preset with that name already exists.".into());
            }
            if profile.brightness > 100 || lighting::parse_colour(&profile.colour).is_none() {
                return Err("Enter a brightness from 0 to 100 and a valid RGB colour.".into());
            }
        }
        Ok(())
    }
}

fn decode(bytes: &[u8]) -> Result<Preferences, String> {
    let ini = ini::Ini::load_from_str_opt(
        std::str::from_utf8(bytes).map_err(|error| error.to_string())?,
        ini::ParseOption {
            enabled_quote: false,
            ..Default::default()
        },
    )
    .map_err(|error| error.to_string())?;
    let mut prefs = Preferences::default();
    if let Some(general) = ini.section(Some("General")) {
        if let Some(profile) = general.get("manual_profile") {
            prefs.manual_profile = profile.to_owned();
        }
        if let Some(categories) = general.get("manual_by_category") {
            prefs.manual_by_category =
                serde_json::from_str(categories).map_err(|error| error.to_string())?;
        }
        if let Some(follow) = general.get("follow_game") {
            prefs.follow_game = follow.parse::<bool>().map_err(|error| error.to_string())?;
        }
        if let Some(hidden) = general.get("hidden_imports") {
            prefs.hidden_imports =
                serde_json::from_str(hidden).map_err(|error| error.to_string())?;
        }
        if let Some(names) = general.get("favourites") {
            prefs.favourites = serde_json::from_str(names).map_err(|error| error.to_string())?;
        }
        if let Some(categories) = general.get("game_defaults_by_category") {
            prefs.assignments_by_category =
                serde_json::from_str(categories).map_err(|error| error.to_string())?;
        }
        if let Some(assignments) = general.get("game_defaults") {
            prefs.assignments =
                serde_json::from_str(assignments).map_err(|error| error.to_string())?;
        }
    }
    for (section, properties) in ini.iter() {
        if let Some(id) = section.and_then(|section| section.strip_prefix("Preset:")) {
            let mut values = serde_json::Map::new();
            values.insert("id".into(), id.into());
            for (key, value) in properties.iter() {
                values.insert(
                    key.into(),
                    serde_json::from_str(value).map_err(|error| error.to_string())?,
                );
            }
            prefs
                .custom_profiles
                .push(serde_json::from_value(values.into()).map_err(|error| error.to_string())?);
        }
    }
    merge_content_manager(&mut prefs.assignments);
    prefs
        .assignments_by_category
        .values_mut()
        .for_each(merge_content_manager);
    prefs.validate()?;
    Ok(prefs)
}

fn merge_content_manager(assignments: &mut BTreeMap<String, String>) {
    if let Some(id) = assignments.remove(crate::games::config::CONTENT_MANAGER_NAME) {
        assignments
            .entry(crate::games::config::ASSETTO_CORSA.into())
            .or_insert(id);
    }
}

fn ini_bytes(ini: &ini::Ini) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    ini.write_to(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

fn encode_settings(prefs: &Preferences) -> Result<Vec<u8>, String> {
    let mut ini = ini::Ini::new();
    ini.with_section(Some("General"))
        .set("manual_profile", &prefs.manual_profile)
        .set(
            "manual_by_category",
            serde_json::to_string(&prefs.manual_by_category).map_err(|error| error.to_string())?,
        )
        .set("follow_game", prefs.follow_game.to_string())
        .set(
            "hidden_imports",
            serde_json::to_string(&prefs.hidden_imports).map_err(|error| error.to_string())?,
        )
        .set(
            "favourites",
            serde_json::to_string(&prefs.favourites).map_err(|error| error.to_string())?,
        )
        .set(
            "game_defaults_by_category",
            serde_json::to_string(&prefs.assignments_by_category)
                .map_err(|error| error.to_string())?,
        )
        .set(
            "game_defaults",
            serde_json::to_string(&prefs.assignments).map_err(|error| error.to_string())?,
        );
    ini_bytes(&ini)
}

fn encode_profile(profile: &LightingProfile) -> Result<Vec<u8>, String> {
    let mut ini = ini::Ini::new();
    let value = serde_json::to_value(profile).map_err(|error| error.to_string())?;
    let mut section = ini.with_section(Some(format!("Preset:{}", profile.id)));
    if let Some(values) = value.as_object() {
        for (key, value) in values {
            if key != "id" {
                section.set(key, value.to_string());
            }
        }
    }
    ini_bytes(&ini)
}

pub(crate) fn atomic_save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        io::Write::write_all(&mut file, bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}

pub struct Store {
    pub preferences: Preferences,
    pub running_games: Vec<String>,
    path: PathBuf,
    load_error: Option<String>,
}

impl Store {
    pub fn open(path: PathBuf, legacy: &Path) -> Self {
        let mut store = Self {
            preferences: Preferences::default(),
            running_games: Vec::new(),
            path,
            load_error: None,
        };
        match std::fs::read(&store.path) {
            Ok(bytes) => {
                let loaded = decode(&bytes);
                match loaded {
                    Ok(prefs) => store.preferences = prefs,
                    Err(error) => {
                        store.load_error = Some(format!("Could not read saved presets: {error}"))
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if let Ok(id) = std::fs::read_to_string(legacy) {
                    store.preferences.manual_profile = id.trim().to_owned();
                }
            }
            Err(error) => store.load_error = Some(format!("Could not open saved presets: {error}")),
        }
        if let Err(error) = store.load_profiles() {
            store.load_error = Some(error);
        }
        store
    }

    fn load_profiles(&mut self) -> Result<(), String> {
        let Some(folder) = self.path.parent() else {
            return Ok(());
        };
        let mut paths = Vec::new();
        for directory in std::iter::once(folder.to_path_buf())
            .chain(Category::ALL.map(|category| folder.join(category.folder())))
        {
            let entries = match std::fs::read_dir(&directory) {
                Ok(entries) => entries,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => {
                    return Err(format!("Could not open {}: {error}", directory.display()))
                }
            };
            for entry in entries {
                let entry = entry.map_err(|error| error.to_string())?;
                if entry
                    .file_type()
                    .map_err(|error| error.to_string())?
                    .is_file()
                {
                    paths.push(entry.path());
                }
            }
        }
        let mut current = self.preferences.clone();
        for path in paths {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let Some(id) = name
                .strip_prefix("preset-")
                .and_then(|name| name.strip_suffix(".ini"))
            else {
                continue;
            };
            let data = std::fs::read(&path).map_err(|error| format!("{name}: {error}"))?;
            let mut data = decode(&data).map_err(|error| format!("{name}: {error}"))?;
            if data.custom_profiles.len() != 1 || data.custom_profiles[0].id != id {
                return Err(format!("Preset ID does not match {name}."));
            }
            current.custom_profiles.append(&mut data.custom_profiles);
        }
        current.validate()?;
        current
            .custom_profiles
            .sort_by_key(|profile| profile.name.to_lowercase());
        self.preferences = current;
        Ok(())
    }

    fn profile_path(&self, profile: &LightingProfile) -> PathBuf {
        let filename = format!("preset-{}.ini", profile.id);
        let root = self.path.with_file_name(&filename);
        let folder = root.parent().expect("preset settings has a parent");
        if let Some(existing) = std::iter::once(root.clone())
            .chain(Category::ALL.map(|category| folder.join(category.folder()).join(&filename)))
            .find(|path| path.is_file())
        {
            existing
        } else {
            folder.join(profile.category.folder()).join(filename)
        }
    }

    pub fn add_automatic_import(&mut self, mut profile: LightingProfile) -> Result<bool, String> {
        if let Some(error) = self.error() {
            return Err(error);
        }
        if self.preferences.contains(&profile.id)
            || self.preferences.hidden_imports.contains(&profile.id)
        {
            return Ok(false);
        }

        let names: std::collections::HashSet<_> = lighting::default_profiles()
            .iter()
            .chain(&self.preferences.custom_profiles)
            .map(|profile| profile.name.trim().to_lowercase())
            .collect();
        if names.contains(&profile.name.to_lowercase()) {
            let original = profile.name.clone();
            for suffix in 2.. {
                let marker = format!(" ({suffix})");
                profile.name = original
                    .chars()
                    .take(128 - marker.len())
                    .collect::<String>()
                    + &marker;
                if !names.contains(&profile.name.to_lowercase()) {
                    break;
                }
            }
        }
        let path = self.profile_path(&profile);
        if path.exists() {
            return Ok(false);
        }
        atomic_save(&path, &encode_profile(&profile)?)
            .map_err(|error| format!("Could not create {}: {error}", path.display()))?;
        self.preferences.custom_profiles.push(profile);
        Ok(true)
    }

    pub fn error(&self) -> Option<String> {
        self.load_error.clone()
    }

    pub fn change(
        &mut self,
        edit: impl FnOnce(&mut Preferences) -> Result<(), String>,
    ) -> Result<(), String> {
        if let Some(error) = self.error() {
            return Err(error);
        }

        let mut next = self.preferences.clone();
        edit(&mut next)?;
        next.validate()?;
        let settings = encode_settings(&next)?;
        let old_settings = encode_settings(&self.preferences)?;
        let previous: std::collections::HashMap<_, _> = self
            .preferences
            .custom_profiles
            .iter()
            .map(|profile| (profile.id.as_str(), profile))
            .collect();
        for profile in &next.custom_profiles {
            let old = previous.get(profile.id.as_str()).copied();
            if old == Some(profile) {
                continue;
            }
            let bytes = encode_profile(profile)?;
            let old = old.map(encode_profile).transpose()?;

            let path = self.profile_path(profile);
            atomic_save(&path, &bytes)
                .map_err(|error| format!("Could not save preset: {error}"))?;
            if let Err(error) = atomic_save(&self.path, &settings) {
                let rollback = match old {
                    Some(bytes) => atomic_save(&path, &bytes),
                    None => std::fs::remove_file(&path),
                };
                return Err(match rollback {
                    Ok(()) => format!("Could not save preset settings: {error}"),
                    Err(rollback) => format!("Could not save preset settings: {error}. Could not restore the preset file: {rollback}"),
                });
            }
            self.preferences = next;
            return Ok(());
        }

        atomic_save(&self.path, &settings)
            .map_err(|error| format!("Could not save preset settings: {error}"))?;
        if let Some(removed) = self.preferences.custom_profiles.iter().find(|old| {
            !next
                .custom_profiles
                .iter()
                .any(|profile| profile.id == old.id)
        }) {
            let path = self.profile_path(removed);
            if let Err(error) = std::fs::remove_file(path) {
                if error.kind() != io::ErrorKind::NotFound {
                    return match atomic_save(&self.path, &old_settings) {
                        Ok(()) => Err(format!("Could not delete preset: {error}")),
                        Err(rollback) => Err(format!("Could not delete preset: {error}. Could not restore preset settings: {rollback}")),
                    };
                }
            }
        }
        self.preferences = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wheel() -> crate::devices::DeviceSummary {
        crate::devices::DeviceSummary {
            id: "wheel".into(),
            name: "CS".into(),
            model: "CS".into(),
            manufacturer: "MOZA".into(),
            kind: crate::devices::DeviceKind::Wheel,
            connected: true,
            firmware: None,
            port: None,
        }
    }

    #[test]
    fn follow_game_restores_manual_selection() {
        let mut prefs = Preferences {
            manual_profile: "night".into(),
            follow_game: true,
            ..Preferences::default()
        };
        prefs
            .assignments
            .insert("Assetto Corsa(CM)".into(), "race".into());
        assert_eq!(
            prefs.effective_profile(
                &["Unassigned".into(), "Assetto Corsa(CM)".into()],
                &[wheel()]
            ),
            "race"
        );
        assert_eq!(prefs.effective_profile(&[], &[wheel()]), "night");
        prefs.follow_game = false;
        assert_eq!(
            prefs.effective_profile(&["Assetto Corsa(CM)".into()], &[wheel()]),
            "night"
        );
    }

    #[test]
    fn shutdown_remembers_game_selection_without_losing_other_categories() {
        let mut prefs = Preferences::default();
        let mut base = lighting::default_profiles().remove(0);
        base.category = Category::Lighting;
        base.id = "ambient-test".into();
        base.name = "Ambient test".into();
        prefs.custom_profiles.push(base);
        prefs.select_manual("ambient-test".into());
        prefs.select_manual("night".into());
        prefs.follow_game = true;
        prefs.assignments.insert("ATS".into(), "race".into());
        prefs.remember_active(&["ATS".into()], &[wheel()]);

        let mut reloaded = decode(&encode_settings(&prefs).unwrap()).unwrap();
        reloaded.custom_profiles = prefs.custom_profiles;
        assert_eq!(reloaded.effective_profile(&[], &[wheel()]), "race");
        assert_eq!(
            reloaded
                .effective_for(Category::SteeringWheel, &[], &[wheel()])
                .as_deref(),
            Some("race")
        );
        assert_eq!(
            reloaded
                .effective_for(Category::Lighting, &[], &[wheel()])
                .as_deref(),
            Some("ambient-test")
        );
    }

    #[test]
    fn saves_presets_and_assignments_across_restarts() {
        let folder = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let path = folder.join("settings.ini");
        let legacy = folder.join("active-lighting-profile");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&legacy, "night").unwrap();
        let mut store = Store::open(path.clone(), &legacy);
        assert_eq!(store.preferences.manual_profile, "night");
        let mut custom = lighting::default_profiles().remove(0);
        custom.id = "custom".into();
        custom.name = "Truck rig".into();
        custom.description = "First line\nC:\\Games #2; \"Rig\"".into();
        store
            .change(|prefs| {
                prefs.custom_profiles.push(custom);
                prefs
                    .assignments
                    .insert("American Truck Simulator".into(), "custom".into());
                prefs.follow_game = true;
                Ok(())
            })
            .unwrap();
        store
            .change(|prefs| {
                prefs.manual_profile = "off".into();
                Ok(())
            })
            .unwrap();
        let reopened = Store::open(path, &legacy);
        assert_eq!(
            reopened
                .preferences
                .effective_profile(&["American Truck Simulator".into()], &[wheel()]),
            "custom"
        );
        assert_eq!(
            reopened.preferences.effective_profile(&[], &[wheel()]),
            "off"
        );
        assert!(folder
            .join("Steering Wheel")
            .join("preset-custom.ini")
            .is_file());
        assert_eq!(
            reopened.preferences.custom_profiles[0].description,
            "First line\nC:\\Games #2; \"Rig\""
        );
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn game_defaults_coexist_across_categories_and_survive_reload() {
        let game = "Euro Truck Simulator 2";
        let mut prefs = Preferences {
            follow_game: true,
            assignments: [(game.into(), "race".into())].into(),
            ..Preferences::default()
        };
        for (id, category) in [
            ("truck-base", Category::Wheelbase),
            ("truck-ambient", Category::Lighting),
            ("replacement-ambient", Category::Lighting),
        ] {
            let mut profile = lighting::default_profiles().remove(0);
            profile.id = id.into();
            profile.name = id.into();
            profile.category = category;
            prefs.custom_profiles.push(profile);
            prefs.set_game_default(category, game.into(), id.into());
        }
        let mut saved = decode(&encode_settings(&prefs).unwrap()).unwrap();
        saved.custom_profiles = prefs.custom_profiles;
        assert_eq!(
            saved.game_defaults()[&Category::SteeringWheel][game],
            "race"
        );
        assert_eq!(
            saved.game_defaults()[&Category::Wheelbase][game],
            "truck-base"
        );

        let games = [game.to_owned()];
        let mut base = wheel();
        base.kind = crate::devices::DeviceKind::Wheelbase;
        let devices = [wheel(), base];
        saved.follow_game = true;
        assert_eq!(
            saved
                .followed(Category::Wheelbase, &games, &devices)
                .map(|found| found.id)
                .as_deref(),
            Some("truck-base")
        );
        assert_eq!(
            saved
                .effective_for(Category::SteeringWheel, &games, &devices)
                .as_deref(),
            Some("race")
        );
        assert_eq!(
            saved
                .effective_for(Category::Lighting, &games, &devices)
                .as_deref(),
            Some("replacement-ambient")
        );

        saved.clear_game_defaults_for("replacement-ambient");
        assert!(saved.game_default(Category::Lighting, game).is_none());
        assert!(saved.game_default(Category::Wheelbase, game).is_some());
        assert!(saved.game_default(Category::SteeringWheel, game).is_some());
    }

    #[test]
    fn stores_ambient_and_wheelbase_in_their_own_folders() {
        let folder = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let settings = folder.join("settings.ini");
        let legacy = folder.join("legacy");
        let mut store = Store::open(settings.clone(), &legacy);
        for (category, id, name) in [
            (Category::Lighting, "ambient", "Ambient rig"),
            (Category::Wheelbase, "base", "Wheel base rig"),
        ] {
            let mut profile = lighting::default_profiles().remove(0);
            profile.id = id.into();
            profile.name = name.into();
            profile.category = category;
            store
                .change(|prefs| {
                    prefs.custom_profiles.push(profile);
                    Ok(())
                })
                .unwrap();
            assert!(folder
                .join(category.folder())
                .join(format!("preset-{id}.ini"))
                .is_file());
        }
        let reopened = Store::open(settings, &legacy);
        assert_eq!(reopened.preferences.custom_profiles.len(), 2);
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn follow_game_picks_binding_then_favourite_then_moza() {
        let preset = |name: &str, official: bool, game: &str| {
            let moza: crate::presets::moza::MozaPreset =
                serde_json::from_value(serde_json::json!({
                    "id": name, "name": name, "deviceType": "Motor", "devices": ["R12"],
                    "deviceParams": {}, "isOfficial": official, "tags": ["R12", game],
                }))
                .unwrap();
            moza.into_profile()
        };
        let profiles = vec![
            preset("R12-ACC-SebOne", true, "Assetto Corsa Competizione"),
            preset("R12-ACC-Official2", true, "Assetto Corsa Competizione"),
            preset("Mine", false, "Assetto Corsa Competizione"),
        ];
        let (seb, official, mine) = (
            profiles[0].id.clone(),
            profiles[1].id.clone(),
            profiles[2].id.clone(),
        );
        let mut prefs = Preferences {
            follow_game: true,
            custom_profiles: profiles,
            ..Default::default()
        };
        let mut base = wheel();
        base.kind = crate::devices::DeviceKind::Wheelbase;
        base.model = "R12".into();
        let games = vec!["Assetto Corsa Competizione".to_string()];
        let pick = |prefs: &Preferences| {
            prefs
                .followed(Category::Wheelbase, &games, std::slice::from_ref(&base))
                .map(|found| (found.id, found.reason))
        };
        assert_eq!(pick(&prefs), Some((official.clone(), Reason::Moza)));
        prefs.favourites.insert("R12-ACC-SebOne".into());
        assert_eq!(pick(&prefs), Some((seb, Reason::Favourite)));
        prefs.set_game_default(Category::Wheelbase, games[0].clone(), mine.clone());
        assert_eq!(pick(&prefs), Some((mine, Reason::Binding)));
        // Switching happens once, and only for a reason.
        let mut follow = Follow::default();
        let start = Instant::now();
        let step = |prefs: &Preferences, follow: &mut Follow, games: &[String], seconds| {
            prefs.follow_step(
                follow,
                games,
                std::slice::from_ref(&base),
                start + Duration::from_secs(seconds),
            )
        };
        let wanted = prefs.game_default(Category::Wheelbase, &games[0]).cloned();
        assert_eq!(step(&prefs, &mut follow, &games, 0), wanted);
        assert_eq!(step(&prefs, &mut follow, &games, 2), None);
        // A pick by hand stays.
        prefs
            .manual_by_category
            .insert(Category::Wheelbase, "something else".into());
        assert_eq!(step(&prefs, &mut follow, &games, 4), None);
        // A short drop-out is not a restart; closing for longer is.
        assert_eq!(step(&prefs, &mut follow, &[], 6), None);
        assert_eq!(step(&prefs, &mut follow, &games, 8), None);
        assert_eq!(step(&prefs, &mut follow, &[], 10), None);
        assert_eq!(step(&prefs, &mut follow, &[], 30), None);
        assert_eq!(step(&prefs, &mut follow, &games, 32), wanted);
        // Binding something else to the running game applies straight away.
        prefs.set_game_default(Category::Wheelbase, games[0].clone(), official.clone());
        assert_eq!(step(&prefs, &mut follow, &games, 34), Some(official));
        prefs.follow_game = false;
        assert_eq!(pick(&prefs), None);
        assert_eq!(step(&prefs, &mut follow, &games, 36), None);
    }
}
