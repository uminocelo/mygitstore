use crate::git::{self, GitError, GitOutput};
use crate::prefs::{load_prefs_from_path, now_iso8601, CommandError};
use crate::status::validate_path_under_root;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

static JOB_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActionKind {
    Fetch,
    Pull,
    Push,
}

impl ActionKind {
    pub fn git_args(self) -> &'static [&'static str] {
        match self {
            ActionKind::Fetch => &["fetch"],
            ActionKind::Pull => &["pull", "--ff-only"],
            ActionKind::Push => &["push"],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActionState {
    Queued,
    Running,
    Ok,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActionJob {
    pub id: String,
    pub repo_id: String,
    pub kind: ActionKind,
    pub state: ActionState,
    pub error_code: Option<String>,
    pub message: Option<String>,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunActionResponse {
    pub job: ActionJob,
}

#[derive(Debug, Default)]
pub struct ActionTracker {
    active_repos: Mutex<HashSet<String>>,
}

#[derive(Debug)]
pub struct RepoLockGuard<'a> {
    tracker: &'a ActionTracker,
    repo_id: String,
}

impl Drop for RepoLockGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.tracker.active_repos.lock() {
            guard.remove(&self.repo_id);
        }
    }
}

impl ActionTracker {
    /// Attempts to acquire an exclusive in-flight action lock for `repo_id`.
    pub fn try_lock(&self, repo_id: &str) -> Result<RepoLockGuard<'_>, CommandError> {
        let mut guard = self
            .active_repos
            .lock()
            .map_err(|_| CommandError::new("internal_error", "Action lock state was poisoned."))?;
        if guard.contains(repo_id) {
            return Err(CommandError::new(
                "repo_busy",
                "An action is already running on this repository.",
            ));
        }
        guard.insert(repo_id.to_string());
        Ok(RepoLockGuard {
            tracker: self,
            repo_id: repo_id.to_string(),
        })
    }
}

fn next_job_id() -> String {
    let seq = JOB_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("job-{seq}")
}

/// Redacts embedded credentials from `https://user:pass@host` URLs in stderr.
pub fn sanitize_stderr(stderr: &str) -> String {
    let mut out = String::with_capacity(stderr.len());
    let mut rest = stderr;
    while let Some(scheme_idx) = rest.find("://") {
        let prefix_end = scheme_idx + 3;
        out.push_str(&rest[..prefix_end]);
        let after_scheme = &rest[prefix_end..];
        let stop = after_scheme
            .find(|c: char| c.is_whitespace() || c == '/' || c == '\'' || c == '"')
            .unwrap_or(after_scheme.len());
        let authority = &after_scheme[..stop];
        if let Some(at_idx) = authority.find('@') {
            out.push_str("***@");
            out.push_str(&authority[at_idx + 1..]);
        } else {
            out.push_str(authority);
        }
        rest = &after_scheme[stop..];
    }
    out.push_str(rest);
    out.trim().to_string()
}

/// Maps git stderr to the MVP error catalog (`no_upstream`, `auth_failed`, or `git_failed`).
pub fn classify_git_failure(stderr: &str) -> (&'static str, String) {
    let sanitized = sanitize_stderr(stderr);
    let lower = sanitized.to_lowercase();

    if lower.contains("no tracking information")
        || lower.contains("has no upstream branch")
        || lower.contains("no upstream configured")
        || lower.contains("no configured push destination")
    {
        let msg = if sanitized.is_empty() {
            "No upstream branch configured for this repository.".to_string()
        } else {
            sanitized
        };
        return ("no_upstream", msg);
    }

    if lower.contains("authentication failed")
        || lower.contains("permission denied")
        || lower.contains("could not read username")
        || lower.contains("publickey")
        || lower.contains("terminal prompts disabled")
    {
        let msg = if sanitized.is_empty() {
            "Git authentication failed. Check your SSH agent or credential helper.".to_string()
        } else {
            sanitized
        };
        return ("auth_failed", msg);
    }

    let msg = if sanitized.is_empty() {
        "Git command failed.".to_string()
    } else {
        sanitized
    };
    ("git_failed", msg)
}

