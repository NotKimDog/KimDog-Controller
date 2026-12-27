use crate::lighting::LightingProfile;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

const OFFICIAL: &str = include_str!("../../resources/moza-official-presets.json");
const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
const MAX_PRESET_BYTES: u64 = 1024 * 1024;

/// A game name without the marks and launcher suffixes that differ between lists.
pub fn game_key(name: &str) -> String {
    name.trim()
        .trim_end_matches("(CM)")
        .chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MozaPreset {
    pub id: String,
    pub name: String,
    pub device_type: String,
    #[serde(default)]
    pub devices: Vec<String>,
    pub device_params: Value,
    #[serde(default)]
    pub games: Value,
    #[serde(flatten)]
    extra: serde_json::Map<String, Value>,
}

impl MozaPreset {
    fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty()
            || self.name.trim().is_empty()
            || !self.device_params.is_object()
        {
            return Err("The MOZA preset is missing its ID, name or device parameters.".into());
        }
        Ok(())
    }

    /// Pit House marks presets people made themselves.
    pub fn unofficial(&self) -> bool {
        self.extra.get("isOfficial").and_then(Value::as_bool) == Some(false)
    }

    /// Pit House tags a preset with the games it was tuned for.
    pub fn made_for(&self, game: &str) -> bool {
        let wanted = game_key(game);
        self.extra
            .get("tags")
            .and_then(Value::as_array)
            .is_some_and(|tags| {
                tags.iter()
                    .filter_map(Value::as_str)
                    .any(|tag| game_key(tag) == wanted)
            })
    }

    pub fn last_modified(&self) -> &str {
        self.extra
            .get("lastModified")
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    pub fn tags(&self) -> Vec<String> {
        self.extra
            .get("tags")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    }

    pub fn into_profile(self) -> LightingProfile {
        let id = uuid::Uuid::parse_str(&self.id).unwrap_or_else(|_| {
            uuid::Uuid::new_v5(
                &uuid::Uuid::NAMESPACE_OID,
                format!("KimDog MOZA preset:{}", self.id).as_bytes(),
            )
        });
        let mut profile = crate::lighting::default_profiles().remove(0);
        profile.id = id.to_string();
        profile.name = self.name.trim().chars().take(128).collect();
        profile.description.clear();
        profile.category = match self.device_type.as_str() {
            "Motor" => crate::presets::Category::Wheelbase,
            "Pedals" => crate::presets::Category::Pedals,
            "Meter" => crate::presets::Category::Meter,
            "Farming Control Panel" => crate::presets::Category::FarmingControlPanel,
            "Vibration Module" => crate::presets::Category::VibrationModule,
            _ => crate::presets::Category::SteeringWheel,
        };
        profile.automatic_import = true;
        self.apply_lighting_defaults(&mut profile);
        profile.moza = Some(self);
        profile
    }

    pub fn apply_lighting_defaults(&self, profile: &mut LightingProfile) {
        let params = &self.device_params;
        if let Some(brightness) = params["newIndicatorGroupBrightness"]
            .as_u64()
            .filter(|value| *value <= 100)
        {
            profile.brightness = brightness as u8;
        }
        if let Some(enabled) = params["indicatorGroupState"]
            .as_u64()
            .filter(|value| *value <= 1)
        {
            profile.rpm_enabled = enabled == 1;
        }
        if let Some(colour) = params["standbyModeIndicatorLightOnColors"][0]
            .as_str()
            .filter(|colour| crate::lighting::parse_colour(colour).is_some())
        {
            profile.colour = colour.to_owned();
        }
    }
}

#[derive(Serialize)]
pub struct MozaBase {
    pub id: String,
    pub name: String,
    pub device_type: String,
    pub devices: Vec<String>,
    pub imported: bool,
}

pub struct Catalog {
    presets: std::collections::BTreeMap<String, (MozaPreset, bool)>,
    pub warnings: Vec<String>,
}

impl Catalog {
    pub fn read(folder: &Path) -> Result<Self, String> {
        let mut catalog = Self::bundled()?;
        catalog.include_folder(folder)?;
        Ok(catalog)
    }

    pub fn bundled() -> Result<Self, String> {
        let defaults =
            serde_json::from_str::<Vec<MozaPreset>>(OFFICIAL).map_err(|error| error.to_string())?;
        Ok(Self {
            presets: defaults
                .into_iter()
                .map(|preset| (preset.id.clone(), (preset, false)))
                .collect(),
            warnings: Vec::new(),
        })
    }

    fn scan(&mut self, folder: &Path, depth: u8) -> Result<(), String> {
        if depth > 8 {
            return Ok(());
        }
        let mut paths: Vec<_> = fs::read_dir(folder)
            .map_err(|error| error.to_string())?
            .collect::<Result<_, _>>()
            .map_err(|error| error.to_string())?;
        paths.sort_by_key(|entry| entry.file_name());
        for entry in paths {
            let path = entry.path();
            let kind = entry.file_type().map_err(|error| error.to_string())?;
            if kind.is_dir() {
                self.scan(&path, depth + 1)?;
            } else if kind.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("mzpreset"))
            {
                match File::open(&path)
                    .map_err(|error| error.to_string())
                    .and_then(read_archive)
                {
                    Ok(preset) => {
                        self.presets.insert(preset.id.clone(), (preset, true));
                    }
                    Err(error) => self
                        .warnings
                        .push(format!("{}: {error}", entry.file_name().to_string_lossy())),
                }
            }
        }
        Ok(())
    }

    pub fn bases(&self) -> Vec<MozaBase> {
        let mut bases: Vec<_> = self
            .presets
            .values()
            .map(|(preset, imported)| MozaBase {
                id: preset.id.clone(),
                name: preset.name.clone(),
                device_type: preset.device_type.clone(),
                devices: preset.devices.clone(),
                imported: *imported,
            })
            .collect();
        bases.sort_by_key(|base| {
            (
                !base.imported,
                base.device_type.clone(),
                base.name.to_lowercase(),
            )
        });
        bases
    }

    pub fn include_folder(&mut self, folder: &Path) -> Result<(), String> {
        if folder.is_dir() {
            self.scan(folder, 0)?;
        }
        Ok(())
    }

    pub fn into_presets(self) -> impl Iterator<Item = MozaPreset> {
        self.presets.into_values().map(|(preset, _)| preset)
    }

    pub fn get(&self, id: &str) -> Option<&MozaPreset> {
        self.presets.get(id).map(|(preset, _)| preset)
    }
}

