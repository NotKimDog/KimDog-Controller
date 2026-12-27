//! Opening as administrator, for games that run as one: Windows stops a normal program
//! sending them keys. Chosen per PC, so it is a file here rather than a synced setting.

use std::{fs, path::Path, path::PathBuf};

const FILE: &str = "run-as-admin";

fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("com.kimdog.controller"))
}

fn chosen(folder: &Path) -> bool {
    folder.join(FILE).is_file()
}

fn choose(folder: &Path, on: bool) -> std::io::Result<()> {
    if on {
        fs::create_dir_all(folder)?;
        fs::write(folder.join(FILE), "")
    } else if chosen(folder) {
        fs::remove_file(folder.join(FILE))
    } else {
        Ok(())
    }
}

pub fn wanted() -> bool {
    folder().is_some_and(|folder| chosen(&folder))
}

pub fn set(on: bool) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("This is a Windows setting.".into());
    }
    let folder = folder().ok_or("Windows did not say where to keep this setting.")?;
    choose(&folder, on).map_err(|error| error.to_string())
}

/// Starts this program again as administrator when that was asked for. True means the new
/// one is on its way and this one should stop. Saying no to Windows carries on as normal.
#[cfg(windows)]
pub fn relaunch_if_wanted() -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        core::{w, PCWSTR},
        Win32::UI::{
            Shell::{IsUserAnAdmin, ShellExecuteW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    };

    // A development run is watched by its terminal, which would lose a second copy.
    // SAFETY: takes nothing and only asks about this process.
    if cfg!(debug_assertions) || !wanted() || unsafe { IsUserAnAdmin() }.as_bool() {
        return false;
    }
    let Ok(program) = std::env::current_exe() else {
        return false;
    };
    let wide = |text: &std::ffi::OsStr| text.encode_wide().chain([0]).collect::<Vec<u16>>();
    let program = wide(program.as_os_str());
    // Such as the switch that starts it in the tray.
    let arguments = std::env::args()
        .skip(1)
        .map(|argument| format!("\"{argument}\""))
        .collect::<Vec<_>>()
        .join(" ");
    let arguments = wide(std::ffi::OsStr::new(&arguments));
    // SAFETY: both strings end in zero and outlive the call.
    let started = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            PCWSTR(program.as_ptr()),
            PCWSTR(arguments.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    // Above 32 is how ShellExecute says it worked.
    started.0 as usize > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_the_choice() {
        let folder = std::env::temp_dir().join(format!("kimdog-admin-{}", std::process::id()));
        choose(&folder, false).unwrap();
        assert!(!chosen(&folder));
        choose(&folder, true).unwrap();
        assert!(chosen(&folder));
        choose(&folder, false).unwrap();
        assert!(!chosen(&folder));
        fs::remove_dir_all(folder).unwrap();
    }
}
