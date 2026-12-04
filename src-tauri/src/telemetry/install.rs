use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const FS22_ARCHIVE: &[u8] = include_bytes!("../../resources/telemetry/FS22_KimDog_Telemtry.zip");
const FS25_ARCHIVE: &[u8] = include_bytes!("../../resources/telemetry/FS25_KimDog_Telmetry.zip");

pub fn install(game: &str, documents: &Path, directory: Option<&str>) -> Result<PathBuf, String> {
    if !cfg!(windows) {
        return Err("These telemetry packages are for Windows.".into());
    }
    if game == "dirt-rally-2" {
        return configure_dirt_rally(documents);
    }
    let (destination, bytes): (PathBuf, &[u8]) = match game {
        "ats" | "ets2" => {
            let exe = if game == "ats" {
                "amtrucks.exe"
            } else {
                "eurotrucks2.exe"
            };
            let root = Path::new(directory.unwrap_or_default());
            if !root.is_absolute() {
                return Err("Enter the full game installation path.".into());
            }
            let bin = if root.join(exe).is_file() {
                root.to_path_buf()
            } else {
                root.join("bin").join("win_x64")
            };
            if !bin.join(exe).is_file() {
                return Err(format!("Could not find {exe} in this installation."));
            }
            (
                bin.join("plugins").join("kimdog-telemetry.dll"),
                include_bytes!("../../resources/telemetry/kimdog-telemetry.dll"),
            )
        }
        "fs22" | "fs25" => {
            let (year, filename, archive) = if game == "fs22" {
                (2022, "FS22_KimDog_Telemtry.zip", FS22_ARCHIVE)
            } else {
                (2025, "FS25_KimDog_Telmetry.zip", FS25_ARCHIVE)
            };
            let game = documents
                .join("My Games")
                .join(format!("FarmingSimulator{year}"));
            let settings = fs::read_to_string(game.join("gameSettings.xml"))
                .map_err(|_| "Launch Farming Simulator once before installing the mod.")?;
            let mut reader = quick_xml::Reader::from_str(&settings);
            let mut mods = game.join("mods");
            loop {
                match reader.read_event().map_err(|err| err.to_string())? {
                    quick_xml::events::Event::Start(tag) | quick_xml::events::Event::Empty(tag)
                        if tag.name().as_ref() == "modsDirectoryOverride" =>
                    {
                        let mut active = false;
                        let mut directory = None;
                        for attr in tag.attributes() {
                            let attr = attr.map_err(|err| err.to_string())?;
                            let value = attr
                                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .map_err(|err| err.to_string())?;
                            if attr.key.as_ref() == "active" {
                                active = value.eq_ignore_ascii_case("true");
                            }
                            if attr.key.as_ref() == "directory" {
                                directory = Some(PathBuf::from(value.as_ref()));
                            }
                        }
                        if active {
                            mods = directory
                                .filter(|path| path.is_absolute())
                                .ok_or("The custom mods directory must be an absolute path.")?;
                        }
                    }
                    quick_xml::events::Event::Eof => break,
                    _ => {}
                }
            }
            (mods.join(filename), archive)
        }
        _ => return Err("There is no installable telemetry package for this game.".into()),
    };
    let folder = destination.parent().ok_or("Missing plug-in directory.")?;
    fs::create_dir_all(folder).map_err(|err| err.to_string())?;
    if matches!(game, "fs22" | "fs25") {
        if fs::read(&destination).ok().as_deref() != Some(bytes) {
            crate::presets::atomic_save(&destination, bytes).map_err(|error| error.to_string())?;
        }
        return Ok(destination);
    }
    let mut file = match fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&destination)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            if fs::read(&destination).ok().as_deref() == Some(bytes) {
                return Ok(destination);
            }
            return Err("An existing telemetry file is already installed at that path.".into());
        }
        Err(error) => return Err(error.to_string()),
    };
    if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(&destination);
        return Err(error.to_string());
    }
    Ok(destination)
}

