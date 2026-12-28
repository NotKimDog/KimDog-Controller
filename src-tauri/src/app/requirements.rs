//! What the app needs on this PC beyond itself, and putting it there.
//! Today that is vJoy, the virtual controller games read pedals and shifters from.

use crate::app::steps::doing;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

/// Set while Device 1 is being made again, so nothing holds it.
pub(crate) static SETTING_UP: AtomicBool = AtomicBool::new(false);

/// Keeps vJoy output let go of the device, and the library unloaded if it has not
/// been loaded yet, for as long as this lives.
struct HandsOff;

impl HandsOff {
    fn new() -> Self {
        SETTING_UP.store(true, Ordering::Release);
        // Long enough for the output to let go of the device.
        std::thread::sleep(std::time::Duration::from_millis(300));
        Self
    }
}

impl Drop for HandsOff {
    fn drop(&mut self) {
        SETTING_UP.store(false, Ordering::Release);
    }
}

/// Device 1 with every axis and as many buttons as KimDog can map.
const DEVICE_SETUP: &str = "1 -f -b 128";
const QUIETLY: &str = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART";

/// The signed build that supports Windows 10 and 11. Only exactly this file is run.
const VJOY_URL: &str = "https://github.com/BrunnerInnovation/vJoy/releases/download/v2.2.2.0/vJoySetup_v2.2.2.0_Win10_Win11.exe";
const VJOY_VERSION: &str = "2.2.2.0";
const VJOY_SHA256: &str = "ef569a3105cd301b89580f18f60c66b339e95296acf2c0dfcaf4b4bbf8ab68fe";
const LARGEST: usize = 16 * 1024 * 1024;

#[derive(serde::Serialize)]
pub struct Requirements {
    /// "ready", "missing", "old", "setup" (Device 1 was never set up) or "restart"
    /// (Windows must restart first).
    vjoy: &'static str,
    version: Option<String>,
}

/// Windows has it on record and its files are there. A file alone is not enough:
/// removing vJoy can leave its library behind.
pub(crate) fn vjoy_installed() -> bool {
    #[cfg(windows)]
    if registered().is_none() {
        return false;
    }
    ["ProgramW6432", "ProgramFiles"]
        .into_iter()
        .filter_map(std::env::var_os)
        .any(|root| {
            PathBuf::from(root)
                .join("vJoy/x64/vJoyInterface.dll")
                .is_file()
        })
}

/// Whether `version` is older than the build the app installs.
fn outdated(version: &str) -> bool {
    let parts = |text: &str| -> Vec<u32> {
        text.split('.')
            .map(|part| part.trim().parse().unwrap_or(0))
            .collect()
    };
    parts(version) < parts(VJOY_VERSION)
}

/// Written when the old vJoy is removed, holding when Windows last started.
fn pending_restart() -> PathBuf {
    std::env::temp_dir().join("kimdog-vjoy-restart")
}

fn waiting_for_restart() -> bool {
    std::fs::read_to_string(pending_restart())
        .ok()
        .and_then(|text| text.trim().parse::<u64>().ok())
        // The start time is worked out from the clock, so it can wobble by a second or two.
        .is_some_and(|then| sysinfo::System::boot_time().abs_diff(then) < 60)
}

#[tauri::command]
pub async fn check_requirements() -> Requirements {
    #[cfg(windows)]
    {
        let version = registered().map(|entry| entry.version);
        let vjoy = if waiting_for_restart() {
            "restart"
        } else if version.as_deref().is_some_and(outdated) {
            "old"
        } else if vjoy_installed() {
            if never_set_up() {
                "setup"
            } else {
                "ready"
            }
        } else {
            "missing"
        };
        Requirements { vjoy, version }
    }
    // Only Windows has vJoy, so nothing is missing anywhere else.
    #[cfg(not(windows))]
    Requirements {
        vjoy: "ready",
        version: None,
    }
}

/// Has KimDog open again by itself once, at the next sign-in, to carry on.
#[cfg(windows)]
fn open_after_restart() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let _ = std::process::Command::new(system_tool("reg.exe"))
        .args([
            "add",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\RunOnce",
            "/v",
            "KimDogController",
            "/t",
            "REG_SZ",
            "/d",
        ])
        .arg(format!("\"{}\"", exe.display()))
        .arg("/f")
        .status();
}
#[cfg(windows)]
struct Registered {
    version: String,
    uninstaller: PathBuf,
}

