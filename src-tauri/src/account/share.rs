//! A setup file one driver can hand to another: base force feedback, button maps,
//! rim lights and stalk keys.
//!
//! Windows gives every controller a different id on every PC, so button maps are
//! stored against the USB model and matched to the other driver's own controller.

use crate::{
    devices::{DeviceKind, DeviceSummary},
    input::{Binding, Device, Settings as Mapping},
    state::AppState,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::Path, sync::Arc};
use tauri::{AppHandle, State};

const KIND: &str = "kimdog-setup";
const VERSION: u8 = 1;
const EXTENSION: &str = "kdsetup";
const MAX_BYTES: u64 = 1024 * 1024;
/// Extra presets one setup may carry; keeps it within the website's size limit.
const MAX_PRESETS: usize = 50;

#[derive(Serialize, Deserialize)]
struct SetupFile {
    kind: String,
    version: u8,
    app_version: String,
    #[serde(default)]
    base_model: Option<String>,
    #[serde(default)]
    rim: Option<String>,
    #[serde(default)]
    base: Option<BasePart>,
    #[serde(default)]
    buttons: Option<ButtonPart>,
    #[serde(default)]
    lights: Option<crate::lighting::Settings>,
    #[serde(default)]
    stalks: Option<crate::input::stalks::Settings>,
    /// Wheel base presets picked by hand, for any base.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    presets: Vec<PresetPart>,
}

#[derive(Serialize, Deserialize)]
struct PresetPart {
    preset: String,
    #[serde(default)]
    model: Option<String>,
    values: crate::wheelbase::Values,
}

#[derive(Serialize)]
pub struct PresetChoice {
    id: String,
    name: String,
    model: Option<String>,
    /// Made here, rather than one that came with the app or Pit House.
    own: bool,
    favourite: bool,
}

#[derive(Serialize, Deserialize)]
struct BasePart {
    preset: String,
    values: crate::wheelbase::Values,
}

#[derive(Serialize, Deserialize)]
struct ButtonPart {
    enabled: bool,
    game_only: bool,
    games: String,
    virtual_buttons_enabled: bool,
    controllers: Vec<Controller>,
}

#[derive(Serialize, Deserialize)]
struct Controller {
    vendor: u16,
    product: u16,
    name: String,
    bindings: Vec<Binding>,
}

/// What the file, or this PC, has to offer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    base_model: Option<String>,
    rim: Option<String>,
    preset: Option<String>,
    values: Vec<(String, i32)>,
    controllers: Vec<ControllerSummary>,
    lights: bool,
    stalks: bool,
    presets: Vec<PresetSummary>,
}

#[derive(Serialize)]
struct PresetSummary {
    name: String,
    model: Option<String>,
}

#[derive(Serialize)]
struct ControllerSummary {
    name: String,
    buttons: usize,
    /// The controller on this PC that the map belongs to.
    connected: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    path: String,
    file_name: String,
    app_version: String,
    base_here: Option<String>,
    summary: Summary,
}

#[derive(Clone, Copy, Deserialize)]
pub struct Parts {
    base: bool,
    buttons: bool,
    lights: bool,
    stalks: bool,
}

/// A controller on this PC.
struct Local {
    device: Device,
    usb: Option<(u16, u16)>,
}

fn locals(state: &AppState) -> Vec<Local> {
    let input = state.input.read();
    input
        .view
        .devices
        .iter()
        .filter(|device| !device.name.to_ascii_lowercase().contains("vjoy"))
        .map(|device| Local {
            device: device.clone(),
            usb: input.usb.get(&device.id).copied(),
        })
        .collect()
}

fn moza_base(vendor: u16, product: u16, name: &str) -> bool {
    // A map shared while its base was unplugged carries only the name.
    let moza = vendor == crate::devices::moza::VENDOR || (vendor == 0 && name.starts_with("MOZA "));
    moza && crate::devices::moza::identity(product, name).1 == DeviceKind::Wheelbase
}

