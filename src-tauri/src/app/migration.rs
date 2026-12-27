use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct Sources {
    pub wheel: Option<PathBuf>,
    pub ambient: Option<PathBuf>,
    pub input: Option<PathBuf>,
    pub application: Option<PathBuf>,
}

pub fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|err| err.to_string())?;
    if bytes.len() > 4 * 1024 * 1024 {
        return Err("Legacy settings exceed 4 MiB".into());
    }
    serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes))
        .map_err(|err| err.to_string())
}

impl Sources {
    pub fn discover() -> Self {
        let local = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_default();
        let v41 = local
            .join("KimDog Studios")
            .join("KimDog Controller")
            .join("v41");
        let older = local.join("KMD Controller");
        let find = |candidates: Vec<PathBuf>| candidates.into_iter().find(|path| path.is_file());
        Self {
            wheel: find(vec![
                v41.join("lighting-studio.json"),
                v41.join("local/lighting-v41.json"),
                older.join("lighting-v41.json"),
            ]),
            ambient: find(vec![
                local.join("KimDog Controller/ambient-rgb-standby.json")
            ]),
            input: find(vec![
                v41.join("local/input-bindings.json"),
                older.join("input-bindings.json"),
            ]),
            application: find(vec![
                v41.join("local/application-v41.json"),
                older.join("application-v41.json"),
            ]),
        }
    }
}

pub fn save_ini<T: serde::Serialize>(
    path: &Path,
    section: &str,
    settings: &T,
    raw: Option<&Value>,
) -> Result<(), String> {
    let mut document = if let Ok(text) = std::fs::read_to_string(path) {
        ini::Ini::load_from_str_opt(
            &text,
            ini::ParseOption {
                enabled_quote: false,
                ..Default::default()
            },
        )
        .map_err(|err| err.to_string())?
    } else {
        ini::Ini::new()
    };
    document.with_section(Some(section)).set(
        "settings",
        serde_json::to_string(settings).map_err(|err| err.to_string())?,
    );
    if let Some(raw) = raw {
        document.with_section(Some("Master")).set(
            "originalJson",
            serde_json::to_string(raw).map_err(|err| err.to_string())?,
        );
    }
    let mut data = Vec::new();
    document
        .write_to(&mut data)
        .map_err(|err| err.to_string())?;
    crate::presets::atomic_save(path, &data).map_err(|err| err.to_string())
}

pub fn load_ini<T: serde::de::DeserializeOwned>(
    path: &Path,
    section: &str,
) -> Result<Option<T>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    let document = ini::Ini::load_from_str_opt(
        &text,
        ini::ParseOption {
            enabled_quote: false,
            ..Default::default()
        },
    )
    .map_err(|err| err.to_string())?;
    let raw = document
        .section(Some(section))
        .and_then(|section| section.get("settings"))
        .ok_or("Settings are missing from the INI.")?;
    serde_json::from_str(raw)
        .map(Some)
        .map_err(|err| err.to_string())
}

pub fn import_wheel_presets(sources: &Sources, store: &mut crate::presets::Store) {
    let Some(directory) = sources
        .wheel
        .as_ref()
        .and_then(|file| file.parent())
        .map(|path| {
            if path.ends_with("local") {
                path.parent().unwrap_or(path)
            } else {
                path
            }
        })
    else {
        return;
    };
    let folders = [
        directory.join("roaming").join("LED Profiles"),
        directory.join("LED Profiles"),
    ];
    let mut migrated = std::collections::BTreeMap::new();
    for folder in folders {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            {
                continue;
            }
            let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            let Ok(raw) = read_json(&path) else {
                continue;
            };
            let settings = crate::lighting::migrate(&raw, None, false);
            if settings.validate().is_err() {
                continue;
            }
            let mut profile = crate::lighting::default_profiles().remove(0);
            profile.id = uuid::Uuid::new_v5(
                &uuid::Uuid::NAMESPACE_OID,
                format!("KimDog Master RGB:{name}").as_bytes(),
            )
            .to_string();
            profile.name = name.chars().take(128).collect();
            profile.description = "Imported from KimDog Controller Master".into();
            profile.colour = settings.primary.clone();
            profile.brightness = settings.brightness;
            profile.rgb_settings = Some(settings);
            profile.legacy_rgb = Some(raw);
            profile.automatic_import = true;
            if let Err(error) = store.add_automatic_import(profile.clone()) {
                tracing::warn!("Could not import Master lighting preset: {error}");
            }
            if store.preferences.contains(&profile.id) {
                migrated.insert(name.to_owned(), profile.id);
            }
        }
    }
    if migrated.is_empty() {
        return;
    }
    if let Some(application) = sources
        .application
        .as_ref()
        .and_then(|file| read_json(file).ok())
    {
        let bindings = [
            ("AtsProfile", "American Truck Simulator"),
            ("EtsProfile", "Euro Truck Simulator 2"),
            ("AssettoCorsaProfile", "Assetto Corsa"),
            ("RaceRoomProfile", "RaceRoom Racing Experience"),
            ("Farming22Profile", "Farming Simulator 22"),
            ("Farming25Profile", "Farming Simulator 25"),
        ];
        let entries: Vec<_> = bindings
            .into_iter()
            .filter_map(|(key, game)| {
                store
                    .preferences
                    .game_default(crate::presets::Category::SteeringWheel, game)
                    .is_none()
                    .then_some(())?;
                Some((
                    game.to_owned(),
                    migrated.get(application[key].as_str()?)?.clone(),
                ))
            })
            .collect();
        if !entries.is_empty() {
            let _ = store.change(|prefs| {
                for (game, id) in entries {
                    prefs.set_game_default(crate::presets::Category::SteeringWheel, game, id);
                }
                Ok(())
            });
        }
    }
}
