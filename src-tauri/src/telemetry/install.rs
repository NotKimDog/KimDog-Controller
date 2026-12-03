use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub fn install(game: &str, documents: &Path, directory: Option<&str>) -> Result<PathBuf, String> {
    if !cfg!(windows) {
        return Err("These telemetry packages are for Windows.".into());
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
            let (year, payload): (&str, &[u8]) = if game == "fs22" {
                (
                    "2022",
                    include_bytes!("../../resources/telemetry/FS2022-moza.zip"),
                )
            } else {
                (
                    "2025",
                    include_bytes!("../../resources/telemetry/FS2025-moza.zip"),
                )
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
            (mods.join("moza.zip"), payload)
        }
        _ => return Err("There is no installable telemetry package for this game.".into()),
    };
    let folder = destination.parent().ok_or("Missing plug-in directory.")?;
    fs::create_dir_all(folder).map_err(|err| err.to_string())?;
    if matches!(game, "fs22" | "fs25") {
        for entry in fs::read_dir(folder).map_err(|err| err.to_string())? {
            let entry = entry.map_err(|err| err.to_string())?;
            if entry.path() != destination
                && entry
                    .file_name()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("moza")
            {
                return Err("Another MOZA mod is already present. Check the mods folder for duplicate telemetry mods.".into());
            }
        }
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

#[cfg(test)]
mod tests {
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
