use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PREFS_VERSION: u32 = 1;
pub const DEFAULT_AUTO_SYNC_INTERVAL_MINS: u64 = 15;

fn default_true() -> bool {
    true
}

fn default_sync_interval() -> u64 {
    DEFAULT_AUTO_SYNC_INTERVAL_MINS
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceProfile {
    pub id: String,
    pub name: String,
    pub root_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prefs {
    pub version: u32,
    pub root_path: Option<String>,
    #[serde(default)]
    pub active_workspace_id: Option<String>,
    #[serde(default)]
    pub workspaces: Vec<WorkspaceProfile>,
    #[serde(default)]
    pub preferred_editor: Option<String>,
    #[serde(default)]
    pub preferred_terminal: Option<String>,
    #[serde(default = "default_true")]
    pub auto_sync_enabled: bool,
    #[serde(default = "default_sync_interval")]
    pub auto_sync_interval_mins: u64,
    #[serde(default = "default_true")]
    pub keep_in_tray: bool,
    #[serde(default)]
    pub launch_agent_enabled: bool,
    #[serde(default)]
    pub last_sync_at: Option<String>,
    #[serde(default)]
    pub github_accounts: Vec<String>,
    pub updated_at: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            version: PREFS_VERSION,
            root_path: None,
            active_workspace_id: None,
            workspaces: Vec::new(),
            preferred_editor: None,
            preferred_terminal: None,
            auto_sync_enabled: true,
            auto_sync_interval_mins: DEFAULT_AUTO_SYNC_INTERVAL_MINS,
            keep_in_tray: true,
            launch_agent_enabled: false,
            last_sync_at: None,
            github_accounts: Vec::new(),
            updated_at: now_iso8601(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SetRootPathResponse {
    pub root_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorDetail {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, Vec<String>>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandError {
    pub error: ErrorDetail,
}

impl CommandError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            error: ErrorDetail {
                code: code.into(),
                message: message.into(),
                fields: None,
            },
        }
    }

    pub fn cancelled(message: impl Into<String>) -> Self {
        Self::new("cancelled", message)
    }

    pub fn validation_failed(
        message: impl Into<String>,
        field: impl Into<String>,
        field_message: impl Into<String>,
    ) -> Self {
        let mut fields = BTreeMap::new();
        fields.insert(field.into(), vec![field_message.into()]);
        Self {
            error: ErrorDetail {
                code: "validation_failed".to_string(),
                message: message.into(),
                fields: Some(fields),
            },
        }
    }
}

/// Returns a basic UTC ISO-8601 timestamp without requiring an external time crate.
pub fn now_iso8601() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let days = secs / 86_400;
    let time_of_day = secs % 86_400;
    let hours = time_of_day / 3_600;
    let minutes = (time_of_day % 3_600) / 60;
    let seconds = time_of_day % 60;

    let (year, month, day) = civil_from_days(days as i64);
    format!("{year:04}-{month:02}-{day:02}T{hours:02}:{minutes:02}:{seconds:02}Z")
}

/// Howard Hinnant's civil-from-days algorithm (days since 1970-01-01).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn default_workspace_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// Ensures v1 prefs with `root_path` but empty `workspaces` get migrated in-memory.
fn normalize_prefs(mut prefs: Prefs) -> Prefs {
    if prefs.workspaces.is_empty() {
        if let Some(ref root) = prefs.root_path {
            let name = default_workspace_name(Path::new(root));
            let id = root.clone();
            prefs.workspaces.push(WorkspaceProfile {
                id: id.clone(),
                name,
                root_path: root.clone(),
            });
            prefs.active_workspace_id = Some(id);
        }
    } else if let Some(ref active_id) = prefs.active_workspace_id {
        if let Some(ws) = prefs.workspaces.iter().find(|w| &w.id == active_id) {
            prefs.root_path = Some(ws.root_path.clone());
        }
    }
    prefs
}

/// Loads prefs from disk. Missing or corrupt files fall back to default empty prefs.
pub fn load_prefs_from_path(path: &Path) -> (Prefs, Option<String>) {
    match fs::read_to_string(path) {
        Ok(contents) => match serde_json::from_str::<Prefs>(&contents) {
            Ok(prefs) => (normalize_prefs(prefs), None),
            Err(err) => {
                eprintln!("Corrupt prefs JSON at {}: {err}", path.display());
                (
                    Prefs::default(),
                    Some("Preferences file was unreadable and has been reset.".to_string()),
                )
            }
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => (Prefs::default(), None),
        Err(err) => {
            eprintln!("Failed to read prefs at {}: {err}", path.display());
            (
                Prefs::default(),
                Some(format!("Could not read preferences: {err}")),
            )
        }
    }
}

fn write_prefs_to_file(prefs_path: &Path, prefs: &Prefs) -> Result<(), CommandError> {
    if let Some(parent) = prefs_path.parent() {
        fs::create_dir_all(parent).map_err(|err| {
            CommandError::new(
                "prefs_write_failed",
                format!("Failed to create preferences directory: {err}"),
            )
        })?;
    }

    let json = serde_json::to_string_pretty(prefs).map_err(|err| {
        CommandError::new(
            "prefs_write_failed",
            format!("Failed to serialize preferences: {err}"),
        )
    })?;

    fs::write(prefs_path, json).map_err(|err| {
        CommandError::new(
            "prefs_write_failed",
            format!("Failed to write preferences file: {err}"),
        )
    })
}

/// Validates that `raw_path` is an existing absolute directory and returns its canonical path.
pub fn validate_root_dir(raw_path: &str) -> Result<PathBuf, CommandError> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(CommandError::validation_failed(
            "Library root path cannot be empty.",
            "path",
            "Path cannot be empty.",
        ));
    }

    let candidate = Path::new(trimmed);
    if !candidate.is_absolute() {
        return Err(CommandError::validation_failed(
            "Library root path must be absolute.",
            "path",
            "Path must be an absolute directory path.",
        ));
    }

    let meta = fs::metadata(candidate).map_err(|_| {
        CommandError::validation_failed(
            "Selected folder does not exist.",
            "path",
            "Folder does not exist or is not accessible.",
        )
    })?;

    if !meta.is_dir() {
        return Err(CommandError::validation_failed(
            "Selected path must be a folder.",
            "path",
            "Path must point to a directory, not a file.",
        ));
    }

    fs::canonicalize(candidate).map_err(|err| {
        CommandError::validation_failed(
            format!("Could not resolve folder path: {err}"),
            "path",
            "Could not resolve canonical directory path.",
        )
    })
}

/// Adds or updates a workspace profile and makes it active.
pub fn add_workspace_to_file(
    prefs_path: &Path,
    raw_path: &str,
    custom_name: Option<&str>,
) -> Result<Prefs, CommandError> {
    let canonical = validate_root_dir(raw_path)?;
    let root_str = canonical.to_string_lossy().into_owned();
    let name = custom_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| default_workspace_name(&canonical));

    let (mut prefs, _) = load_prefs_from_path(prefs_path);
    prefs.version = PREFS_VERSION;

    if let Some(existing) = prefs
        .workspaces
        .iter_mut()
        .find(|w| w.root_path == root_str)
    {
        if custom_name.is_some() {
            existing.name = name;
        }
        prefs.active_workspace_id = Some(existing.id.clone());
    } else {
        let id = root_str.clone();
        prefs.workspaces.push(WorkspaceProfile {
            id: id.clone(),
            name,
            root_path: root_str.clone(),
        });
        prefs.active_workspace_id = Some(id);
    }

    prefs.root_path = Some(root_str);
    prefs.updated_at = now_iso8601();
    write_prefs_to_file(prefs_path, &prefs)?;
    Ok(prefs)
}

