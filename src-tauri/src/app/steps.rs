//! What the app is busy with, said on screen as it goes, and a record of any time
//! the window stops answering or the app crashes, to say next time.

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
/// A freeze never recovered from, or a crash, from an earlier run, until told.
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

/// The last thing on record, if it is a crash, or a freeze never come out of.
fn unrecovered(text: &str) -> Option<String> {
    let last = text.lines().last()?;
    (last.contains(" crashed at ") || last.contains(" froze while: ")).then(|| last.to_string())
}

/// A release build stops dead on a fault of its own, so it is written down first.
fn record_crashes() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |fault| {
        let place = fault
            .location()
            .map(|at| format!("{}:{}", at.file(), at.line()))
            .unwrap_or_else(|| "an unknown place".into());
        let message = fault
            .payload()
            .downcast_ref::<&str>()
            .map(|text| text.to_string())
            .or_else(|| fault.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        // One line, so the last line of the record is the whole of it.
        record(&format!(
            "crashed at {place} {}",
            message.replace('\n', " ")
        ));
        before(fault);
    }));
}

/// Watches the window from a thread of its own.
pub fn start(app: AppHandle, path: PathBuf) {
    *LAST_TIME.lock() = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| unrecovered(&text));
    let _ = APP.set(app.clone());
    let _ = RECORD.set(path);
    record_crashes();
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

/// The record's line about last time, handed over once.
pub(super) fn take_last_time() -> Option<String> {
    let line = LAST_TIME.lock().take()?;
    record("told about last time");
    Some(line)
}

/// Where the record is kept.
pub(super) fn folder() -> Option<PathBuf> {
    RECORD.get()?.parent().map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::unrecovered;

    #[test]
    fn only_a_crash_or_a_freeze_never_come_out_of_is_told() {
        let froze = "2026-01-01 10:00:00 v1 froze while: Installing the vJoy driver";
        assert_eq!(unrecovered(froze).as_deref(), Some(froze));
        let back = format!("{froze}\n2026-01-01 10:00:09 v1 answered again after 9 seconds");
        assert_eq!(unrecovered(&back), None);
        assert_eq!(unrecovered(""), None);
    }
}
