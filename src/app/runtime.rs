//! Runtime helpers for fonts, theme setup, and tray process handoff.

use std::{
    env,
    process::Command,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use eframe::egui::{self, Stroke};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::{
    logger,
    named_event::{self, NamedEvent},
    single_instance,
};

use super::{AppTheme, ThemePalette};

const MODE_TRAY: &str = "--tray";

pub(super) fn detect_tray_ready() -> Result<bool> {
    NamedEvent::create(named_event::APP_TRAY_READY_EVENT_NAME)?.wait(Duration::from_millis(0))
}

fn detect_tray_process_running() -> Result<bool> {
    single_instance::is_running(single_instance::APP_INSTANCE_NAME)
}

fn spawn_tray_process() -> Result<()> {
    let exe = env::current_exe().context("failed to resolve current executable path")?;
    let mut command = Command::new(exe);
    #[cfg(windows)]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
        .arg(MODE_TRAY)
        .spawn()
        .context("failed to start tray process")?;
    Ok(())
}

pub(super) fn ensure_tray_ready(timeout: Duration) -> Result<bool> {
    let ready_event = NamedEvent::create(named_event::APP_TRAY_READY_EVENT_NAME)?;

    if ready_event.wait(Duration::from_millis(0))? {
        return Ok(true);
    }

    let tray_was_running = detect_tray_process_running()?;
    if !tray_was_running {
        spawn_tray_process()?;
    }

    let start = Instant::now();
    while start.elapsed() < timeout {
        if ready_event.wait(Duration::from_millis(100))? {
            return Ok(true);
        }
    }

    if tray_was_running && detect_tray_process_running()? {
        return Ok(true);
    }

    Ok(false)
}

pub(super) fn configure_fonts(ctx: &egui::Context) {
    let candidates = [
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/msyh.ttf",
        "C:/Windows/Fonts/msyhbd.ttc",
        "C:/Windows/Fonts/simhei.ttf",
        "C:/Windows/Fonts/simsun.ttc",
    ];

    for path in candidates {
        match std::fs::read(path) {
            Ok(bytes) => {
                let mut fonts = egui::FontDefinitions::default();
                fonts.font_data.insert(
                    "windows_ui".to_string(),
                    egui::FontData::from_owned(bytes).into(),
                );
                fonts
                    .families
                    .entry(egui::FontFamily::Proportional)
                    .or_default()
                    .insert(0, "windows_ui".to_string());
                fonts
                    .families
                    .entry(egui::FontFamily::Monospace)
                    .or_default()
                    .push("windows_ui".to_string());
                ctx.set_fonts(fonts);
                logger::info(&format!("loaded UI font: {path}"));
                return;
            }
            Err(_) => continue,
        }
    }

    logger::error("failed to load a Windows CJK font, UI may render non-ASCII text incorrectly");
}

pub(super) fn configure_material_theme(ctx: &egui::Context, theme: AppTheme, colors: ThemePalette) {
    let mut style = (*ctx.style()).clone();
    style.visuals = match theme {
        AppTheme::Light => egui::Visuals::light(),
        AppTheme::Dark => egui::Visuals::dark(),
    };
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 10.0);
    style.spacing.window_margin = egui::Margin::same(12.0);
    style.spacing.indent = 0.0;
    style.visuals.widgets.noninteractive.bg_fill = colors.surface;
    style.visuals.widgets.inactive.bg_fill = colors.card;
    style.visuals.widgets.hovered.bg_fill = colors.primary_soft;
    style.visuals.widgets.active.bg_fill = colors.primary;
    style.visuals.widgets.open.bg_fill = colors.card;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, colors.card_border);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, colors.primary);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, colors.primary);
    style.visuals.selection.bg_fill = colors.primary;
    style.visuals.selection.stroke = Stroke::new(1.0, colors.primary);
    style.visuals.window_fill = colors.surface;
    style.visuals.panel_fill = colors.surface;
    style.visuals.extreme_bg_color = colors.card;
    style.visuals.faint_bg_color = colors.surface;
    ctx.set_style(style);
}
