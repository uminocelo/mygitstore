use crate::prefs::{load_prefs_from_path, CommandError};
use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoCard {
    pub id: String,
    pub name: String,
    pub path: String,
    pub status: Option<serde_json::Value>,
    pub action: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScanLibraryResponse {
    pub root_path: String,
    pub repos: Vec<RepoCard>,
}

/// Scans immediate child directories of `root_path` for `.git` entries (D3).
pub fn scan_directory(root_path: &Path) -> Result<ScanLibraryResponse, CommandError> {
    if !root_path.is_absolute() {
        return Err(CommandError::validation_failed(
            "Library root path must be absolute.",
            "root_path",
            "Path must be an absolute directory path.",
        ));
    }

    let meta = fs::metadata(root_path).map_err(|_| {
        CommandError::new(
            "root_missing",
            format!(
                "Library root folder does not exist: {}",
                root_path.display()
            ),
        )
    })?;

    if !meta.is_dir() {
        return Err(CommandError::new(
            "root_missing",
            format!(
                "Library root path is not a directory: {}",
                root_path.display()
            ),
        ));
    }

    let canonical_root = fs::canonicalize(root_path).unwrap_or_else(|_| root_path.to_path_buf());
    let entries = fs::read_dir(&canonical_root).map_err(|err| {
        CommandError::new(
            "root_missing",
            format!("Could not read library root folder: {err}"),
        )
    })?;

    let mut repos = Vec::new();

    for entry in entries.flatten() {
        let entry_path = entry.path();
        // fs::metadata follows symlinks, so symlinked repo directories are included.
        let Ok(child_meta) = fs::metadata(&entry_path) else {
            continue;
        };
        if !child_meta.is_dir() {
            continue;
        }
        if !entry_path.join(".git").exists() {
            continue;
        }

        let name = entry.file_name().to_string_lossy().into_owned();
        let abs_path = fs::canonicalize(&entry_path)
            .unwrap_or(entry_path)
            .to_string_lossy()
            .into_owned();

        repos.push(RepoCard {
            id: abs_path.clone(),
            name,
            path: abs_path,
            status: None,
            action: None,
        });
    }

    repos.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });

    Ok(ScanLibraryResponse {
        root_path: canonical_root.to_string_lossy().into_owned(),
        repos,
    })
}

/// Resolves the root path (explicit or from prefs) and scans it.
pub fn scan_from_prefs(
    prefs_path: &Path,
    explicit_root: Option<&str>,
) -> Result<ScanLibraryResponse, CommandError> {
    let target = match explicit_root {
        Some(path) => path.to_string(),
        None => {
            let (prefs, _) = load_prefs_from_path(prefs_path);
            prefs.root_path.ok_or_else(|| {
                CommandError::new("root_unset", "No library root folder is configured.")
            })?
        }
    };

    scan_directory(Path::new(&target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("myplaystore_scan_{name}_{nanos}"))
    }

    #[test]
    fn scan_directory_returns_only_immediate_git_children_sorted() {
        let root = temp_dir("mixed");
        fs::create_dir_all(root.join("zeta/.git")).unwrap();
        fs::create_dir_all(root.join("Alpha/.git")).unwrap();
        fs::create_dir_all(root.join("notes")).unwrap();
        fs::create_dir_all(root.join("notes/nested_repo/.git")).unwrap();
        fs::write(root.join("README.md"), "not a dir").unwrap();

        let res = scan_directory(&root).unwrap();
        let names: Vec<&str> = res.repos.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, vec!["Alpha", "zeta"]);
        assert!(res.repos.iter().all(|r| r.id == r.path));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn scan_directory_empty_root_returns_empty_list() {
        let root = temp_dir("empty");
        fs::create_dir_all(&root).unwrap();

        let res = scan_directory(&root).unwrap();
        assert!(res.repos.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn scan_directory_missing_root_returns_root_missing() {
        let root = temp_dir("does_not_exist");
        let err = scan_directory(&root).unwrap_err();
        assert_eq!(err.error.code, "root_missing");
    }

    #[test]
    fn scan_from_prefs_unset_returns_root_unset() {
        let prefs_path = temp_dir("unset_prefs.json");
        let err = scan_from_prefs(&prefs_path, None).unwrap_err();
        assert_eq!(err.error.code, "root_unset");
    }

    #[cfg(unix)]
    #[test]
    fn scan_directory_includes_symlink_to_git_repo() {
        use std::os::unix::fs::symlink;

        let root = temp_dir("symlink_root");
        let target = temp_dir("symlink_target");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(target.join(".git")).unwrap();
        symlink(&target, root.join("linked-repo")).unwrap();

        let res = scan_directory(&root).unwrap();
        assert_eq!(res.repos.len(), 1);
        assert_eq!(res.repos[0].name, "linked-repo");

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&target);
    }
}
