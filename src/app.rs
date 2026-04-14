use std::{
    env,
    process::Command,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use eframe::egui::{self, Color32, RichText, Stroke};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::{
    git::{self, GitIdentityConfig},
    logger,
    named_event::{self, NamedEvent},
    proxy::{self, SystemProxyState},
    single_instance,
};

const SURFACE: Color32 = Color32::from_rgb(245, 247, 250);
const CARD: Color32 = Color32::from_rgb(255, 255, 255);
const CARD_BORDER: Color32 = Color32::from_rgb(219, 224, 230);
const TITLE: Color32 = Color32::from_rgb(15, 23, 42);
const TEXT: Color32 = Color32::from_rgb(51, 65, 85);
const MUTED: Color32 = Color32::from_rgb(100, 116, 139);
const PRIMARY: Color32 = Color32::from_rgb(33, 150, 243);
const PRIMARY_SOFT: Color32 = Color32::from_rgb(227, 242, 253);
const SUCCESS_BG: Color32 = Color32::from_rgb(232, 245, 233);
const SUCCESS_FG: Color32 = Color32::from_rgb(27, 94, 32);
const ERROR_BG: Color32 = Color32::from_rgb(255, 235, 238);
const ERROR_FG: Color32 = Color32::from_rgb(183, 28, 28);
const INFO_BG: Color32 = Color32::from_rgb(236, 239, 241);
const INFO_FG: Color32 = Color32::from_rgb(55, 71, 79);

pub struct GitProxySyncApp {
    user_name: String,
    user_email: String,
    loaded_identity: GitIdentityConfig,
    status_message: String,
    status_tone: StatusTone,
    last_proxy_state: String,
    keep_in_background_on_close: bool,
    tray_running: bool,
    close_request_in_progress: bool,
    status_overlay_collapsed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StatusTone {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct StatusChipModel {
    label: &'static str,
    bg: Color32,
    fg: Color32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct StatusOverlayModel {
    title: &'static str,
    message: String,
    bg: Color32,
    fg: Color32,
    close_chip: StatusChipModel,
    tray_chip: StatusChipModel,
    details_visible: bool,
    toggle_label: &'static str,
}

impl GitProxySyncApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_material_theme(&cc.egui_ctx);
        configure_fonts(&cc.egui_ctx);

        let identity = git::read_git_identity().unwrap_or_else(|error| {
            logger::error(&format!("failed to read Git identity on startup: {error:#}"));
            GitIdentityConfig {
                user_name: String::new(),
                user_email: String::new(),
            }
        });

        let last_proxy_state = match proxy::read_system_proxy_state() {
            Ok(state) => state.describe(),
            Err(error) => {
                logger::error(&format!("failed to read proxy state on startup: {error:#}"));
                "unavailable".to_string()
            }
        };

        let tray_running = detect_tray_ready().unwrap_or(false);
        Self {
            user_name: identity.user_name.clone(),
            user_email: identity.user_email.clone(),
            loaded_identity: identity,
            status_message: "Ready".to_string(),
            status_tone: StatusTone::Info,
            last_proxy_state,
            keep_in_background_on_close: true,
            tray_running,
            close_request_in_progress: false,
            status_overlay_collapsed: false,
        }
    }

    fn set_status(&mut self, tone: StatusTone, message: impl Into<String>) {
        self.status_tone = tone;
        self.status_message = message.into();
    }

    fn normalized_identity(&self) -> GitIdentityConfig {
        GitIdentityConfig {
            user_name: self.user_name.trim().to_string(),
            user_email: self.user_email.trim().to_string(),
        }
    }

    fn refresh_tray_state(&mut self) {
        self.tray_running = detect_tray_ready().unwrap_or(false);
    }

    fn reload_identity(&mut self) {
        match git::read_git_identity() {
            Ok(identity) => {
                self.user_name = identity.user_name.clone();
                self.user_email = identity.user_email.clone();
                self.loaded_identity = identity;
                self.set_status(StatusTone::Success, "Git identity reloaded");
            }
            Err(error) => {
                self.set_status(
                    StatusTone::Error,
                    format!("Failed to reload Git identity: {error:#}"),
                );
                logger::error(&self.status_message);
            }
        }
    }

    fn reload_proxy_state(&mut self) {
        match proxy::read_system_proxy_state() {
            Ok(state) => {
                self.last_proxy_state = state.describe();
                self.set_status(StatusTone::Success, "Proxy state refreshed");
            }
            Err(error) => {
                self.set_status(
                    StatusTone::Error,
                    format!("Failed to refresh proxy state: {error:#}"),
                );
                logger::error(&self.status_message);
            }
        }
    }

    fn save_identity(&mut self) {
        let config = self.normalized_identity();
        if config == self.loaded_identity {
            self.set_status(StatusTone::Info, "No changes to save");
            return;
        }

        match git::write_git_identity(&config) {
            Ok(true) => {
                self.user_name = config.user_name.clone();
                self.user_email = config.user_email.clone();
                self.loaded_identity = config;
                self.set_status(StatusTone::Success, "Git identity saved");
            }
            Ok(false) => {
                self.loaded_identity = config;
                self.set_status(StatusTone::Info, "No changes to save");
            }
            Err(error) => {
                self.set_status(
                    StatusTone::Error,
                    format!("Failed to save Git identity: {error:#}"),
                );
                logger::error(&self.status_message);
            }
        }
    }

    fn apply_proxy_now(&mut self) {
        match proxy::read_system_proxy_state().and_then(|state| sync_proxy(&state)) {
            Ok(state) => {
                self.last_proxy_state = state.describe();
                self.set_status(StatusTone::Success, "Git proxy synchronized");
            }
            Err(error) => {
                self.set_status(
                    StatusTone::Error,
                    format!("Failed to synchronize Git proxy: {error:#}"),
                );
                logger::error(&self.status_message);
            }
        }
    }

    fn start_tray_mode(&mut self, ctx: &egui::Context) {
        self.refresh_tray_state();

        if self.tray_running {
            self.close_request_in_progress = true;
            self.set_status(StatusTone::Info, "Tray is already running");
            logger::info("tray already ready, closing GUI window");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        self.close_request_in_progress = true;
        match ensure_tray_ready(Duration::from_secs(2)) {
            Ok(true) => {
                self.tray_running = true;
                self.set_status(StatusTone::Success, "Background tray process started");
                logger::info("tray process started from GUI action");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Ok(false) => {
                self.close_request_in_progress = false;
                self.set_status(
                    StatusTone::Error,
                    "Tray process did not become ready in time",
                );
                logger::error(&self.status_message);
            }
            Err(error) => {
                self.close_request_in_progress = false;
                self.set_status(
                    StatusTone::Error,
                    format!("Failed to start tray process: {error:#}"),
                );
                logger::error(&self.status_message);
            }
        }
    }

    fn handle_close_request(&mut self, ctx: &egui::Context) {
        let close_requested = ctx.input(|input| input.viewport().close_requested());
        if !close_requested || self.close_request_in_progress {
            return;
        }

        if !self.keep_in_background_on_close {
            self.close_request_in_progress = true;
            logger::info("GUI close requested without tray handoff");
            return;
        }

        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        self.close_request_in_progress = true;
        self.set_status(StatusTone::Info, "Starting tray before closing window...");
        logger::info("GUI close intercepted, waiting for tray readiness");

        match ensure_tray_ready(Duration::from_secs(2)) {
            Ok(true) => {
                self.tray_running = true;
                logger::info("tray ready after close interception");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Ok(false) => {
                let message = "Tray process did not become ready in time".to_string();
                self.set_status(StatusTone::Error, message.clone());
                logger::error(&message);
                self.close_request_in_progress = false;
            }
            Err(error) => {
                let message = format!("Failed to keep app in background on close: {error:#}");
                self.set_status(StatusTone::Error, message.clone());
                logger::error(&message);
                self.close_request_in_progress = false;
            }
        }
    }

    fn status_overlay_model(&self) -> StatusOverlayModel {
        let (bg, fg, title) = match self.status_tone {
            StatusTone::Info => (INFO_BG, INFO_FG, "STATUS"),
            StatusTone::Success => (SUCCESS_BG, SUCCESS_FG, "SUCCESS"),
            StatusTone::Error => (ERROR_BG, ERROR_FG, "ERROR"),
        };

        let close_chip = if self.keep_in_background_on_close {
            StatusChipModel {
                label: "Close -> Tray",
                bg: PRIMARY,
                fg: Color32::WHITE,
            }
        } else {
            StatusChipModel {
                label: "Close -> Exit",
                bg: INFO_BG,
                fg: INFO_FG,
            }
        };

        let tray_chip = if self.tray_running {
            StatusChipModel {
                label: "Tray Running",
                bg: SUCCESS_BG,
                fg: SUCCESS_FG,
            }
        } else {
            StatusChipModel {
                label: "GUI Only",
                bg: INFO_BG,
                fg: INFO_FG,
            }
        };

        StatusOverlayModel {
            title,
            message: self.status_message.clone(),
            bg,
            fg,
            close_chip,
            tray_chip,
            details_visible: !self.status_overlay_collapsed,
            toggle_label: if self.status_overlay_collapsed {
                "Click to expand"
            } else {
                "Click to collapse"
            },
        }
    }

    fn toggle_status_overlay(&mut self) {
        self.status_overlay_collapsed = !self.status_overlay_collapsed;
    }

    fn draw_status_overlay(&mut self, ctx: &egui::Context) {
        let model = self.status_overlay_model();

        egui::Area::new(egui::Id::new("status_overlay"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-18.0, -18.0))
            .show(ctx, |ui| {
                ui.set_max_width(if model.details_visible { 320.0 } else { 240.0 });
                let overlay = egui::Frame::group(ui.style())
                    .fill(model.bg)
                    .stroke(Stroke::new(1.0, CARD_BORDER))
                    .rounding(egui::Rounding::same(16.0))
                    .inner_margin(egui::Margin::symmetric(16.0, 14.0))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(model.title)
                                    .size(12.0)
                                    .strong()
                                    .color(model.fg),
                            );
                            chip(ui, model.tray_chip.label, model.tray_chip.bg, model.tray_chip.fg);
                        });
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(model.toggle_label)
                                .size(12.0)
                                .color(model.fg),
                        );

                        if model.details_visible {
                            ui.add_space(10.0);
                            ui.horizontal_wrapped(|ui| {
                                chip(
                                    ui,
                                    model.close_chip.label,
                                    model.close_chip.bg,
                                    model.close_chip.fg,
                                );
                            });
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(model.message)
                                    .size(14.0)
                                    .strong()
                                    .color(model.fg),
                            );
                        }
                    });

                let response = ui.interact(
                    overlay.response.rect,
                    ui.id().with("status_overlay_toggle"),
                    egui::Sense::click(),
                );
                if response.clicked() {
                    self.toggle_status_overlay();
                }
            });
    }

    fn draw_identity_card(&mut self, ui: &mut egui::Ui) {
        material_card(ui, "Git Identity", "Edit global user.name and user.email", |ui| {
            field(ui, "user.name", "e.g. Linus Torvalds", &mut self.user_name);
            ui.add_space(10.0);
            field(ui, "user.email", "e.g. linus@example.com", &mut self.user_email);
            ui.add_space(14.0);
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, "Save identity").clicked() {
                    self.save_identity();
                }
                if secondary_button(ui, "Reload").clicked() {
                    self.reload_identity();
                }
            });
        });
    }

    fn draw_proxy_card(&mut self, ui: &mut egui::Ui) {
        let summary = self.last_proxy_state.clone();
        material_card(ui, "Proxy Synchronization", "Read Windows proxy settings and sync them to Git", |ui| {
            ui.label(
                RichText::new("CURRENT SYSTEM PROXY")
                    .size(12.0)
                    .strong()
                    .color(MUTED),
            );
            ui.add_space(6.0);
            egui::Frame::group(ui.style())
                .fill(SURFACE)
                .stroke(Stroke::new(1.0, CARD_BORDER))
                .rounding(egui::Rounding::same(10.0))
                .inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(summary)
                            .size(14.0)
                            .monospace()
                            .color(TITLE),
                    );
                });
            ui.add_space(14.0);
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, "Sync now").clicked() {
                    self.apply_proxy_now();
                }
                if secondary_button(ui, "Refresh state").clicked() {
                    self.reload_proxy_state();
                }
            });
        });
    }

    fn draw_runtime_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        material_card(
            ui,
            "Runtime Mode",
            "Control what happens on close and optionally keep the app in the tray",
            |ui| {
                ui.checkbox(
                    &mut self.keep_in_background_on_close,
                    "Keep running in tray after closing the window",
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new(if self.keep_in_background_on_close {
                        "Closing the window should leave the background tray process running."
                    } else {
                        "Closing the window should exit the application completely."
                    })
                    .size(14.0)
                    .color(TEXT),
                );
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    if primary_button(ui, "Start tray now").clicked() {
                        self.start_tray_mode(ctx);
                    }
                    if secondary_button(ui, "Refresh tray status").clicked() {
                        self.refresh_tray_state();
                    }
                    if self.tray_running {
                        chip(ui, "Background active", SUCCESS_BG, SUCCESS_FG);
                    }
                });
            },
        );
    }
}