/// Imports immediate non-hidden subdirectories of `parent_raw_path` as workspace profiles.
pub fn import_parent_workspaces_to_file(
    prefs_path: &Path,
    parent_raw_path: &str,
) -> Result<Prefs, CommandError> {
    let canonical_parent = validate_root_dir(parent_raw_path)?;
    let entries = fs::read_dir(&canonical_parent).map_err(|err| {
        CommandError::validation_failed(
            format!("Could not read parent folder: {err}"),
            "path",
            "Parent folder is not readable.",
        )
    })?;

    let mut subdirs: Vec<PathBuf> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                return None;
            }
            let p = entry.path();
            let meta = fs::metadata(&p).ok()?;
            if !meta.is_dir() {
                return None;
            }
            fs::canonicalize(&p).ok()
        })
        .collect();

    subdirs.sort();

    if subdirs.is_empty() {
        return Err(CommandError::validation_failed(
            "No workspace subfolders found inside the selected directory.",
            "path",
            "Directory has no subfolders to import.",
        ));
    }

    let (mut prefs, _) = load_prefs_from_path(prefs_path);
    prefs.version = PREFS_VERSION;

    for dir in subdirs {
        let root_str = dir.to_string_lossy().into_owned();
        if !prefs.workspaces.iter().any(|w| w.root_path == root_str) {
            prefs.workspaces.push(WorkspaceProfile {
                id: root_str.clone(),
                name: default_workspace_name(&dir),
                root_path: root_str,
            });
        }
    }

    if prefs.active_workspace_id.is_none() {
        if let Some(first) = prefs.workspaces.first() {
            prefs.active_workspace_id = Some(first.id.clone());
            prefs.root_path = Some(first.root_path.clone());
        }
    }

    prefs.updated_at = now_iso8601();
    write_prefs_to_file(prefs_path, &prefs)?;
    Ok(prefs)
}

