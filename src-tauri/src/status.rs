use crate::git::{self, GitError};
use crate::prefs::{load_prefs_from_path, CommandError};
use crate::scanner;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoStatus {
    pub branch: Option<String>,
    pub dirty: bool,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    pub upstream: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GetStatusResponse {
    pub statuses: BTreeMap<String, RepoStatus>,
}

/// Ensures `target` is an existing path inside `root`.
pub fn validate_path_under_root(root: &Path, target: &Path) -> Result<PathBuf, CommandError> {
    if !target.is_absolute() {
        return Err(CommandError::validation_failed(
            "Repository path must be absolute.",
            "paths",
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
            format!("Repository path does not exist: {}", target.display()),
        ));
    }

    let canonical_target = fs::canonicalize(target).map_err(|err| {
        CommandError::new(
            "path_missing",
            format!("Could not resolve repository path: {err}"),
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

/// Parses `git status --porcelain=v1 -b` output into a `RepoStatus`.
pub fn parse_porcelain_v1_branch(stdout: &str) -> RepoStatus {
    let mut lines = stdout.lines();
    let header = lines.next().unwrap_or("");
    let dirty = lines.any(|line| !line.trim().is_empty());

    let mut branch = None;
    let mut upstream = None;
    let mut ahead = None;
    let mut behind = None;

    if let Some(rest) = header.strip_prefix("## ") {
        if rest == "HEAD (no branch)" {
            branch = Some("HEAD (detached)".to_string());
        } else if let Some(b) = rest.strip_prefix("No commits yet on ") {
            branch = Some(b.trim().to_string());
        } else if let Some(b) = rest.strip_prefix("Initial commit on ") {
            branch = Some(b.trim().to_string());
        } else if let Some((local_part, remote_and_counts)) = rest.split_once("...") {
            branch = Some(local_part.trim().to_string());

            if let Some((up_part, bracket_part)) = remote_and_counts.split_once(" [") {
                upstream = Some(up_part.trim().to_string());
                let counts = bracket_part.trim_end_matches(']');
                let mut a = 0u32;
                let mut b = 0u32;
                for token in counts.split(',') {
                    let token = token.trim();
                    if let Some(num) = token.strip_prefix("ahead ") {
                        a = num.trim().parse().unwrap_or(0);
                    } else if let Some(num) = token.strip_prefix("behind ") {
                        b = num.trim().parse().unwrap_or(0);
                    }
                }
                ahead = Some(a);
                behind = Some(b);
            } else {
                upstream = Some(remote_and_counts.trim().to_string());
                ahead = Some(0);
                behind = Some(0);
            }
        } else {
            branch = Some(rest.trim().to_string());
        }
    }

    RepoStatus {
        branch,
        dirty,
        ahead,
        behind,
        upstream,
        error: None,
    }
}

/// Reads git status for the given paths (or all scanned repos if `paths` is empty).
pub fn get_statuses_for_root(
    root: &Path,
    paths: &[String],
) -> Result<GetStatusResponse, CommandError> {
    let target_paths: Vec<String> = if paths.is_empty() {
        scanner::scan_directory(root)?
            .repos
            .into_iter()
            .map(|r| r.path)
            .collect()
    } else {
        for p in paths {
            validate_path_under_root(root, Path::new(p))?;
        }
        paths.to_vec()
    };

    let mut statuses = BTreeMap::new();

    for path_str in target_paths {
        let repo_path = Path::new(&path_str);
        match git::run(repo_path, &["status", "--porcelain=v1", "-b"]) {
            Ok(out) => {
                statuses.insert(path_str, parse_porcelain_v1_branch(&out.stdout));
            }
            Err(GitError::NotFound) => {
                return Err(CommandError::new(
                    "git_not_found",
                    "git executable was not found on PATH.",
                ));
            }
            Err(GitError::Io(msg)) => {
                statuses.insert(
                    path_str,
                    RepoStatus {
                        branch: None,
                        dirty: false,
                        ahead: None,
                        behind: None,
                        upstream: None,
                        error: Some(msg),
                    },
                );
            }
            Err(GitError::NonZero { stderr, .. }) => {
                let message = if stderr.is_empty() {
                    "git status failed".to_string()
                } else {
                    stderr
                };
                statuses.insert(
                    path_str,
                    RepoStatus {
                        branch: None,
                        dirty: false,
                        ahead: None,
                        behind: None,
                        upstream: None,
                        error: Some(message),
                    },
                );
            }
        }
    }

    Ok(GetStatusResponse { statuses })
}

/// Resolves the root path from prefs and reads status for `paths`.
pub fn get_statuses_from_prefs(
    prefs_path: &Path,
    paths: &[String],
) -> Result<GetStatusResponse, CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);
    let root_str = prefs
        .root_path
        .ok_or_else(|| CommandError::new("root_unset", "No library root folder is configured."))?;
    get_statuses_for_root(Path::new(&root_str), paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("myplaystore_status_{name}_{nanos}"))
    }

    #[test]
    fn parses_clean_synced_branch() {
        let status = parse_porcelain_v1_branch("## main...origin/main\n");
        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.upstream.as_deref(), Some("origin/main"));
        assert_eq!(status.ahead, Some(0));
        assert_eq!(status.behind, Some(0));
        assert!(!status.dirty);
        assert!(status.error.is_none());
    }

    #[test]
    fn parses_dirty_ahead_and_behind() {
        let status = parse_porcelain_v1_branch(
            "## feat/ui...origin/feat/ui [ahead 2, behind 1]\n M src/App.svelte\n",
        );
        assert_eq!(status.branch.as_deref(), Some("feat/ui"));
        assert_eq!(status.upstream.as_deref(), Some("origin/feat/ui"));
        assert_eq!(status.ahead, Some(2));
        assert_eq!(status.behind, Some(1));
        assert!(status.dirty);
    }

    #[test]
    fn parses_no_upstream_branch() {
        let status = parse_porcelain_v1_branch("## local-only\n");
        assert_eq!(status.branch.as_deref(), Some("local-only"));
        assert_eq!(status.upstream, None);
        assert_eq!(status.ahead, None);
        assert_eq!(status.behind, None);
        assert!(!status.dirty);
    }

    #[test]
    fn parses_detached_head() {
        let status = parse_porcelain_v1_branch("## HEAD (no branch)\n");
        assert_eq!(status.branch.as_deref(), Some("HEAD (detached)"));
        assert_eq!(status.upstream, None);
    }

    #[test]
    fn rejects_path_outside_root() {
        let root = temp_dir("root");
        let outside = temp_dir("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();

        let err =
            get_statuses_for_root(&root, &[outside.to_string_lossy().into_owned()]).unwrap_err();
        assert_eq!(err.error.code, "path_outside_root");

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn real_git_repo_detects_dirty_and_no_upstream() {
        let root = temp_dir("git_fixture");
        let repo = root.join("sample-repo");
        fs::create_dir_all(&repo).unwrap();

        let init = Command::new("git")
            .args(["init", "-b", "main"])
            .current_dir(&repo)
            .output()
            .unwrap();
        assert!(init.status.success());

        fs::write(repo.join("hello.txt"), "world").unwrap();

        let res = get_statuses_for_root(&root, &[]).unwrap();
        let canonical_repo = fs::canonicalize(&repo).unwrap();
        let status = res
            .statuses
            .get(canonical_repo.to_string_lossy().as_ref())
            .unwrap();

        assert_eq!(status.branch.as_deref(), Some("main"));
        assert_eq!(status.upstream, None);
        assert!(status.dirty);
        assert!(status.error.is_none());

        let _ = fs::remove_dir_all(&root);
    }
}
