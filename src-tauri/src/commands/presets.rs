//! Saved presets, including MOZA's.

use crate::devices::DeviceSummary;
use crate::lighting::LightingProfile;
use crate::state::AppState;
use std::sync::Arc;
use tauri::State;

#[derive(serde::Serialize)]
pub struct ProfileView {
    id: String,
    name: String,
    author: Option<String>,
    /// Made by this user rather than shipped by MOZA.
    own: bool,
    description: String,
    rpm_enabled: bool,
    flags_enabled: bool,
    brightness: u8,
    colour: String,
    games: Vec<String>,
    /// Pit House's tags, which name the games a preset was tuned for.
    tags: Vec<String>,
    pub(super) category: crate::presets::Category,
    automatic_import: bool,
    ambient: Option<crate::lighting::AmbientSettings>,
    moza: Option<MozaSummary>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MozaSummary {
    id: String,
    name: String,
    device_type: String,
    devices: Vec<String>,
}

pub(super) fn is_own(profile: &LightingProfile) -> bool {
    !matches!(profile.id.as_str(), "default" | "race" | "night" | "off")
        && (!profile.automatic_import
            || profile
                .moza
                .as_ref()
                .is_some_and(|preset| preset.unofficial()))
}

/// A name someone typed, or nothing.
pub(super) fn author_name(author: Option<String>) -> Option<String> {
    let author: String = author?.trim().chars().take(64).collect();
    (!author.is_empty()).then_some(author)
}

#[tauri::command]
pub fn rename_preset(
    state: State<'_, Arc<AppState>>,
    id: String,
    name: String,
    author: Option<String>,
) -> Result<(), String> {
    let name: String = name.trim().chars().take(128).collect();
    if name.is_empty() {
        return Err("Give the preset a name.".into());
    }
    state.presets.write().change(|preferences| {
        let profile = preferences
            .custom_profiles
            .iter_mut()
            .find(|profile| profile.id == id)
            .ok_or("Only saved presets can be renamed.")?;
        profile.name = name;
        profile.author = author_name(author);
        Ok(())
    })
}

pub(super) fn profile_views(
    preferences: &crate::presets::Preferences,
    devices: &[DeviceSummary],
) -> Vec<ProfileView> {
    crate::lighting::default_profiles()
        .iter()
        .chain(&preferences.custom_profiles)
        .filter(|profile| crate::presets::compatibility::matches(profile, devices))
        .map(|profile| ProfileView {
            id: profile.id.clone(),
            name: profile.name.clone(),
            author: profile.author.clone(),
            own: is_own(profile),
            description: profile.description.clone(),
            rpm_enabled: profile.rpm_enabled,
            flags_enabled: profile.flags_enabled,
            brightness: profile.brightness,
            colour: profile.colour.clone(),
            games: profile.games.clone(),
            tags: profile
                .moza
                .as_ref()
                .map(|preset| preset.tags())
                .unwrap_or_default(),
            category: profile.category,
            automatic_import: profile.automatic_import,
            ambient: profile.ambient.clone(),
            moza: profile.moza.as_ref().map(|preset| MozaSummary {
                id: preset.id.clone(),
                name: preset.name.clone(),
                device_type: preset.device_type.clone(),
                devices: preset.devices.clone(),
            }),
        })
        .collect()
}

#[derive(serde::Serialize)]
pub struct PresetsView {
    profiles: Vec<ProfileView>,
    manual_profile: String,
    manual_by_category: std::collections::BTreeMap<crate::presets::Category, String>,
    active_by_category: std::collections::BTreeMap<crate::presets::Category, String>,
    effective_profile: String,
    running_games: Vec<String>,
    follow_game: bool,
    assignments_by_category: std::collections::BTreeMap<
        crate::presets::Category,
        std::collections::BTreeMap<String, String>,
    >,
    error: Option<String>,
    folder: std::path::PathBuf,
    /// Imported presets that were deleted and can be restored.
    deleted: usize,
    /// The wheel base preset Follow game is holding, while a game runs.
    followed: Option<crate::presets::Followed>,
}

#[tauri::command]
pub fn get_presets(state: State<'_, Arc<AppState>>, device_id: Option<String>) -> PresetsView {
    let connected = state.devices.read();
    let scoped: Vec<_>;
    let devices = if let Some(id) = device_id {
        scoped = connected
            .iter()
            .filter(|device| device.id == id && device.connected)
            .cloned()
            .collect();
        &scoped
    } else {
        &connected
    };
    let store = state.presets.read();
    PresetsView {
        profiles: profile_views(&store.preferences, devices),
        manual_profile: store.preferences.manual_profile.clone(),
        manual_by_category: store.preferences.manual_by_category.clone(),
        active_by_category: crate::presets::Category::ALL
            .into_iter()
            .filter_map(|category| {
                store
                    .preferences
                    .effective_for(category, &store.running_games, devices)
                    .map(|id| (category, id))
            })
            .collect(),
        effective_profile: store
            .preferences
            .effective_profile(&store.running_games, devices),
        running_games: store.running_games.clone(),
        follow_game: store.preferences.follow_game,
        assignments_by_category: store.preferences.game_defaults(),
        error: store.error(),
        folder: state.preset_folder.clone(),
        deleted: store.preferences.hidden_imports.len(),
        followed: store.preferences.followed(
            crate::presets::Category::Wheelbase,
            &store.running_games,
            devices,
        ),
    }
}

#[tauri::command]
pub fn set_favourite_presets(
    state: State<'_, Arc<AppState>>,
    names: std::collections::BTreeSet<String>,
) -> Result<(), String> {
    if state.presets.read().preferences.favourites == names {
        return Ok(());
    }
    state.presets.write().change(|preferences| {
        preferences.favourites = names;
        Ok(())
    })
}

/// The games a wheel base preset is bound to. A game has one preset, so binding
/// it here takes it from whichever held it.
#[tauri::command]
pub fn set_preset_games(
    state: State<'_, Arc<AppState>>,
    id: String,
    games: Vec<String>,
) -> Result<(), String> {
    state.presets.write().change(|preferences| {
        let category = preferences
            .custom_profiles
            .iter()
            .find(|profile| profile.id == id)
            .ok_or("Only saved presets can be bound to a game.")?
            .category;
        preferences.clear_game_defaults_for(&id);
        for game in games {
            preferences.set_game_default(category, game, id.clone());
        }
        Ok(())
    })
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetDraft {
    id: Option<String>,
    name: String,
    notes: String,
    brightness: u8,
    colour: String,
    rpm_enabled: bool,
    flags_enabled: bool,
    games: Vec<String>,
    game_default: bool,
    moza_id: Option<String>,
    #[serde(default)]
    category: crate::presets::Category,
    ambient: Option<crate::lighting::AmbientSettings>,
}

#[tauri::command]
pub fn save_preset(state: State<'_, Arc<AppState>>, draft: PresetDraft) -> Result<String, String> {
    if draft.notes.chars().count() > 1000 {
        return Err("Preset notes must fit within 1,000 characters.".into());
    }
    let mut seen = std::collections::HashSet::new();
    let games: Vec<_> = draft
        .games
        .into_iter()
        .filter(|name| seen.insert(name.clone()))
        .collect();
    let game_default = draft.game_default;
    let selected_moza = draft.moza_id;
    let mut store = state.presets.write();
    let existing = match draft.id {
        Some(id) => Some(
            store
                .preferences
                .custom_profiles
                .iter()
                .find(|profile| profile.id == id)
                .ok_or("Only saved KimDog Controller presets can be edited.")?
                .clone(),
        ),
        None => None,
    };
    let moza = match selected_moza {
        Some(id) => {
            if let Some(previous) = existing
                .as_ref()
                .and_then(|preset| preset.moza.as_ref())
                .filter(|preset| preset.id == id)
            {
                Some(previous.clone())
            } else {
                let catalog = moza_catalog(&state)?;
                Some(
                    catalog
                        .get(&id)
                        .ok_or("The selected MOZA preset is unavailable.")?
                        .clone(),
                )
            }
        }
        None => None,
    };
    let id = existing.as_ref().map_or_else(
        || uuid::Uuid::new_v4().to_string(),
        |profile| profile.id.clone(),
    );
    let category = existing
        .as_ref()
        .map_or(draft.category, |profile| profile.category);
    let author = existing.as_ref().and_then(|profile| profile.author.clone());
    let ambient = draft.ambient.or_else(|| {
        existing
            .as_ref()
            .and_then(|profile| profile.ambient.clone())
    });
    let target_model = existing
        .as_ref()
        .and_then(|profile| profile.target_model.clone());
    let automatic_import = existing
        .as_ref()
        .is_some_and(|profile| profile.automatic_import);
    let rgb_settings = existing
        .as_ref()
        .and_then(|profile| profile.rgb_settings.clone());
    let legacy_rgb = existing
        .as_ref()
        .and_then(|profile| profile.legacy_rgb.clone());
    let wheelbase = existing.and_then(|profile| profile.wheelbase);
    let preset = LightingProfile {
        id: id.clone(),
        name: draft.name.trim().to_owned(),
        author,
        description: draft.notes,
        brightness: draft.brightness,
        colour: draft.colour,
        rpm_enabled: draft.rpm_enabled,
        flags_enabled: draft.flags_enabled,
        games,
        category,
        automatic_import,
        target_model,
        rgb_settings,
        legacy_rgb,
        wheelbase,
        ambient,
        moza,
    };
    store.change(|preferences| {
        preferences.clear_game_defaults_for(&id);
        if game_default {
            for game in &preset.games {
                preferences.set_game_default(category, game.clone(), id.clone());
            }
        }
        if let Some(previous) = preferences
            .custom_profiles
            .iter_mut()
            .find(|previous| previous.id == id)
        {
            *previous = preset;
        } else {
            preferences.custom_profiles.push(preset);
        }
        preferences.select_manual(id.clone());
        Ok(())
    })?;
    Ok(id)
}

#[tauri::command]
pub fn delete_preset(state: State<'_, Arc<AppState>>, id: String) -> Result<(), String> {
    state.presets.write().change(|preferences| {
        let index = preferences
            .custom_profiles
            .iter()
            .position(|profile| profile.id == id)
            .ok_or("Only saved KimDog Controller presets can be deleted.")?;
        if preferences.custom_profiles.remove(index).automatic_import {
            preferences.hidden_imports.insert(id.clone());
        }
        preferences.clear_game_defaults_for(&id);
        preferences
            .manual_by_category
            .retain(|_, selected| selected != &id);
        if preferences.manual_profile == id {
            preferences.manual_profile = "default".into();
        }
        Ok(())
    })
}

#[derive(serde::Serialize)]
pub struct MozaBasesView {
    bases: Vec<crate::presets::moza::MozaBase>,
    warnings: Vec<String>,
}

pub(super) fn moza_catalog(state: &AppState) -> Result<crate::presets::moza::Catalog, String> {
    let mut catalog = crate::presets::moza::Catalog::read(
        &state.documents.join("MOZA Pit House").join("Presets"),
    )?;
    catalog.include_folder(&state.preset_folder)?;
    Ok(catalog)
}

#[tauri::command]
pub fn list_moza_bases(state: State<'_, Arc<AppState>>) -> Result<MozaBasesView, String> {
    let catalog = moza_catalog(&state)?;
    Ok(MozaBasesView {
        bases: catalog
            .bases()
            .into_iter()
            .filter(|base| {
                crate::presets::compatibility::vendor_matches(
                    &base.device_type,
                    &base.devices,
                    &state.devices.read(),
                )
            })
            .collect(),
        warnings: catalog.warnings,
    })
}

#[tauri::command]
pub fn get_moza_lighting_defaults(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> Result<LightingProfile, String> {
    let catalog = moza_catalog(&state)?;
    let source = catalog.get(&id).ok_or("MOZA preset not found.")?;
    if !crate::presets::compatibility::vendor_matches(
        &source.device_type,
        &source.devices,
        &state.devices.read(),
    ) {
        return Err("This MOZA preset requires compatible connected hardware.".into());
    }
    let mut profile = crate::lighting::default_profiles().remove(0);
    source.apply_lighting_defaults(&mut profile);
    profile.name = source.name.clone();
    Ok(profile)
}

#[tauri::command]
pub fn import_moza_preset(state: State<'_, Arc<AppState>>, bytes: Vec<u8>) -> Result<(), String> {
    crate::presets::moza::import(&state.preset_folder, bytes)
}

#[derive(serde::Serialize)]
pub struct RgbPresetView {
    id: String,
    name: String,
    settings: crate::lighting::Settings,
}

#[tauri::command]
pub fn list_rgb_profiles(state: State<'_, Arc<AppState>>, ambient: bool) -> Vec<RgbPresetView> {
    let category = if ambient {
        crate::presets::Category::Lighting
    } else {
        crate::presets::Category::SteeringWheel
    };
    let store = state.presets.read();
    store
        .preferences
        .custom_profiles
        .iter()
        .filter(|profile| profile.category == category)
        .filter_map(|profile| {
            Some(RgbPresetView {
                id: profile.id.clone(),
                name: profile.name.clone(),
                settings: profile.rgb_settings.clone()?,
            })
        })
        .collect()
}

#[tauri::command]
pub fn save_rgb_profile(
    state: State<'_, Arc<AppState>>,
    ambient: bool,
    id: Option<String>,
    name: String,
    settings: crate::lighting::Settings,
) -> Result<String, String> {
    settings.validate()?;
    let category = if ambient {
        crate::presets::Category::Lighting
    } else {
        crate::presets::Category::SteeringWheel
    };
    let id = id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let mut store = state.presets.write();
    store.change(|prefs| {
        if let Some(profile) = prefs
            .custom_profiles
            .iter_mut()
            .find(|profile| profile.id == id)
        {
            if profile.category != category || profile.rgb_settings.is_none() {
                return Err("Matching RGB preset is unavailable.".into());
            }
            profile.name = name.trim().to_owned();
            profile.rgb_settings = Some(settings);
        } else {
            let mut profile = crate::lighting::default_profiles().remove(0);
            profile.id = id.clone();
            profile.name = name.trim().to_owned();
            profile.description.clear();
            profile.category = category;
            profile.colour = settings.primary.clone();
            profile.brightness = settings.brightness;
            profile.rgb_settings = Some(settings);
            prefs.custom_profiles.push(profile);
        }
        Ok(())
    })?;
    Ok(id)
}