/// The same USB model first, then the same name, then any MOZA base for another.
fn find<'a>(controller: &Controller, locals: &'a [Local]) -> Option<&'a Local> {
    let usb = (controller.vendor, controller.product);
    locals
        .iter()
        .find(|local| usb != (0, 0) && local.usb == Some(usb))
        .or_else(|| {
            locals
                .iter()
                .find(|local| local.device.name.eq_ignore_ascii_case(&controller.name))
        })
        .or_else(|| {
            moza_base(controller.vendor, controller.product, &controller.name)
                .then(|| {
                    locals.iter().find(|local| {
                        local
                            .usb
                            .is_some_and(|(vendor, pid)| moza_base(vendor, pid, &local.device.name))
                    })
                })
                .flatten()
        })
}

fn group(mapping: &Mapping, locals: &[Local]) -> Vec<Controller> {
    let mut controllers: Vec<(String, Controller)> = Vec::new();
    for binding in &mapping.bindings {
        let index = controllers
            .iter()
            .position(|(id, _)| *id == binding.device)
            .unwrap_or_else(|| {
                let local = locals
                    .iter()
                    .find(|local| local.device.id == binding.device);
                let (vendor, product) = local.and_then(|local| local.usb).unwrap_or_default();
                controllers.push((
                    binding.device.clone(),
                    Controller {
                        vendor,
                        product,
                        name: local.map_or_else(
                            || binding.label.clone(),
                            |local| local.device.name.clone(),
                        ),
                        bindings: Vec::new(),
                    },
                ));
                controllers.len() - 1
            });
        let mut shared = binding.clone();
        // This PC's controller id means nothing on another one.
        shared.device.clear();
        shared.id.clear();
        controllers[index].1.bindings.push(shared);
    }
    controllers
        .into_iter()
        .map(|(_, controller)| controller)
        .collect()
}

/// The maps re-addressed to this PC's controllers, and the ids they replace.
fn retarget(part: &ButtonPart, locals: &[Local]) -> (Vec<Binding>, Vec<String>, Vec<String>) {
    let mut bindings = Vec::new();
    let mut replaced = Vec::new();
    let mut missing = Vec::new();
    for controller in &part.controllers {
        let Some(local) = find(controller, locals) else {
            missing.push(controller.name.clone());
            continue;
        };
        replaced.push(local.device.id.clone());
        bindings.extend(controller.bindings.iter().map(|binding| Binding {
            id: uuid::Uuid::new_v4().to_string(),
            device: local.device.id.clone(),
            label: local.device.name.clone(),
            ..binding.clone()
        }));
    }
    (bindings, replaced, missing)
}

fn connected(state: &AppState) -> Vec<DeviceSummary> {
    crate::commands::with_rim(state, state.devices.read().clone())
}

fn name_of(devices: &[DeviceSummary], kind: DeviceKind) -> Option<String> {
    devices
        .iter()
        .find(|device| device.connected && device.kind == kind)
        .map(|device| device.name.clone())
}

fn current_base(state: &AppState) -> Option<(String, BasePart)> {
    let devices = crate::commands::wheelbase_scope(state, None);
    let model = devices.first()?.model.clone();
    let store = state.presets.read();
    let lookup = |id: &str| {
        store.preferences.profiles().find(|profile| {
            profile.id == id && crate::commands::wheelbase_profile(profile, &devices)
        })
    };
    let profile = store
        .preferences
        .effective_for(
            crate::presets::Category::Wheelbase,
            &store.running_games,
            &devices,
        )
        .and_then(|id| lookup(&id))
        .or_else(|| lookup("default"))?;
    Some((
        model,
        BasePart {
            values: crate::wheelbase::settings(&profile),
            preset: profile.name,
        },
    ))
}

/// Everything this PC can put in a file.
fn current(state: &AppState) -> SetupFile {
    let devices = connected(state);
    let locals = locals(state);
    let (base_model, base) = current_base(state).unzip();
    let mapping = state.input.read().view.settings.clone();
    let controllers = group(&mapping, &locals);
    let mut lights = state.rgb.read().wheel.settings.clone();
    // Bluetooth addresses belong to this PC's hardware.
    lights.devices.clear();
    let mut stalks = state.stalks.read().settings.clone();
    stalks.device = None;
    let rim = name_of(&devices, DeviceKind::Wheel);
    SetupFile {
        kind: KIND.into(),
        version: VERSION,
        app_version: state.info.version.to_string(),
        base_model,
        rim,
        base,
        buttons: (!controllers.is_empty()).then(|| ButtonPart {
            enabled: mapping.enabled,
            game_only: mapping.game_only,
            games: mapping.games,
            virtual_buttons_enabled: mapping.virtual_buttons_enabled,
            controllers,
        }),
        lights: Some(lights),
        stalks: Some(stalks),
        presets: Vec::new(),
    }
}

