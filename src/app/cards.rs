//! Settings and status card rendering for the GUI.

use eframe::egui::{self, RichText, Stroke};

use super::{
    widgets::{chip, field, material_card, primary_button, secondary_button, view_toggle_button},
    *,
};

impl GitProxySyncApp {
    pub(super) fn draw_status_overlay(&mut self, ctx: &egui::Context) {
        let model = self.status_overlay_model();
        let colors = self.colors();

        egui::Area::new(egui::Id::new("status_overlay"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-18.0, -18.0))
            .show(ctx, |ui| {
                ui.set_max_width(if model.details_visible { 320.0 } else { 240.0 });
                let overlay = egui::Frame::group(ui.style())
                    .fill(model.bg)
                    .stroke(Stroke::new(1.0, colors.card_border))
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
                            chip(
                                ui,
                                model.tray_chip.label,
                                model.tray_chip.bg,
                                model.tray_chip.fg,
                            );
                        });
                        ui.add_space(6.0);
                        ui.label(RichText::new(model.toggle_label).size(12.0).color(model.fg));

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

    pub(super) fn draw_identity_card(&mut self, ui: &mut egui::Ui) {
        let colors = self.colors();
        material_card(
            ui,
            colors,
            self.tr("Git 身份", "Git Identity"),
            self.tr(
                "编辑全局 user.name 和 user.email",
                "Edit global user.name and user.email",
            ),
            |ui| {
                field(
                    ui,
                    colors,
                    "user.name",
                    "e.g. Linus Torvalds",
                    &mut self.user_name,
                );
                ui.add_space(10.0);
                field(
                    ui,
                    colors,
                    "user.email",
                    "e.g. linus@example.com",
                    &mut self.user_email,
                );
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    if primary_button(ui, colors, self.tr("保存身份", "Save identity")).clicked()
                    {
                        self.save_identity();
                    }
                    if secondary_button(ui, colors, self.tr("重新读取", "Reload")).clicked() {
                        self.reload_identity();
                    }
                });
            },
        );
    }

    pub(super) fn draw_proxy_card(&mut self, ui: &mut egui::Ui) {
        let colors = self.colors();
        let summary = self.last_proxy_state.clone();
        material_card(
            ui,
            colors,
            self.tr("代理同步", "Proxy Synchronization"),
            self.tr(
                "读取 Windows 代理并同步到 Git",
                "Read Windows proxy settings and sync them to Git",
            ),
            |ui| {
                ui.label(
                    RichText::new(self.tr("当前系统代理", "CURRENT SYSTEM PROXY"))
                        .size(12.0)
                        .strong()
                        .color(colors.muted),
                );
                ui.add_space(6.0);
                egui::Frame::group(ui.style())
                    .fill(colors.surface)
                    .stroke(Stroke::new(1.0, colors.card_border))
                    .rounding(egui::Rounding::same(10.0))
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(summary)
                                .size(14.0)
                                .monospace()
                                .color(colors.title),
                        );
                    });
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    if primary_button(ui, colors, self.tr("立即同步", "Sync now")).clicked() {
                        self.apply_proxy_now();
                    }
                    if secondary_button(ui, colors, self.tr("刷新状态", "Refresh state")).clicked()
                    {
                        self.reload_proxy_state();
                    }
                });
            },
        );
    }

    pub(super) fn draw_runtime_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let colors = self.colors();
        let keep_running_label = self.tr(
            "关闭窗口后继续在托盘运行",
            "Keep running in tray after closing the window",
        );
        material_card(
            ui,
            colors,
            self.tr("运行模式", "Runtime Mode"),
            self.tr(
                "控制关闭窗口后的行为",
                "Control what happens on close and optionally keep the app in the tray",
            ),
            |ui| {
                ui.checkbox(&mut self.keep_in_background_on_close, keep_running_label);
                ui.add_space(8.0);
                ui.label(
                    RichText::new(if self.keep_in_background_on_close {
                        self.tr(
                            "关闭窗口后保留托盘后台进程。",
                            "Closing the window should leave the background tray process running.",
                        )
                    } else {
                        self.tr(
                            "关闭窗口后直接退出应用。",
                            "Closing the window should exit the application completely.",
                        )
                    })
                    .size(14.0)
                    .color(colors.text),
                );
                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    if primary_button(ui, colors, self.tr("启动托盘", "Start tray now")).clicked()
                    {
                        self.start_tray_mode(ctx);
                    }
                    if secondary_button(ui, colors, self.tr("刷新托盘状态", "Refresh tray status"))
                        .clicked()
                    {
                        self.refresh_tray_state();
                    }
                    if self.tray_running {
                        chip(
                            ui,
                            self.tr("后台运行中", "Background active"),
                            colors.success_bg,
                            colors.success_fg,
                        );
                    }
                });
            },
        );
    }

    pub(super) fn draw_preferences_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let colors = self.colors();
        material_card(
            ui,
            colors,
            self.tr("界面设置", "Preferences"),
            self.tr("切换语言和主题", "Switch language and theme"),
            |ui| {
                ui.label(
                    RichText::new(self.tr("语言", "Language"))
                        .size(13.0)
                        .strong()
                        .color(colors.text),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for (language, label) in [
                        (AppLanguage::Chinese, "中文"),
                        (AppLanguage::English, "English"),
                    ] {
                        let selected = self.language == language;
                        if ui
                            .add(view_toggle_button(colors, label, selected))
                            .clicked()
                        {
                            self.language = language;
                        }
                    }
                });

                ui.add_space(14.0);
                ui.label(
                    RichText::new(self.tr("主题", "Theme"))
                        .size(13.0)
                        .strong()
                        .color(colors.text),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for (theme, label) in [
                        (AppTheme::Light, self.tr("白天", "Light")),
                        (AppTheme::Dark, self.tr("黑夜", "Dark")),
                    ] {
                        let selected = self.theme == theme;
                        if ui
                            .add(view_toggle_button(colors, label, selected))
                            .clicked()
                        {
                            self.theme = theme;
                            self.apply_theme(ctx);
                        }
                    }
                });
            },
        );
    }
}
