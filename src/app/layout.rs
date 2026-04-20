//! Top-level window layout, sidebar layout, and app update orchestration.

use eframe::egui::{self, Color32, RichText, Stroke};

use super::{
    widgets::{
        chip, drive_selector_button, material_card, toolbar_primary_button,
        toolbar_secondary_button,
    },
    *,
};

impl GitProxySyncApp {
    pub(super) fn draw_top_bar(&mut self, ctx: &egui::Context) {
        let colors = self.colors();
        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::none()
                    .fill(colors.card)
                    .stroke(Stroke::new(1.0, colors.card_border))
                    .inner_margin(egui::Margin::symmetric(16.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(
                                self.tr("扫描盘符中的 Git 仓库", "Scan Drive For Git Repositories"),
                            )
                            .size(12.0)
                            .strong()
                            .color(colors.muted),
                        );
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            for (index, drive) in self.drives.iter().enumerate() {
                                let selected = self.selected_drive_index == index;
                                let response = ui.add(drive_selector_button(
                                    colors,
                                    drive.label.as_str(),
                                    selected,
                                ));
                                if response.clicked() {
                                    self.selected_drive_index = index;
                                }
                            }

                            let scan_button = ui.add_enabled(
                                !self.scan_in_progress && self.selected_drive().is_some(),
                                toolbar_primary_button(colors, self.tr("扫描", "Scan Drive")),
                            );
                            if scan_button.clicked() {
                                self.start_scan();
                            }

                            if self.scan_in_progress {
                                ui.add(egui::Spinner::new());
                                chip(
                                    ui,
                                    self.tr("扫描中", "Scanning"),
                                    colors.info_bg,
                                    colors.info_fg,
                                );
                            } else if self.repositories.is_empty() {
                                chip(
                                    ui,
                                    self.tr("暂无结果", "No results"),
                                    colors.info_bg,
                                    colors.info_fg,
                                );
                            } else {
                                chip(
                                    ui,
                                    &format!("{} repos", self.repositories.len()),
                                    colors.success_bg,
                                    colors.success_fg,
                                );
                            }
                        });
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(toolbar_secondary_button(
                                colors,
                                self.tr("设置", "Settings"),
                            ))
                            .clicked()
                        {
                            self.settings_open = true;
                        }
                    });
                });
            });
    }

    pub(super) fn draw_repository_sidebar(&mut self, ui: &mut egui::Ui) {
        let colors = self.colors();
        material_card(
            ui,
            colors,
            self.tr("仓库列表", "Repositories"),
            "",
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    let master_label = if self.all_repositories_checked() {
                        self.tr("取消全选", "Clear all")
                    } else {
                        self.tr("全选", "Select all")
                    };

                    if ui
                        .add_enabled(
                            !self.repositories.is_empty(),
                            toolbar_secondary_button(colors, master_label),
                        )
                        .clicked()
                    {
                        self.set_all_repositories_checked(!self.all_repositories_checked());
                    }
                    if ui
                        .add_enabled(
                            !self.repositories.is_empty(),
                            toolbar_secondary_button(colors, self.tr("反选", "Invert")),
                        )
                        .clicked()
                    {
                        self.invert_repository_selection();
                    }
                    if ui
                        .add_enabled(
                            self.has_checked_repositories(),
                            toolbar_primary_button(colors, self.tr("删除远程", "Delete remotes")),
                        )
                        .clicked()
                    {
                        self.delete_selected_repository_remotes();
                    }
                });

                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "{} / {}",
                        self.checked_repository_count(),
                        self.repositories.len()
                    ))
                    .size(12.0)
                    .color(colors.muted),
                );
                ui.add_space(8.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for index in 0..self.repositories.len() {
                            let is_current = self.selected_repository_index == Some(index);
                            let mut checked = self.repositories[index].checked;
                            let title = self.repositories[index].summary.name.clone();
                            let path = self.repositories[index]
                                .summary
                                .path
                                .to_string_lossy()
                                .to_string();

                            egui::Frame::group(ui.style())
                                .fill(if is_current {
                                    colors.primary_soft
                                } else {
                                    colors.surface
                                })
                                .stroke(Stroke::new(
                                    1.0,
                                    if is_current {
                                        colors.primary
                                    } else {
                                        colors.card_border
                                    },
                                ))
                                .rounding(egui::Rounding::same(12.0))
                                .inner_margin(egui::Margin::symmetric(10.0, 10.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.checkbox(&mut checked, "");
                                        let content = format!("{title}\n{path}");
                                        let row = egui::Button::new(
                                            RichText::new(content).size(13.0).color(colors.title),
                                        )
                                        .fill(Color32::TRANSPARENT)
                                        .stroke(Stroke::NONE)
                                        .min_size(egui::vec2(ui.available_width(), 44.0));
                                        if ui.add(row).clicked() {
                                            self.request_repository_details(index);
                                        }
                                    });
                                });

                            self.repositories[index].checked = checked;
                            ui.add_space(8.0);
                        }

                        if self.repositories.is_empty() && !self.scan_in_progress {
                            ui.label(
                                RichText::new(self.tr(
                                    "选择盘符后点击扫描，结果会显示在这里。",
                                    "Choose a drive and run a scan. Repositories will appear here.",
                                ))
                                .size(14.0)
                                .color(colors.muted),
                            );
                        }
                    });
            },
        );
    }

    pub(super) fn draw_repository_details(&mut self, ui: &mut egui::Ui) {
        let colors = self.colors();
        match self.repository_details.clone() {
            RepositoryDetailsState::Empty => {
                material_card(
                    ui,
                    colors,
                    self.tr("仓库详情", "Repository Details"),
                    self.tr(
                        "从左侧选择一个仓库查看详情",
                        "Select a scanned repository to inspect its local and remote state",
                    ),
                    |ui| {
                        ui.label(
                            RichText::new(self.tr(
                                "还没有选中仓库。先扫描盘符，再从左侧列表中切换仓库。",
                                "Nothing is selected yet. Scan a drive, then pick a repository from the left list.",
                            ))
                            .size(15.0)
                            .color(colors.text),
                        );
                    },
                );
            }
            RepositoryDetailsState::Loading { path } => {
                material_card(
                    ui,
                    colors,
                    self.tr("仓库详情", "Repository Details"),
                    self.tr("正在加载仓库信息", "Loading repository metadata"),
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new());
                            ui.label(
                                RichText::new(format!("Reading {path}"))
                                    .size(14.0)
                                    .color(colors.text),
                            );
                        });
                    },
                );
            }
            RepositoryDetailsState::Failed { path, message } => {
                material_card(
                    ui,
                    colors,
                    self.tr("仓库详情", "Repository Details"),
                    self.tr(
                        "仓库加载失败",
                        "The selected repository could not be loaded",
                    ),
                    |ui| {
                        ui.label(
                            RichText::new(path)
                                .size(13.0)
                                .monospace()
                                .color(colors.muted),
                        );
                        ui.add_space(8.0);
                        ui.label(RichText::new(message).size(14.0).color(colors.error_fg));
                    },
                );
            }
            RepositoryDetailsState::Loaded(details) => {
                let summary_height = 132.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), summary_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.draw_repository_summary_card(ui, &details);
                    },
                );
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), ui.available_height().max(320.0)),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.draw_commit_workspace(ui, &details);
                    },
                );
            }
        }
    }

    pub(super) fn draw_main_content(&mut self, ctx: &egui::Context) {
        let colors = self.colors();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(colors.surface)
                    .inner_margin(egui::Margin::same(12.0)),
            )
            .show(ctx, |ui| {
                let content_height = ui.available_height();
                let sidebar_width = (ui.available_width() * 0.28).clamp(236.0, 280.0);

                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(sidebar_width, content_height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| self.draw_repository_sidebar(ui),
                        );
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), content_height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| self.draw_repository_details(ui),
                        );
                    });
                });
            });
    }

    pub(super) fn draw_settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }

        let mut open = self.settings_open;
        egui::Window::new(self.tr("设置", "Settings"))
            .open(&mut open)
            .default_size(egui::vec2(560.0, 640.0))
            .resizable(true)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.draw_preferences_card(ui, ctx);
                        ui.add_space(12.0);
                        self.draw_identity_card(ui);
                        ui.add_space(12.0);
                        self.draw_proxy_card(ui);
                        ui.add_space(12.0);
                        self.draw_runtime_card(ui, ctx);
                    });
            });
        self.settings_open = open;
    }
}

impl eframe::App for GitProxySyncApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme(ctx);
        self.poll_background_work();
        self.handle_close_request(ctx);
        self.draw_top_bar(ctx);
        self.draw_main_content(ctx);
        self.draw_settings_window(ctx);
        self.draw_status_overlay(ctx);
    }
}
