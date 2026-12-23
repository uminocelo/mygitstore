pub mod actions;
pub mod bulk;
pub mod daemon;
pub mod git;
pub mod github;
pub mod open;
pub mod prefs;
pub mod repo_detail;
pub mod scanner;
pub mod status;

use actions::{ActionKind, ActionTracker, RunActionResponse};
use bulk::{BulkTracker, RunBulkResponse, DEFAULT_BULK_CONCURRENCY};
use daemon::SyncSummary;
use github::{CloneRepoResponse, ListRemoteReposResponse, RepoGithubActivity};
use open::OpenFolderResponse;
use prefs::{load_prefs_from_path, CommandError, Prefs, SetRootPathResponse};
use repo_detail::{CommitNode, RepoDetail};
use scanner::ScanLibraryResponse;
use status::GetStatusResponse;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_dialog::DialogExt;

fn prefs_file_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, CommandError> {
    let app_dir = app.path().app_data_dir().map_err(|err| {
        CommandError::new(
            "prefs_read_failed",
            format!("Failed to resolve app data directory: {err}"),
        )
    })?;
    Ok(app_dir.join("prefs.json"))
}

/// Returns the persisted app preferences, or defaults with `root_path: null` if unset.
#[tauri::command]
fn get_prefs(app: tauri::AppHandle) -> Result<Prefs, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    let (prefs, _warning) = prefs::load_prefs_from_path(&prefs_path);
    Ok(prefs)
}

async fn pick_folder_from_dialog(
    app: &tauri::AppHandle,
    title: &str,
) -> Result<String, CommandError> {
    let app_handle = app.clone();
    let title = title.to_string();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app_handle
            .dialog()
            .file()
            .set_title(&title)
            .blocking_pick_folder()
    })
    .await
    .map_err(|err| CommandError::new("dialog_failed", format!("Folder picker failed: {err}")))?;

    match picked {
        Some(file_path) => Ok(file_path
            .into_path()
            .map_err(|err| {
                CommandError::validation_failed(
                    format!("Invalid folder path selected: {err}"),
                    "path",
                    "Selected path is not a valid filesystem path.",
                )
            })?
            .to_string_lossy()
            .into_owned()),
        None => Err(CommandError::cancelled("Folder selection was cancelled.")),
    }
}

/// Sets the active library root via an explicit absolute path or the OS folder picker (`pick: true`).
#[tauri::command]
async fn set_root_path(
    app: tauri::AppHandle,
    path: Option<String>,
    pick: Option<bool>,
) -> Result<SetRootPathResponse, CommandError> {
    let prefs_path = prefs_file_path(&app)?;

    let chosen_path = if pick == Some(true) {
        pick_folder_from_dialog(&app, "Choose your library folder").await?
    } else if let Some(raw) = path {
        raw
    } else {
        return Err(CommandError::validation_failed(
            "Provide either a folder path or pick: true.",
            "path",
            "Missing folder path.",
        ));
    };

    prefs::save_root_path_to_file(&prefs_path, &chosen_path)
}

/// Adds a new workspace profile (via picker or explicit path) and switches to it.
#[tauri::command]
async fn add_workspace(
    app: tauri::AppHandle,
    path: Option<String>,
    pick: Option<bool>,
    name: Option<String>,
) -> Result<Prefs, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    let chosen_path = if pick == Some(true) {
        pick_folder_from_dialog(&app, "Add workspace folder").await?
    } else if let Some(raw) = path {
        raw
    } else {
        return Err(CommandError::validation_failed(
            "Provide either a folder path or pick: true.",
            "path",
            "Missing folder path.",
        ));
    };

    prefs::add_workspace_to_file(&prefs_path, &chosen_path, name.as_deref())
}

/// Imports immediate subdirectories of a parent folder (e.g. Documents/Github) as workspace profiles.
#[tauri::command]
async fn import_parent_workspaces(
    app: tauri::AppHandle,
    path: Option<String>,
    pick: Option<bool>,
) -> Result<Prefs, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    let chosen_path = if pick == Some(true) {
        pick_folder_from_dialog(&app, "Choose parent folder containing workspaces").await?
    } else if let Some(raw) = path {
        raw
    } else {
        return Err(CommandError::validation_failed(
            "Provide either a parent folder path or pick: true.",
            "path",
            "Missing parent folder path.",
        ));
    };

    prefs::import_parent_workspaces_to_file(&prefs_path, &chosen_path)
}