fn summarise(file: &SetupFile, locals: &[Local]) -> Summary {
    Summary {
        base_model: file.base_model.clone(),
        rim: file.rim.clone(),
        preset: file.base.as_ref().map(|base| base.preset.clone()),
        values: file.base.as_ref().map_or_else(Vec::new, |base| {
            base.values
                .iter()
                .map(|(key, value)| (key.clone(), *value))
                .collect()
        }),
        controllers: file.buttons.as_ref().map_or_else(Vec::new, |part| {
            part.controllers
                .iter()
                .map(|controller| ControllerSummary {
                    name: controller.name.clone(),
                    buttons: controller.bindings.len(),
                    connected: find(controller, locals).map(|local| local.device.name.clone()),
                })
                .collect()
        }),
        lights: file.lights.is_some(),
        stalks: file.stalks.is_some(),
        presets: file
            .presets
            .iter()
            .map(|part| PresetSummary {
                name: part.preset.clone(),
                model: part.model.clone(),
            })
            .collect(),
    }
}

fn parse(bytes: &[u8]) -> Result<SetupFile, String> {
    let invalid = || "This is not a KimDog Controller setup file.".to_owned();
    let file: SetupFile = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    if file.kind != KIND {
        return Err(invalid());
    }
    if file.version != VERSION {
        return Err("This setup file is from a newer version. Update KimDog Controller.".into());
    }
    if let Some(base) = &file.base {
        crate::wheelbase::validate(&base.values)?;
    }
    if file.presets.len() > MAX_PRESETS {
        return Err("This setup file has too many presets.".into());
    }
    for part in &file.presets {
        crate::wheelbase::validate(&part.values)?;
    }
    Ok(file)
}

fn read(path: &Path) -> Result<SetupFile, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("Could not read the setup file: {error}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("This setup file is too large.".into());
    }
    parse(&bytes)
}

#[tauri::command]
pub fn get_share_info(state: State<'_, Arc<AppState>>) -> Summary {
    summarise(&current(&state), &locals(&state))
}

/// The base a preset was made for, where it says.
fn preset_model(profile: &crate::lighting::LightingProfile) -> Option<String> {
    profile.target_model.clone().or_else(|| {
        profile
            .moza
            .as_ref()
            .and_then(|preset| preset.devices.first().cloned())
    })
}

/// Every wheel base preset on this PC, whichever base is plugged in.
#[tauri::command]
pub fn list_shareable_presets(state: State<'_, Arc<AppState>>) -> Vec<PresetChoice> {
    let store = state.presets.read();
    store
        .preferences
        .profiles()
        .filter(|profile| profile.category == crate::presets::Category::Wheelbase)
        .map(|profile| PresetChoice {
            model: preset_model(&profile),
            own: !profile.automatic_import,
            favourite: store.preferences.favourites.contains(&profile.name),
            id: profile.id,
            name: profile.name,
        })
        .collect()
}

fn picked(state: &AppState, ids: &[String]) -> Result<Vec<PresetPart>, String> {
    if ids.len() > MAX_PRESETS {
        return Err(format!("Choose up to {MAX_PRESETS} presets at a time."));
    }
    let store = state.presets.read();
    Ok(store
        .preferences
        .profiles()
        .filter(|profile| {
            profile.category == crate::presets::Category::Wheelbase && ids.contains(&profile.id)
        })
        .map(|profile| PresetPart {
            model: preset_model(&profile),
            values: crate::wheelbase::settings(&profile),
            preset: profile.name,
        })
        .collect())
}

/// What this PC has to offer, narrowed to the chosen parts.
fn chosen(state: &AppState, parts: Parts, preset_ids: &[String]) -> Result<SetupFile, String> {
    let mut file = current(state);
    file.presets = picked(state, preset_ids)?;
    file.base = file.base.filter(|_| parts.base);
    file.buttons = file.buttons.filter(|_| parts.buttons);
    file.lights = file.lights.filter(|_| parts.lights);
    file.stalks = file.stalks.filter(|_| parts.stalks);
    if file.base.is_none()
        && file.buttons.is_none()
        && file.lights.is_none()
        && file.stalks.is_none()
        && file.presets.is_empty()
    {
        return Err("Choose at least one thing to share.".into());
    }
    Ok(file)
}

