use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::Duration,
};

const KINO_URL: &str =
    "https://github.com/trbflxr/kino/releases/download/v3.39.1/kino_3.39.1_win.zip";
const KINO_HASH: &str = "f91c7ed090f1d88b71da6a381c499f7980343dff50170f3aadb9877bfc1652b2";
const KSL_HASH: &str = "ac48fae06e08a4997ef92580629e389ac9a00db0afe5145729b73f43f059a355";
const ERIN_URL: &str = "https://raw.githubusercontent.com/ErinSteph/ErinsMod/4655213954666a5e9e809c4cb016b860b8eb1b1c/ErinsMod.ksm";
const ERIN_HASH: &str = "e869ec7d512ecb7c0ab9808feeb8ca005136b6fe502c6ce4c3b3d13ea2585035";
const KINO_FILES: &[&str] = &[
    "kino/mods/kino.dll",
    "kino/extensions/KSL.CarX.kse",
    "winhttp.dll",
];
const ERIN_FILE: &str = "kino/mods/ErinsMod.ksm";

pub(super) fn install(root: &Path) -> Result<PathBuf, String> {
    static INSTALL: parking_lot::Mutex<()> = parking_lot::const_mutex(());
    let _guard = INSTALL.lock();
    if !root.is_absolute() || !root.join("Drift Racing Online.exe").is_file() {
        return Err("Choose the CarX Drift Racing Online install folder.".into());
    }
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    let manifest = root
        .parent()
        .and_then(Path::parent)
        .map(|steamapps| steamapps.join("appmanifest_635260.acf"))
        .and_then(|path| fs::read_to_string(path).ok());
    if !manifest.as_deref().is_some_and(moddable) {
        return Err("Select the moddable branch in CarX Steam Properties > Betas first.".into());
    }
    ensure_game_closed()?;

    let missing: Vec<_> = KINO_FILES
        .iter()
        .copied()
        .filter(|name| !root.join(name).is_file())
        .collect();
    let erin_missing = !root.join(ERIN_FILE).is_file();
    if missing.is_empty() && !erin_missing {
        return Ok(root.join("kino/mods"));
    }
    let proxy = root.join("winhttp.dll");
    if proxy.exists()
        && !matches_digest(
            &fs::read(&proxy).map_err(|error| error.to_string())?,
            KSL_HASH,
        )
    {
        return Err("A different winhttp.dll is installed. Review your existing CarX mod loader before adding telemetry.".into());
    }

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|error| error.to_string())?;
    let mut files = Vec::new();
    if !missing.is_empty() {
        let data = download(&client, KINO_URL, KINO_HASH, 16 * 1024 * 1024)?;
        let mut zip = zip::ZipArchive::new(Cursor::new(data)).map_err(|error| error.to_string())?;
        for name in missing {
            let entry = (0..zip.len())
                .find(|&index| {
                    zip.name_for_index(index)
                        .is_some_and(|entry| entry.replace('\\', "/") == name)
                })
                .ok_or_else(|| format!("KiNO release is missing {name}."))?;
            let item = zip
                .by_index(entry)
                .map_err(|error| format!("{name}: {error}"))?;
            let mut bytes = Vec::new();
            item.take(16 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            if bytes.len() > 16 * 1024 * 1024 {
                return Err("A KiNO package entry is larger than expected.".into());
            }
            files.push((name, bytes));
        }
    }
    if erin_missing {
        files.push((
            ERIN_FILE,
            download(&client, ERIN_URL, ERIN_HASH, 2 * 1024 * 1024)?,
        ));
    }

    for (name, bytes) in files {
        ensure_game_closed()?;
        let path = root.join(name);
        let parent = path.parent().ok_or("Missing CarX mod folder.")?;
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let parent = parent.canonicalize().map_err(|error| error.to_string())?;
        if !parent.starts_with(&root) {
            return Err("A CarX mod folder points outside the game install.".into());
        }
        // Publish complete files without replacing packages installed by another mod manager.
        let temporary = parent.join(format!(".kimdog-{}.tmp", uuid::Uuid::new_v4()));
        crate::presets::atomic_save(&temporary, &bytes).map_err(|error| error.to_string())?;
        let linked = fs::hard_link(&temporary, &path);
        let _ = fs::remove_file(&temporary);
        if let Err(error) = linked {
            if error.kind() != std::io::ErrorKind::AlreadyExists || !path.is_file() {
                return Err(format!("Could not install {name}: {error}"));
            }
        }
    }
    Ok(root.join("kino/mods"))
}

fn ensure_game_closed() -> Result<(), String> {
    let mut system = sysinfo::System::new();
    system.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::All,
        true,
        sysinfo::ProcessRefreshKind::nothing(),
    );
    if system.processes().values().any(|process| {
        process
            .name()
            .to_string_lossy()
            .eq_ignore_ascii_case("Drift Racing Online.exe")
    }) {
        return Err("Close CarX Drift Racing Online before installing its mods.".into());
    }
    Ok(())
}

fn moddable(manifest: &str) -> bool {
    manifest.lines().any(|line| {
        let mut fields = line.split('"');
        fields.nth(1) == Some("BetaKey") && fields.nth(1) == Some("moddable")
    })
}

fn matches_digest(bytes: &[u8], expected: &str) -> bool {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
        == expected
}

fn download(
    client: &reqwest::blocking::Client,
    url: &str,
    expected: &str,
    limit: u64,
) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|error| format!("Could not download the official CarX mod: {error}"))?;
    let mut content = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut content)
        .map_err(|error| error.to_string())?;
    if content.len() as u64 > limit || !matches_digest(&content, expected) {
        return Err("The downloaded CarX mod did not match the expected release checksum.".into());
    }
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "downloads pinned official CarX mod releases"]
    fn installs_verified_packages_into_a_temporary_moddable_steam_layout() {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let temp = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let steamapps = temp.join("steamapps");
        let root = steamapps.join("common").join("CarX Drift Racing Online");
        fs::create_dir_all(&root).unwrap();
        fs::write(
            steamapps.join("appmanifest_635260.acf"),
            r#""BetaKey" "moddable""#,
        )
        .unwrap();
        fs::write(root.join("Drift Racing Online.exe"), b"fixture").unwrap();
        let result = install(&root);
        if result.is_ok() {
            assert!(matches_digest(
                &fs::read(root.join("winhttp.dll")).unwrap(),
                KSL_HASH
            ));
            assert!(matches_digest(
                &fs::read(root.join(ERIN_FILE)).unwrap(),
                ERIN_HASH
            ));
            assert!(root.join("kino/extensions/KSL.CarX.kse").is_file());
            fs::write(root.join("kino/mods/kino.dll"), b"existing copy").unwrap();
            assert!(install(&root).is_ok());
            assert_eq!(
                fs::read(root.join("kino/mods/kino.dll")).unwrap(),
                b"existing copy"
            );
        }
        fs::remove_dir_all(temp).unwrap();
        result.unwrap();
    }

    #[test]
    fn steam_branch_and_sha_checks_reject_unexpected_inputs() {
        assert!(moddable("\"BetaKey\" \"moddable\""));
        assert!(!moddable("\"BetaKey\" \"public\""));
        assert!(!moddable("\"Name\" \"moddable\""));
        assert!(matches_digest(
            b"abc",
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        ));
        assert!(!matches_digest(b"altered", ERIN_HASH));
    }
}