impl eframe::App for GitProxySyncApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_close_request(ctx);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(SURFACE)
                    .inner_margin(egui::Margin::same(14.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.draw_identity_card(ui);
                        ui.add_space(12.0);
                        self.draw_proxy_card(ui);
                        ui.add_space(12.0);
                        self.draw_runtime_card(ui, ctx);
                        ui.add_space(96.0);
                    });
            });

        self.draw_status_overlay(ctx);
    }
}

fn sync_proxy(state: &SystemProxyState) -> Result<SystemProxyState> {
    git::sync_git_proxy(state)?;
    Ok(state.clone())
}

fn detect_tray_ready() -> Result<bool> {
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
        .arg("--tray")
        .spawn()
        .context("failed to start tray process")?;
    Ok(())
}

fn ensure_tray_ready(timeout: Duration) -> Result<bool> {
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

fn configure_fonts(ctx: &egui::Context) {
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

fn configure_material_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::light();
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 10.0);
    style.spacing.window_margin = egui::Margin::same(12.0);
    style.spacing.indent = 0.0;
    style.visuals.widgets.noninteractive.bg_fill = SURFACE;
    style.visuals.widgets.inactive.bg_fill = CARD;
    style.visuals.widgets.hovered.bg_fill = PRIMARY_SOFT;
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(210, 233, 255);
    style.visuals.widgets.open.bg_fill = CARD;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, CARD_BORDER);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, PRIMARY);
    style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, PRIMARY);
    style.visuals.selection.bg_fill = PRIMARY;
    style.visuals.selection.stroke = Stroke::new(1.0, PRIMARY);
    style.visuals.window_fill = SURFACE;
    style.visuals.panel_fill = SURFACE;
    style.visuals.extreme_bg_color = Color32::WHITE;
    style.visuals.faint_bg_color = SURFACE;
    ctx.set_style(style);
}