/// Executes a single git action (`fetch`, `pull --ff-only`, `push`) with path & busy-lock checks.
pub fn run_action_with_runner<F>(
    tracker: &ActionTracker,
    root: &Path,
    target: &Path,
    kind: ActionKind,
    runner: F,
) -> Result<RunActionResponse, CommandError>
where
    F: FnOnce(&Path, &[&str]) -> Result<GitOutput, GitError>,
{
    let canonical = validate_path_under_root(root, target)?;
    let repo_id = canonical.to_string_lossy().into_owned();
    let _lock = tracker.try_lock(&repo_id)?;

    let started_at = now_iso8601();
    let id = next_job_id();

    match runner(&canonical, kind.git_args()) {
        Ok(_) => Ok(RunActionResponse {
            job: ActionJob {
                id,
                repo_id,
                kind,
                state: ActionState::Ok,
                error_code: None,
                message: None,
                started_at: Some(started_at),
                finished_at: Some(now_iso8601()),
            },
        }),
        Err(GitError::NotFound) => Err(CommandError::new(
            "git_not_found",
            "git executable was not found on PATH.",
        )),
        Err(GitError::Io(err)) => Ok(RunActionResponse {
            job: ActionJob {
                id,
                repo_id,
                kind,
                state: ActionState::Error,
                error_code: Some("git_failed".to_string()),
                message: Some(err),
                started_at: Some(started_at),
                finished_at: Some(now_iso8601()),
            },
        }),
        Err(GitError::NonZero { stderr, .. }) => {
            let (code, message) = classify_git_failure(&stderr);
            Ok(RunActionResponse {
                job: ActionJob {
                    id,
                    repo_id,
                    kind,
                    state: ActionState::Error,
                    error_code: Some(code.to_string()),
                    message: Some(message),
                    started_at: Some(started_at),
                    finished_at: Some(now_iso8601()),
                },
            })
        }
    }
}

/// Resolves the library root from prefs and runs a git action on `target_path`.
pub fn run_action_from_prefs(
    tracker: &ActionTracker,
    prefs_path: &Path,
    target_path: &str,
    kind: ActionKind,
) -> Result<RunActionResponse, CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);
    let root_str = prefs
        .root_path
        .ok_or_else(|| CommandError::new("root_unset", "No library root folder is configured."))?;

    run_action_with_runner(
        tracker,
        Path::new(&root_str),
        Path::new(target_path),
        kind,
        git::run,
    )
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
        std::env::temp_dir().join(format!("myplaystore_act_{name}_{nanos}"))
    }

    #[test]
    fn pull_uses_ff_only_flag() {
        assert_eq!(ActionKind::Pull.git_args(), &["pull", "--ff-only"]);
        assert_eq!(ActionKind::Fetch.git_args(), &["fetch"]);
        assert_eq!(ActionKind::Push.git_args(), &["push"]);
    }

    #[test]
    fn repo_busy_prevents_concurrent_action_on_same_repo() {
        let tracker = ActionTracker::default();
        let _guard = tracker.try_lock("/tmp/repo-a").unwrap();

        let err = tracker.try_lock("/tmp/repo-a").unwrap_err();
        assert_eq!(err.error.code, "repo_busy");

        // Different repo can still acquire lock.
        let _other = tracker.try_lock("/tmp/repo-b").unwrap();
    }

    #[test]
    fn maps_no_upstream_auth_failed_and_git_failed() {
        let root = temp_dir("classify");
        let repo = root.join("repo");
        fs::create_dir_all(&repo).unwrap();
        let tracker = ActionTracker::default();

        let res_no_up = run_action_with_runner(&tracker, &root, &repo, ActionKind::Push, |_, _| {
            Err(GitError::NonZero {
                status_code: Some(128),
                stderr: "fatal: The current branch main has no upstream branch.".to_string(),
            })
        })
        .unwrap();
        assert_eq!(res_no_up.job.state, ActionState::Error);
        assert_eq!(res_no_up.job.error_code.as_deref(), Some("no_upstream"));

        let res_auth = run_action_with_runner(&tracker, &root, &repo, ActionKind::Fetch, |_, _| {
            Err(GitError::NonZero {
                status_code: Some(128),
                stderr: "fatal: Authentication failed for 'https://user:secret@example.com/r.git'"
                    .to_string(),
            })
        })
        .unwrap();
        assert_eq!(res_auth.job.state, ActionState::Error);
        assert_eq!(res_auth.job.error_code.as_deref(), Some("auth_failed"));
        assert!(!res_auth.job.message.unwrap().contains("secret"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_path_outside_root() {
        let root = temp_dir("root");
        let outside = temp_dir("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();
        let tracker = ActionTracker::default();

        let err = run_action_with_runner(&tracker, &root, &outside, ActionKind::Fetch, |_, _| {
            Ok(GitOutput {
                status_code: Some(0),
                stdout: String::new(),
                stderr: String::new(),
            })
        })
        .unwrap_err();
        assert_eq!(err.error.code, "path_outside_root");

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn happy_fetch_against_local_bare_remote() {
        let base = temp_dir("bare_fetch");
        let remote = base.join("remote.git");
        let root = base.join("library");
        let local = root.join("my-repo");
        fs::create_dir_all(&remote).unwrap();
        fs::create_dir_all(&root).unwrap();

        assert!(Command::new("git")
            .args(["init", "--bare"])
            .current_dir(&remote)
            .status()
            .unwrap()
            .success());

        assert!(Command::new("git")
            .args([
                "clone",
                remote.to_string_lossy().as_ref(),
                local.to_string_lossy().as_ref(),
            ])
            .status()
            .unwrap()
            .success());

        let tracker = ActionTracker::default();
        let res =
            run_action_with_runner(&tracker, &root, &local, ActionKind::Fetch, git::run).unwrap();
        assert_eq!(res.job.state, ActionState::Ok);
        assert!(res.job.error_code.is_none());

        let _ = fs::remove_dir_all(&base);
    }
}
