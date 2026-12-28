use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Component, Path, PathBuf},
};

const ROOT_FILES: &[&str] = &[
    "input-mapping.ini",
    "indicator-stalks.ini",
    "app-preferences.ini",
    "GameConfigInfo.xml",
    "haptics.json",
    "wheel-lighting.json",
    "telemetry-forward.json",
    "themes.json",
    "units.json",
    "tablet-dashboards.json",
    "wheel-controls.json",
];
const MAX_BUNDLE: u64 = 32 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub compact_sidebar: bool,
    pub start_minimized: bool,
    pub privacy_mode: bool,
    pub developer_mode: bool,
    pub discord_rich_presence: bool,
    pub automatic_telemetry_setup: bool,
    pub compact_density: bool,
    pub close_to_tray: bool,
    pub minimize_to_tray: bool,
    pub performance_mode: bool,
    /// "dark", "light", "oled" or "system".
    pub theme: String,
    /// The accent colour, as #rrggbb.
    pub accent: String,
    /// "normal", "bold" or "black".
    pub text_weight: String,
    /// "geist", "mono" or "system".
    pub font: String,
    /// The first run has been done somewhere on this account, so another PC can
    /// take what was chosen instead of asking again.
    pub setup_complete: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            compact_sidebar: false,
            start_minimized: false,
            privacy_mode: false,
            developer_mode: false,
            discord_rich_presence: true,
            automatic_telemetry_setup: true,
            compact_density: false,
            close_to_tray: false,
            minimize_to_tray: true,
            performance_mode: false,
            theme: "dark".into(),
            accent: "#9d6bff".into(),
            text_weight: "normal".into(),
            font: "geist".into(),
            setup_complete: false,
        }
    }
}

#[derive(Serialize)]
pub struct Inventory {
    pub root: PathBuf,
    pub snapshots: Vec<String>,
    pub restore_pending: bool,
}

#[derive(Serialize, Deserialize)]
struct Bundle {
    version: u8,
    files: BTreeMap<String, String>,
}

fn backup_folder(root: &Path) -> PathBuf {
    root.join("Backups")
}
fn staged_file(root: &Path) -> PathBuf {
    root.join("Backups").join("restore-on-start.txt")
}

fn valid_path(name: &str) -> bool {
    if ROOT_FILES.contains(&name) {
        return true;
    }
    let parts: Vec<_> = name.split('/').collect();
    if !matches!(parts.as_slice(), ["Presets", _] | ["Presets", _, _]) {
        return false;
    }
    if parts.iter().any(|piece| {
        piece.is_empty()
            || piece.contains(['\\', ':'])
            || !matches!(
                Path::new(piece).components().next(),
                Some(Component::Normal(_))
            )
    }) {
        return false;
    }
    if parts.len() == 3
        && !crate::presets::Category::ALL
            .iter()
            .any(|category| category.folder() == parts[1])
    {
        return false;
    }
    let file = parts.last().unwrap();
    file.ends_with(".ini")
        && (file
            .strip_prefix("preset-")
            .and_then(|name| name.strip_suffix(".ini"))
            .is_some_and(|id| {
                !id.is_empty()
                    && id
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            })
            || matches!(*file, "settings.ini" | "wheel-rgb.ini" | "ambient-rgb.ini"))
}

pub fn preferences(root: &Path) -> Preferences {
    crate::app::migration::load_ini(&root.join("app-preferences.ini"), "Application")
        .unwrap_or_default()
        .unwrap_or_default()
}

/// When this PC's preferences were last changed, in milliseconds. 0 if never.
pub fn saved_at(root: &Path) -> u64 {
    fs::read_to_string(root.join("app-preferences.saved"))
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(0)
}

pub fn save_preferences(root: &Path, preferences: Preferences) -> Result<(), String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    save_preferences_at(root, preferences, now)
}

/// Saves preferences that were changed at a known time, such as the account's copy.
pub fn save_preferences_at(
    root: &Path,
    preferences: Preferences,
    saved: u64,
) -> Result<(), String> {
    crate::app::migration::save_ini(
        &root.join("app-preferences.ini"),
        "Application",
        &preferences,
        None,
    )?;
    fs::write(root.join("app-preferences.saved"), saved.to_string())
        .map_err(|error| error.to_string())
}

pub fn inventory(root: &Path) -> Inventory {
    let mut snapshots: Vec<_> = fs::read_dir(backup_folder(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|item| item.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|item| item.file_name().into_string().ok())
        .filter(|name| valid_name(name))
        .collect();
    snapshots.sort_unstable_by(|a, b| b.cmp(a));
    Inventory {
        root: root.to_owned(),
        snapshots,
        restore_pending: staged_file(root).is_file(),
    }
}

fn valid_name(name: &str) -> bool {
    name.starts_with("settings-")
        && (name.ends_with(".zip") || name.ends_with(".json"))
        && Path::new(name).components().count() == 1
        && !name.contains(['\\', ':'])
}

fn real_path(path: &Path) -> Result<(), String> {
    for part in path.ancestors() {
        let Ok(meta) = fs::symlink_metadata(part) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            return Err(format!(
                "Linked settings paths are unsupported: {}",
                part.display()
            ));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err(format!(
                    "Linked settings paths are unsupported: {}",
                    part.display()
                ));
            }
        }
    }
    Ok(())
}

