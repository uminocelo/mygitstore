use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const PREFS_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prefs {
    pub version: u32,
    pub root_path: Option<String>,
    pub updated_at: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            version: PREFS_VERSION,
            root_path: None,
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

/// Loads prefs from disk. Missing or corrupt files fall back to default empty prefs.
pub fn load_prefs_from_path(path: &Path) -> (Prefs, Option<String>) {
    match fs::read_to_string(path) {
        Ok(contents) => match serde_json::from_str::<Prefs>(&contents) {
            Ok(prefs) => (prefs, None),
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

/// Validates and persists `root_path` to `prefs_path`, returning the updated `SetRootPathResponse`.
pub fn save_root_path_to_file(
    prefs_path: &Path,
    raw_path: &str,
) -> Result<SetRootPathResponse, CommandError> {
    let canonical = validate_root_dir(raw_path)?;
    let root_str = canonical.to_string_lossy().into_owned();

    if let Some(parent) = prefs_path.parent() {
        fs::create_dir_all(parent).map_err(|err| {
            CommandError::new(
                "prefs_write_failed",
                format!("Failed to create preferences directory: {err}"),
            )
        })?;
    }

    let (mut prefs, _) = load_prefs_from_path(prefs_path);
    prefs.version = PREFS_VERSION;
    prefs.root_path = Some(root_str.clone());
    prefs.updated_at = now_iso8601();

    let json = serde_json::to_string_pretty(&prefs).map_err(|err| {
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
    })?;

    Ok(SetRootPathResponse {
        root_path: root_str,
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
    fn valid_prefs_deserializes_root_path() {
        let path = temp_path("valid.json");
        fs::write(
            &path,
            r#"{"version":1,"root_path":"/Users/dev/Github","updated_at":"2026-01-01T00:00:00Z"}"#,
        )
        .unwrap();
        let (prefs, warning) = load_prefs_from_path(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(prefs.root_path.as_deref(), Some("/Users/dev/Github"));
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

        let _ = fs::remove_file(&prefs_file);
        let _ = fs::remove_dir_all(&root_dir);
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
}