/// Switches the active workspace profile by `workspace_id`.
pub fn switch_workspace_in_file(
    prefs_path: &Path,
    workspace_id: &str,
) -> Result<Prefs, CommandError> {
    let (mut prefs, _) = load_prefs_from_path(prefs_path);
    let target = prefs
        .workspaces
        .iter()
        .find(|w| w.id == workspace_id)
        .cloned()
        .ok_or_else(|| {
            CommandError::validation_failed(
                "Workspace profile not found.",
                "id",
                "Unknown workspace profile.",
            )
        })?;

    prefs.active_workspace_id = Some(target.id);
    prefs.root_path = Some(target.root_path);
    prefs.updated_at = now_iso8601();
    write_prefs_to_file(prefs_path, &prefs)?;
    Ok(prefs)
}

/// Removes a workspace profile and updates the active workspace if needed.
pub fn remove_workspace_from_file(
    prefs_path: &Path,
    workspace_id: &str,
) -> Result<Prefs, CommandError> {
    let (mut prefs, _) = load_prefs_from_path(prefs_path);
    let prev_len = prefs.workspaces.len();
    prefs.workspaces.retain(|w| w.id != workspace_id);

    if prefs.workspaces.len() == prev_len {
        return Err(CommandError::validation_failed(
            "Workspace profile not found.",
            "id",
            "Unknown workspace profile.",
        ));
    }

    if prefs.active_workspace_id.as_deref() == Some(workspace_id) {
        if let Some(next) = prefs.workspaces.first() {
            prefs.active_workspace_id = Some(next.id.clone());
            prefs.root_path = Some(next.root_path.clone());
        } else {
            prefs.active_workspace_id = None;
            prefs.root_path = None;
        }
    }

    prefs.updated_at = now_iso8601();
    write_prefs_to_file(prefs_path, &prefs)?;
    Ok(prefs)
}

/// Updates the preferred editor and terminal in `prefs.json`.
pub fn update_tool_prefs_in_file(
    prefs_path: &Path,
    preferred_editor: Option<String>,
    preferred_terminal: Option<String>,
) -> Result<Prefs, CommandError> {
    let (mut prefs, _) = load_prefs_from_path(prefs_path);
    prefs.version = PREFS_VERSION;
    prefs.preferred_editor = preferred_editor
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != "auto");
    prefs.preferred_terminal = preferred_terminal
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != "auto");
    prefs.updated_at = now_iso8601();
    write_prefs_to_file(prefs_path, &prefs)?;
    Ok(prefs)
}

/// Updates background daemon & auto-sync settings in `prefs.json`.
pub fn update_daemon_prefs_in_file(
    prefs_path: &Path,
    auto_sync_enabled: bool,
    auto_sync_interval_mins: u64,
    keep_in_tray: bool,
    launch_agent_enabled: bool,
) -> Result<Prefs, CommandError> {
    let (mut prefs, _) = load_prefs_from_path(prefs_path);
    prefs.version = PREFS_VERSION;
    prefs.auto_sync_enabled = auto_sync_enabled;
    prefs.auto_sync_interval_mins = auto_sync_interval_mins.max(1);
    prefs.keep_in_tray = keep_in_tray;
    prefs.launch_agent_enabled = launch_agent_enabled;
    prefs.updated_at = now_iso8601();
    write_prefs_to_file(prefs_path, &prefs)?;
    Ok(prefs)
}

/// Records `last_sync_at` in `prefs.json` after a background or manual sync.
pub fn record_last_sync_in_file(prefs_path: &Path, timestamp: &str) -> Result<Prefs, CommandError> {
    let (mut prefs, _) = load_prefs_from_path(prefs_path);
    prefs.version = PREFS_VERSION;
    prefs.last_sync_at = Some(timestamp.to_string());
    prefs.updated_at = now_iso8601();
    write_prefs_to_file(prefs_path, &prefs)?;
    Ok(prefs)
}