fn read_archive(mut reader: impl Read + std::io::Seek) -> Result<MozaPreset, String> {
    if reader
        .seek(std::io::SeekFrom::End(0))
        .map_err(|e| e.to_string())?
        > MAX_FILE_BYTES as u64
    {
        return Err("The preset file exceeds 8 MiB.".into());
    }
    reader.rewind().map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(reader).map_err(|error| error.to_string())?;
    let member = zip
        .by_name("preset.json")
        .map_err(|error| error.to_string())?;
    if member.size() > MAX_PRESET_BYTES {
        return Err("The preset data exceeds 1 MiB.".into());
    }
    let mut bytes = Vec::new();
    member
        .take(MAX_PRESET_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_PRESET_BYTES {
        return Err("The preset data exceeds 1 MiB.".into());
    }
    let preset: MozaPreset = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
    preset.validate()?;
    Ok(preset)
}

pub fn import(folder: &Path, bytes: Vec<u8>) -> Result<(), String> {
    let preset = read_archive(std::io::Cursor::new(&bytes))?;
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let name = uuid::Uuid::parse_str(&preset.id).unwrap_or_else(|_| uuid::Uuid::new_v4());
    let path = folder.join(format!("{name}.mzpreset"));
    let mut file = match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(file) => file,
        Err(error)
            if error.kind() == std::io::ErrorKind::AlreadyExists
                && fs::read(&path).ok().as_deref() == Some(&bytes) =>
        {
            return Ok(())
        }
        Err(error) => return Err(format!("Could not import {}: {error}", preset.name)),
    };
    if let Err(error) = std::io::Write::write_all(&mut file, &bytes).and_then(|()| file.sync_all())
    {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(error.to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    #[test]
    fn reads_bundled_bases_and_imports_pit_house_zip() {
        let folder = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let initial = Catalog::read(&folder).unwrap();
        assert_eq!(initial.bases().len(), 421);
        let id = uuid::Uuid::new_v4().to_string();
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive
            .start_file(
                "preset.json",
                zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated),
            )
            .unwrap();
        let payload = serde_json::json!({
            "id": id, "name": "Test wheel base", "deviceType": "Steering Wheel", "devices": ["CS"],
            "deviceParams": {"newIndicatorGroupBrightness": 42, "indicatorGroupState": 0,
            "standbyModeIndicatorLightOnColors": ["#ffff00"], "unknown": [1,2,3]}
        });
        archive.write_all(payload.to_string().as_bytes()).unwrap();
        let bytes = archive.finish().unwrap().into_inner();
        import(&folder, bytes).unwrap();

        let catalog = Catalog::read(&folder).unwrap();
        assert_eq!(catalog.bases().len(), 422);
        let imported = catalog.get(&id).unwrap();
        assert_eq!(imported.device_params, payload["deviceParams"]);
        let mut profile = crate::lighting::default_profiles().remove(0);
        imported.apply_lighting_defaults(&mut profile);
        assert_eq!(profile.brightness, 42);
        assert_eq!(profile.colour, "#ffff00");
        assert!(!profile.rpm_enabled);
        profile.id = uuid::Uuid::new_v4().to_string();
        profile.name = "My wheel".into();
        profile.moza = Some(imported.clone());
        let settings = folder.join("settings.ini");
        let legacy = folder.join("legacy");
        let mut store = crate::presets::Store::open(settings.clone(), &legacy);
        store
            .change(|prefs| {
                prefs.custom_profiles.push(profile);
                Ok(())
            })
            .unwrap();
        let reopened = crate::presets::Store::open(settings, &legacy);
        assert_eq!(
            reopened.preferences.custom_profiles[0]
                .moza
                .as_ref()
                .unwrap()
                .device_params,
            payload["deviceParams"]
        );
        fs::remove_dir_all(folder).unwrap();
    }
}