/// The code at the end of a share link, or a code on its own.
fn link_code(link: &str) -> Result<&str, String> {
    let code = link
        .trim()
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let valid = code.len() == 16
        && code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    valid
        .then_some(code)
        .ok_or_else(|| "That is not a KimDog Controller share link.".into())
}

/// Saves to the KimDog account. Returns the share link when one was asked for.
#[tauri::command]
pub async fn save_setup_online(
    state: State<'_, Arc<AppState>>,
    account: State<'_, crate::account::Account>,
    parts: Parts,
    name: String,
    share: bool,
    preset_ids: Vec<String>,
) -> Result<Option<String>, String> {
    let file = chosen(&state, parts, &preset_ids)?;
    let setup = serde_json::to_value(&file).map_err(|error| error.to_string())?;
    account.save_setup(name.trim(), setup, share).await
}

/// Fetches a shared link into a file, so it loads the same way a file does.
#[tauri::command]
pub async fn open_shared_setup(
    state: State<'_, Arc<AppState>>,
    account: State<'_, crate::account::Account>,
    link: String,
) -> Result<Opened, String> {
    let code = link_code(&link)?;
    let reply = account.shared_setup(code).await?;
    let bytes = serde_json::to_vec_pretty(&reply["setup"]).map_err(|error| error.to_string())?;
    let file = parse(&bytes)?;
    let folder = state.documents.join("KimDog Controller").join("Shared");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let path = folder.join(format!("{code}.{EXTENSION}"));
    crate::presets::atomic_save(&path, &bytes).map_err(|error| error.to_string())?;
    Ok(Opened {
        file_name: reply["name"].as_str().unwrap_or("Shared setup").to_owned(),
        path: path.display().to_string(),
        app_version: file.app_version.clone(),
        base_here: current_base(&state).map(|(model, _)| model),
        summary: summarise(&file, &locals(&state)),
    })
}

/// Returns the saved path, or nothing when the dialog was cancelled.
#[tauri::command]
pub async fn export_setup(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    parts: Parts,
    preset_ids: Vec<String>,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let file = chosen(&state, parts, &preset_ids)?;
    let bytes = serde_json::to_vec_pretty(&file).map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(chosen) = app
            .dialog()
            .file()
            .set_title("Save your setup")
            .set_file_name(format!("My KimDog Controller setup.{EXTENSION}"))
            .add_filter("KimDog Controller setup", &[EXTENSION])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = chosen
            .into_path()
            .map_err(|_| "Choose a folder on this PC.")?;
        crate::presets::atomic_save(&path, &bytes).map_err(|error| error.to_string())?;
        Ok(Some(path.display().to_string()))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn open_setup(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<Option<Opened>, String> {
    use tauri_plugin_dialog::DialogExt;
    let chosen = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Open a shared setup")
            .add_filter("KimDog Controller setup", &[EXTENSION])
            .blocking_pick_file()
    })
    .await
    .map_err(|error| error.to_string())?;
    let Some(chosen) = chosen else {
        return Ok(None);
    };
    let path = chosen
        .into_path()
        .map_err(|_| "Choose a file on this PC.")?;
    let file = read(&path)?;
    Ok(Some(Opened {
        file_name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        path: path.display().to_string(),
        app_version: file.app_version.clone(),
        base_here: current_base(&state).map(|(model, _)| model),
        summary: summarise(&file, &locals(&state)),
    }))
}

