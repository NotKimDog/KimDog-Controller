//! Reading and applying wheel base settings.

use super::*;
use crate::devices::{self, DeviceSummary};
use crate::lighting::LightingProfile;
use crate::state::AppState;
use std::sync::Arc;
use tauri::State;

#[derive(serde::Serialize)]
pub struct WheelbaseView {
    controls: &'static [crate::wheelbase::Control],
    profile_id: String,
    profile_name: String,
    values: crate::wheelbase::Values,
    can_update: bool,
}

pub(crate) fn wheelbase_profile(profile: &LightingProfile, devices: &[DeviceSummary]) -> bool {
    (matches!(profile.id.as_str(), "default" | "race" | "night" | "off")
        || profile.category == crate::presets::Category::Wheelbase)
        && crate::presets::compatibility::matches(profile, devices)
}

pub(crate) fn wheelbase_scope(state: &AppState, device_id: Option<&str>) -> Vec<DeviceSummary> {
    state
        .devices
        .read()
        .iter()
        .filter(|device| device.connected && device.kind == devices::DeviceKind::Wheelbase)
        .find(|device| device_id.is_none_or(|id| device.id == id))
        .cloned()
        .into_iter()
        .collect()
}

#[tauri::command]
pub fn get_wheelbase_settings(
    state: State<'_, Arc<AppState>>,
    profile_id: Option<String>,
    device_id: Option<String>,
) -> Result<WheelbaseView, String> {
    let devices = wheelbase_scope(&state, device_id.as_deref());
    let store = state.presets.read();
    let lookup = |id: &str| {
        store
            .preferences
            .profiles()
            .find(|profile| profile.id == id && wheelbase_profile(profile, &devices))
    };
    let profile = if let Some(id) = profile_id {
        lookup(&id).ok_or("This preset requires a compatible wheelbase.")?
    } else {
        let id = store.preferences.effective_for(
            crate::presets::Category::Wheelbase,
            &store.running_games,
            &devices,
        );
        id.as_deref()
            .and_then(lookup)
            .or_else(|| lookup("default"))
            .expect("built-in default profile")
    };
    let values = crate::wheelbase::settings(&profile);
    Ok(WheelbaseView {
        controls: crate::wheelbase::CONTROLS,
        values,
        // Built-in presets cannot be written over.
        can_update: matches!(profile.category, crate::presets::Category::Wheelbase)
            && store
                .preferences
                .custom_profiles
                .iter()
                .any(|custom| custom.id == profile.id),
        profile_id: profile.id,
        profile_name: profile.name,
    })
}

#[tauri::command]
pub fn save_wheelbase_settings(
    state: State<'_, Arc<AppState>>,
    profile_id: String,
    new_name: Option<String>,
    values: crate::wheelbase::Values,
    device_id: Option<String>,
    author: Option<String>,
) -> Result<String, String> {
    let devices = wheelbase_scope(&state, device_id.as_deref());
    let base = devices
        .first()
        .ok_or("Connect a wheelbase to save its preset.")?;
    crate::wheelbase::validate(&values)?;
    let mut result = profile_id.clone();
    state.presets.write().change(|prefs| {
        if let Some(name) = new_name {
            let mut profile = prefs
                .profiles()
                .find(|profile| profile.id == profile_id && wheelbase_profile(profile, &devices))
                .ok_or("This preset requires a compatible wheelbase.")?;
            result = uuid::Uuid::new_v4().to_string();
            profile.id = result.clone();
            profile.category = crate::presets::Category::Wheelbase;
            profile.target_model = Some(base.model.clone());
            profile.name = name.trim().to_owned();
            profile.author = author_name(author);
            profile.games.clear();
            profile.automatic_import = false;
            profile.wheelbase = Some(values);
            profile.ambient = None;
            profile.rgb_settings = None;
            profile.legacy_rgb = None;
            prefs.custom_profiles.push(profile);
            prefs.select_manual(result.clone());
        } else {
            let profile = prefs
                .custom_profiles
                .iter_mut()
                .find(|profile| {
                    profile.id == profile_id
                        && matches!(profile.category, crate::presets::Category::Wheelbase)
                        && wheelbase_profile(profile, &devices)
                })
                .ok_or("Choose Save as new preset to create a wheelbase preset.")?;
            profile.wheelbase = Some(values);
        }
        Ok(())
    })?;
    Ok(result)
}

#[tauri::command]
pub fn save_ambient_preset(
    state: State<'_, Arc<AppState>>,
    id: Option<String>,
    name: String,
    brightness: u8,
    colour: String,
    ambient: crate::lighting::AmbientSettings,
) -> Result<String, String> {
    let mut result = String::new();
    state.presets.write().change(|prefs| {
        let index = if let Some(id) = id {
            prefs
                .custom_profiles
                .iter()
                .position(|profile| {
                    profile.id == id
                        && matches!(profile.category, crate::presets::Category::Lighting)
                })
                .ok_or("Ambient RGB preset not found.")?
        } else {
            let mut profile = crate::lighting::default_profiles().remove(0);
            profile.id = uuid::Uuid::new_v4().to_string();
            profile.description.clear();
            profile.category = crate::presets::Category::Lighting;
            profile.rpm_enabled = false;
            profile.flags_enabled = false;
            prefs.custom_profiles.push(profile);
            prefs.custom_profiles.len() - 1
        };
        let profile = &mut prefs.custom_profiles[index];
        profile.name = name.trim().to_owned();
        profile.colour = colour;
        profile.brightness = brightness;
        profile.ambient = Some(ambient);
        result = profile.id.clone();
        Ok(())
    })?;
    Ok(result)
}

#[tauri::command]
pub fn get_wheelbase_apply_status(
    state: State<'_, Arc<AppState>>,
) -> crate::wheelbase::apply::Status {
    state.wheelbase_status.read().clone()
}
