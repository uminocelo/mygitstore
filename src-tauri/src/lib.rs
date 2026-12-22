pub mod actions;
pub mod bulk;
pub mod git;
pub mod open;
pub mod prefs;
pub mod scanner;
pub mod status;

use actions::{ActionKind, ActionTracker, RunActionResponse};
use bulk::{BulkTracker, RunBulkResponse, DEFAULT_BULK_CONCURRENCY};
use open::OpenFolderResponse;
use prefs::{CommandError, Prefs, SetRootPathResponse};
use scanner::ScanLibraryResponse;
use status::GetStatusResponse;
use std::sync::Arc;
use tauri::{Emitter, Manager};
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

/// Sets the active library root via an explicit absolute path or the OS folder picker (`pick: true`).
#[tauri::command]
async fn set_root_path(
    app: tauri::AppHandle,
    path: Option<String>,
    pick: Option<bool>,
) -> Result<SetRootPathResponse, CommandError> {
    let prefs_path = prefs_file_path(&app)?;

    let chosen_path = if pick == Some(true) {
        let picked = tauri::async_runtime::spawn_blocking(move || {
            app.dialog()
                .file()
                .set_title("Choose your library folder")
                .blocking_pick_folder()
        })
        .await
        .map_err(|err| {
            CommandError::new("dialog_failed", format!("Folder picker failed: {err}"))
        })?;

        match picked {
            Some(file_path) => file_path
                .into_path()
                .map_err(|err| {
                    CommandError::validation_failed(
                        format!("Invalid folder path selected: {err}"),
                        "path",
                        "Selected path is not a valid filesystem path.",
                    )
                })?
                .to_string_lossy()
                .into_owned(),
            None => return Err(CommandError::cancelled("Folder selection was cancelled.")),
        }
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

/// Scans immediate child directories of the configured (or provided) root for git repositories.
#[tauri::command]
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
    tauri::Builder::default()
        .manage(Arc::new(ActionTracker::default()))
        .manage(Arc::new(BulkTracker::default()))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_prefs,
            set_root_path,
            scan_library,
            get_status,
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
