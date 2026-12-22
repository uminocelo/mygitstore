use crate::prefs::{load_prefs_from_path, CommandError};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpenFolderResponse {
    pub ok: bool,
}

/// Validates that `target` exists on disk and resides under `root`.
pub fn validate_open_target(root: &Path, target: &Path) -> Result<PathBuf, CommandError> {
    if !target.is_absolute() {
        return Err(CommandError::validation_failed(
            "Repository path must be absolute.",
            "path",
            "Path must be absolute.",
        ));
    }

    let canonical_root = fs::canonicalize(root).map_err(|_| {
        CommandError::new(
            "root_missing",
            format!("Library root folder does not exist: {}", root.display()),
        )
    })?;

    if !target.exists() {
        return Err(CommandError::new(
            "path_missing",
            format!("Repository folder no longer exists: {}", target.display()),
        ));
    }

    let canonical_target = fs::canonicalize(target).map_err(|err| {
        CommandError::new(
            "path_missing",
            format!("Could not resolve repository folder: {err}"),
        )
    })?;

    if !canonical_target.starts_with(&canonical_root) {
        return Err(CommandError::new(
            "path_outside_root",
            format!(
                "Path {} is outside configured library root {}",
                target.display(),
                root.display()
            ),
        ));
    }

    Ok(canonical_target)
}

/// Reveals `path` in the OS file manager using the supplied runner.
pub fn open_with_runner<F>(
    root: &Path,
    target: &Path,
    runner: F,
) -> Result<OpenFolderResponse, CommandError>
where
    F: FnOnce(&Path) -> Result<(), String>,
{
    let canonical = validate_open_target(root, target)?;
    runner(&canonical).map_err(|msg| CommandError::new("os_open_failed", msg))?;
    Ok(OpenFolderResponse { ok: true })
}

/// Launches the native file manager to reveal `canonical_path`.
pub fn reveal_in_os_file_manager(canonical_path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let status = Command::new("open")
        .arg("-R")
        .arg(canonical_path)
        .status()
        .map_err(|err| format!("Failed to launch Finder: {err}"))?;

    #[cfg(target_os = "linux")]
    let status = Command::new("xdg-open")
        .arg(canonical_path)
        .status()
        .map_err(|err| format!("Failed to launch file manager: {err}"))?;

    #[cfg(target_os = "windows")]
    let status = Command::new("explorer")
        .arg(canonical_path)
        .status()
        .map_err(|err| format!("Failed to launch Explorer: {err}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "File manager exited with status {}",
            status
                .code()
                .map_or_else(|| "unknown".to_string(), |c| c.to_string())
        ))
    }
}

/// Launches the native terminal at `canonical_path`.
pub fn open_terminal_in_os(canonical_path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let status = Command::new("open")
        .args(["-a", "Terminal"])
        .arg(canonical_path)
        .status()
        .map_err(|err| format!("Failed to launch Terminal: {err}"))?;

    #[cfg(target_os = "linux")]
    let status = Command::new("x-terminal-emulator")
        .current_dir(canonical_path)
        .status()
        .map_err(|err| format!("Failed to launch terminal: {err}"))?;

    #[cfg(target_os = "windows")]
    let status = Command::new("cmd")
        .args(["/C", "start", "cmd", "/K", "cd", "/d"])
        .arg(canonical_path)
        .status()
        .map_err(|err| format!("Failed to launch Command Prompt: {err}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "Terminal exited with status {}",
            status
                .code()
                .map_or_else(|| "unknown".to_string(), |c| c.to_string())
        ))
    }
}

/// Launches the configured or detected code editor on `canonical_path`.
pub fn open_editor_in_os(canonical_path: &Path) -> Result<(), String> {
    if let Ok(editor_cmd) = std::env::var("MYPLAYSTORE_EDITOR") {
        let trimmed = editor_cmd.trim();
        if !trimmed.is_empty() {
            let status = Command::new(trimmed)
                .arg(canonical_path)
                .status()
                .map_err(|err| format!("Failed to launch editor '{trimmed}': {err}"))?;
            if status.success() {
                return Ok(());
            }
            return Err(format!("Editor '{trimmed}' exited with error"));
        }
    }

    #[cfg(target_os = "macos")]
    {
        for app_name in ["Cursor", "Visual Studio Code"] {
            if let Ok(status) = Command::new("open")
                .args(["-a", app_name])
                .arg(canonical_path)
                .status()
            {
                if status.success() {
                    return Ok(());
                }
            }
        }
    }

    for cli in ["cursor", "code"] {
        if let Ok(status) = Command::new(cli).arg(canonical_path).status() {
            if status.success() {
                return Ok(());
            }
        }
    }

    Err(
        "No supported editor found (tried Cursor and VS Code; set MYPLAYSTORE_EDITOR to override)."
            .to_string(),
    )
}

/// Resolves the library root from prefs and opens `target_path` in the OS file manager.
pub fn open_from_prefs(
    prefs_path: &Path,
    target_path: &str,
) -> Result<OpenFolderResponse, CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);
    let root_str = prefs
        .root_path
        .ok_or_else(|| CommandError::new("root_unset", "No library root folder is configured."))?;

    open_with_runner(
        Path::new(&root_str),
        Path::new(target_path),
        reveal_in_os_file_manager,
    )
}

/// Resolves the library root from prefs and opens `target_path` in the editor.
pub fn open_editor_from_prefs(
    prefs_path: &Path,
    target_path: &str,
) -> Result<OpenFolderResponse, CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);
    let root_str = prefs
        .root_path
        .ok_or_else(|| CommandError::new("root_unset", "No library root folder is configured."))?;

    open_with_runner(
        Path::new(&root_str),
        Path::new(target_path),
        open_editor_in_os,
    )
}

/// Resolves the library root from prefs and opens `target_path` in the terminal.
pub fn open_terminal_from_prefs(
    prefs_path: &Path,
    target_path: &str,
) -> Result<OpenFolderResponse, CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);
    let root_str = prefs
        .root_path
        .ok_or_else(|| CommandError::new("root_unset", "No library root folder is configured."))?;

    open_with_runner(
        Path::new(&root_str),
        Path::new(target_path),
        open_terminal_in_os,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("myplaystore_open_{name}_{nanos}"))
    }

    #[test]
    fn rejects_path_outside_root() {
        let root = temp_dir("root");
        let outside = temp_dir("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();

        let err = open_with_runner(&root, &outside, |_| Ok(())).unwrap_err();
        assert_eq!(err.error.code, "path_outside_root");

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn rejects_missing_path_with_path_missing() {
        let root = temp_dir("root_missing_child");
        fs::create_dir_all(&root).unwrap();
        let missing = root.join("deleted-repo");

        let err = open_with_runner(&root, &missing, |_| Ok(())).unwrap_err();
        assert_eq!(err.error.code, "path_missing");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn maps_os_runner_failure_to_os_open_failed() {
        let root = temp_dir("root_fail");
        let repo = root.join("repo");
        fs::create_dir_all(&repo).unwrap();

        let err =
            open_with_runner(&root, &repo, |_| Err("Finder unavailable".to_string())).unwrap_err();
        assert_eq!(err.error.code, "os_open_failed");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn succeeds_for_valid_child_repo() {
        let root = temp_dir("root_ok");
        let repo = root.join("repo");
        fs::create_dir_all(&repo).unwrap();

        let res = open_with_runner(&root, &repo, |_| Ok(())).unwrap();
        assert!(res.ok);

        let _ = fs::remove_dir_all(&root);
    }
}
