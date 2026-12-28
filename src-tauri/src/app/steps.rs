//! What the app is busy with, said on screen as it goes, and a record of any time
//! the window stops answering: what it was busy with then, to say next time.

use parking_lot::Mutex;
use std::{
    io::Write,
    path::PathBuf,
    sync::{mpsc, OnceLock},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};

/// How long the window may go without answering before it counts as frozen.
const FROZEN: Duration = Duration::from_secs(5);

static APP: OnceLock<AppHandle> = OnceLock::new();
static RECORD: OnceLock<PathBuf> = OnceLock::new();
static STEP: Mutex<String> = Mutex::new(String::new());
/// A freeze from an earlier run that was never recovered from, until it is told.
static LAST_TIME: Mutex<Option<String>> = Mutex::new(None);

/// Says what is happening now. An empty string means nothing in particular.
pub fn doing(step: impl Into<String>) {
    let step = step.into();
    {
        let mut current = STEP.lock();
        if *current == step {
            return;
        }
        current.clone_from(&step);
    }
    if let Some(app) = APP.get().filter(|_| !step.is_empty()) {
        let _ = app.emit("app-step", step);
    }
}

fn record(line: &str) {
    let Some(path) = RECORD.get() else {
        return;
    };
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| {
            writeln!(
                file,
                "{} v{} {line}",
                chrono::Utc::now().format("%Y-%m-%d %H:%M:%S"),
                env!("CARGO_PKG_VERSION")
            )
        });
    if let Err(error) = written {
        tracing::warn!("Could not record a freeze: {error}");
    }
}

/// The latest lines of the record, for diagnostics.
pub fn recent() -> Vec<String> {
    let text = RECORD
        .get()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    let lines: Vec<_> = text.lines().map(str::to_string).collect();
    lines[lines.len().saturating_sub(20)..].to_vec()
}

/// What the app was doing if the last thing on record is a freeze it never came out of.
fn unrecovered(text: &str) -> Option<String> {
    let last = text.lines().last()?;
    let (_, step) = last.split_once(" froze while: ")?;
    Some(step.to_string())
}

/// Watches the window from a thread of its own.
pub fn start(app: AppHandle, path: PathBuf) {
    *LAST_TIME.lock() = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| unrecovered(&text));
    let _ = APP.set(app.clone());
    let _ = RECORD.set(path);
    crate::spawn_named("freeze-watch", move || loop {
        std::thread::sleep(Duration::from_secs(2));
        let (answered, answer) = mpsc::channel();
        if app
            .run_on_main_thread(move || {
                let _ = answered.send(());
            })
            .is_err()
        {
            continue;
        }
        let asked = Instant::now();
        if answer.recv_timeout(FROZEN) != Err(mpsc::RecvTimeoutError::Timeout) {
            continue;
        }
        let step = STEP.lock().clone();
        let step = if step.is_empty() {
            "nothing in particular"
        } else {
            &step
        };
        // Written at once, as the app may be force closed from here.
        record(&format!("froze while: {step}"));
        if answer.recv().is_ok() {
            record(&format!(
                "answered again after {} seconds",
                asked.elapsed().as_secs()
            ));
        }
    });
}

/// What the app was doing when it froze last time, told once.
#[tauri::command]
pub fn last_freeze() -> Option<String> {
    let step = LAST_TIME.lock().take()?;
    record("told about the last freeze");
    Some(step)
}

#[cfg(test)]
mod tests {
    use super::unrecovered;

    #[test]
    fn only_a_freeze_never_come_out_of_is_told() {
        let froze = "2026-01-01 10:00:00 v1 froze while: Installing the vJoy driver";
        assert_eq!(
            unrecovered(froze).as_deref(),
            Some("Installing the vJoy driver")
        );
        let back = format!("{froze}\n2026-01-01 10:00:09 v1 answered again after 9 seconds");
        assert_eq!(unrecovered(&back), None);
        assert_eq!(unrecovered(""), None);
    }
}
