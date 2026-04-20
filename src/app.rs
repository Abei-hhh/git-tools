//! GUI application state types and module wiring.

mod actions;
mod background;
mod cards;
mod core;
mod layout;
mod repository_ui;
mod runtime;
#[cfg(test)]
mod tests;
mod widgets;

use std::sync::mpsc::Receiver;

use eframe::egui::Color32;

use crate::{
    git::GitIdentityConfig,
    repo::{
        DriveOption, GitCommit, GitCommitFileChange, GitRepositoryDetails, GitRepositorySummary,
    },
};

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
    settings_open: bool,
    drives: Vec<DriveOption>,
    selected_drive_index: usize,
    repositories: Vec<RepositoryListItem>,
    selected_repository_index: Option<usize>,
    repository_details: RepositoryDetailsState,
    scan_in_progress: bool,
    scan_receiver: Option<Receiver<anyhow::Result<Vec<GitRepositorySummary>>>>,
    detail_receiver: Option<Receiver<RepositoryDetailsMessage>>,
    commit_view: CommitView,
    selected_branch: Option<String>,
    selected_commit_id: Option<String>,
    commit_changes_state: CommitChangesState,
    commit_receiver: Option<Receiver<CommitChangesMessage>>,
    branch_receiver: Option<Receiver<BranchCommitsMessage>>,
    selected_file_path: Option<String>,
    file_patch_state: FilePatchState,
    file_patch_receiver: Option<Receiver<FilePatchMessage>>,
    language: AppLanguage,
    theme: AppTheme,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RepositoryListItem {
    summary: GitRepositorySummary,
    checked: bool,
}

type RepositoryDetailsMessage = (String, anyhow::Result<GitRepositoryDetails>);

type CommitChangesMessage = (
    String,
    CommitView,
    String,
    anyhow::Result<Vec<GitCommitFileChange>>,
);

type BranchCommitsMessage = (String, String, anyhow::Result<Vec<GitCommit>>);

type FilePatchMessage = (String, CommitView, String, String, anyhow::Result<String>);

#[derive(Clone, Debug, PartialEq, Eq)]
enum RepositoryDetailsState {
    Empty,
    Loading { path: String },
    Loaded(GitRepositoryDetails),
    Failed { path: String, message: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CommitView {
    Local,
    Remote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum CommitChangesState {
    Empty,
    Loading {
        commit_id: String,
    },
    Loaded {
        commit: GitCommit,
        files: Vec<GitCommitFileChange>,
    },
    Failed {
        commit_id: String,
        message: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum FilePatchState {
    Empty,
    Loading { file_path: String },
    Loaded { file_path: String, patch: String },
    Failed { file_path: String, message: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppLanguage {
    Chinese,
    English,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppTheme {
    Light,
    Dark,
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

#[derive(Clone, Copy)]
struct ThemePalette {
    surface: Color32,
    card: Color32,
    card_border: Color32,
    title: Color32,
    text: Color32,
    muted: Color32,
    primary: Color32,
    primary_soft: Color32,
    success_bg: Color32,
    success_fg: Color32,
    error_bg: Color32,
    error_fg: Color32,
    info_bg: Color32,
    info_fg: Color32,
}