fn add(root: &Path, name: &str, files: &mut BTreeMap<String, String>) -> Result<(), String> {
    if !valid_path(name) {
        return Ok(());
    }
    let path = root.join(name);
    real_path(&path)?;
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_file() && meta.len() <= MAX_BUNDLE => {
            files.insert(
                name.to_owned(),
                fs::read_to_string(&path).map_err(|err| err.to_string())?,
            );
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.to_string()),
    }
    Ok(())
}

pub fn export(root: &Path) -> Result<String, String> {
    let files = collect(root)?;
    save_bundle(root, &Bundle { version: 1, files })
}

/// Every settings file on this PC, by its path under the KimDog folder.
pub fn collect(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut files = BTreeMap::new();
    for name in ROOT_FILES {
        add(root, name, &mut files)?;
    }
    for folder in std::iter::once("Presets".to_owned()).chain(
        crate::presets::Category::ALL
            .iter()
            .map(|category| format!("Presets/{}", category.folder())),
    ) {
        let Ok(entries) = fs::read_dir(root.join(&folder)) else {
            continue;
        };
        for entry in entries {
            let entry = entry.map_err(|err| err.to_string())?;
            if let Ok(name) = entry.file_name().into_string() {
                add(root, &format!("{folder}/{name}"), &mut files)?;
            }
        }
    }
    Ok(files)
}

/// Queues these files to replace this PC's at the next start.
pub fn stage(root: &Path, files: BTreeMap<String, String>) -> Result<(), String> {
    let name = save_bundle(root, &Bundle { version: 1, files })?;
    // Queuing reads it back, which checks every path and file first.
    queue_restore(root, &name)
}

pub fn restore_pending(root: &Path) -> bool {
    staged_file(root).is_file()
}

const ZIP_ENTRY: &str = "settings.json";

fn save_bundle(root: &Path, bundle: &Bundle) -> Result<String, String> {
    use std::io::{Cursor, Write};
    let bytes = serde_json::to_vec(bundle).map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_BUNDLE {
        return Err("Settings bundle is larger than 32 MiB.".into());
    }
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    archive
        .start_file(ZIP_ENTRY, options)
        .map_err(|error| error.to_string())?;
    archive
        .write_all(&bytes)
        .map_err(|error| error.to_string())?;
    let archive = archive
        .finish()
        .map_err(|error| error.to_string())?
        .into_inner();
    let name = format!(
        "settings-{}-{}.zip",
        chrono::Utc::now().format("%Y%m%dT%H%M%S"),
        uuid::Uuid::new_v4().simple()
    );
    crate::presets::atomic_save(&backup_folder(root).join(&name), &archive)
        .map_err(|error| error.to_string())?;
    Ok(name)
}

fn read_bundle(path: &Path) -> Result<Bundle, String> {
    use std::io::{Cursor, Read};
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|error| error.to_string())?
        .take(MAX_BUNDLE + 65_537)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_BUNDLE + 65_536 {
        return Err("Settings backup exceeds the maximum archive size.".into());
    }
    if bytes.starts_with(b"PK\x03\x04") {
        let mut archive =
            zip::ZipArchive::new(Cursor::new(bytes)).map_err(|error| error.to_string())?;
        if archive.len() != 1 {
            return Err("Expected a KimDog Controller backup ZIP with one settings file.".into());
        }
        let file = archive.by_index(0).map_err(|error| error.to_string())?;
        if file.name() != ZIP_ENTRY
            || !file.is_file()
            || file.is_symlink()
            || file.size() > MAX_BUNDLE
        {
            return Err("The ZIP must contain only a settings.json file of up to 32 MiB.".into());
        }
        bytes = Vec::new();
        file.take(MAX_BUNDLE + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
    }
    if bytes.len() as u64 > MAX_BUNDLE {
        return Err("Settings bundle is larger than 32 MiB.".into());
    }
    let bundle: Bundle = serde_json::from_slice(&bytes).map_err(|err| err.to_string())?;
    if bundle.version != 1
        || bundle.files.len() > 3000
        || !bundle.files.keys().all(|name| valid_path(name))
    {
        return Err("This settings bundle is invalid or from an unsupported version.".into());
    }
    for (name, contents) in &bundle.files {
        if name.ends_with(".ini") {
            ini::Ini::load_from_str_opt(
                contents,
                ini::ParseOption {
                    enabled_quote: false,
                    ..Default::default()
                },
            )
            .map_err(|error| format!("{name}: {error}"))?;
        } else if name.ends_with(".json") {
            serde_json::from_str::<serde_json::Value>(contents)
                .map_err(|error| format!("{name}: {error}"))?;
        } else if !contents.contains("<Game_Config>") {
            return Err("The bundle contains an invalid game configuration.".into());
        }
    }
    Ok(bundle)
}

