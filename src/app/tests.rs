//! Focused tests for app-level presentation state.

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
        settings_open: false,
        drives: Vec::new(),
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
        language: AppLanguage::English,
        theme: AppTheme::Light,
    }
}

#[test]
fn status_overlay_uses_success_palette_and_tray_badges() {
    let app = overlay_app(
        StatusTone::Success,
        "Background tray process started",
        true,
        true,
    );
    let model = app.status_overlay_model();
    let colors = app.colors();

    assert_eq!(model.title, "SUCCESS");
    assert_eq!(model.bg, colors.success_bg);
    assert_eq!(model.fg, colors.success_fg);
    assert_eq!(model.message, "Background tray process started");
    assert_eq!(model.close_chip.label, "Close -> Tray");
    assert_eq!(model.tray_chip.label, "Tray Running");
    assert!(model.details_visible);
    assert_eq!(model.toggle_label, "Click to collapse");
}

#[test]
fn status_overlay_uses_info_palette_for_exit_mode() {
    let app = overlay_app(StatusTone::Info, "Ready", false, false);
    let model = app.status_overlay_model();
    let colors = app.colors();

    assert_eq!(model.title, "STATUS");
    assert_eq!(model.bg, colors.info_bg);
    assert_eq!(model.fg, colors.info_fg);
    assert_eq!(model.close_chip.label, "Close -> Exit");
    assert_eq!(model.tray_chip.label, "GUI Only");
    assert!(model.details_visible);
}

#[test]
fn status_overlay_uses_error_palette_for_failures() {
    let app = overlay_app(
        StatusTone::Error,
        "Tray process did not become ready in time",
        true,
        false,
    );
    let model = app.status_overlay_model();
    let colors = app.colors();

    assert_eq!(model.title, "ERROR");
    assert_eq!(model.bg, colors.error_bg);
    assert_eq!(model.fg, colors.error_fg);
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
