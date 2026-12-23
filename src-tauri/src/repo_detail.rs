use crate::actions::sanitize_stderr;
use crate::git::{self, GitError};
use crate::prefs::{load_prefs_from_path, CommandError};
use crate::status::{parse_porcelain_v1_branch, validate_path_under_root, RepoStatus};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemoteInfo {
    pub name: String,
    pub fetch_url: String,
    pub push_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BranchInfo {
    pub name: String,
    pub is_current: bool,
    pub is_remote: bool,
    pub upstream: Option<String>,
    pub last_commit_sha: String,
    pub last_commit_subject: String,
    pub last_commit_relative: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitNode {
    pub sha: String,
    pub short_sha: String,
    pub parents: Vec<String>,
    pub refs: Vec<String>,
    pub subject: String,
    pub author: String,
    pub relative_date: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorktreeInfo {
    pub path: String,
    pub head: String,
    pub branch: Option<String>,
    pub is_bare: bool,
    pub is_detached: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangedFile {
    pub code: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepoDetail {
    pub id: String,
    pub name: String,
    pub path: String,
    pub status: RepoStatus,
    pub remotes: Vec<RemoteInfo>,
    pub branches: Vec<BranchInfo>,
    pub commits: Vec<CommitNode>,
    pub worktrees: Vec<WorktreeInfo>,
    pub changed_files: Vec<ChangedFile>,
}

/// Parses `git remote -v` output into deduplicated `RemoteInfo` entries.
pub fn parse_remotes(stdout: &str) -> Vec<RemoteInfo> {
    let mut map: BTreeMap<String, (String, String)> = BTreeMap::new();
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 3 {
            continue;
        }
        let name = parts[0].to_string();
        let url = sanitize_stderr(parts[1]);
        let kind = parts[2];
        let entry = map
            .entry(name)
            .or_insert_with(|| (url.clone(), url.clone()));
        if kind == "(fetch)" {
            entry.0 = url;
        } else if kind == "(push)" {
            entry.1 = url;
        }
    }

    map.into_iter()
        .map(|(name, (fetch_url, push_url))| RemoteInfo {
            name,
            fetch_url,
            push_url,
        })
        .collect()
}

/// Parses `git for-each-ref` output (tab/unit-separator delimited) into `BranchInfo`.
pub fn parse_branches(stdout: &str) -> Vec<BranchInfo> {
    let mut branches = Vec::new();
    for line in stdout.lines() {
        let fields: Vec<&str> = line.split('\x1f').collect();
        if fields.len() < 7 {
            continue;
        }
        let full_ref = fields[0].trim();
        let head_marker = fields[1].trim();
        let short_name = fields[2].trim().to_string();
        let upstream_raw = fields[3].trim();
        let sha = fields[4].trim().to_string();
        let subject = fields[5].trim().to_string();
        let relative = fields[6].trim().to_string();

        let is_remote = full_ref.starts_with("refs/remotes/");
        if is_remote && short_name.ends_with("/HEAD") {
            continue;
        }

        branches.push(BranchInfo {
            name: short_name,
            is_current: head_marker == "*",
            is_remote,
            upstream: if upstream_raw.is_empty() {
                None
            } else {
                Some(upstream_raw.to_string())
            },
            last_commit_sha: sha,
            last_commit_subject: subject,
            last_commit_relative: relative,
        });
    }
    branches
}

/// Parses `git log` unit-separator delimited output into `CommitNode` items.
pub fn parse_commits(stdout: &str) -> Vec<CommitNode> {
    let mut commits = Vec::new();
    for line in stdout.lines() {
        let fields: Vec<&str> = line.split('\x1f').collect();
        if fields.len() < 7 {
            continue;
        }
        let sha = fields[0].trim().to_string();
        let short_sha = fields[1].trim().to_string();
        let parents: Vec<String> = fields[2]
            .split_whitespace()
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        let refs: Vec<String> = fields[3]
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        let subject = fields[4].trim().to_string();
        let author = fields[5].trim().to_string();
        let relative_date = fields[6].trim().to_string();

        commits.push(CommitNode {
            sha,
            short_sha,
            parents,
            refs,
            subject,
            author,
            relative_date,
        });
    }
    commits
}

/// Parses `git worktree list --porcelain` output into `WorktreeInfo` items.
pub fn parse_worktrees(stdout: &str) -> Vec<WorktreeInfo> {
    let mut worktrees = Vec::new();
    let mut current: Option<WorktreeInfo> = None;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if let Some(wt) = current.take() {
                worktrees.push(wt);
            }
            continue;
        }

        if let Some(path) = trimmed.strip_prefix("worktree ") {
            if let Some(wt) = current.take() {
                worktrees.push(wt);
            }
            current = Some(WorktreeInfo {
                path: path.to_string(),
                head: String::new(),
                branch: None,
                is_bare: false,
                is_detached: false,
            });
        } else if let Some(ref mut wt) = current {
            if let Some(head) = trimmed.strip_prefix("HEAD ") {
                wt.head = head.chars().take(7).collect();
            } else if let Some(branch_ref) = trimmed.strip_prefix("branch ") {
                let short = branch_ref
                    .strip_prefix("refs/heads/")
                    .unwrap_or(branch_ref)
                    .to_string();
                wt.branch = Some(short);
            } else if trimmed == "bare" {
                wt.is_bare = true;
            } else if trimmed == "detached" {
                wt.is_detached = true;
            }
        }
    }

    if let Some(wt) = current {
        worktrees.push(wt);
    }

    worktrees
}

/// Parses `git status --porcelain=v1 -b` lines after the header into `ChangedFile` items.
pub fn parse_changed_files(stdout: &str) -> Vec<ChangedFile> {
    stdout
        .lines()
        .skip(1)
        .filter(|line| line.len() >= 3)
        .map(|line| {
            let code = line[..2].trim().to_string();
            let path = line[3..].trim().to_string();
            ChangedFile { code, path }
        })
        .collect()
}

/// Collects full repository details for `target` under `root`.
pub fn get_repo_detail_for_root(root: &Path, target: &Path) -> Result<RepoDetail, CommandError> {
    let canonical = validate_path_under_root(root, target)?;
    let path_str = canonical.to_string_lossy().into_owned();
    let name = canonical
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path_str.clone());

    let status_out = match git::run(&canonical, &["status", "--porcelain=v1", "-b"]) {
        Ok(out) => out.stdout,
        Err(GitError::NotFound) => {
            return Err(CommandError::new(
                "git_not_found",
                "git executable was not found on PATH.",
            ));
        }
        Err(GitError::Io(msg)) | Err(GitError::NonZero { stderr: msg, .. }) => {
            return Err(CommandError::new("git_failed", msg));
        }
    };

    let status = parse_porcelain_v1_branch(&status_out);
    let changed_files = parse_changed_files(&status_out);

    let remotes = git::run(&canonical, &["remote", "-v"])
        .map(|o| parse_remotes(&o.stdout))
        .unwrap_or_default();

    let branches = git::run(
        &canonical,
        &[
            "for-each-ref",
            "--sort=-HEAD",
            "--sort=-committerdate",
            "--format=%(refname)%1f%(HEAD)%1f%(refname:short)%1f%(upstream:short)%1f%(objectname:short)%1f%(subject)%1f%(committerdate:relative)",
            "refs/heads",
            "refs/remotes",
        ],
    )
    .map(|o| parse_branches(&o.stdout))
    .unwrap_or_default();

    let commits = git::run(
        &canonical,
        &[
            "log",
            "--all",
            "-n",
            "25",
            "--date-order",
            "--format=%H%x1f%h%x1f%P%x1f%D%x1f%s%x1f%an%x1f%ar",
        ],
    )
    .map(|o| parse_commits(&o.stdout))
    .unwrap_or_default();

    let worktrees = git::run(&canonical, &["worktree", "list", "--porcelain"])
        .map(|o| parse_worktrees(&o.stdout))
        .unwrap_or_default();

    Ok(RepoDetail {
        id: path_str.clone(),
        name,
        path: path_str,
        status,
        remotes,
        branches,
        commits,
        worktrees,
        changed_files,
    })
}

/// Resolves the library root from prefs and loads full details for `target_path`.
pub fn get_repo_detail_from_prefs(
    prefs_path: &Path,
    target_path: &str,
) -> Result<RepoDetail, CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);
    let root_str = prefs
        .root_path
        .ok_or_else(|| CommandError::new("root_unset", "No library root folder is configured."))?;
    get_repo_detail_for_root(Path::new(&root_str), Path::new(target_path))
}

