//! State transitions and user-triggered actions for the GUI.

use std::{sync::mpsc, time::Duration};

use eframe::egui;

use crate::{git, logger, proxy, repo};

use super::{runtime::ensure_tray_ready, *};

impl GitProxySyncApp {
    pub(super) fn choose_default_commit(&mut self, details: &GitRepositoryDetails) {
        self.selected_branch = Some(details.branch.clone());
        self.commit_view = if !details.local_commits.is_empty() {
            CommitView::Local
        } else if !details.remote_commits.is_empty() {
            CommitView::Remote
        } else {
            CommitView::Local
        };

        self.selected_commit_id = self
            .current_commit_list(details)
            .first()
            .map(|commit| commit.id.clone());
    }

    pub(super) fn reset_commit_selection(&mut self) {
        self.selected_branch = None;
        self.selected_commit_id = None;
        self.selected_file_path = None;
        self.commit_changes_state = CommitChangesState::Empty;
        self.commit_receiver = None;
        self.branch_receiver = None;
        self.file_patch_state = FilePatchState::Empty;
        self.file_patch_receiver = None;
    }

    pub(super) fn switch_commit_view(&mut self, commit_view: CommitView) {
        if self.commit_view == commit_view {
            return;
        }

        self.commit_view = commit_view;
        self.selected_file_path = None;
        self.file_patch_state = FilePatchState::Empty;
        self.file_patch_receiver = None;

        if let RepositoryDetailsState::Loaded(details) = &self.repository_details {
            self.selected_commit_id = self
                .current_commit_list(details)
                .first()
                .map(|commit| commit.id.clone());
        } else {
            self.selected_commit_id = None;
        }

        self.request_selected_commit_changes();
    }

    pub(super) fn select_branch(&mut self, branch: &str) {
        let Some(repository) = self.selected_repository() else {
            return;
        };

        let repository_path = repository.summary.path.clone();
        let path_text = repository_path.to_string_lossy().to_string();
        let branch_name = branch.to_string();
        let (tx, rx) = mpsc::channel();

        self.selected_branch = Some(branch_name.clone());
        self.selected_commit_id = None;
        self.selected_file_path = None;
        self.commit_changes_state = CommitChangesState::Empty;
        self.file_patch_state = FilePatchState::Empty;
        self.branch_receiver = Some(rx);

        std::thread::spawn(move || {
            let result = repo::load_local_commits_for_reference(&repository_path, &branch_name);
            let _ = tx.send((path_text, branch_name, result));
        });
    }

    pub(super) fn request_selected_commit_changes(&mut self) {
        let Some(repository) = self.selected_repository() else {
            self.reset_commit_selection();
            return;
        };
        let Some(commit_id) = self.selected_commit_id.clone() else {
            self.selected_file_path = None;
            self.file_patch_state = FilePatchState::Empty;
            self.file_patch_receiver = None;
            self.commit_changes_state = CommitChangesState::Empty;
            self.commit_receiver = None;
            return;
        };

        let path = repository.summary.path.clone();
        let repository_path = path.to_string_lossy().to_string();
        let commit_view = self.commit_view;
        let (tx, rx) = mpsc::channel();

        self.selected_file_path = None;
        self.file_patch_state = FilePatchState::Empty;
        self.file_patch_receiver = None;
        self.commit_changes_state = CommitChangesState::Loading {
            commit_id: commit_id.clone(),
        };
        self.commit_receiver = Some(rx);

        std::thread::spawn(move || {
            let result = repo::load_commit_file_changes(&path, &commit_id);
            let _ = tx.send((repository_path, commit_view, commit_id, result));
        });
    }

    pub(super) fn request_selected_file_patch(&mut self) {
        let Some(repository) = self.selected_repository() else {
            self.selected_file_path = None;
            self.file_patch_state = FilePatchState::Empty;
            self.file_patch_receiver = None;
            return;
        };
        let Some(commit_id) = self.selected_commit_id.clone() else {
            self.selected_file_path = None;
            self.file_patch_state = FilePatchState::Empty;
            self.file_patch_receiver = None;
            return;
        };
        let Some(file_path) = self.selected_file_path.clone() else {
            self.file_patch_state = FilePatchState::Empty;
            self.file_patch_receiver = None;
            return;
        };

        let repository_path = repository.summary.path.clone();
        let repository_text = repository_path.to_string_lossy().to_string();
        let commit_view = self.commit_view;
        let (tx, rx) = mpsc::channel();

        self.file_patch_state = FilePatchState::Loading {
            file_path: file_path.clone(),
        };
        self.file_patch_receiver = Some(rx);

        std::thread::spawn(move || {
            let result = repo::load_commit_file_patch(&repository_path, &commit_id, &file_path);
            let _ = tx.send((repository_text, commit_view, commit_id, file_path, result));
        });
    }