pub fn queue_restore(root: &Path, name: &str) -> Result<(), String> {
    if !valid_name(name) {
        return Err("Choose a KimDog Controller settings bundle.".into());
    }
    read_bundle(&backup_folder(root).join(name))?;
    crate::presets::atomic_save(&staged_file(root), name.as_bytes()).map_err(|err| err.to_string())
}

pub fn import_file(root: &Path, path: &Path) -> Result<String, String> {
    let bundle = read_bundle(path)?;
    save_bundle(root, &bundle)
}

pub fn restore_at_launch(root: &Path) -> Result<(), String> {
    let marker = staged_file(root);
    let name = match fs::read_to_string(&marker) {
        Ok(name) => name,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.to_string()),
    };
    if !valid_name(&name) {
        return Err("Invalid queued settings snapshot.".into());
    }
    let bundle = read_bundle(&backup_folder(root).join(name))?;
    for relative in bundle.files.keys() {
        real_path(&root.join(relative))?;
    }
    let rollback_name = export(root)?;
    let rollback = read_bundle(&backup_folder(root).join(rollback_name))?;
    let mut changed = Vec::new();
    for (relative, contents) in &bundle.files {
        let path = root.join(relative);
        if let Err(error) = crate::presets::atomic_save(&path, contents.as_bytes()) {
            for name in changed {
                let target = root.join(name);
                if let Some(previous) = rollback.files.get(name) {
                    let _ = crate::presets::atomic_save(&target, previous.as_bytes());
                } else {
                    let _ = fs::remove_file(target);
                }
            }
            return Err(format!("Could not restore {relative}: {error}"));
        }
        changed.push(relative);
    }
    fs::remove_file(marker).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn discord_presence_defaults_on_and_respects_an_explicit_opt_out() {
        let existing: Preferences = serde_json::from_str(r#"{"privacy_mode":true}"#).unwrap();
        assert!(existing.discord_rich_presence);
        assert!(existing.privacy_mode);
        let disabled: Preferences =
            serde_json::from_str(r#"{"discord_rich_presence":false}"#).unwrap();
        assert!(!disabled.discord_rich_presence);
    }

    use super::*;
    #[test]
    fn imports_legacy_json_as_a_zip_backup() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&root).unwrap();
        let legacy = root.join("legacy.json");
        fs::write(&legacy, br#"{"version":1,"files":{}}"#).unwrap();
        let imported = import_file(&root, &legacy).unwrap();
        assert!(imported.ends_with(".zip"));
        assert!(read_bundle(&backup_folder(&root).join(imported))
            .unwrap()
            .files
            .is_empty());
        fs::write(
            &legacy,
            br#"{"version":1,"files":{"../outside.ini":"[General]"}}"#,
        )
        .unwrap();
        assert!(import_file(&root, &legacy).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn backup_restore_preserves_previous_settings_and_rejects_path_escape() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        save_preferences(
            &root,
            Preferences {
                compact_sidebar: true,
                start_minimized: false,
                privacy_mode: true,
                developer_mode: true,
                discord_rich_presence: true,
                automatic_telemetry_setup: true,
                ..Default::default()
            },
        )
        .unwrap();
        let snapshot = export(&root).unwrap();
        assert!(snapshot.ends_with(".zip"));
        let archive = fs::read(backup_folder(&root).join(&snapshot)).unwrap();
        assert!(archive.starts_with(b"PK\x03\x04"));
        save_preferences(&root, Preferences::default()).unwrap();
        assert!(queue_restore(&root, "../snapshot.json").is_err());
        queue_restore(&root, &snapshot).unwrap();
        restore_at_launch(&root).unwrap();
        assert!(preferences(&root).compact_sidebar);
        assert!(preferences(&root).privacy_mode);
        assert!(preferences(&root).developer_mode);
        assert!(preferences(&root).discord_rich_presence);
        assert_eq!(inventory(&root).snapshots.len(), 2);
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod appearance_tests {
    use super::*;

    #[test]
    fn the_chosen_look_survives_a_save() {
        let root = std::env::temp_dir().join(format!("kimdog-look-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let chosen = Preferences {
            theme: "oled".into(),
            accent: "#22c55e".into(),
            ..Default::default()
        };
        save_preferences(&root, chosen.clone()).unwrap();
        save_preferences(&root, chosen).unwrap();
        let read = preferences(&root);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(
            (read.theme.as_str(), read.accent.as_str()),
            ("oled", "#22c55e")
        );
    }
}