/// What Windows has on record for the installed vJoy.
#[cfg(windows)]
fn registered() -> Option<Registered> {
    use windows::{
        core::{HSTRING, PCWSTR},
        Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
    };
    const KEY: &str =
        r"Microsoft\Windows\CurrentVersion\Uninstall\{8E31F76F-74C3-47F1-9550-E041EEDC5FBB}_is1";
    let read = |root: &str, name: &str| {
        let (key, name) = (
            HSTRING::from(format!(r"SOFTWARE\{root}{KEY}")),
            HSTRING::from(name),
        );
        let mut text = [0u16; 520];
        let mut size = std::mem::size_of_val(&text) as u32;
        // SAFETY: the buffer is passed with its own size in bytes.
        let result = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(text.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        let end = text.iter().position(|&unit| unit == 0).unwrap_or(0);
        result
            .is_ok()
            .then(|| String::from_utf16_lossy(&text[..end]))
    };
    ["", r"WOW6432Node\"].into_iter().find_map(|root| {
        Some(Registered {
            version: read(root, "DisplayVersion")?,
            uninstaller: PathBuf::from(read(root, "UninstallString")?.trim_matches('"')),
        })
    })
}

/// Where the user's own virtual device setup waits while vJoy is replaced.
fn backup() -> PathBuf {
    std::env::temp_dir().join("kimdog-vjoy-devices.reg")
}

const DEVICES: &str = r"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\services\vjoy\Parameters";

/// Only vJoy's own settings may be written back with administrator rights.
fn only_vjoy_keys(reg: &str) -> bool {
    reg.lines()
        .filter(|line| line.starts_with('['))
        .all(|line| {
            line.strip_prefix('[')
                .and_then(|key| key.strip_suffix(']'))
                .is_some_and(|key| !key.starts_with('-') && key.starts_with(DEVICES))
        })
}

pub(super) fn system_tool(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
        .join("System32")
        .join(name)
}
#[allow(deprecated)] // The same TLS provider as the rest of the app.
async fn download() -> Result<Vec<u8>, String> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let failed = |error: reqwest::Error| format!("Could not download vJoy: {error}");
    let client = reqwest::Client::builder()
        .https_only(true)
        .timeout(std::time::Duration::from_secs(120))
        .user_agent("KimDogController")
        .build()
        .map_err(failed)?;
    let mut response = client
        .get(VJOY_URL)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(failed)?;
    let size = response.content_length();
    let megabytes = |count: u64| count as f64 / 1_048_576.0;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(failed)? {
        if bytes.len() + chunk.len() > LARGEST {
            return Err("The vJoy download is larger than it should be.".into());
        }
        bytes.extend_from_slice(&chunk);
        doing(match size {
            Some(size) => format!(
                "Downloading vJoy · {:.1} of {:.1} MB",
                megabytes(bytes.len() as u64),
                megabytes(size)
            ),
            None => format!("Downloading vJoy · {:.1} MB", megabytes(bytes.len() as u64)),
        });
    }
    Ok(bytes)
}

#[cfg(windows)]
fn verified(bytes: &[u8]) -> bool {
    use sha2::{Digest, Sha256};
    let found: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    found == VJOY_SHA256
}

/// Longer than this and something is wrong, so it is said rather than waited for.
#[cfg(windows)]
const TOO_LONG: u64 = 300;

/// Says how long a step has been going, and what to look for once it drags.
fn timed(step: &str, seconds: u64) -> String {
    if seconds < 60 {
        format!("{step} · {seconds} s")
    } else {
        format!("{step} · {seconds} s · taking longer than usual, check the taskbar for a Windows window")
    }
}

