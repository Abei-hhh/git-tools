use std::{
    fs::{create_dir_all, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result};

static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// Initializes the application log destination under %LOCALAPPDATA%.
pub fn init() -> Result<()> {
    let base_dir = std::env::var("LOCALAPPDATA").context("LOCALAPPDATA is not set")?;
    let log_dir = PathBuf::from(base_dir).join("git-proxy-sync");
    create_dir_all(&log_dir).context("failed to create log directory")?;

    let log_path = log_dir.join("sync.log");
    let _ = LOG_PATH.set(log_path);
    Ok(())
}

pub fn info(message: &str) {
    write_line("INFO", message);
}

pub fn error(message: &str) {
    write_line("ERROR", message);
}

fn write_line(level: &str, message: &str) {
    let Some(path) = LOG_PATH.get() else {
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
