//! What went wrong last time, in words, for the next start to show. The app's own
//! record holds its faults and freezes. A crash inside a driver or Windows leaves
//! nothing there, so what Windows noted about it is read too.

use super::steps;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize, Debug, PartialEq)]
pub struct Report {
    /// When it happened, in UTC.
    when: String,
    version: String,
    /// What caused it, in plain words.
    cause: String,
    /// The technical part, for whoever fixes it.
    detail: String,
}

/// One crash or hang from the Windows application log.
#[derive(Debug, PartialEq)]
struct Noted {
    when: String,
    hang: bool,
    version: String,
    module: String,
    code: String,
}

/// The newest entry about this app in `wevtutil`'s XML, newest first.
fn noted(xml: &str) -> Option<Noted> {
    xml.split("</Event>").find_map(|event| {
        let values: Vec<&str> = event
            .split("<Data")
            .skip(1)
            .filter_map(|part| {
                let (tag, rest) = part.split_once('>')?;
                // Not the surrounding <EventData>, nor an empty <Data/>.
                if tag.ends_with('/') || !(tag.is_empty() || tag.starts_with(' ')) {
                    return None;
                }
                rest.split_once("</Data>").map(|(value, _)| value)
            })
            .collect();
        if !values
            .first()?
            .eq_ignore_ascii_case("kimdog-controller.exe")
        {
            return None;
        }
        let when = event
            .split_once("SystemTime=")?
            .1
            .get(1..20)?
            .replace('T', " ");
        let hang = event.contains(">1002</EventID>");
        let value = |index: usize| values.get(index).copied().unwrap_or_default().to_string();
        Some(Noted {
            when,
            hang,
            version: value(1),
            module: if hang { String::new() } else { value(3) },
            code: if hang { String::new() } else { value(6) },
        })
    })
}

/// Who a faulting file belongs to.
fn owner(module: &str) -> String {
    let name = module.to_ascii_lowercase();
    let starts = |words: &[&str]| words.iter().any(|word| name.starts_with(word));
    if starts(&["kimdog"]) {
        "A fault in KimDog Controller itself".into()
    } else if starts(&["vjoy"]) {
        "The vJoy driver".into()
    } else if starts(&["nv", "amd", "atig", "ig9", "igd"]) {
        "Your graphics driver".into()
    } else if starts(&["dinput", "hid", "xinput"]) {
        "Windows game controller input, often a device's driver".into()
    } else if starts(&["embeddedbrowser", "msedge", "webview"]) {
        "The part of Windows that draws the app's window (WebView2)".into()
    } else if starts(&["ntdll", "kernelbase", "kernel32", "ucrtbase"]) {
        "Windows stopped the app after a fault inside it".into()
    } else {
        format!("A fault in {module}")
    }
}

/// The report for a line of the app's own record.
fn from_record(line: &str) -> Option<Report> {
    let mut parts = line.splitn(4, ' ');
    let (day, time, version, what) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let (cause, detail) = if let Some(place) = what.strip_prefix("crashed at ") {
        ("A fault in KimDog Controller itself".to_string(), place)
    } else {
        let step = what.strip_prefix("froze while: ")?;
        ("The app stopped responding".to_string(), step)
    };
    Some(Report {
        when: format!("{day} {time}"),
        version: version.trim_start_matches('v').into(),
        cause,
        detail: detail.into(),
    })
}

fn from_windows(found: Noted) -> Report {
    let (cause, detail) = if found.hang {
        (
            "The app stopped responding and was closed".to_string(),
            "Windows noted that it was not responding".to_string(),
        )
    } else {
        (
            owner(&found.module),
            format!("{} · exception {}", found.module, found.code),
        )
    };
    Report {
        when: found.when,
        version: found.version,
        cause,
        detail,
    }
}

#[cfg(windows)]
fn windows_log() -> String {
    use std::os::windows::process::CommandExt;
    // The last week's crashes and hangs, newest first.
    const QUERY: &str = "*[System[(EventID=1000 or EventID=1002) and \
                         TimeCreated[timediff(@SystemTime) <= 604800000]]]";
    let tool = super::requirements::system_tool("wevtutil.exe");
    std::process::Command::new(tool)
        .args([
            "qe",
            "Application",
            &format!("/q:{QUERY}"),
            "/rd:true",
            "/c:50",
            "/f:xml",
        ])
        .creation_flags(0x0800_0000) // No console window.
        .output()
        .map(|found| String::from_utf8_lossy(&found.stdout).into_owned())
        .unwrap_or_default()
}

#[cfg(not(windows))]
fn windows_log() -> String {
    String::new()
}

/// Told once. `seen` keeps the time of the newest entry of Windows' already shown.
fn gather(record: Option<String>, log: &str, seen: &Path) -> Option<Report> {
    let shown = std::fs::read_to_string(seen).unwrap_or_default();
    let fresh = noted(log).filter(|found| found.when.as_str() > shown.trim());
    if let Some(found) = &fresh {
        if let Err(error) = std::fs::write(seen, &found.when) {
            tracing::warn!("Could not note the crash as shown: {error}");
        }
    }
    // The app's own record says more, where it has one.
    record
        .as_deref()
        .and_then(from_record)
        .or_else(|| fresh.map(from_windows))
}

/// What went wrong last time, if anything did.
#[tauri::command]
pub async fn crash_report() -> Option<Report> {
    let seen = steps::folder()?.join("crash-seen");
    tauri::async_runtime::spawn_blocking(move || {
        gather(steps::take_last_time(), &windows_log(), &seen)
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "<Event><System><EventID Qualifiers='0'>1000</EventID>\
        <TimeCreated SystemTime='2026-12-28T18:29:04.123Z'/></System><EventData>\
        <Data Name='AppName'>kimdog-controller.exe</Data><Data>0.2.4.0</Data><Data>1</Data>\
        <Data>vJoyInterface.dll</Data><Data>2</Data><Data>3</Data><Data>c0000005</Data>\
        </EventData></Event>";

    #[test]
    fn reads_what_windows_noted_about_the_app_only() {
        let other = LOG.replace("kimdog-controller.exe", "other.exe");
        let found = noted(&format!("{other}{LOG}")).unwrap();
        assert_eq!(found.when, "2026-12-28 18:29:04");
        assert_eq!(found.module, "vJoyInterface.dll");
        assert_eq!(found.code, "c0000005");
        assert_eq!(owner(&found.module), "The vJoy driver");
        assert_eq!(noted(&other), None);
    }

    #[test]
    fn each_crash_is_told_once_and_the_apps_own_record_comes_first() {
        let seen = std::env::temp_dir().join(format!("kmd-seen-{}", uuid::Uuid::new_v4()));
        let line = "2026-12-28 18:29:03 v0.2.5 crashed at src/a.rs:3 oh".to_string();
        let report = gather(Some(line), LOG, &seen).unwrap();
        assert_eq!(report.detail, "src/a.rs:3 oh");
        assert_eq!(report.version, "0.2.5");
        // Windows' entry for the same crash is not told a second time.
        assert_eq!(gather(None, LOG, &seen), None);
        let _ = std::fs::remove_file(seen);
    }
}
