use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(name: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("myplaystore_{name}_{nanos}.json"))
    }

    #[test]
    fn missing_prefs_returns_default_without_warning() {
        let path = temp_file("missing");
        let (prefs, warning) = load_prefs_from_path(&path);
        assert_eq!(prefs.version, PREFS_VERSION);
        assert_eq!(prefs.root_path, None);
        assert!(warning.is_none());
        assert!(prefs.updated_at.ends_with('Z'));
    }

    #[test]
    fn corrupt_prefs_falls_back_to_default_with_warning() {
        let path = temp_file("corrupt");
        fs::write(&path, "{not valid json").unwrap();
        let (prefs, warning) = load_prefs_from_path(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(prefs.version, PREFS_VERSION);
        assert_eq!(prefs.root_path, None);
        assert!(warning.is_some());
    }

    #[test]
    fn valid_prefs_deserializes_root_path() {
        let path = temp_file("valid");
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
}