fn material_card(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::group(ui.style())
        .fill(CARD)
        .stroke(Stroke::new(1.0, CARD_BORDER))
        .rounding(egui::Rounding::same(16.0))
        .inner_margin(egui::Margin::same(18.0))
        .show(ui, |ui| {
            ui.label(
                RichText::new(title)
                    .size(24.0)
                    .strong()
                    .color(TITLE),
            );
            ui.add_space(4.0);
            ui.label(RichText::new(subtitle).size(13.0).color(MUTED));
            ui.add_space(14.0);
            add_contents(ui);
        });
}

fn field(ui: &mut egui::Ui, label: &str, hint: &str, value: &mut String) {
    ui.label(RichText::new(label).size(13.0).strong().color(TEXT));
    ui.add_space(6.0);
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    );
}

fn chip(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::group(ui.style())
        .fill(bg)
        .stroke(Stroke::NONE)
        .rounding(egui::Rounding::same(999.0))
        .inner_margin(egui::Margin::symmetric(12.0, 6.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).strong().color(fg));
        });
}

fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).strong().color(Color32::WHITE))
            .fill(PRIMARY)
            .stroke(Stroke::NONE)
            .min_size(egui::vec2(132.0, 40.0)),
    )
}

fn secondary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).strong().color(TITLE))
            .fill(PRIMARY_SOFT)
            .stroke(Stroke::NONE)
            .min_size(egui::vec2(132.0, 40.0)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlay_app(
        tone: StatusTone,
        message: &str,
        keep_in_background_on_close: bool,
        tray_running: bool,
    ) -> GitProxySyncApp {
        GitProxySyncApp {
            user_name: String::new(),
            user_email: String::new(),
            loaded_identity: GitIdentityConfig {
                user_name: String::new(),
                user_email: String::new(),
            },
            status_message: message.to_string(),
            status_tone: tone,
            last_proxy_state: String::new(),
            keep_in_background_on_close,
            tray_running,
            close_request_in_progress: false,
            status_overlay_collapsed: false,
        }
    }

    #[test]
    fn status_overlay_uses_success_palette_and_tray_badges() {
        let model = overlay_app(
            StatusTone::Success,
            "Background tray process started",
            true,
            true,
        )
        .status_overlay_model();

        assert_eq!(model.title, "SUCCESS");
        assert_eq!(model.bg, SUCCESS_BG);
        assert_eq!(model.fg, SUCCESS_FG);
        assert_eq!(model.message, "Background tray process started");
        assert_eq!(model.close_chip.label, "Close -> Tray");
        assert_eq!(model.tray_chip.label, "Tray Running");
        assert!(model.details_visible);
        assert_eq!(model.toggle_label, "Click to collapse");
    }

    #[test]
    fn status_overlay_uses_info_palette_for_exit_mode() {
        let model = overlay_app(StatusTone::Info, "Ready", false, false).status_overlay_model();

        assert_eq!(model.title, "STATUS");
        assert_eq!(model.bg, INFO_BG);
        assert_eq!(model.fg, INFO_FG);
        assert_eq!(model.close_chip.label, "Close -> Exit");
        assert_eq!(model.tray_chip.label, "GUI Only");
        assert!(model.details_visible);
    }

    #[test]
    fn status_overlay_uses_error_palette_for_failures() {
        let model = overlay_app(
            StatusTone::Error,
            "Tray process did not become ready in time",
            true,
            false,
        )
        .status_overlay_model();

        assert_eq!(model.title, "ERROR");
        assert_eq!(model.bg, ERROR_BG);
        assert_eq!(model.fg, ERROR_FG);
        assert_eq!(model.message, "Tray process did not become ready in time");
    }

    #[test]
    fn status_overlay_toggle_hides_details_when_collapsed() {
        let mut app = overlay_app(StatusTone::Info, "Ready", true, false);

        app.toggle_status_overlay();
        let model = app.status_overlay_model();

        assert!(!model.details_visible);
        assert_eq!(model.toggle_label, "Click to expand");
    }
}