/// Switches the active workspace profile.
#[tauri::command]
fn switch_workspace(app: tauri::AppHandle, id: String) -> Result<Prefs, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    prefs::switch_workspace_in_file(&prefs_path, &id)
}

/// Removes a workspace profile by id.
#[tauri::command]
fn remove_workspace(app: tauri::AppHandle, id: String) -> Result<Prefs, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    prefs::remove_workspace_from_file(&prefs_path, &id)
}

/// Updates preferred editor and terminal in persisted preferences.
#[tauri::command(rename_all = "snake_case")]
fn update_tool_prefs(
    app: tauri::AppHandle,
    preferred_editor: Option<String>,
    preferred_terminal: Option<String>,
) -> Result<Prefs, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    prefs::update_tool_prefs_in_file(&prefs_path, preferred_editor, preferred_terminal)
}

/// Updates background daemon & auto-sync preferences and configures the macOS LaunchAgent.
#[tauri::command(rename_all = "snake_case")]
fn update_daemon_prefs(
    app: tauri::AppHandle,
    auto_sync_enabled: bool,
    auto_sync_interval_mins: u64,
    keep_in_tray: bool,
    launch_agent_enabled: bool,
) -> Result<Prefs, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    daemon::configure_launch_agent(launch_agent_enabled, auto_sync_interval_mins)?;
    prefs::update_daemon_prefs_in_file(
        &prefs_path,
        auto_sync_enabled,
        auto_sync_interval_mins,
        keep_in_tray,
        launch_agent_enabled,
    )
}

/// Updates the configured GitHub accounts/orgs in persisted preferences.
#[tauri::command]
fn update_github_accounts(
    app: tauri::AppHandle,
    accounts: Vec<String>,
) -> Result<Prefs, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    prefs::update_github_accounts_in_file(&prefs_path, accounts)
}

/// Triggers an immediate background fetch across all configured workspaces.
#[tauri::command]
async fn sync_now(
    app: tauri::AppHandle,
    action_tracker: tauri::State<'_, Arc<ActionTracker>>,
    bulk_tracker: tauri::State<'_, Arc<BulkTracker>>,
) -> Result<SyncSummary, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    let action_tracker = Arc::clone(action_tracker.inner());
    let bulk_tracker = Arc::clone(bulk_tracker.inner());
    let app_handle = app.clone();

    let summary = tauri::async_runtime::spawn_blocking(move || {
        daemon::sync_all_workspaces(&prefs_path, &action_tracker, &bulk_tracker)
    })
    .await
    .map_err(|err| CommandError::new("sync_failed", format!("Sync task failed: {err}")))??;

    let _ = app_handle.emit("daemon://synced", summary.clone());
    Ok(summary)
}

/// Lists ephemeral GitHub repositories for the active workspace owner via `gh`.
#[tauri::command]
async fn list_remote_repos(
    app: tauri::AppHandle,
    owner: Option<String>,
) -> Result<ListRemoteReposResponse, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        github::list_remote_repos_from_prefs(&prefs_path, owner.as_deref())
    })
    .await
    .map_err(|err| CommandError::new("gh_failed", format!("GitHub list task failed: {err}")))?
}

/// Clones a GitHub repository into the active workspace root.
#[tauri::command(rename_all = "snake_case")]
async fn clone_remote_repo(
    app: tauri::AppHandle,
    clone_url: String,
    name: String,
) -> Result<CloneRepoResponse, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        github::clone_remote_repo_from_prefs(&prefs_path, &clone_url, &name)
    })
    .await
    .map_err(|err| CommandError::new("git_failed", format!("Clone task failed: {err}")))?
}

/// Scans immediate child directories of the configured (or provided) root for git repositories.
#[tauri::command(rename_all = "snake_case")]
fn scan_library(
    app: tauri::AppHandle,
    root_path: Option<String>,
) -> Result<ScanLibraryResponse, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    scanner::scan_from_prefs(&prefs_path, root_path.as_deref())
}

