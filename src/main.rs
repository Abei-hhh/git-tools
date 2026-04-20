#![cfg_attr(windows, windows_subsystem = "windows")]

//! Application entry point and mode dispatch for GUI, tray, and background workers.

#[cfg(not(windows))]
compile_error!("git-tool only supports Windows.");

mod app;
mod git;
mod logger;
mod named_event;
mod proxy;
mod repo;
mod single_instance;

use std::{
    env,
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

use anyhow::{anyhow, Context, Result};
use eframe::{egui, NativeOptions};
use proxy::SystemProxyState;
use single_instance::APP_INSTANCE_NAME;
use tray_item::{IconSource, TrayItem};

const POLL_INTERVAL: Duration = Duration::from_secs(2);
const RETRY_INTERVAL: Duration = Duration::from_secs(30);
const MODE_GUI: &str = "--gui";
const MODE_BACKGROUND: &str = "--background";
const MODE_TRAY: &str = "--tray";
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app.png");

struct SyncState {
    last_state: Option<SystemProxyState>,
    last_sync_ok: bool,
    last_attempt: Option<Instant>,
}

impl SyncState {
    fn new() -> Self {
        Self {
            last_state: None,
            last_sync_ok: false,
            last_attempt: None,
        }
    }
}

fn sync_once(state: &mut SyncState) {
    match proxy::read_system_proxy_state() {
        Ok(current) => {
            let changed = state.last_state.as_ref() != Some(&current);
            let retry_due = !state.last_sync_ok
                && state
                    .last_attempt
                    .map(|attempt| attempt.elapsed() >= RETRY_INTERVAL)
                    .unwrap_or(true);

            if changed || retry_due {
                if changed {
                    logger::info(&format!(
                        "detected proxy state change: {}",
                        current.describe()
                    ));
                } else {
                    logger::info("retrying git proxy sync after previous failure");
                }

                state.last_attempt = Some(Instant::now());
                match git::sync_git_proxy(&current) {
                    Ok(()) => {
                        state.last_state = Some(current);
                        state.last_sync_ok = true;
                        logger::info("git proxy synced");
                    }
                    Err(error) => {
                        state.last_state = Some(current);
                        state.last_sync_ok = false;
                        logger::error(&format!("failed to sync git proxy: {error:#}"));
                    }
                }
            }
        }
        Err(error) => {
            logger::error(&format!("failed to read Windows proxy state: {error:#}"));
        }
    }
}

fn run_sync_loop(stop_flag: Arc<AtomicBool>) {
    let mut state = SyncState::new();
    while !stop_flag.load(Ordering::Relaxed) {
        sync_once(&mut state);
        thread::sleep(POLL_INTERVAL);
    }
}

fn run_background() -> Result<()> {
    let _instance = match single_instance::SingleInstance::acquire(APP_INSTANCE_NAME)? {
        Some(instance) => instance,
        None => {
            logger::info("another instance is already running, exiting");
            return Ok(());
        }
    };

    logger::info("git-tool background mode started");
    let stop_flag = Arc::new(AtomicBool::new(false));
    run_sync_loop(stop_flag);
    Ok(())
}

fn run_gui() -> Result<()> {
    logger::info("git-tool GUI mode started");

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([980.0, 640.0])
        .with_resizable(true)
        .with_title("git-tool");

    match load_window_icon() {
        Ok(icon) => {
            viewport = viewport.with_icon(icon);
        }
        Err(error) => {
            logger::error(&format!(
                "failed to load embedded window icon, continuing without custom icon: {error:#}"
            ));
        }
    }

    let options = NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "git-tool",
        options,
        Box::new(|cc| Ok(Box::new(app::GitProxySyncApp::new(cc)))),
    )
    .map_err(|error| anyhow!(error.to_string()))
}

fn open_gui_process() -> Result<()> {
    let exe = env::current_exe().context("failed to resolve current executable path")?;
    Command::new(exe)
        .arg(MODE_GUI)
        .spawn()
        .context("failed to start GUI process")?;
    Ok(())
}