    pub(super) fn set_status(&mut self, tone: StatusTone, message: impl Into<String>) {
        self.status_tone = tone;
        self.status_message = message.into();
    }

    pub(super) fn normalized_identity(&self) -> GitIdentityConfig {
        GitIdentityConfig {
            user_name: self.user_name.trim().to_string(),
            user_email: self.user_email.trim().to_string(),
        }
    }

    pub(super) fn refresh_tray_state(&mut self) {
        self.tray_running = super::runtime::detect_tray_ready().unwrap_or(false);
    }

    pub(super) fn reload_identity(&mut self) {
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

    pub(super) fn reload_proxy_state(&mut self) {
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

    pub(super) fn save_identity(&mut self) {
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

    pub(super) fn apply_proxy_now(&mut self) {
        match proxy::read_system_proxy_state().and_then(|state| {
            git::sync_git_proxy(&state)?;
            Ok(state)
        }) {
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

    pub(super) fn start_tray_mode(&mut self, ctx: &egui::Context) {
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

    pub(super) fn handle_close_request(&mut self, ctx: &egui::Context) {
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

    pub(super) fn start_scan(&mut self) {
        let Some(drive) = self.selected_drive() else {
            self.set_status(StatusTone::Error, "No accessible drive was detected");
            return;
        };

        let drive_label = drive.label.clone();
        let drive_root = drive.root.clone();
        let (tx, rx) = mpsc::channel();

        self.scan_in_progress = true;
        self.scan_receiver = Some(rx);
        self.detail_receiver = None;
        self.repositories.clear();
        self.selected_repository_index = None;
        self.repository_details = RepositoryDetailsState::Empty;
        self.reset_commit_selection();
        self.set_status(
            StatusTone::Info,
            format!("Scanning {drive_label} for Git repositories..."),
        );

        std::thread::spawn(move || {
            let result = repo::scan_git_repositories(&drive_root);
            let _ = tx.send(result);
        });
    }

    pub(super) fn request_repository_details(&mut self, index: usize) {
        let Some(item) = self.repositories.get(index) else {
            return;
        };

        let path = item.summary.path.clone();
        let path_text = path.to_string_lossy().to_string();
        let (tx, rx) = mpsc::channel();

        self.selected_repository_index = Some(index);
        self.repository_details = RepositoryDetailsState::Loading {
            path: path_text.clone(),
        };
        self.detail_receiver = Some(rx);
        self.reset_commit_selection();

        std::thread::spawn(move || {
            let result = repo::load_repository_details(&path);
            let _ = tx.send((path.to_string_lossy().to_string(), result));
        });
    }

    pub(super) fn refresh_selected_repository_details(&mut self) {
        if let Some(index) = self.selected_repository_index {
            self.request_repository_details(index);
        }
    }

    pub(super) fn set_all_repositories_checked(&mut self, checked: bool) {
        for item in &mut self.repositories {
            item.checked = checked;
        }
    }

    pub(super) fn invert_repository_selection(&mut self) {
        for item in &mut self.repositories {
            item.checked = !item.checked;
        }
    }

    pub(super) fn delete_selected_repository_remotes(&mut self) {
        let selected_paths: Vec<_> = self
            .repositories
            .iter()
            .filter(|item| item.checked)
            .map(|item| item.summary.path.clone())
            .collect();

        if selected_paths.is_empty() {
            self.set_status(StatusTone::Info, "No Git repository is selected");
            return;
        }

        let mut removed_remote_count = 0usize;
        let mut updated_repository_count = 0usize;

        for path in &selected_paths {
            match repo::clear_all_remotes(path) {
                Ok(removed) => {
                    removed_remote_count += removed;
                    updated_repository_count += 1;
                }
                Err(error) => {
                    let message = format!(
                        "Failed to remove remotes from {}: {error:#}",
                        path.display()
                    );
                    self.set_status(StatusTone::Error, message.clone());
                    logger::error(&message);
                    return;
                }
            }
        }

        self.set_status(
            StatusTone::Success,
            format!(
                "Removed {removed_remote_count} remote entries from {updated_repository_count} repositories"
            ),
        );
        self.refresh_selected_repository_details();
    }
}
