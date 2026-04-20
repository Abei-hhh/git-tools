//! Background worker polling and async result integration for the GUI state.

use std::sync::mpsc::{Receiver, TryRecvError};

use crate::logger;

use super::*;

enum ReceiverPoll<T> {
    Message(T),
    Empty,
    Disconnected,
}

fn poll_receiver<T>(receiver: Option<&Receiver<T>>) -> ReceiverPoll<T> {
    let Some(receiver) = receiver else {
        return ReceiverPoll::Disconnected;
    };

    match receiver.try_recv() {
        Ok(message) => ReceiverPoll::Message(message),
        Err(TryRecvError::Empty) => ReceiverPoll::Empty,
        Err(TryRecvError::Disconnected) => ReceiverPoll::Disconnected,
    }
}

impl GitProxySyncApp {
    pub(super) fn poll_background_work(&mut self) {
        match poll_receiver(self.scan_receiver.as_ref()) {
            ReceiverPoll::Message(Ok(repositories)) => {
                self.scan_in_progress = false;
                self.scan_receiver = None;
                self.repositories = repositories
                    .into_iter()
                    .map(|summary| RepositoryListItem {
                        summary,
                        checked: false,
                    })
                    .collect();

                if self.repositories.is_empty() {
                    self.set_status(
                        StatusTone::Info,
                        "No Git repositories were found on the selected drive",
                    );
                    self.repository_details = RepositoryDetailsState::Empty;
                    self.selected_repository_index = None;
                    self.reset_commit_selection();
                } else {
                    let count = self.repositories.len();
                    self.set_status(
                        StatusTone::Success,
                        format!("Found {count} Git repositories on the selected drive"),
                    );
                    self.request_repository_details(0);
                }
            }
            ReceiverPoll::Message(Err(error)) => {
                self.scan_in_progress = false;
                self.scan_receiver = None;
                let message = format!("Repository scan failed: {error:#}");
                self.set_status(StatusTone::Error, message.clone());
                logger::error(&message);
            }
            ReceiverPoll::Empty => {}
            ReceiverPoll::Disconnected => {
                if self.scan_in_progress {
                    self.scan_in_progress = false;
                    self.scan_receiver = None;
                    let message = "Repository scan worker disconnected unexpectedly".to_string();
                    self.set_status(StatusTone::Error, message.clone());
                    logger::error(&message);
                }
            }
        }

        match poll_receiver(self.detail_receiver.as_ref()) {
            ReceiverPoll::Message((path, Ok(details))) => {
                self.detail_receiver = None;
                if self.selected_repository_path().as_deref() == Some(path.as_str()) {
                    self.choose_default_commit(&details);
                    self.repository_details = RepositoryDetailsState::Loaded(details);
                    self.request_selected_commit_changes();
                }
            }
            ReceiverPoll::Message((path, Err(error))) => {
                self.detail_receiver = None;
                if self.selected_repository_path().as_deref() == Some(path.as_str()) {
                    let message = format!("Failed to load repository details: {error:#}");
                    self.repository_details = RepositoryDetailsState::Failed {
                        path,
                        message: message.clone(),
                    };
                    self.reset_commit_selection();
                    self.set_status(StatusTone::Error, message.clone());
                    logger::error(&message);
                }
            }
            ReceiverPoll::Empty => {}
            ReceiverPoll::Disconnected => {
                if matches!(
                    self.repository_details,
                    RepositoryDetailsState::Loading { .. }
                ) {
                    let path = self.selected_repository_path().unwrap_or_default();
                    self.detail_receiver = None;
                    self.repository_details = RepositoryDetailsState::Failed {
                        path,
                        message: "Repository details worker disconnected unexpectedly".to_string(),
                    };
                    self.reset_commit_selection();
                }
            }
        }

        match poll_receiver(self.branch_receiver.as_ref()) {
            ReceiverPoll::Message((repository_path, branch, Ok(commits))) => {
                self.branch_receiver = None;
                if self.selected_repository_path().as_deref() == Some(repository_path.as_str())
                    && self.selected_branch.as_deref() == Some(branch.as_str())
                {
                    if let RepositoryDetailsState::Loaded(details) = &mut self.repository_details {
                        details.local_commits = commits;
                        details.branch = branch;
                        self.selected_commit_id = details
                            .local_commits
                            .first()
                            .map(|commit| commit.id.clone());
                        self.selected_file_path = None;
                        self.commit_changes_state = CommitChangesState::Empty;
                        self.file_patch_state = FilePatchState::Empty;
                        if self.commit_view == CommitView::Local {
                            self.request_selected_commit_changes();
                        }
                    }
                }
            }
            ReceiverPoll::Message((repository_path, branch, Err(error))) => {
                self.branch_receiver = None;
                if self.selected_repository_path().as_deref() == Some(repository_path.as_str())
                    && self.selected_branch.as_deref() == Some(branch.as_str())
                {
                    let message = format!("Failed to load branch commits: {error:#}");
                    self.set_status(StatusTone::Error, message.clone());
                    logger::error(&message);
                }
            }
            ReceiverPoll::Empty => {}
            ReceiverPoll::Disconnected => {
                self.branch_receiver = None;
            }
        }

        match poll_receiver(self.commit_receiver.as_ref()) {
            ReceiverPoll::Message((repository_path, commit_view, commit_id, Ok(files))) => {
                self.commit_receiver = None;
                if self.selected_repository_path().as_deref() == Some(repository_path.as_str())
                    && self.commit_view == commit_view
                    && self.selected_commit_id.as_deref() == Some(commit_id.as_str())
                {
                    let selected_commit = match &self.repository_details {
                        RepositoryDetailsState::Loaded(details) => {
                            self.selected_commit(details).cloned()
                        }
                        _ => None,
                    };

                    if let Some(commit) = selected_commit {
                        self.selected_file_path = files.first().map(|file| file.path.clone());
                        self.commit_changes_state = CommitChangesState::Loaded { commit, files };
                        self.request_selected_file_patch();
                    }
                }
            }
            ReceiverPoll::Message((repository_path, commit_view, commit_id, Err(error))) => {
                self.commit_receiver = None;
                if self.selected_repository_path().as_deref() == Some(repository_path.as_str())
                    && self.commit_view == commit_view
                    && self.selected_commit_id.as_deref() == Some(commit_id.as_str())
                {
                    let message = format!("Failed to load commit changes: {error:#}");
                    self.commit_changes_state = CommitChangesState::Failed {
                        commit_id,
                        message: message.clone(),
                    };
                    self.set_status(StatusTone::Error, message.clone());
                    logger::error(&message);
                }
            }
            ReceiverPoll::Empty => {}
            ReceiverPoll::Disconnected => {
                if matches!(
                    self.commit_changes_state,
                    CommitChangesState::Loading { .. }
                ) {
                    let commit_id = self.selected_commit_id.clone().unwrap_or_default();
                    self.commit_receiver = None;
                    self.commit_changes_state = CommitChangesState::Failed {
                        commit_id,
                        message: "Commit changes worker disconnected unexpectedly".to_string(),
                    };
                }
            }
        }

        match poll_receiver(self.file_patch_receiver.as_ref()) {
            ReceiverPoll::Message((
                repository_path,
                commit_view,
                commit_id,
                file_path,
                Ok(patch),
            )) => {
                self.file_patch_receiver = None;
                if self.selected_repository_path().as_deref() == Some(repository_path.as_str())
                    && self.commit_view == commit_view
                    && self.selected_commit_id.as_deref() == Some(commit_id.as_str())
                    && self.selected_file_path.as_deref() == Some(file_path.as_str())
                {
                    self.file_patch_state = FilePatchState::Loaded { file_path, patch };
                }
            }
            ReceiverPoll::Message((
                repository_path,
                commit_view,
                commit_id,
                file_path,
                Err(error),
            )) => {
                self.file_patch_receiver = None;
                if self.selected_repository_path().as_deref() == Some(repository_path.as_str())
                    && self.commit_view == commit_view
                    && self.selected_commit_id.as_deref() == Some(commit_id.as_str())
                    && self.selected_file_path.as_deref() == Some(file_path.as_str())
                {
                    let message = format!("Failed to load file patch: {error:#}");
                    self.file_patch_state = FilePatchState::Failed { file_path, message };
                }
            }
            ReceiverPoll::Empty => {}
            ReceiverPoll::Disconnected => {
                self.file_patch_receiver = None;
            }
        }
    }
}