fn apply_proxy_once_now() -> Result<()> {
    let state = proxy::read_system_proxy_state()?;
    git::sync_git_proxy(&state)
}

fn run_tray() -> Result<()> {
    let _instance = match single_instance::SingleInstance::acquire(APP_INSTANCE_NAME)? {
        Some(instance) => instance,
        None => {
            logger::info("tray/background instance already running, opening GUI instead");
            return open_gui_process();
        }
    };

    logger::info("git-tool tray mode started");

    let mut tray =
        TrayItem::new("git-tool", load_tray_icon()).context("failed to create system tray icon")?;

    let stop_flag = Arc::new(AtomicBool::new(false));
    let worker_flag = Arc::clone(&stop_flag);
    let worker = thread::spawn(move || {
        run_sync_loop(worker_flag);
    });

    tray.add_label("git-tool")
        .context("failed to add tray label")?;

    let open_gui_requested = Arc::new(AtomicBool::new(false));
    let sync_requested = Arc::new(AtomicBool::new(false));
    let exit_requested = Arc::new(AtomicBool::new(false));

    {
        let flag = Arc::clone(&open_gui_requested);
        tray.add_menu_item("Open settings", move || {
            flag.store(true, Ordering::Relaxed);
        })
        .context("failed to add 'Open settings' tray menu item")?;
    }

    {
        let flag = Arc::clone(&sync_requested);
        tray.add_menu_item("Sync proxy now", move || {
            flag.store(true, Ordering::Relaxed);
        })
        .context("failed to add 'Sync proxy now' tray menu item")?;
    }

    tray.inner_mut()
        .add_separator()
        .context("failed to add tray separator")?;

    {
        let flag = Arc::clone(&exit_requested);
        tray.add_menu_item("Exit", move || {
            flag.store(true, Ordering::Relaxed);
        })
        .context("failed to add 'Exit' tray menu item")?;
    }

    let tray_ready = named_event::NamedEvent::create(named_event::APP_TRAY_READY_EVENT_NAME)
        .context("failed to create tray ready event")?;
    tray_ready
        .signal()
        .context("failed to signal tray ready event")?;
    logger::info("tray icon initialized and ready");

    loop {
        if open_gui_requested.swap(false, Ordering::Relaxed) {
            if let Err(error) = open_gui_process() {
                logger::error(&format!("failed to open GUI from tray: {error:#}"));
            }
        }

        if sync_requested.swap(false, Ordering::Relaxed) {
            match apply_proxy_once_now() {
                Ok(()) => logger::info("manual tray request applied current proxy to Git"),
                Err(error) => logger::error(&format!("manual tray sync failed: {error:#}")),
            }
        }

        if exit_requested.load(Ordering::Relaxed) {
            logger::info("tray exit requested");
            break;
        }

        thread::sleep(Duration::from_millis(200));
    }

    stop_flag.store(true, Ordering::Relaxed);
    let _ = worker.join();
    Ok(())
}

fn load_tray_icon() -> IconSource {
    IconSource::Resource("1")
}

fn load_window_icon() -> Result<egui::IconData> {
    let image = image::load_from_memory(APP_ICON_PNG)
        .context("failed to decode embedded app icon")?
        .into_rgba8();

    let width = image.width();
    let height = image.height();

    Ok(egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}

fn run() -> Result<()> {
    match env::args().nth(1).as_deref() {
        Some(MODE_BACKGROUND) => run_background(),
        Some(MODE_TRAY) => run_tray(),
        Some(MODE_GUI) | None => run_gui(),
        Some(other) => {
            logger::error(&format!("unknown argument: {other}"));
            run_gui()
        }
    }
}

fn main() {
    let _ = logger::init();
    logger::install_panic_hook();

    if let Err(error) = run() {
        logger::error(&format!("fatal error: {error:#}"));
    }
}

#[cfg(test)]
mod tests {
    use super::load_window_icon;

    #[test]
    fn embedded_window_icon_decodes() {
        let icon = load_window_icon().expect("embedded icon should decode");
        assert!(icon.width > 0);
        assert!(icon.height > 0);
        assert!(!icon.rgba.is_empty());
    }
}