/// Applies the chosen parts and says what happened to each.
#[tauri::command]
pub fn apply_setup(
    state: State<'_, Arc<AppState>>,
    path: String,
    parts: Parts,
    use_now: bool,
    presets: Vec<usize>,
) -> Result<Vec<String>, String> {
    state.onboarding.read().require_complete()?;
    let file = read(Path::new(&path))?;
    let mut done = Vec::new();
    let backup = crate::account::settings_sync::export(&state.documents.join("KimDog Controller"))?;
    done.push(format!("Your old settings were backed up as {backup}."));

    if let Some(base) = file.base.filter(|_| parts.base) {
        done.push(save_base(&state, base, use_now).unwrap_or_else(|error| error));
    }
    let wanted: Vec<PresetPart> = file
        .presets
        .into_iter()
        .enumerate()
        .filter_map(|(index, part)| presets.contains(&index).then_some(part))
        .collect();
    if !wanted.is_empty() {
        let count = wanted.len();
        let saved = wanted.into_iter().try_for_each(|part| {
            add_preset(&state, &part.preset, part.model, part.values, false).map(|_| ())
        });
        done.push(match saved {
            Ok(()) => format!(
                "{count} base presets saved. They show on the Wheel Base page with their base connected."
            ),
            Err(error) => format!("Not all presets were saved: {error}"),
        });
    }
    if let Some(part) = file.buttons.filter(|_| parts.buttons) {
        let (bindings, replaced, missing) = retarget(&part, &locals(&state));
        if !replaced.is_empty() {
            let count = bindings.len();
            let shared = Mapping {
                enabled: part.enabled,
                game_only: part.game_only,
                games: part.games,
                virtual_buttons_enabled: part.virtual_buttons_enabled,
                bindings,
                ..Mapping::default()
            };
            done.push(
                match state.input.write().import_mapping(shared, &replaced) {
                    Ok(()) => format!("{count} button mappings loaded."),
                    Err(error) => format!("Button maps were not loaded: {error}"),
                },
            );
        }
        for name in missing {
            done.push(format!(
                "{name} is not connected, so its button map was skipped. Plug it in and import again."
            ));
        }
    }
    if let Some(mut lights) = file.lights.filter(|_| parts.lights) {
        let mut rgb = state.rgb.write();
        let channel = rgb.channel(false);
        lights.devices.clone_from(&channel.settings.devices);
        done.push(match channel.save(lights, false) {
            Ok(()) => "Rim lights loaded.".into(),
            Err(error) => format!("Rim lights were not loaded: {error}"),
        });
    }
    if let Some(mut stalks) = file.stalks.filter(|_| parts.stalks) {
        let mut store = state.stalks.write();
        stalks.device.clone_from(&store.settings.device);
        done.push(match store.save(stalks) {
            Ok(()) => "Stalk keys loaded.".into(),
            Err(error) => format!("Stalk keys were not loaded: {error}"),
        });
    }
    Ok(done)
}

fn save_base(state: &AppState, base: BasePart, use_now: bool) -> Result<String, String> {
    let devices = crate::commands::wheelbase_scope(state, None);
    let model = devices
        .first()
        .ok_or("Base settings were not loaded: connect the wheelbase and import again.")?
        .model
        .clone();
    let saved = add_preset(state, &base.preset, Some(model), base.values, use_now)?;
    Ok(if use_now {
        format!("Base preset \u{201c}{saved}\u{201d} saved and selected.")
    } else {
        format!("Base preset \u{201c}{saved}\u{201d} saved. Pick it on the Wheel Base page.")
    })
}