fn configure_dirt_rally(documents: &Path) -> Result<PathBuf, String> {
    static CONFIGURATION: parking_lot::Mutex<()> = parking_lot::const_mutex(());
    let _guard = CONFIGURATION.lock();
    let folder = dirt_settings_folder(documents);
    let mut configurations = Vec::new();
    for name in [
        "hardware_settings_config.xml",
        "hardware_settings_config_vr.xml",
    ] {
        let path = folder.join(name);
        let original = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("Could not read {name}: {error}")),
        };
        let (updated, _) = dirt_udp_xml(&original).map_err(|error| format!("{name}: {error}"))?;
        configurations.push((path, original, updated));
    }
    if configurations.is_empty() {
        return Err("Launch DiRT Rally 2.0 once, then close it to generate its settings.".into());
    }
    for (path, original, updated) in configurations {
        if original == updated {
            continue;
        }
        let backup = path.with_extension("xml.kimdog-backup");
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&backup)
        {
            Ok(mut file) => {
                if let Err(error) = file.write_all(&original).and_then(|_| file.sync_all()) {
                    drop(file);
                    let _ = fs::remove_file(&backup);
                    return Err(format!("Could not back up the game settings: {error}"));
                }
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(format!("Could not back up the game settings: {error}")),
        }
        crate::presets::atomic_save(&path, &updated)
            .map_err(|error| format!("Could not save {}: {error}", path.display()))?;
    }
    Ok(folder)
}

fn dirt_settings_folder(documents: &Path) -> PathBuf {
    documents
        .join("My Games")
        .join("DiRT Rally 2.0")
        .join("hardwaresettings")
}