/// Reads git branch, dirty, ahead/behind, and upstream status for the requested repo paths.
#[tauri::command]
async fn get_status(
    app: tauri::AppHandle,
    paths: Vec<String>,
) -> Result<GetStatusResponse, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        status::get_statuses_from_prefs(&prefs_path, &paths)
    })
    .await
    .map_err(|err| CommandError::new("status_failed", format!("Status task failed: {err}")))?
}

/// Loads detailed repository info (remotes, branches, commit graph, worktrees, changed files).
#[tauri::command]
async fn get_repo_detail(app: tauri::AppHandle, path: String) -> Result<RepoDetail, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        repo_detail::get_repo_detail_from_prefs(&prefs_path, &path)
    })
    .await
    .map_err(|err| CommandError::new("detail_failed", format!("Repo detail task failed: {err}")))?
}

/// Loads extended commit history for the full-history modal.
#[tauri::command]
async fn get_repo_commit_history(
    app: tauri::AppHandle,
    path: String,
    limit: Option<usize>,
) -> Result<Vec<CommitNode>, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        repo_detail::get_repo_commit_history_from_prefs(&prefs_path, &path, limit)
    })
    .await
    .map_err(|err| {
        CommandError::new(
            "history_failed",
            format!("Commit history task failed: {err}"),
        )
    })?
}

/// Fetches GitHub Pull Requests and Actions workflow runs for a repository via `gh`.
#[tauri::command]
async fn get_repo_github_activity(
    app: tauri::AppHandle,
    path: String,
) -> Result<RepoGithubActivity, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        github::get_repo_github_activity_from_prefs(&prefs_path, &path)
    })
    .await
    .map_err(|err| {
        CommandError::new(
            "gh_task_failed",
            format!("GitHub activity task failed: {err}"),
        )
    })?
}

/// Reveals a repository folder in the OS file manager.
#[tauri::command]
async fn open_in_file_manager(
    app: tauri::AppHandle,
    path: String,
) -> Result<OpenFolderResponse, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || open::open_from_prefs(&prefs_path, &path))
        .await
        .map_err(|err| CommandError::new("os_open_failed", format!("Open task failed: {err}")))?
}

/// Opens a repository folder in the configured or detected code editor.
#[tauri::command]
async fn open_in_editor(
    app: tauri::AppHandle,
    path: String,
) -> Result<OpenFolderResponse, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || open::open_editor_from_prefs(&prefs_path, &path))
        .await
        .map_err(|err| CommandError::new("os_open_failed", format!("Editor task failed: {err}")))?
}

/// Opens a terminal window in the repository directory.
#[tauri::command]
async fn open_in_terminal(
    app: tauri::AppHandle,
    path: String,
) -> Result<OpenFolderResponse, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || open::open_terminal_from_prefs(&prefs_path, &path))
        .await
        .map_err(|err| {
            CommandError::new("os_open_failed", format!("Terminal task failed: {err}"))
        })?
}

/// Runs a git action (`fetch`, `pull`, `push`) for a single repository.
#[tauri::command]
async fn run_action(
    app: tauri::AppHandle,
    tracker: tauri::State<'_, Arc<ActionTracker>>,
    path: String,
    kind: ActionKind,
) -> Result<RunActionResponse, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    let tracker = Arc::clone(tracker.inner());
    tauri::async_runtime::spawn_blocking(move || {
        actions::run_action_from_prefs(&tracker, &prefs_path, &path, kind)
    })
    .await
    .map_err(|err| CommandError::new("git_failed", format!("Action task failed: {err}")))?
}

