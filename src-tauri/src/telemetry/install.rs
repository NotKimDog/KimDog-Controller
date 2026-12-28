use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const FS22_ARCHIVE: &[u8] = include_bytes!("../../resources/telemetry/FS22_KimDog_Telemtry.zip");
const FS25_ARCHIVE: &[u8] = include_bytes!("../../resources/telemetry/FS25_KimDog_Telmetry.zip");
const FS19_ARCHIVE: &[u8] = include_bytes!("../../resources/telemetry/FS19_KimDog_Telemetry.zip");

pub fn install(game: &str, documents: &Path, directory: Option<&str>) -> Result<PathBuf, String> {
    install_package(game, documents, directory, false)
}

fn install_package(
    game: &str,
    documents: &Path,
    directory: Option<&str>,
    automatic: bool,
) -> Result<PathBuf, String> {
    #[cfg(windows)]
    if game == "carx-drift-racing-online" {
        return super::carx_setup::install(Path::new(directory.unwrap_or_default()));
    }
    #[cfg(windows)]
    if game == "rfactor1" {
        return super::games::rfactor1::install(
            Path::new(directory.unwrap_or_default()),
            "rFactor.exe",
        );
    }
    #[cfg(windows)]
    if game == "automobilista" {
        return super::games::rfactor1::install(
            Path::new(directory.unwrap_or_default()),
            "AMS.exe",
        );
    }
    #[cfg(windows)]
    if game == "rfactor2" {
        return super::games::rfactor2::install(Path::new(directory.unwrap_or_default()));
    }
    static INSTALL: parking_lot::Mutex<()> = parking_lot::const_mutex(());
    let _guard = INSTALL.lock();
    if !cfg!(windows) {
        return Err("These telemetry packages are for Windows.".into());
    }
    if let Some(&(name, _)) = super::games::dirt_rally_2::GAMES
        .iter()
        .find(|(_, id)| *id == game)
    {
        return configure_dirt_rally(documents, name, automatic);
    }
    if game == super::games::ea_sports_wrc::ID {
        return super::games::ea_sports_wrc::configure(documents);
    }
    if game == "beamng-drive" {
        let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        return install_beamng(
            Path::new(directory.unwrap_or_default()),
            local_app_data.as_deref(),
        );
    }
    if game == "ac" {
        let directory = Path::new(directory.unwrap_or_default());
        if !directory.is_absolute() || !directory.join("acs.exe").is_file() {
            return Err(
                "Choose the original Assetto Corsa install folder containing acs.exe.".into(),
            );
        }
        if !directory.join("extension/internal/lua-sdk").is_dir() {
            return Err(
                "Install Custom Shaders Patch before adding the KimDog Controller Lua app.".into(),
            );
        }
        let target = directory.join("apps/lua/KimDogTelemetry");
        for (file, data) in [
            (
                "manifest.ini",
                include_str!("../../resources/telemetry/assetto-corsa-csp/manifest.ini"),
            ),
            (
                "KimDogTelemetry.lua",
                include_str!("../../resources/telemetry/assetto-corsa-csp/KimDogTelemetry.lua"),
            ),
        ] {
            let path = target.join(file);
            if fs::read(&path).ok().as_deref() != Some(data.as_bytes()) {
                crate::presets::atomic_save(&path, data.as_bytes())
                    .map_err(|error| error.to_string())?;
            }
        }
        return Ok(target);
    }
    if game == "fs19" {
        return install_farming_19(documents);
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
            let mods = farming_mods_folder(&game, &format!("Farming Simulator {year}"))?;
            (mods.join(filename), archive)
        }
        _ => return Err("There is no installable telemetry package for this game.".into()),
    };
    let folder = destination.parent().ok_or("Missing plug-in directory.")?;
    fs::create_dir_all(folder)
        .map_err(|err| format!("Could not create {}: {err}", folder.display()))?;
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
            let existing = fs::read(&destination).map_err(|error| error.to_string())?;
            if existing == bytes {
                return Ok(destination);
            }
            if is_kimdog_truck_plugin(&existing) {
                crate::presets::atomic_save(&destination, bytes)
                    .map_err(|error| error.to_string())?;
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

fn install_beamng(directory: &Path, local_app_data: Option<&Path>) -> Result<PathBuf, String> {
    let root = directory
        .ancestors()
        .take(3)
        .find(|path| path.is_absolute() && path.join("BeamNG.drive.exe").is_file())
        .ok_or("Choose the BeamNG.drive installation folder.")?;
    let startup = root.join("startup.ini");
    let config = match ini::Ini::load_from_file_noescape(&startup) {
        Ok(config) => config,
        Err(ini::Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => ini::Ini::new(),
        Err(error) => return Err(format!("Could not read BeamNG startup.ini: {error}")),
    };
    let user_root = match config
        .section(Some("filesystem"))
        .and_then(|section| section.get("UserPath"))
        .map(str::trim)
        .filter(|path| !path.is_empty())
    {
        Some(path) => root.join(path),
        None => local_app_data
            .ok_or("Could not locate the BeamNG user folder.")?
            .join("BeamNG/BeamNG.drive"),
    };
    let user_folder = [user_root.join("current"), user_root]
        .into_iter()
        .find(|path| path.join("settings").is_dir())
        .ok_or("Launch BeamNG.drive once to create its user folder, then try again.")?;
    let destination = user_folder.join("mods/KimDog_BeamNG_Telemetry.zip");
    let mut archive = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    archive
        .start_file(
            "lua/vehicle/protocols/kimdogController.lua",
            zip::write::SimpleFileOptions::default(),
        )
        .map_err(|error| error.to_string())?;
    archive
        .write_all(include_bytes!(
            "../../resources/telemetry/beamng/kimdogController.lua"
        ))
        .map_err(|error| error.to_string())?;
    let bytes = archive
        .finish()
        .map_err(|error| error.to_string())?
        .into_inner();
    if fs::read(&destination).ok().as_deref() != Some(bytes.as_slice()) {
        crate::presets::atomic_save(&destination, &bytes).map_err(|error| error.to_string())?;
    }
    Ok(destination)
}

fn farming_mods_folder(game: &Path, title: &str) -> Result<PathBuf, String> {
    let settings = fs::read_to_string(game.join("gameSettings.xml"))
        .map_err(|_| format!("Launch {title} once before installing the mod."))?;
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
    Ok(mods)
}

fn install_farming_19(documents: &Path) -> Result<PathBuf, String> {
    let game = documents.join("My Games").join("FarmingSimulator2019");
    let mods = farming_mods_folder(&game, "Farming Simulator 19")?;
    let destination = mods.join("FS19_KimDog_Telemetry.zip");
    if fs::read(&destination).ok().as_deref() != Some(FS19_ARCHIVE) {
        crate::presets::atomic_save(&destination, FS19_ARCHIVE)
            .map_err(|error| error.to_string())?;
    }
    Ok(destination)
}

#[cfg(windows)]
pub(crate) fn start(state: &std::sync::Arc<crate::state::AppState>) {
    use std::sync::atomic::Ordering;
    let app = std::sync::Arc::downgrade(state);
    crate::spawn_named("telemetry-install", move || {
        let Some(initial) = app.upgrade() else { return };
        let documents = initial.documents.clone();
        drop(initial);
        let settings = documents.join("KimDog Controller");
        if !crate::account::settings_sync::preferences(&settings).automatic_telemetry_setup {
            return;
        }
        let integrations = super::supported_games();
        let mut system = sysinfo::System::new();
        loop {
            let Some(state) = app.upgrade() else { return };
            if state.rgb_stop.load(Ordering::Acquire)
                || !crate::account::settings_sync::preferences(&settings).automatic_telemetry_setup
            {
                return;
            }
            drop(state);
            let Ok(config) = crate::games::config::read(&documents) else {
                return;
            };
            let running =
                crate::games::detection::running_games(&mut system, config.games, Some(&documents));
            match crate::games::installations::discover(&documents, None) {
                Ok(installed) => {
                    for game in installed {
                        if !game.executable.is_file() {
                            continue;
                        }
                        let name = game.name.trim();
                        if running.iter().any(|running| running == name) {
                            continue;
                        }
                        let Some(integration) = integrations.iter().find(|integration| {
                            integration.name == name
                                && matches!(integration.setup_mode, super::SetupMode::Automatic)
                        }) else {
                            continue;
                        };
                        match install_package(
                            integration.id.as_str(),
                            &documents,
                            game.folder.to_str(),
                            true,
                        ) {
                            Ok(_) => {
                                tracing::debug!(game = name, "Bundled telemetry is up to date")
                            }
                            Err(error) => {
                                tracing::debug!(game = name, %error, "Automatic telemetry setup skipped")
                            }
                        }
                    }
                }
                Err(error) => {
                    tracing::info!(%error, "Automatic telemetry setup could not scan games")
                }
            }
            std::thread::sleep(std::time::Duration::from_secs(30));
        }
    });
}

fn is_kimdog_truck_plugin(data: &[u8]) -> bool {
    data.starts_with(b"MZ")
        && [b"KimDog-Studios".as_slice(), b"kimdog-telemetry".as_slice()]
            .into_iter()
            .all(|marker| data.windows(marker.len()).any(|part| part == marker))
}

fn configure_dirt_rally(documents: &Path, game: &str, automatic: bool) -> Result<PathBuf, String> {
    let folder = dirt_settings_folder(documents, game);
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
        let (updated, _) =
            rewrite_dirt_udp(&original, automatic).map_err(|error| format!("{name}: {error}"))?;
        configurations.push((path, original, updated));
    }
    if configurations.is_empty() {
        return Err(format!(
            "Launch {game} once, then close it to generate its settings."
        ));
    }
    // Whatever another program set up keeps getting the data, through KimDog.
    for (_, original, _) in &configurations {
        if let Some(port) = dirt_other_port(original) {
            super::forward::add_port(documents, game, port)?;
        }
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

fn dirt_settings_folder(documents: &Path, game: &str) -> PathBuf {
    documents
        .join("My Games")
        .join(game)
        .join("hardwaresettings")
}

pub(super) fn dirt_udp_configured(documents: &Path, game: &str) -> bool {
    let folder = dirt_settings_folder(documents, game);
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

/// The port of a feed already sent to this PC for something other than KimDog.
fn dirt_other_port(original: &[u8]) -> Option<u16> {
    use quick_xml::events::Event;

    let mut reader = quick_xml::Reader::from_reader(original);
    loop {
        match reader.read_event().ok()? {
            Event::Start(tag) | Event::Empty(tag) if tag.name().as_ref() == "udp" => {
                let value = |key: &str| {
                    tag.attributes()
                        .flatten()
                        .find(|attribute| attribute.key.as_ref() == key)
                        .and_then(|attribute| {
                            attribute
                                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .ok()
                        })
                        .map(|value| value.into_owned())
                };
                return (value("enabled")? == "true" && value("ip")? == "127.0.0.1")
                    .then(|| value("port")?.parse().ok())
                    .flatten()
                    .filter(|port| *port != 20777);
            }
            Event::Eof => return None,
            _ => {}
        }
    }
}

fn dirt_udp_xml(original: &[u8]) -> Result<(Vec<u8>, bool), String> {
    rewrite_dirt_udp(original, false)
}

fn rewrite_dirt_udp(original: &[u8], automatic: bool) -> Result<(Vec<u8>, bool), String> {
    use quick_xml::events::{BytesStart, Event};

    let mut reader = quick_xml::Reader::from_reader(original);
    let mut writer = quick_xml::Writer::new(Vec::new());
    let mut depth = 0;
    let mut motion_depth = None;
    let mut found = false;
    let mut matched = [false; 4];
    loop {
        let event = reader.read_event().map_err(|error| error.to_string())?;
        if automatic {
            if let Event::Start(tag) | Event::Empty(tag) = &event {
                if tag.name().as_ref() == "custom_udp" && motion_depth == Some(depth) {
                    for attr in tag.attributes() {
                        let attr = attr.map_err(|error| error.to_string())?;
                        if attr.key.as_ref() == "enabled"
                            && attr
                                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                                .map_err(|error| error.to_string())?
                                .eq_ignore_ascii_case("true")
                        {
                            return Err("A custom UDP feed is already enabled. Review Configure to make changes.".into());
                        }
                    }
                }
            }
        }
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
                        if automatic && index == 0 && !matches!(value.as_ref(), "false" | "true") {
                            return Err(
                                "UDP has custom settings. Review Configure to make changes.".into(),
                            );
                        }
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
    if automatic && matched[0] && !configured {
        return Err(
            "UDP is already enabled with different settings. Review Configure to make changes."
                .into(),
        );
    }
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
        for (year, desc, archive) in [
            (2019, 51, FS19_ARCHIVE),
            (2022, 62, FS22_ARCHIVE),
            (2025, 92, FS25_ARCHIVE),
        ] {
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
        let external = br#"<settings><motion_platform><udp port="12345" enabled="true"/></motion_platform></settings>"#;
        assert!(rewrite_dirt_udp(external, true).is_err());
        assert!(rewrite_dirt_udp(external, false).is_ok());
        let custom = br#"<settings><motion_platform><udp enabled="false"/><custom_udp enabled="true"/></motion_platform></settings>"#;
        assert!(rewrite_dirt_udp(custom, true).is_err());
    }

    use super::*;

    #[test]
    fn beamng_installs_and_updates_the_addon_in_the_custom_user_folder() {
        use std::io::Read;

        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let user_folder = root.join("Custom BeamNG/current");
        fs::create_dir_all(user_folder.join("settings")).unwrap();
        fs::write(root.join("BeamNG.drive.exe"), b"fixture").unwrap();
        fs::write(
            root.join("startup.ini"),
            format!(
                "[filesystem]\nUserPath = {}\n",
                root.join("Custom BeamNG").display()
            ),
        )
        .unwrap();
        let path = install_beamng(&root, None).unwrap();
        assert_eq!(path, user_folder.join("mods/KimDog_BeamNG_Telemetry.zip"));
        let expected = fs::read(&path).unwrap();
        let mut archive = zip::ZipArchive::new(io::Cursor::new(&expected)).unwrap();
        let mut source = String::new();
        archive
            .by_name("lua/vehicle/protocols/kimdogController.lua")
            .unwrap()
            .read_to_string(&mut source)
            .unwrap();
        assert_eq!(
            source,
            include_str!("../../resources/telemetry/beamng/kimdogController.lua")
        );
        fs::write(&path, b"previous version").unwrap();
        assert_eq!(install_beamng(&root, None).unwrap(), path);
        assert_eq!(fs::read(&path).unwrap(), expected);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn fs19_install_reuses_the_mod_and_restores_the_bundled_copy() {
        if !cfg!(windows) {
            return;
        }
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let game = root.join("My Games").join("FarmingSimulator2019");
        fs::create_dir_all(&game).unwrap();
        fs::write(
            game.join("gameSettings.xml"),
            r#"<?xml version="1.0"?><gameSettings/>"#,
        )
        .unwrap();
        let path = install("fs19", &root, None).unwrap();
        assert_eq!(path, game.join("mods/FS19_KimDog_Telemetry.zip"));
        let expected = fs::read(&path).unwrap();
        assert_eq!(install("fs19", &root, None).unwrap(), path);
        fs::write(&path, b"another mod").unwrap();
        assert_eq!(install("fs19", &root, None).unwrap(), path);
        assert_eq!(fs::read(&path).unwrap(), expected);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn rfactor1_install_rejects_foreign_plugins_and_bad_roots() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        assert!(crate::telemetry::games::rfactor1::install(&root, "rFactor.exe").is_err());
        fs::create_dir_all(root.join("Plugins")).unwrap();
        fs::write(root.join("rFactor.exe"), b"fixture").unwrap();
        fs::write(root.join("Plugins/rFactorSharedMemoryMap.dll"), b"foreign").unwrap();
        assert!(crate::telemetry::games::rfactor1::install(&root, "rFactor.exe").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn rfactor2_install_rejects_foreign_plugins_and_bad_roots() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        assert!(crate::telemetry::games::rfactor2::install(&root).is_err());
        fs::create_dir_all(root.join("Plugins")).unwrap();
        fs::write(root.join("rFactor2.exe"), b"fixture").unwrap();
        fs::write(
            root.join("Plugins/rFactor2SharedMemoryMapPlugin64.dll"),
            b"foreign",
        )
        .unwrap();
        assert!(crate::telemetry::games::rfactor2::install(&root).is_err());
        fs::remove_dir_all(root).unwrap();
    }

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
        fs::write(&path, b"MZ old KimDog-Studios kimdog-telemetry").unwrap();
        assert_eq!(
            install_package("ats", &root, root.to_str(), true).unwrap(),
            path
        );
        assert!(is_kimdog_truck_plugin(&fs::read(&path).unwrap()));
        fs::remove_dir_all(root).unwrap();
    }
}
