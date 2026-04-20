//! Minimal file logger used across GUI, tray, and background modes.

use std::{
    backtrace::Backtrace,
    fs::{create_dir_all, OpenOptions},
    io::Write,
    panic,
    path::PathBuf,
    sync::{Once, OnceLock},
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
static PANIC_HOOK: Once = Once::new();

/// Initializes the application log destination under %LOCALAPPDATA%.
pub fn init() -> Result<()> {
    ensure_log_path().map(|_| ())
}

/// Installs a global panic hook that writes panic details and backtraces to the log file.
pub fn install_panic_hook() {
    PANIC_HOOK.call_once(|| {
        let previous_hook = panic::take_hook();
        panic::set_hook(Box::new(move |panic_info| {
            log_panic(panic_info);
            previous_hook(panic_info);
        }));
    });
}

pub fn info(message: &str) {
    write_line("INFO", message);
}

pub fn error(message: &str) {
    write_line("ERROR", message);
}

fn ensure_log_path() -> Result<&'static PathBuf> {
    if let Some(path) = LOG_PATH.get() {
        return Ok(path);
    }

    let base_dir = std::env::var("LOCALAPPDATA").context("LOCALAPPDATA is not set")?;
    let log_dir = PathBuf::from(base_dir).join("git-tool");
    create_dir_all(&log_dir).context("failed to create log directory")?;

    let log_path = log_dir.join("sync.log");
    let _ = LOG_PATH.set(log_path);
    LOG_PATH
        .get()
        .context("failed to initialize application log path")
}

fn log_panic(panic_info: &panic::PanicHookInfo<'_>) {
    let thread = thread::current();
    let thread_name = thread.name().unwrap_or("unnamed");
    let location = panic_info
        .location()
        .map(|location| {
            format!(
                "{}:{}:{}",
                location.file(),
                location.line(),
                location.column()
            )
        })
        .unwrap_or_else(|| "unknown".to_string());
    let payload = if let Some(message) = panic_info.payload().downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = panic_info.payload().downcast_ref::<String>() {
        message.clone()
    } else {
        "non-string panic payload".to_string()
    };
    let backtrace = Backtrace::force_capture();

    write_line(
        "PANIC",
        &format!(
            "thread={thread_name}\nlocation={location}\npayload={payload}\nbacktrace:\n{backtrace}"
        ),
    );
}

fn write_line(level: &str, message: &str) {
    let Some(path) = ensure_log_path().ok() else {
        return;
    };

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    let line = format!("[{timestamp}] [{level}] {message}\n");

    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line.as_bytes());
    }
}
