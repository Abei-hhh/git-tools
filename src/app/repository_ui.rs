//! Repository detail panels, commit history, and file diff views.

use eframe::egui::{self, Color32, RichText, Stroke};

use super::{
    widgets::{chip, material_card, view_toggle_button},
    *,
};

impl GitProxySyncApp {
    pub(super) fn draw_repository_summary_card(
        &mut self,
        ui: &mut egui::Ui,
        details: &GitRepositoryDetails,
    ) {
        let colors = self.colors();
        let path_text = details.summary.path.to_string_lossy().to_string();
        let branches = if details.branches.is_empty() {
            vec![details.branch.clone()]
        } else {
            details.branches.clone()
        };
        let current_branch = self
            .selected_branch
            .clone()
            .unwrap_or_else(|| details.branch.clone());
        let mut next_branch = current_branch.clone();

        egui::Frame::group(ui.style())
            .fill(colors.card)
            .stroke(Stroke::new(1.0, colors.card_border))
            .rounding(egui::Rounding::same(14.0))
            .inner_margin(egui::Margin::same(12.0))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(self.tr("仓库信息", "Repository Info"))
                            .size(18.0)
                            .strong()
                            .color(colors.title),
                    );
                    chip(
                        ui,
                        &format!(
                            "{} {}",
                            details.local_commits.len(),
                            self.tr("本地提交", "local commits")
                        ),
                        colors.primary_soft,
                        colors.title,
                    );
                    chip(
                        ui,
                        &format!(
                            "{} {}",
                            details.remote_commits.len(),
                            self.tr("远程提交", "remote commits")
                        ),
                        colors.success_bg,
                        colors.success_fg,
                    );
                    chip(
                        ui,
                        &format!(
                            "{} {}",
                            details.remote_branches.len(),
                            self.tr("远程分支", "remote refs")
                        ),
                        colors.info_bg,
                        colors.info_fg,
                    );
                });
                ui.add_space(8.0);

                ui.columns(2, |columns| {
                    columns[0].horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{}:", self.tr("名称", "Name")))
                                .size(12.0)
                                .strong()
                                .color(colors.muted),
                        );
                        ui.label(
                            RichText::new(&details.summary.name)
                                .size(14.0)
                                .color(colors.title),
                        );
                    });
                    columns[0].add_space(6.0);
                    columns[0].horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{}:", self.tr("分支", "Branch")))
                                .size(12.0)
                                .strong()
                                .color(colors.muted),
                        );
                        egui::ComboBox::from_id_salt(format!("branch_selector:{path_text}"))
                            .selected_text(
                                RichText::new(&next_branch)
                                    .size(13.0)
                                    .monospace()
                                    .color(colors.title),
                            )
                            .width(180.0)
                            .show_ui(ui, |ui| {
                                for branch in &branches {
                                    ui.selectable_value(
                                        &mut next_branch,
                                        branch.clone(),
                                        RichText::new(branch).monospace(),
                                    );
                                }
                            });
                        if self.branch_receiver.is_some() {
                            ui.add(egui::Spinner::new());
                        }
                    });
                    columns[0].add_space(6.0);
                    columns[0].horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{}:", self.tr("路径", "Path")))
                                .size(12.0)
                                .strong()
                                .color(colors.muted),
                        );
                        ui.label(
                            RichText::new(&path_text)
                                .size(12.0)
                                .monospace()
                                .color(colors.text),
                        );
                    });

                    columns[1].label(
                        RichText::new(self.tr("远程仓库", "Remotes"))
                            .size(12.0)
                            .strong()
                            .color(colors.muted),
                    );
                    columns[1].add_space(4.0);
                    if details.remotes.is_empty() {
                        columns[1].label(
                            RichText::new(self.tr("未配置远程仓库", "No remotes configured"))
                                .size(12.0)
                                .color(colors.text),
                        );
                    } else {
                        for remote in &details.remotes {
                            columns[1].label(
                                RichText::new(format!(
                                    "{}  {}",
                                    remote.name,
                                    remote.fetch_url.as_deref().unwrap_or("-")
                                ))
                                .size(12.0)
                                .monospace()
                                .color(colors.text),
                            );
                        }
                    }
                });
            });

        if next_branch != current_branch {
            self.select_branch(&next_branch);
        }
    }

    pub(super) fn draw_commit_workspace(
        &mut self,
        ui: &mut egui::Ui,
        details: &GitRepositoryDetails,
    ) {
        let workspace_height = ui.available_height().max(480.0);
        let total_width = ui.available_width();
        let left_width = (total_width * 0.32).clamp(240.0, 400.0);
        let right_width = (total_width - left_width - 8.0).max(320.0);

        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(left_width, workspace_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.draw_commit_list_panel(ui, details);
                    },
                );
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(right_width, workspace_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        self.draw_commit_changes_panel(ui, details);
                    },
                );
            });
        });
    }

    pub(super) fn draw_commit_list_panel(
        &mut self,
        ui: &mut egui::Ui,
        details: &GitRepositoryDetails,
    ) {
        let colors = self.colors();
        let commits: Vec<GitCommit> = self.current_commit_list(details).to_vec();
        let selected_id = self.selected_commit_id.clone();

        material_card(
            ui,
            colors,
            self.tr("提交记录", "Commit History"),
            "",
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    let local_selected = self.commit_view == CommitView::Local;
                    let remote_selected = self.commit_view == CommitView::Remote;

                    if ui
                        .add(view_toggle_button(
                            colors,
                            self.tr("本地", "Local"),
                            local_selected,
                        ))
                        .clicked()
                    {
                        self.switch_commit_view(CommitView::Local);
                    }
                    if ui
                        .add(view_toggle_button(
                            colors,
                            self.tr("远程", "Remote"),
                            remote_selected,
                        ))
                        .clicked()
                    {
                        self.switch_commit_view(CommitView::Remote);
                    }
                });

                if self.commit_view == CommitView::Local {
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        chip(
                            ui,
                            &format!(
                                "{} {}",
                                self.tr("分支", "Branch"),
                                self.selected_branch
                                    .as_deref()
                                    .unwrap_or(details.branch.as_str())
                            ),
                            colors.info_bg,
                            colors.info_fg,
                        );
                        if self.branch_receiver.is_some() {
                            ui.add(egui::Spinner::new());
                        }
                    });
                }

                ui.add_space(10.0);

                if commits.is_empty() {
                    ui.label(
                        RichText::new(match self.commit_view {
                            CommitView::Local => self.tr(
                                "当前仓库没有本地提交。",
                                "This repository has no local commits.",
                            ),
                            CommitView::Remote => self.tr(
                                "当前仓库没有可用的远程跟踪提交。",
                                "No remote-tracking commits are available.",
                            ),
                        })
                        .size(14.0)
                        .color(colors.muted),
                    );
                    return;
                }

                egui::ScrollArea::vertical()
                    .id_salt(format!(
                        "commit_list:{}:{}",
                        details.summary.path.display(),
                        match self.commit_view {
                            CommitView::Local => "local",
                            CommitView::Remote => "remote",
                        }
                    ))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for commit in &commits {
                            let is_selected = selected_id.as_deref() == Some(commit.id.as_str());
                            let button = egui::Button::new(
                                RichText::new(format!(
                                    "{}\n{}  |  {}\n{}",
                                    commit.summary, commit.short_id, commit.author, commit.date
                                ))
                                .size(13.0)
                                .color(if is_selected {
                                    Color32::WHITE
                                } else {
                                    colors.title
                                }),
                            )
                            .fill(if is_selected {
                                colors.primary
                            } else {
                                colors.surface
                            })
                            .stroke(Stroke::new(
                                1.0,
                                if is_selected {
                                    colors.primary
                                } else {
                                    colors.card_border
                                },
                            ))
                            .min_size(egui::vec2(0.0, 76.0));

                            if ui.add_sized([ui.available_width(), 76.0], button).clicked() {
                                self.selected_commit_id = Some(commit.id.clone());
                                self.selected_file_path = None;
                                self.file_patch_state = FilePatchState::Empty;
                                self.file_patch_receiver = None;
                                self.request_selected_commit_changes();
                            }
                            ui.add_space(8.0);
                        }
                    });
            },
        );
    }

    pub(super) fn draw_commit_changes_panel(
        &mut self,
        ui: &mut egui::Ui,
        details: &GitRepositoryDetails,
    ) {
        let colors = self.colors();
        let selected_commit = self.selected_commit(details).cloned();
        let commit_changes_state = self.commit_changes_state.clone();
        let file_patch_state = self.file_patch_state.clone();

        material_card(
            ui,
            colors,
            self.tr("文件变更", "File Changes"),
            "",
            |ui| {
                ui.set_min_height(ui.available_height().max(360.0));

                if let Some(commit) = selected_commit.as_ref() {
                    ui.label(
                        RichText::new(commit.summary.as_str())
                            .size(16.0)
                            .strong()
                            .color(colors.title),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!(
                            "{}  |  {}  |  {}",
                            commit.short_id, commit.author, commit.date
                        ))
                        .size(12.0)
                        .color(colors.muted),
                    );
                    ui.add_space(12.0);
                }

                match commit_changes_state {
                    CommitChangesState::Empty => {
                        ui.label(
                            RichText::new(self.tr(
                                "选择一条提交后，这里会显示对应的文件变更。",
                                "Select a commit to inspect its file changes.",
                            ))
                            .size(14.0)
                            .color(colors.muted),
                        );
                    }
                    CommitChangesState::Loading { .. } => {
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new());
                            ui.label(
                                RichText::new(
                                    self.tr("正在读取文件变更...", "Loading file changes..."),
                                )
                                .size(14.0)
                                .color(colors.text),
                            );
                        });
                    }
                    CommitChangesState::Failed { message, .. } => {
                        ui.label(RichText::new(message).size(14.0).color(colors.error_fg));
                    }
                    CommitChangesState::Loaded { files, .. } => {
                        if files.is_empty() {
                            ui.label(
                                RichText::new(self.tr(
                                    "这个提交没有文件差异信息。",
                                    "This commit does not contain file diff metadata.",
                                ))
                                .size(14.0)
                                .color(colors.muted),
                            );
                            return;
                        }

                        let selected_file = self
                            .selected_file_path
                            .as_deref()
                            .and_then(|path| files.iter().find(|file| file.path == path))
                            .or_else(|| files.first());
                        let file_list_height = 156.0;

                        ui.label(
                            RichText::new(self.tr("变更文件", "Changed Files"))
                                .size(13.0)
                                .strong()
                                .color(colors.muted),
                        );
                        ui.add_space(6.0);
                        egui::Frame::group(ui.style())
                            .fill(colors.surface)
                            .stroke(Stroke::new(1.0, colors.card_border))
                            .rounding(egui::Rounding::same(12.0))
                            .inner_margin(egui::Margin::same(10.0))
                            .show(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .id_salt(format!(
                                        "file_list:{}:{}",
                                        details.summary.path.display(),
                                        self.selected_commit_id.as_deref().unwrap_or_default()
                                    ))
                                    .auto_shrink([false, false])
                                    .max_height(file_list_height)
                                    .show(ui, |ui| {
                                        for file in &files {
                                            let additions = file
                                                .additions
                                                .map(|value| value.to_string())
                                                .unwrap_or_else(|| "-".to_string());
                                            let deletions = file
                                                .deletions
                                                .map(|value| value.to_string())
                                                .unwrap_or_else(|| "-".to_string());
                                            let is_selected = self.selected_file_path.as_deref()
                                                == Some(file.path.as_str());
                                            let button = egui::Button::new(
                                                RichText::new(format!(
                                                    "{}\n+{}  -{}",
                                                    file.path, additions, deletions
                                                ))
                                                .size(13.0)
                                                .monospace()
                                                .color(if is_selected {
                                                    Color32::WHITE
                                                } else {
                                                    colors.title
                                                }),
                                            )
                                            .fill(if is_selected {
                                                colors.primary
                                            } else {
                                                colors.card
                                            })
                                            .stroke(Stroke::new(
                                                1.0,
                                                if is_selected {
                                                    colors.primary
                                                } else {
                                                    colors.card_border
                                                },
                                            ))
                                            .min_size(egui::vec2(0.0, 52.0));

                                            if ui
                                                .add_sized([ui.available_width(), 52.0], button)
                                                .clicked()
                                            {
                                                self.selected_file_path = Some(file.path.clone());
                                                self.request_selected_file_patch();
                                            }
                                            ui.add_space(6.0);
                                        }
                                    });
                            });

                        ui.add_space(12.0);
                        let detail_frame_height = ui.available_height().max(220.0);
                        ui.label(
                            RichText::new(self.tr("文件详情", "File Detail"))
                                .size(13.0)
                                .strong()
                                .color(colors.muted),
                        );
                        ui.add_space(6.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), detail_frame_height),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                egui::Frame::group(ui.style())
                                    .fill(colors.surface)
                                    .stroke(Stroke::new(1.0, colors.card_border))
                                    .rounding(egui::Rounding::same(12.0))
                                    .inner_margin(egui::Margin::same(12.0))
                                    .show(ui, |ui| {
                                        ui.set_min_height(detail_frame_height - 24.0);
                                        if let Some(file) = selected_file {
                                            ui.label(
                                                RichText::new(file.path.as_str())
                                                    .size(13.0)
                                                    .monospace()
                                                    .color(colors.title),
                                            );
                                            ui.add_space(6.0);
                                            ui.horizontal_wrapped(|ui| {
                                                let additions = file
                                                    .additions
                                                    .map(|value| value.to_string())
                                                    .unwrap_or_else(|| "-".to_string());
                                                let deletions = file
                                                    .deletions
                                                    .map(|value| value.to_string())
                                                    .unwrap_or_else(|| "-".to_string());
                                                chip(
                                                    ui,
                                                    &format!("+{additions}"),
                                                    colors.success_bg,
                                                    colors.success_fg,
                                                );
                                                chip(
                                                    ui,
                                                    &format!("-{deletions}"),
                                                    colors.error_bg,
                                                    colors.error_fg,
                                                );
                                            });
                                            ui.add_space(10.0);

                                            match file_patch_state {
                                                FilePatchState::Empty => {
                                                    ui.label(
                                                        RichText::new(self.tr(
                                                            "选择一个文件查看变更详情。",
                                                            "Select a file to inspect its diff detail.",
                                                        ))
                                                        .size(14.0)
                                                        .color(colors.muted),
                                                    );
                                                }
                                                FilePatchState::Loading { .. } => {
                                                    ui.horizontal(|ui| {
                                                        ui.add(egui::Spinner::new());
                                                        ui.label(
                                                            RichText::new(self.tr(
                                                                "正在读取文件详情...",
                                                                "Loading file detail...",
                                                            ))
                                                            .size(14.0)
                                                            .color(colors.text),
                                                        );
                                                    });
                                                }
                                                FilePatchState::Failed { message, .. } => {
                                                    ui.label(
                                                        RichText::new(message)
                                                            .size(14.0)
                                                            .color(colors.error_fg),
                                                    );
                                                }
                                                FilePatchState::Loaded { patch, .. } => {
                                                    let patch_height =
                                                        ui.available_height().max(180.0);
                                                    egui::ScrollArea::both()
                                                        .id_salt(format!(
                                                            "file_patch:{}:{}:{}",
                                                            details.summary.path.display(),
                                                            self.selected_commit_id
                                                                .as_deref()
                                                                .unwrap_or_default(),
                                                            file.path
                                                        ))
                                                        .auto_shrink([false, false])
                                                        .max_height(patch_height)
                                                        .show(ui, |ui| {
                                                            ui.label(
                                                                RichText::new(patch)
                                                                    .size(12.0)
                                                                    .monospace()
                                                                    .color(colors.text),
                                                            );
                                                        });
                                                }
                                            }
                                        } else {
                                            ui.label(
                                                RichText::new(self.tr(
                                                    "当前没有可显示的文件变更。",
                                                    "No file detail is available for the current selection.",
                                                ))
                                                .size(14.0)
                                                .color(colors.muted),
                                            );
                                        }
                                    });
                            },
                        );
                    }
                }
            },
        );
    }
}