pub(super) fn dirt_udp_configured(documents: &Path) -> bool {
    let folder = dirt_settings_folder(documents);
    let mut found = false;
    for name in [
        "hardware_settings_config.xml",
        "hardware_settings_config_vr.xml",
    ] {
        match fs::read(folder.join(name)) {
            Ok(bytes) => {
                found = true;
                if !dirt_udp_xml(&bytes).is_ok_and(|(_, configured)| configured) {
                    return false;
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return false,
        }
    }
    found
}

fn dirt_udp_xml(original: &[u8]) -> Result<(Vec<u8>, bool), String> {
    use quick_xml::events::{BytesStart, Event};

    let mut reader = quick_xml::Reader::from_reader(original);
    let mut writer = quick_xml::Writer::new(Vec::new());
    let mut depth = 0;
    let mut motion_depth = None;
    let mut found = false;
    let mut matched = [false; 4];
    loop {
        let event = reader.read_event().map_err(|error| error.to_string())?;
        let tag = match &event {
            Event::Start(tag) | Event::Empty(tag)
                if tag.name().as_ref() == "udp" && motion_depth == Some(depth) =>
            {
                Some(tag)
            }
            _ => None,
        };
        if let Some(tag) = tag {
            if found {
                return Err("Found multiple UDP settings in motion_platform.".into());
            }
            found = true;
            let settings = [
                ("enabled", "true"),
                ("extradata", "3"),
                ("ip", "127.0.0.1"),
                ("port", "20777"),
                ("delay", "1"),
            ];
            let mut updated = BytesStart::new("udp");
            for attr in tag.attributes() {
                let attr = attr.map_err(|error| error.to_string())?;
                if let Some(index) = settings
                    .iter()
                    .position(|(key, _)| attr.key.as_ref() == *key)
                {
                    if index < matched.len() {
                        let value = attr
                            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                            .map_err(|error| error.to_string())?;
                        matched[index] = value == settings[index].1;
                    }
                } else {
                    updated.push_attribute(attr);
                }
            }
            for setting in settings {
                updated.push_attribute(setting);
            }
            let replacement = if matches!(event, Event::Start(_)) {
                depth += 1;
                Event::Start(updated)
            } else {
                Event::Empty(updated)
            };
            writer
                .write_event(replacement)
                .map_err(|error| error.to_string())?;
            continue;
        }
        match &event {
            Event::Start(tag) => {
                depth += 1;
                if tag.name().as_ref() == "motion_platform" {
                    motion_depth = Some(depth);
                }
            }
            Event::End(_) => {
                if motion_depth == Some(depth) {
                    motion_depth = None;
                }
                depth -= 1;
            }
            Event::Eof => break,
            _ => {}
        }
        writer
            .write_event(event)
            .map_err(|error| error.to_string())?;
    }
    if !found || depth != 0 {
        return Err(
            "Could not find a valid motion_platform UDP entry. Use the game's manual setup.".into(),
        );
    }
    let configured = matched.into_iter().all(|value| value);
    Ok((
        if configured {
            original.to_vec()
        } else {
            writer.into_inner()
        },
        configured,
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn packages_each_farming_version_with_its_own_protocol_identity() {
        use std::io::Read;
        for (year, desc, archive) in [(2022, 62, FS22_ARCHIVE), (2025, 92, FS25_ARCHIVE)] {
            let mut zip = zip::ZipArchive::new(io::Cursor::new(archive)).unwrap();
            let mut manifest = String::new();
            zip.by_name("modDesc.xml")
                .unwrap()
                .read_to_string(&mut manifest)
                .unwrap();
            let expected_manifest = include_str!("../../resources/telemetry/farming/modDesc.xml")
                .replace("KIMDOG_DESC_VERSION", &desc.to_string());
            assert_eq!(
                manifest.replace("\r\n", "\n"),
                expected_manifest.replace("\r\n", "\n")
            );
            let mut lua = String::new();
            zip.by_name("KimDogTelemetry.lua")
                .unwrap()
                .read_to_string(&mut lua)
                .unwrap();
            let expected_lua =
                include_str!("../../resources/telemetry/farming/KimDogTelemetry.lua")
                    .replace("KIMDOG_GAME_YEAR", &(year % 100).to_string());
            assert_eq!(
                lua.replace("\r\n", "\n"),
                expected_lua.replace("\r\n", "\n")
            );
            assert!(zip.by_name("icon.png").is_ok());
        }
    }

    #[test]
    fn dirt_configuration_changes_only_the_motion_platform_udp_entry() {
        let xml = br#"<settings><udp enabled="false"/><motion_platform><udp enabled="false" extra="keep"/><custom_udp enabled="false"/></motion_platform></settings>"#;
        let (configured, was_enabled) = dirt_udp_xml(xml).unwrap();
        assert!(!was_enabled);
        assert_eq!(configured, br#"<settings><udp enabled="false"/><motion_platform><udp extra="keep" enabled="true" extradata="3" ip="127.0.0.1" port="20777" delay="1"/><custom_udp enabled="false"/></motion_platform></settings>"#);
        assert_eq!(dirt_udp_xml(&configured).unwrap(), (configured, true));
        let manual = br#"<settings><motion_platform><udp port="20777" enabled="true" delay="2" ip="127.0.0.1" extradata="3" /></motion_platform></settings>"#;
        assert_eq!(dirt_udp_xml(manual).unwrap(), (manual.to_vec(), true));
        assert!(dirt_udp_xml(b"<settings><motion_platform/></settings>").is_err());
    }

    use super::*;

    #[test]
    fn installs_and_reuses_scs_payload_without_overwriting_another_plugin() {
        if !cfg!(windows) {
            return;
        }
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(root.join("bin/win_x64")).unwrap();
        fs::write(root.join("bin/win_x64/amtrucks.exe"), b"fixture").unwrap();
        let path = install("ats", &root, root.to_str()).unwrap();
        assert_eq!(install("ats", &root, root.to_str()).unwrap(), path);
        fs::write(&path, b"another DLL").unwrap();
        assert!(install("ats", &root, root.to_str()).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"another DLL");
        fs::remove_dir_all(root).unwrap();
    }
}