/// Adds a shared preset under a name that is not taken, and returns the name.
fn add_preset(
    state: &AppState,
    preset: &str,
    model: Option<String>,
    values: crate::wheelbase::Values,
    use_now: bool,
) -> Result<String, String> {
    let mut name: String = preset.trim().chars().take(100).collect();
    name.push_str(" (shared)");
    let mut saved = name.clone();
    state.presets.write().change(|prefs| {
        let taken: HashMap<String, ()> =
            prefs.profiles().map(|profile| (profile.name, ())).collect();
        let mut profile = prefs
            .profiles()
            .find(|profile| profile.id == "default")
            .ok_or("The built-in preset is missing.")?;
        profile.id = uuid::Uuid::new_v4().to_string();
        profile.category = crate::presets::Category::Wheelbase;
        profile.target_model = model;
        profile.name = (2..)
            .map(|number| format!("{name} {number}"))
            .find(|candidate| !taken.contains_key(candidate))
            .filter(|_| taken.contains_key(&name))
            .unwrap_or_else(|| name.clone());
        saved.clone_from(&profile.name);
        profile.author = None;
        profile.moza = None;
        profile.games.clear();
        profile.automatic_import = false;
        profile.wheelbase = Some(values);
        profile.ambient = None;
        profile.rgb_settings = None;
        profile.legacy_rgb = None;
        let id = profile.id.clone();
        prefs.custom_profiles.push(profile);
        if use_now {
            prefs.select_manual(id);
        }
        Ok(())
    })?;
    Ok(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(id: &str, name: &str, usb: (u16, u16)) -> Local {
        Local {
            device: Device {
                id: id.into(),
                name: name.into(),
                button_count: 128,
            },
            usb: Some(usb),
        }
    }

    fn binding(device: &str, button: usize) -> Binding {
        Binding {
            id: format!("{device}-{button}"),
            device: device.into(),
            label: "Base".into(),
            button,
            key: "KeyH".into(),
            mode: "Hold".into(),
            milliseconds: 90,
            virtual_button: None,
            name: "Horn".into(),
            game: String::new(),
            action: String::new(),
        }
    }

    #[test]
    fn button_maps_follow_the_usb_model_to_the_other_pc() {
        let mine = [local("my-guid", "R12 Base", (0x346E, 0x0006))];
        let mapping = Mapping {
            bindings: vec![binding("my-guid", 3), binding("my-guid", 4)],
            ..Mapping::default()
        };
        let part = ButtonPart {
            enabled: true,
            game_only: true,
            games: "amtrucks".into(),
            virtual_buttons_enabled: false,
            controllers: group(&mapping, &mine),
        };
        assert!(!serde_json::to_string(&part).unwrap().contains("my-guid"));

        let mates = [local(
            "their-guid",
            "MOZA R12 Base renamed",
            (0x346E, 0x0006),
        )];
        let (bindings, replaced, missing) = retarget(&part, &mates);
        assert_eq!(replaced, ["their-guid"]);
        assert!(missing.is_empty());
        assert_eq!(bindings.len(), 2);
        assert!(bindings.iter().all(|item| item.device == "their-guid"));
        assert_eq!(bindings[0].name, "Horn");

        let (bindings, replaced, missing) = retarget(&part, &[]);
        assert!(bindings.is_empty() && replaced.is_empty());
        assert_eq!(missing, ["R12 Base"]);
    }

    #[test]
    fn a_base_map_moves_to_another_moza_base() {
        let mine = [local("my-guid", "MOZA R12 Base", (0x346E, 0x0016))];
        let mapping = Mapping {
            bindings: vec![binding("my-guid", 3)],
            ..Mapping::default()
        };
        let controllers = group(&mapping, &mine);
        let mates = [
            local("pedals", "MOZA CRP Pedals", (0x346E, 0x0001)),
            local("base", "MOZA R5 Base", (0x346E, 0x0014)),
        ];
        assert_eq!(find(&controllers[0], &mates).unwrap().device.id, "base");
    }

    #[test]
    fn a_base_map_shared_while_unplugged_still_finds_a_moza_base() {
        let mapping = Mapping {
            bindings: vec![binding("gone", 3)],
            ..Mapping::default()
        };
        let mut controllers = group(&mapping, &[]);
        controllers[0].name = "MOZA R12 Base".into();
        let mates = [local("base", "MOZA R5 Base", (0x346E, 0x0014))];
        assert_eq!(find(&controllers[0], &mates).unwrap().device.id, "base");

        controllers[0].name = "Shift Knob".into();
        assert!(find(&controllers[0], &mates).is_none());
    }

    #[test]
    fn share_links_give_up_only_a_code() {
        let code = "Ab3_-fGh9JkLmNoP";
        let link = format!("https://kimdog-logistics.com/controller/share/{code}/");
        assert_eq!(link_code(&link).unwrap(), code);
        assert_eq!(link_code(code).unwrap(), code);
        assert!(link_code("https://example.com/..").is_err());
        assert!(link_code("").is_err());
    }

    #[test]
    fn other_files_are_refused() {
        assert!(parse(b"{}").is_err());
        assert!(parse(br#"{"kind":"other","version":1,"app_version":"1"}"#).is_err());
        assert!(parse(br#"{"kind":"kimdog-setup","version":9,"app_version":"1"}"#).is_err());
        assert!(parse(br#"{"kind":"kimdog-setup","version":1,"app_version":"1"}"#).is_ok());
    }
}