/// Runs a program as administrator, which Windows asks the user about. `step`
/// names what it is doing at that moment.
#[cfg(windows)]
fn elevated(
    program: &std::path::Path,
    arguments: &str,
    step: &dyn Fn() -> &'static str,
) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        core::{w, HSTRING, PCWSTR},
        Win32::{
            Foundation::{CloseHandle, WAIT_TIMEOUT},
            System::Threading::{GetExitCodeProcess, WaitForSingleObject},
            UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW},
        },
    };
    let path: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    let arguments = HSTRING::from(arguments);
    let mut run = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(path.as_ptr()),
        lpParameters: PCWSTR(arguments.as_ptr()),
        ..Default::default()
    };
    doing("Windows is asking for permission · choose Yes (it may be flashing on the taskbar)");
    // SAFETY: every pointer in `run` outlives the call, and the process handle
    // it returns is closed once here.
    unsafe {
        ShellExecuteExW(&mut run)
            .map_err(|_| "Windows was not given permission to change vJoy.".to_string())?;
        let began = std::time::Instant::now();
        while WaitForSingleObject(run.hProcess, 500) == WAIT_TIMEOUT {
            let seconds = began.elapsed().as_secs();
            if seconds >= TOO_LONG {
                let _ = CloseHandle(run.hProcess);
                return Err(format!(
                    "{} had not finished after 5 minutes. Restart Windows, then open KimDog Controller again.",
                    step()
                ));
            }
            doing(timed(step(), seconds));
        }
        let mut code = 0;
        let read = GetExitCodeProcess(run.hProcess, &mut code);
        let _ = CloseHandle(run.hProcess);
        read.map_err(|error| error.to_string())?;
        // 3010 is success with a Windows restart still to come.
        if code != 0 && code != 3010 {
            return Err(format!("The vJoy setup stopped with code {code}."));
        }
    }
    Ok(())
}

