use crate::{presets::moza::Catalog, state::AppState};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::{Duration, SystemTime};

type Archive = (PathBuf, u64, Option<SystemTime>);

fn inventory(folder: &Path, depth: usize, files: &mut Vec<Archive>) -> std::io::Result<()> {
    if depth > 8 {
        return Ok(());
    }
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    for item in entries {
        let item = item?;
        let kind = item.file_type()?;
        let path = item.path();
        if kind.is_dir() {
            inventory(&path, depth + 1, files)?;
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("mzpreset"))
        {
            let meta = item.metadata()?;
            files.push((path, meta.len(), meta.modified().ok()));
        }
    }
    Ok(())
}

pub fn start(state: &Arc<AppState>) {
    let state = Arc::downgrade(state);
    crate::spawn_named("preset-import", move || watch(state));
}

fn watch(state: Weak<AppState>) {
    let mut last_inventory = None;
    while let Some(app) = state.upgrade() {
        let pit_house = app.documents.join("MOZA Pit House").join("Presets");
        let mut current = Vec::new();
        if let Err(error) = inventory(&pit_house, 0, &mut current) {
            tracing::warn!("could not scan the Pit House preset folder: {error}");
        }
        let refresh = inventory(&app.preset_folder, 0, &mut current);
        match refresh {
            Ok(()) => {
                current.sort_unstable();
                if last_inventory.as_ref() != Some(&current) {
                    match populate(&app, &pit_house) {
                        Ok(()) => last_inventory = Some(current),
                        Err(error) => tracing::warn!("automatic preset import: {error}"),
                    }
                }
            }
            Err(error) => tracing::warn!("could not scan for preset archives: {error}"),
        }
        drop(app);
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// Brings back imported presets that were deleted.
#[tauri::command]
pub async fn restore_presets(state: tauri::State<'_, Arc<AppState>>) -> Result<(), String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        app.presets.write().change(|preferences| {
            preferences.hidden_imports.clear();
            Ok(())
        })?;
        populate(&app, &app.documents.join("MOZA Pit House").join("Presets"))
    })
    .await
    .map_err(|error| error.to_string())?
}

fn populate(app: &AppState, pit_house: &Path) -> Result<(), String> {
    let mut catalog = Catalog::bundled()?;
    if let Err(error) = catalog.include_folder(pit_house) {
        tracing::warn!("could not read Pit House presets: {error}");
    }
    // KimDog imports take precedence when both sources have the same MOZA ID.
    catalog.include_folder(&app.preset_folder)?;
    for warning in &catalog.warnings {
        tracing::warn!("MOZA preset: {warning}");
    }
    for preset in catalog.into_presets() {
        app.presets
            .write()
            .add_automatic_import(preset.into_profile())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn materializes_catalog_once_and_preserves_existing_preset() {
        let documents = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let app = AppState::new(documents.clone(), documents.join("legacy"), false);
        let pit_house = documents.join("MOZA Pit House").join("Presets");
        populate(&app, &pit_house).unwrap();
        let preset = app
            .presets
            .read()
            .preferences
            .custom_profiles
            .iter()
            .find(|profile| matches!(profile.category, crate::presets::Category::Wheelbase))
            .unwrap()
            .clone();
        let path = app
            .preset_folder
            .join("Wheel Base")
            .join(format!("preset-{}.ini", preset.id));
        let bytes = fs::read(&path).unwrap();
        assert_eq!(app.presets.read().preferences.custom_profiles.len(), 421);

        let reopened = AppState::new(documents.clone(), documents.join("legacy"), false);
        populate(&reopened, &pit_house).unwrap();
        assert_eq!(
            reopened.presets.read().preferences.custom_profiles.len(),
            421
        );
        assert_eq!(fs::read(path).unwrap(), bytes);
        fs::remove_dir_all(documents).unwrap();
    }
}