/// Starts a bulk fetch, pull, or confirmed push across all or selected repositories.
#[tauri::command]
async fn run_bulk(
    app: tauri::AppHandle,
    action_tracker: tauri::State<'_, Arc<ActionTracker>>,
    bulk_tracker: tauri::State<'_, Arc<BulkTracker>>,
    kind: ActionKind,
    paths: Option<Vec<String>>,
    confirmed: Option<bool>,
) -> Result<RunBulkResponse, CommandError> {
    let prefs_path = prefs_file_path(&app)?;
    let (root, initial, guard) = bulk::prepare_bulk_from_prefs(
        bulk_tracker.inner(),
        &prefs_path,
        kind,
        paths,
        confirmed.unwrap_or(false),
    )?;

    let snapshot = initial.clone();
    let action_tracker = Arc::clone(action_tracker.inner());
    let app_handle = app.clone();

    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        bulk::execute_bulk_run(
            &action_tracker,
            &root,
            initial,
            DEFAULT_BULK_CONCURRENCY,
            bulk::run_git_command,
            |payload| {
                let _ = app_handle.emit("action://progress", payload);
            },
        );
    });

    Ok(RunBulkResponse { bulk: snapshot })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let action_tracker = Arc::new(ActionTracker::default());
    let bulk_tracker = Arc::new(BulkTracker::default());

    tauri::Builder::default()
        .manage(Arc::clone(&action_tracker))
        .manage(Arc::clone(&bulk_tracker))
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let show_item =
                MenuItem::with_id(app, "tray_open", "Open MyGitStore", true, None::<&str>)?;
            let sync_item = MenuItem::with_id(
                app,
                "tray_sync",
                "Sync All Workspaces Now",
                true,
                None::<&str>,
            )?;
            let quit_item = MenuItem::with_id(app, "tray_quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &sync_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("MyGitStore — Local Git Store");
            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            let tray_action_tracker = Arc::clone(&action_tracker);
            let tray_bulk_tracker = Arc::clone(&bulk_tracker);
            tray_builder
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "tray_open" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "tray_sync" => {
                        let app_handle = app.clone();
                        let act = Arc::clone(&tray_action_tracker);
                        let bulk = Arc::clone(&tray_bulk_tracker);
                        tauri::async_runtime::spawn_blocking(move || {
                            if let Ok(prefs_path) = prefs_file_path(&app_handle) {
                                if let Ok(summary) =
                                    daemon::sync_all_workspaces(&prefs_path, &act, &bulk)
                                {
                                    let _ = app_handle.emit("daemon://synced", summary);
                                }
                            }
                        });
                    }
                    "tray_quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            let loop_app = app.handle().clone();
            let loop_action = Arc::clone(&action_tracker);
            let loop_bulk = Arc::clone(&bulk_tracker);
            std::thread::spawn(move || {
                let mut last_run = Instant::now();
                loop {
                    std::thread::sleep(Duration::from_secs(60));
                    let Ok(prefs_path) = prefs_file_path(&loop_app) else {
                        continue;
                    };
                    let (prefs, _) = load_prefs_from_path(&prefs_path);
                    if !prefs.auto_sync_enabled {
                        continue;
                    }
                    let interval = Duration::from_secs(prefs.auto_sync_interval_mins.max(1) * 60);
                    if last_run.elapsed() < interval {
                        continue;
                    }
                    last_run = Instant::now();
                    if let Ok(summary) =
                        daemon::sync_all_workspaces(&prefs_path, &loop_action, &loop_bulk)
                    {
                        let _ = loop_app.emit("daemon://synced", summary);
                    }
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if let Ok(prefs_path) = prefs_file_path(window.app_handle()) {
                    let (prefs, _) = load_prefs_from_path(&prefs_path);
                    if prefs.keep_in_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_prefs,
            set_root_path,
            add_workspace,
            import_parent_workspaces,
            switch_workspace,
            remove_workspace,
            update_tool_prefs,
            update_daemon_prefs,
            update_github_accounts,
            sync_now,
            list_remote_repos,
            clone_remote_repo,
            scan_library,
            get_status,
            get_repo_detail,
            get_repo_commit_history,
            get_repo_github_activity,
            open_in_file_manager,
            open_in_editor,
            open_in_terminal,
            run_action,
            run_bulk
        ])
        .run(tauri::generate_context!())
        .expect("error while running MyPlaystore");
}

#[cfg(test)]
mod tests {
    use super::prefs::{Prefs, PREFS_VERSION};

    #[test]
    fn smoke_default_prefs_has_v1_schema() {
        let prefs = Prefs::default();
        assert_eq!(prefs.version, PREFS_VERSION);
        assert!(prefs.root_path.is_none());
    }
}