/// Takes an older vJoy off, keeping the user's device setup. Windows must then restart.
#[cfg(windows)]
fn remove_old() -> Result<(), String> {
    let entry = registered().ok_or("The old vJoy is no longer there.")?;
    let expected = ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(std::env::var_os)
        .any(|root| entry.uninstaller.starts_with(root));
    // The record is only trusted for an uninstaller that sits in Program Files.
    if !expected || !entry.uninstaller.is_file() {
        return Err("The old vJoy's uninstaller was not found.".into());
    }
    // Reading the settings needs no administrator rights. Failing means there are none.
    doing("Keeping a copy of your vJoy device settings");
    let _ = std::process::Command::new(system_tool("reg.exe"))
        .args(["export", &DEVICES.replace("HKEY_LOCAL_MACHINE", "HKLM")])
        .arg(backup())
        .arg("/y")
        .status();
    elevated(
        &entry.uninstaller,
        "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART",
        &|| "Removing the old vJoy",
    )?;
    doing("Waiting for Windows to finish removing the old vJoy");
    // The uninstaller finishes in a copy of itself, so wait for the record to go.
    for _ in 0..180 {
        if registered().is_none() {
            open_after_restart();
            return std::fs::write(pending_restart(), sysinfo::System::boot_time().to_string())
                .map_err(|error| error.to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err("The old vJoy did not finish uninstalling.".into())
}

/// vJoy's own configuration tool.
#[cfg(windows)]
fn config_tool() -> Option<PathBuf> {
    ["ProgramW6432", "ProgramFiles"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|root| PathBuf::from(root).join("vJoy/x64/vJoyConfig.exe"))
        .find(|path| path.is_file())
}

/// Windows only records a device once someone has configured it: without that,
/// vJoy gives games eight buttons.
#[cfg(windows)]
fn never_set_up() -> bool {
    use std::os::windows::process::CommandExt;
    let device = format!(
        r"{}\Device01",
        DEVICES.replace("HKEY_LOCAL_MACHINE", "HKLM")
    );
    config_tool().is_some()
        && std::process::Command::new(system_tool("reg.exe"))
            .args(["query", &device])
            .creation_flags(0x0800_0000) // No console window.
            .output()
            .is_ok_and(|found| !found.status.success())
}

/// One command prompt line that installs and then sets up Device 1, so Windows
/// asks once. The `&` runs the second whatever the installer reports.
fn install_and_set_up(installer: &std::path::Path, tool: &std::path::Path) -> String {
    format!(
        "/d /s /c \"\"{}\" {QUIETLY} & \"{}\" {DEVICE_SETUP}\"",
        installer.display(),
        tool.display()
    )
}

/// Whether the tool's report of Device 1 shows it as KimDog sets it up.
fn set_up(report: &str) -> bool {
    report.lines().any(|line| {
        line.trim()
            .strip_prefix("Buttons:")
            .is_some_and(|count| count.trim() == "128")
    })
}

#[cfg(windows)]
fn make_device() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let tool = config_tool().ok_or("vJoy's configuration tool was not found.")?;
    let _hands_off = HandsOff::new();
    elevated(&tool, DEVICE_SETUP, &|| "Setting up vJoy Device 1").and_then(|()| {
        doing("Checking vJoy Device 1 took the setup");
        let report = std::process::Command::new(&tool)
            .args(["-t", "1"])
            .creation_flags(0x0800_0000) // No console window.
            .output()
            .map_err(|error| error.to_string())?;
        set_up(&String::from_utf8_lossy(&report.stdout))
            .then_some(())
            .ok_or_else(|| "vJoy did not take the new setup. Restart Windows and try again.".into())
    })
}

/// Gives Device 1 every axis and 128 buttons. Windows asks permission.
#[tauri::command]
pub async fn set_up_vjoy_device() -> Result<(), String> {
    #[cfg(windows)]
    {
        tauri::async_runtime::spawn_blocking(|| {
            let result = make_device();
            doing("");
            result
        })
        .await
        .map_err(|error| error.to_string())?
    }
    #[cfg(not(windows))]
    Err("vJoy is only for Windows.".into())
}

/// Whether the saved setup holds a device of the user's own.
fn has_own_device(bytes: &[u8]) -> bool {
    let text = String::from_utf16_lossy(
        &bytes
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect::<Vec<_>>(),
    );
    text.contains(r"\Parameters\Device") && only_vjoy_keys(text.trim_start_matches('\u{feff}'))
}

#[cfg(windows)]
fn own_devices_saved() -> bool {
    std::fs::read(backup()).is_ok_and(|bytes| has_own_device(&bytes))
}

/// Puts the saved device setup back after the new vJoy is in.
#[cfg(windows)]
fn restore_devices() -> Result<(), String> {
    use std::{io::Read, os::windows::fs::OpenOptionsExt};
    let file = backup();
    let Ok(mut held) = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&file)
    else {
        return Ok(());
    };
    let mut bytes = Vec::new();
    held.read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    // With no device of the user's own there is nothing to ask permission for.
    if has_own_device(&bytes) {
        doing("Putting your own vJoy devices back");
        elevated(
            &system_tool("reg.exe"),
            &format!("import \"{}\"", file.display()),
            &|| "Putting your own vJoy devices back",
        )?;
    }
    drop(held);
    let _ = std::fs::remove_file(&file);
    Ok(())
}
/// Runs the installer as administrator, which Windows asks the user about.
#[cfg(windows)]
fn run_installer(bytes: &[u8]) -> Result<(), String> {
    use std::{io::Read, os::windows::fs::OpenOptionsExt};

    let folder = std::env::temp_dir().join(format!("kimdog-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&folder).map_err(|error| error.to_string())?;
    let file = folder.join("vJoySetup.exe");
    let result = (|| {
        std::fs::write(&file, bytes).map_err(|error| error.to_string())?;
        // Held open for reading only, so nothing can swap the file once it is checked.
        let mut held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&file)
            .map_err(|error| error.to_string())?;
        let mut on_disk = Vec::new();
        held.read_to_end(&mut on_disk)
            .map_err(|error| error.to_string())?;
        if !verified(&on_disk) {
            return Err("The vJoy installer did not pass its check, so it was not run.".into());
        }
        // Someone with their own devices saved gets those back instead.
        let tool = std::env::var_os("ProgramW6432")
            .or_else(|| std::env::var_os("ProgramFiles"))
            .filter(|_| !own_devices_saved())
            .map(|root| PathBuf::from(root).join("vJoy/x64/vJoyConfig.exe"));
        // One permission covers both, so which it is up to is read from vJoy itself.
        let step = || {
            if vjoy_installed() {
                "Setting up vJoy Device 1"
            } else {
                "Installing the vJoy driver"
            }
        };
        let ran = match tool {
            Some(tool) => elevated(
                &system_tool("cmd.exe"),
                &install_and_set_up(&file, &tool),
                &step,
            ),
            None => elevated(&file, QUIETLY, &step),
        };
        drop(held);
        doing("Checking vJoy is there");
        if !vjoy_installed() {
            ran?;
            return Err(
                "vJoy is not there yet. Restart Windows, then open KimDog Controller again.".into(),
            );
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&folder);
    result
}

#[tauri::command]
pub async fn install_vjoy() -> Result<(), String> {
    #[cfg(windows)]
    {
        if vjoy_installed() {
            return Ok(());
        }
        doing("Downloading vJoy");
        let bytes = download().await.inspect_err(|_| doing(""))?;
        doing("Checking the download is the genuine vJoy");
        if !verified(&bytes) {
            return Err("The vJoy download did not pass its check, so it was not run.".into());
        }
        tauri::async_runtime::spawn_blocking(move || {
            // The installer and the device setup after it need vJoy to themselves.
            let _hands_off = HandsOff::new();
            let ran = run_installer(&bytes);
            let result = ran.and_then(|()| {
                let _ = std::fs::remove_file(pending_restart());
                restore_devices()
            });
            doing("");
            result
        })
        .await
        .map_err(|error| error.to_string())?
    }
    #[cfg(not(windows))]
    {
        let _ = download;
        Err("vJoy is only for Windows.".into())
    }
}

#[tauri::command]
pub async fn remove_old_vjoy() -> Result<(), String> {
    #[cfg(windows)]
    {
        if !registered().is_some_and(|entry| outdated(&entry.version)) {
            return Ok(());
        }
        tauri::async_runtime::spawn_blocking(|| {
            let _hands_off = HandsOff::new();
            let result = remove_old();
            doing("");
            result
        })
        .await
        .map_err(|error| error.to_string())?
    }
    #[cfg(not(windows))]
    Err("vJoy is only for Windows.".into())
}

/// Restarts Windows. Only ever called from the user's "Restart now".
#[tauri::command]
pub fn restart_windows() -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Restart your computer to finish.".into());
    }
    std::process::Command::new(system_tool("shutdown.exe"))
        .args([
            "/r",
            "/t",
            "5",
            "/c",
            "KimDog Controller is finishing the vJoy update.",
        ])
        .status()
        .map_err(|error| error.to_string())?
        .success()
        .then_some(())
        .ok_or_else(|| "Windows did not accept the restart. Restart it yourself.".into())
}
#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn knows_an_older_vjoy_and_writes_back_only_its_settings() {
        assert!(super::outdated("2.1.9.1") && super::outdated("2.2.1.1"));
        assert!(!super::outdated("2.2.2.0") && !super::outdated("2.2.10.0"));
        let own = format!(
            "Windows Registry Editor\r\n[{}\\Device01]\r\n",
            super::DEVICES
        );
        assert!(super::only_vjoy_keys(&own));
        assert!(!super::only_vjoy_keys(
            r"[HKEY_LOCAL_MACHINE\SOFTWARE\Other]"
        ));
        assert!(!super::only_vjoy_keys(&format!("[-{}]", super::DEVICES)));
    }
    #[test]
    fn reads_whether_device_one_is_set_up() {
        assert!(super::set_up("Device:\t\t\t1\r\nButtons:\t\t128\r\n"));
        assert!(!super::set_up("Device:\t\t\t1\r\nButtons:\t\t8\r\n"));
    }

    #[test]
    fn installs_and_sets_up_in_one_go() {
        let line = super::install_and_set_up(
            std::path::Path::new(r"C:\Temp\A B\vJoySetup.exe"),
            std::path::Path::new(r"C:\Program Files\vJoy\x64\vJoyConfig.exe"),
        );
        assert_eq!(
            line,
            r#"/d /s /c ""C:\Temp\A B\vJoySetup.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART & "C:\Program Files\vJoy\x64\vJoyConfig.exe" 1 -f -b 128""#
        );
    }

    #[test]
    #[ignore = "downloads from GitHub"]
    fn the_pinned_installer_is_still_what_is_published() {
        let bytes = tauri::async_runtime::block_on(super::download()).unwrap();
        assert!(super::verified(&bytes));
    }
}
