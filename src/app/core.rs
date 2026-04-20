//! Core application state construction, theme palette, and shared selectors.

use eframe::egui::{self, Color32};

use crate::{git, logger, proxy, repo};

use super::{
    runtime::{configure_fonts, configure_material_theme, detect_tray_ready},
    *,
};

impl GitProxySyncApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_fonts(&cc.egui_ctx);

        let identity = git::read_git_identity().unwrap_or_else(|error| {
            logger::error(&format!(
                "failed to read Git identity on startup: {error:#}"
            ));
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
        let drives = repo::available_drives();
        let app = Self {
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
            settings_open: false,
            drives,
            selected_drive_index: 0,
            repositories: Vec::new(),
            selected_repository_index: None,
            repository_details: RepositoryDetailsState::Empty,
            scan_in_progress: false,
            scan_receiver: None,
            detail_receiver: None,
            commit_view: CommitView::Local,
            selected_branch: None,
            selected_commit_id: None,
            commit_changes_state: CommitChangesState::Empty,
            commit_receiver: None,
            branch_receiver: None,
            selected_file_path: None,
            file_patch_state: FilePatchState::Empty,
            file_patch_receiver: None,
            language: AppLanguage::Chinese,
            theme: AppTheme::Light,
        };
        app.apply_theme(&cc.egui_ctx);
        app
    }

    pub(super) fn tr(&self, zh: &'static str, en: &'static str) -> &'static str {
        match self.language {
            AppLanguage::Chinese => zh,
            AppLanguage::English => en,
        }
    }

    pub(super) fn colors(&self) -> ThemePalette {
        match self.theme {
            AppTheme::Light => ThemePalette {
                surface: Color32::from_rgb(245, 247, 250),
                card: Color32::from_rgb(255, 255, 255),
                card_border: Color32::from_rgb(219, 224, 230),
                title: Color32::from_rgb(15, 23, 42),
                text: Color32::from_rgb(51, 65, 85),
                muted: Color32::from_rgb(100, 116, 139),
                primary: Color32::from_rgb(33, 150, 243),
                primary_soft: Color32::from_rgb(227, 242, 253),
                success_bg: Color32::from_rgb(232, 245, 233),
                success_fg: Color32::from_rgb(27, 94, 32),
                error_bg: Color32::from_rgb(255, 235, 238),
                error_fg: Color32::from_rgb(183, 28, 28),
                info_bg: Color32::from_rgb(236, 239, 241),
                info_fg: Color32::from_rgb(55, 71, 79),
            },
            AppTheme::Dark => ThemePalette {
                surface: Color32::from_rgb(16, 20, 26),
                card: Color32::from_rgb(23, 29, 36),
                card_border: Color32::from_rgb(54, 67, 79),
                title: Color32::from_rgb(241, 245, 249),
                text: Color32::from_rgb(203, 213, 225),
                muted: Color32::from_rgb(148, 163, 184),
                primary: Color32::from_rgb(56, 189, 248),
                primary_soft: Color32::from_rgb(8, 47, 73),
                success_bg: Color32::from_rgb(20, 83, 45),
                success_fg: Color32::from_rgb(220, 252, 231),
                error_bg: Color32::from_rgb(127, 29, 29),
                error_fg: Color32::from_rgb(254, 226, 226),
                info_bg: Color32::from_rgb(30, 41, 59),
                info_fg: Color32::from_rgb(226, 232, 240),
            },
        }
    }

    pub(super) fn apply_theme(&self, ctx: &egui::Context) {
        configure_material_theme(ctx, self.theme, self.colors());
    }

    pub(super) fn selected_repository(&self) -> Option<&RepositoryListItem> {
        self.selected_repository_index
            .and_then(|index| self.repositories.get(index))
    }

    pub(super) fn current_commit_list<'a>(
        &self,
        details: &'a GitRepositoryDetails,
    ) -> &'a [GitCommit] {
        match self.commit_view {
            CommitView::Local => &details.local_commits,
            CommitView::Remote => &details.remote_commits,
        }
    }

    pub(super) fn selected_commit<'a>(
        &self,
        details: &'a GitRepositoryDetails,
    ) -> Option<&'a GitCommit> {
        let commit_id = self.selected_commit_id.as_deref()?;
        self.current_commit_list(details)
            .iter()
            .find(|commit| commit.id == commit_id)
    }

    pub(super) fn selected_drive(&self) -> Option<&DriveOption> {
        self.drives.get(self.selected_drive_index)
    }

    pub(super) fn selected_repository_path(&self) -> Option<String> {
        self.selected_repository_index
            .and_then(|index| self.repositories.get(index))
            .map(|item| item.summary.path.to_string_lossy().to_string())
    }

    pub(super) fn checked_repository_count(&self) -> usize {
        self.repositories.iter().filter(|item| item.checked).count()
    }

    pub(super) fn all_repositories_checked(&self) -> bool {
        !self.repositories.is_empty() && self.checked_repository_count() == self.repositories.len()
    }

    pub(super) fn has_checked_repositories(&self) -> bool {
        self.checked_repository_count() > 0
    }

    pub(super) fn status_overlay_model(&self) -> StatusOverlayModel {
        let colors = self.colors();
        let (bg, fg, title) = match self.status_tone {
            StatusTone::Info => (colors.info_bg, colors.info_fg, self.tr("状态", "STATUS")),
            StatusTone::Success => (
                colors.success_bg,
                colors.success_fg,
                self.tr("成功", "SUCCESS"),
            ),
            StatusTone::Error => (colors.error_bg, colors.error_fg, self.tr("错误", "ERROR")),
        };

        let close_chip = if self.keep_in_background_on_close {
            StatusChipModel {
                label: self.tr("关闭后驻留托盘", "Close -> Tray"),
                bg: colors.primary,
                fg: Color32::WHITE,
            }
        } else {
            StatusChipModel {
                label: self.tr("关闭后退出", "Close -> Exit"),
                bg: colors.info_bg,
                fg: colors.info_fg,
            }
        };

        let tray_chip = if self.tray_running {
            StatusChipModel {
                label: self.tr("托盘运行中", "Tray Running"),
                bg: colors.success_bg,
                fg: colors.success_fg,
            }
        } else {
            StatusChipModel {
                label: self.tr("仅前台窗口", "GUI Only"),
                bg: colors.info_bg,
                fg: colors.info_fg,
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
                self.tr("点击展开", "Click to expand")
            } else {
                self.tr("点击折叠", "Click to collapse")
            },
        }
    }

    pub(super) fn toggle_status_overlay(&mut self) {
        self.status_overlay_collapsed = !self.status_overlay_collapsed;
    }
}