/// Loads extended commit history (up to `limit`, default 500) for `target_path`.
pub fn get_repo_commit_history_from_prefs(
    prefs_path: &Path,
    target_path: &str,
    limit: Option<usize>,
) -> Result<Vec<CommitNode>, CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);
    let root_str = prefs
        .root_path
        .ok_or_else(|| CommandError::new("root_unset", "No library root folder is configured."))?;
    let canonical = validate_path_under_root(Path::new(&root_str), Path::new(target_path))?;
    let count = limit.unwrap_or(500).clamp(1, 2000).to_string();

    let output = git::run(
        &canonical,
        &[
            "log",
            "--all",
            "-n",
            &count,
            "--date-order",
            "--format=%H%x1f%h%x1f%P%x1f%D%x1f%s%x1f%an%x1f%ar",
        ],
    )
    .map_err(|err| match err {
        GitError::NotFound => CommandError::new("git_not_found", "git executable not found."),
        GitError::Io(msg) | GitError::NonZero { stderr: msg, .. } => {
            CommandError::new("git_failed", sanitize_stderr(&msg))
        }
    })?;

    Ok(parse_commits(&output.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::process::Command;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("myplaystore_detail_{name}_{nanos}"))
    }

    #[test]
    fn parses_remotes_branches_worktrees_and_commits() {
        let remotes = parse_remotes(
            "origin\thttps://user:secret@github.com/org/repo.git (fetch)\norigin\thttps://user:secret@github.com/org/repo.git (push)\n",
        );
        assert_eq!(remotes.len(), 1);
        assert!(!remotes[0].fetch_url.contains("secret"));

        let branches = parse_branches(
            "refs/heads/main\x1f*\x1fmain\x1forigin/main\x1fabc1234\x1finit\x1f2 hours ago\nrefs/remotes/origin/HEAD\x1f \x1forigin/HEAD\x1f\x1fabc1234\x1finit\x1f2 hours ago\n",
        );
        assert_eq!(branches.len(), 1);
        assert!(branches[0].is_current);
        assert_eq!(branches[0].upstream.as_deref(), Some("origin/main"));

        let worktrees = parse_worktrees(
            "worktree /tmp/repo\nHEAD abcdef123456\nbranch refs/heads/main\n\nworktree /tmp/repo-wt\nHEAD 1234567890\ndetached\n",
        );
        assert_eq!(worktrees.len(), 2);
        assert_eq!(worktrees[0].branch.as_deref(), Some("main"));
        assert!(worktrees[1].is_detached);

        let commits = parse_commits(
            "1111111\x1f1111\x1f0000\x1fHEAD -> main, origin/main\x1ffeat: add detail\x1fDev\x1f1 hour ago\n",
        );
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].parents, vec!["0000"]);
        assert_eq!(commits[0].refs, vec!["HEAD -> main", "origin/main"]);
    }

    #[test]
    fn rejects_path_outside_root() {
        let root = temp_dir("root");
        let outside = temp_dir("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();

        let err = get_repo_detail_for_root(&root, &outside).unwrap_err();
        assert_eq!(err.error.code, "path_outside_root");

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn real_git_repo_returns_detail_with_branch_commit_and_worktree() {
        let root = temp_dir("real_detail");
        let repo = root.join("app");
        fs::create_dir_all(&repo).unwrap();

        assert!(Command::new("git")
            .args(["init", "-b", "main"])
            .current_dir(&repo)
            .status()
            .unwrap()
            .success());
        assert!(Command::new("git")
            .args(["config", "user.email", "dev@example.com"])
            .current_dir(&repo)
            .status()
            .unwrap()
            .success());
        assert!(Command::new("git")
            .args(["config", "user.name", "Dev"])
            .current_dir(&repo)
            .status()
            .unwrap()
            .success());
        fs::write(repo.join("README.md"), "# app\n").unwrap();
        assert!(Command::new("git")
            .args(["add", "README.md"])
            .current_dir(&repo)
            .status()
            .unwrap()
            .success());
        assert!(Command::new("git")
            .args(["commit", "-m", "initial commit"])
            .current_dir(&repo)
            .status()
            .unwrap()
            .success());

        let detail = get_repo_detail_for_root(&root, &repo).unwrap();
        assert_eq!(detail.name, "app");
        assert_eq!(detail.branches.len(), 1);
        assert_eq!(detail.commits.len(), 1);
        assert_eq!(detail.commits[0].subject, "initial commit");
        assert_eq!(detail.worktrees.len(), 1);

        let _ = fs::remove_dir_all(&root);
    }
}