/// Updates the configured GitHub usernames/organizations in `prefs.json`.
pub fn update_github_accounts_in_file(
    prefs_path: &Path,
    accounts: Vec<String>,
) -> Result<Prefs, CommandError> {
    let mut deduped = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for raw in accounts {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_lowercase()) {
            deduped.push(trimmed.to_string());
        }
    }

    let (mut prefs, _) = load_prefs_from_path(prefs_path);
    prefs.version = PREFS_VERSION;
    prefs.github_accounts = deduped;
    prefs.updated_at = now_iso8601();
    write_prefs_to_file(prefs_path, &prefs)?;
    Ok(prefs)
}

/// Validates and persists `root_path` to `prefs_path`, returning the updated `SetRootPathResponse`.
pub fn save_root_path_to_file(
    prefs_path: &Path,
    raw_path: &str,
) -> Result<SetRootPathResponse, CommandError> {
    let prefs = add_workspace_to_file(prefs_path, raw_path, None)?;
    Ok(SetRootPathResponse {
        root_path: prefs.root_path.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("myplaystore_{name}_{nanos}"))
    }

    #[test]
    fn missing_prefs_returns_default_without_warning() {
        let path = temp_path("missing.json");
        let (prefs, warning) = load_prefs_from_path(&path);
        assert_eq!(prefs.version, PREFS_VERSION);
        assert_eq!(prefs.root_path, None);
        assert!(prefs.workspaces.is_empty());
        assert!(warning.is_none());
        assert!(prefs.updated_at.ends_with('Z'));
    }

    #[test]
    fn corrupt_prefs_falls_back_to_default_with_warning() {
        let path = temp_path("corrupt.json");
        fs::write(&path, "{not valid json").unwrap();
        let (prefs, warning) = load_prefs_from_path(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(prefs.version, PREFS_VERSION);
        assert_eq!(prefs.root_path, None);
        assert!(warning.is_some());
    }

    #[test]
    fn valid_prefs_deserializes_root_path_and_migrates_to_workspace() {
        let path = temp_path("valid.json");
        fs::write(
            &path,
            r#"{"version":1,"root_path":"/Users/dev/Github","updated_at":"2026-01-01T00:00:00Z"}"#,
        )
        .unwrap();
        let (prefs, warning) = load_prefs_from_path(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(prefs.root_path.as_deref(), Some("/Users/dev/Github"));
        assert_eq!(prefs.workspaces.len(), 1);
        assert_eq!(prefs.workspaces[0].name, "Github");
        assert!(warning.is_none());
    }

    #[test]
    fn save_root_path_persists_absolute_directory() {
        let root_dir = temp_path("root_dir");
        fs::create_dir_all(&root_dir).unwrap();
        let prefs_file = temp_path("prefs_save.json");

        let res = save_root_path_to_file(&prefs_file, &root_dir.to_string_lossy()).unwrap();
        let expected = fs::canonicalize(&root_dir).unwrap();
        assert_eq!(res.root_path, expected.to_string_lossy());

        let (loaded, warning) = load_prefs_from_path(&prefs_file);
        assert!(warning.is_none());
        assert_eq!(
            loaded.root_path.as_deref(),
            Some(expected.to_string_lossy().as_ref())
        );
        assert_eq!(loaded.workspaces.len(), 1);

        let _ = fs::remove_file(&prefs_file);
        let _ = fs::remove_dir_all(&root_dir);
    }

    #[test]
    fn add_switch_and_remove_workspaces_updates_active_root() {
        let ws_a = temp_path("ws_a");
        let ws_b = temp_path("ws_b");
        fs::create_dir_all(&ws_a).unwrap();
        fs::create_dir_all(&ws_b).unwrap();
        let prefs_file = temp_path("prefs_ws.json");

        let p1 =
            add_workspace_to_file(&prefs_file, &ws_a.to_string_lossy(), Some("uminocelo")).unwrap();
        assert_eq!(p1.workspaces.len(), 1);
        assert_eq!(p1.workspaces[0].name, "uminocelo");

        let p2 =
            add_workspace_to_file(&prefs_file, &ws_b.to_string_lossy(), Some("Org B")).unwrap();
        assert_eq!(p2.workspaces.len(), 2);
        let id_a = p2.workspaces[0].id.clone();
        let id_b = p2.workspaces[1].id.clone();
        assert_eq!(p2.active_workspace_id.as_deref(), Some(id_b.as_str()));

        let p3 = switch_workspace_in_file(&prefs_file, &id_a).unwrap();
        assert_eq!(p3.active_workspace_id.as_deref(), Some(id_a.as_str()));
        assert_eq!(p3.root_path.as_deref(), Some(id_a.as_str()));

        let p4 = remove_workspace_from_file(&prefs_file, &id_a).unwrap();
        assert_eq!(p4.workspaces.len(), 1);
        assert_eq!(p4.active_workspace_id.as_deref(), Some(id_b.as_str()));

        let _ = fs::remove_file(&prefs_file);
        let _ = fs::remove_dir_all(&ws_a);
        let _ = fs::remove_dir_all(&ws_b);
    }

    #[test]
    fn import_parent_workspaces_adds_subdirectories_as_profiles() {
        let parent = temp_path("parent_github");
        fs::create_dir_all(parent.join("uminocelo")).unwrap();
        fs::create_dir_all(parent.join("org-one")).unwrap();
        fs::create_dir_all(parent.join(".hidden")).unwrap();
        let prefs_file = temp_path("prefs_import.json");

        let prefs =
            import_parent_workspaces_to_file(&prefs_file, &parent.to_string_lossy()).unwrap();
        let names: Vec<&str> = prefs.workspaces.iter().map(|w| w.name.as_str()).collect();
        assert_eq!(names, vec!["org-one", "uminocelo"]);
        assert!(prefs.active_workspace_id.is_some());
        assert!(prefs.root_path.is_some());

        let _ = fs::remove_file(&prefs_file);
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn save_root_path_rejects_relative_path_with_validation_failed() {
        let prefs_file = temp_path("prefs_rel.json");
        let err = save_root_path_to_file(&prefs_file, "relative/path").unwrap_err();
        assert_eq!(err.error.code, "validation_failed");
        assert!(err
            .error
            .fields
            .as_ref()
            .and_then(|f| f.get("path"))
            .is_some());
        assert!(!prefs_file.exists());
    }

    #[test]
    fn save_root_path_rejects_file_path_with_validation_failed() {
        let file_path = temp_path("not_a_dir.txt");
        fs::write(&file_path, "hello").unwrap();
        let prefs_file = temp_path("prefs_file.json");

        let err = save_root_path_to_file(&prefs_file, &file_path.to_string_lossy()).unwrap_err();
        assert_eq!(err.error.code, "validation_failed");
        assert!(!prefs_file.exists());

        let _ = fs::remove_file(&file_path);
    }

    #[test]
    fn cancelled_error_uses_expected_code() {
        let err = CommandError::cancelled("Folder selection was cancelled.");
        assert_eq!(err.error.code, "cancelled");
    }

    #[test]
    fn update_tool_prefs_persists_editor_and_terminal() {
        let prefs_file = temp_path("prefs_tools.json");

        let p1 = update_tool_prefs_in_file(
            &prefs_file,
            Some("zed".to_string()),
            Some("ghostty".to_string()),
        )
        .unwrap();
        assert_eq!(p1.preferred_editor.as_deref(), Some("zed"));
        assert_eq!(p1.preferred_terminal.as_deref(), Some("ghostty"));

        let (loaded, _) = load_prefs_from_path(&prefs_file);
        assert_eq!(loaded.preferred_editor.as_deref(), Some("zed"));
        assert_eq!(loaded.preferred_terminal.as_deref(), Some("ghostty"));

        let p2 = update_tool_prefs_in_file(&prefs_file, Some("auto".to_string()), None).unwrap();
        assert_eq!(p2.preferred_editor, None);
        assert_eq!(p2.preferred_terminal, None);

        let _ = fs::remove_file(&prefs_file);
    }

    #[test]
    fn update_github_accounts_deduplicates_and_persists() {
        let prefs_file = temp_path("prefs_gh.json");
        let p = update_github_accounts_in_file(
            &prefs_file,
            vec![
                " uminocelo ".to_string(),
                "UMINOCELO".to_string(),
                "work-org".to_string(),
                "".to_string(),
            ],
        )
        .unwrap();

        assert_eq!(p.github_accounts, vec!["uminocelo", "work-org"]);
        let _ = fs::remove_file(&prefs_file);
    }
}
