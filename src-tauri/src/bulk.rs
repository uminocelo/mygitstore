use crate::actions::{run_action_with_runner, ActionJob, ActionKind, ActionState, ActionTracker};
use crate::git::{self, GitError, GitOutput};
use crate::prefs::{load_prefs_from_path, now_iso8601, CommandError};
use crate::scanner;
use crate::status::validate_path_under_root;
use serde::Serialize;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const DEFAULT_BULK_CONCURRENCY: usize = 4;

static BULK_COUNTER: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BulkState {
    Running,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BulkRun {
    pub id: String,
    pub kind: ActionKind,
    pub repo_ids: Vec<String>,
    pub jobs: Vec<ActionJob>,
    pub state: BulkState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunBulkResponse {
    pub bulk: BulkRun,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ActionProgressPayload {
    pub bulk_id: Option<String>,
    pub job: ActionJob,
}

#[derive(Debug, Default)]
pub struct BulkTracker {
    running: Mutex<bool>,
}

#[derive(Debug)]
pub struct BulkLockGuard {
    tracker: Arc<BulkTracker>,
}

impl Drop for BulkLockGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.tracker.running.lock() {
            *guard = false;
        }
    }
}

impl BulkTracker {
    /// Acquires the exclusive bulk-run lock, rejecting concurrent bulk runs.
    pub fn try_lock(self: &Arc<Self>) -> Result<BulkLockGuard, CommandError> {
        let mut guard = self
            .running
            .lock()
            .map_err(|_| CommandError::new("internal_error", "Bulk lock state was poisoned."))?;
        if *guard {
            return Err(CommandError::new(
                "bulk_busy",
                "A bulk operation is already in progress.",
            ));
        }
        *guard = true;
        Ok(BulkLockGuard {
            tracker: Arc::clone(self),
        })
    }
}

fn next_bulk_id() -> String {
    let seq = BULK_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("bulk-{seq}")
}

/// Validates inputs, resolves target repos, acquires the bulk lock, and builds the initial `BulkRun`.
pub fn prepare_bulk_run(
    bulk_tracker: &Arc<BulkTracker>,
    root: &Path,
    kind: ActionKind,
    paths: Option<Vec<String>>,
    confirmed: bool,
) -> Result<(BulkRun, BulkLockGuard), CommandError> {
    if kind == ActionKind::Push && !confirmed {
        return Err(CommandError::validation_failed(
            "Bulk push requires explicit confirmation.",
            "confirmed",
            "Confirm bulk push before running.",
        ));
    }

    let target_paths: Vec<String> = match paths {
        None => scanner::scan_directory(root)?
            .repos
            .into_iter()
            .map(|r| r.path)
            .collect(),
        Some(list) => {
            let mut seen = HashSet::new();
            let mut resolved = Vec::new();
            for p in list {
                let canonical = validate_path_under_root(root, Path::new(&p))?;
                let s = canonical.to_string_lossy().into_owned();
                if seen.insert(s.clone()) {
                    resolved.push(s);
                }
            }
            resolved
        }
    };

    if target_paths.is_empty() {
        return Err(CommandError::new(
            "library_empty",
            "No repositories available for bulk action.",
        ));
    }

    let guard = bulk_tracker.try_lock()?;
    let bulk_id = next_bulk_id();

    let jobs: Vec<ActionJob> = target_paths
        .iter()
        .enumerate()
        .map(|(idx, repo_id)| ActionJob {
            id: format!("{bulk_id}-job-{}", idx + 1),
            repo_id: repo_id.clone(),
            kind,
            state: ActionState::Queued,
            error_code: None,
            message: None,
            started_at: None,
            finished_at: None,
        })
        .collect();

    let bulk = BulkRun {
        id: bulk_id,
        kind,
        repo_ids: target_paths,
        jobs,
        state: BulkState::Running,
    };

    Ok((bulk, guard))
}

/// Executes a prepared `BulkRun` using a bounded worker pool and emits progress for each job.
pub fn execute_bulk_run<F, E>(
    action_tracker: &ActionTracker,
    root: &Path,
    initial: BulkRun,
    concurrency: usize,
    runner: F,
    on_progress: E,
) -> BulkRun
where
    F: Fn(&Path, &[&str]) -> Result<GitOutput, GitError> + Sync,
    E: Fn(ActionProgressPayload) + Sync,
{
    let worker_count = concurrency.max(1).min(initial.jobs.len().max(1));
    let queue: Mutex<VecDeque<(usize, ActionJob)>> =
        Mutex::new(initial.jobs.iter().cloned().enumerate().collect());
    let results: Mutex<Vec<Option<ActionJob>>> = Mutex::new(vec![None; initial.jobs.len()]);
    let bulk_id = initial.id.clone();

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            scope.spawn(|| loop {
                let next_item = {
                    let mut q = queue.lock().expect("bulk queue poisoned");
                    q.pop_front()
                };
                let Some((idx, queued_job)) = next_item else {
                    break;
                };

                let started_at = now_iso8601();
                let running_job = ActionJob {
                    started_at: Some(started_at.clone()),
                    state: ActionState::Running,
                    ..queued_job.clone()
                };
                on_progress(ActionProgressPayload {
                    bulk_id: Some(bulk_id.clone()),
                    job: running_job,
                });

                let finished_job = match run_action_with_runner(
                    action_tracker,
                    root,
                    Path::new(&queued_job.repo_id),
                    queued_job.kind,
                    &runner,
                ) {
                    Ok(res) => ActionJob {
                        id: queued_job.id,
                        started_at: Some(started_at),
                        ..res.job
                    },
                    Err(cmd_err) => ActionJob {
                        id: queued_job.id,
                        repo_id: queued_job.repo_id,
                        kind: queued_job.kind,
                        state: ActionState::Error,
                        error_code: Some(cmd_err.error.code),
                        message: Some(cmd_err.error.message),
                        started_at: Some(started_at),
                        finished_at: Some(now_iso8601()),
                    },
                };

                on_progress(ActionProgressPayload {
                    bulk_id: Some(bulk_id.clone()),
                    job: finished_job.clone(),
                });

                let mut res_guard = results.lock().expect("bulk results poisoned");
                res_guard[idx] = Some(finished_job);
            });
        }
    });

    let final_jobs = results
        .into_inner()
        .expect("bulk results poisoned")
        .into_iter()
        .zip(initial.jobs)
        .map(|(maybe, fallback)| maybe.unwrap_or(fallback))
        .collect();

    BulkRun {
        id: initial.id,
        kind: initial.kind,
        repo_ids: initial.repo_ids,
        jobs: final_jobs,
        state: BulkState::Done,
    }
}

/// Resolves the library root from prefs and prepares a bulk run.
pub fn prepare_bulk_from_prefs(
    bulk_tracker: &Arc<BulkTracker>,
    prefs_path: &Path,
    kind: ActionKind,
    paths: Option<Vec<String>>,
    confirmed: bool,
) -> Result<(PathBuf, BulkRun, BulkLockGuard), CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);
    let root_str = prefs
        .root_path
        .ok_or_else(|| CommandError::new("root_unset", "No library root folder is configured."))?;
    let root = PathBuf::from(root_str);
    let (bulk, guard) = prepare_bulk_run(bulk_tracker, &root, kind, paths, confirmed)?;
    Ok((root, bulk, guard))
}

/// Runs bulk git commands using system `git`.
pub fn run_git_command(cwd: &Path, args: &[&str]) -> Result<GitOutput, GitError> {
    git::run(cwd, args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::AtomicUsize;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("myplaystore_bulk_{name}_{nanos}"))
    }

    #[test]
    fn rejects_unconfirmed_push_and_allows_confirmed_push() {
        let root = temp_dir("push_confirm");
        fs::create_dir_all(root.join("repo/.git")).unwrap();
        let bulk_tracker = Arc::new(BulkTracker::default());

        let err =
            prepare_bulk_run(&bulk_tracker, &root, ActionKind::Push, None, false).unwrap_err();
        assert_eq!(err.error.code, "validation_failed");

        let (bulk, _guard) =
            prepare_bulk_run(&bulk_tracker, &root, ActionKind::Push, None, true).unwrap();
        assert_eq!(bulk.kind, ActionKind::Push);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn returns_library_empty_when_no_repos() {
        let root = temp_dir("empty");
        fs::create_dir_all(&root).unwrap();
        let bulk_tracker = Arc::new(BulkTracker::default());

        let err =
            prepare_bulk_run(&bulk_tracker, &root, ActionKind::Fetch, None, false).unwrap_err();
        assert_eq!(err.error.code, "library_empty");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_second_bulk_while_first_is_running() {
        let root = temp_dir("busy");
        fs::create_dir_all(root.join("repo/.git")).unwrap();
        let bulk_tracker = Arc::new(BulkTracker::default());

        let (_bulk, _guard) =
            prepare_bulk_run(&bulk_tracker, &root, ActionKind::Fetch, None, false).unwrap();
        let err =
            prepare_bulk_run(&bulk_tracker, &root, ActionKind::Pull, None, false).unwrap_err();
        assert_eq!(err.error.code, "bulk_busy");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn executes_mixed_results_within_concurrency_limit() {
        let root = temp_dir("mixed");
        for i in 0..6 {
            fs::create_dir_all(root.join(format!("repo-{i}/.git"))).unwrap();
        }
        let bulk_tracker = Arc::new(BulkTracker::default());
        let action_tracker = ActionTracker::default();
        let (initial, _guard) =
            prepare_bulk_run(&bulk_tracker, &root, ActionKind::Fetch, None, false).unwrap();

        let in_flight = AtomicUsize::new(0);
        let max_in_flight = AtomicUsize::new(0);
        let progress_events = Mutex::new(Vec::new());

        let done = execute_bulk_run(
            &action_tracker,
            &root,
            initial,
            DEFAULT_BULK_CONCURRENCY,
            |cwd, _| {
                let current = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                max_in_flight.fetch_max(current, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(15));
                in_flight.fetch_sub(1, Ordering::SeqCst);

                if cwd.ends_with("repo-2") {
                    Err(GitError::NonZero {
                        status_code: Some(1),
                        stderr: "fatal: could not read from remote".to_string(),
                    })
                } else {
                    Ok(GitOutput {
                        status_code: Some(0),
                        stdout: String::new(),
                        stderr: String::new(),
                    })
                }
            },
            |ev| {
                progress_events.lock().unwrap().push(ev);
            },
        );

        assert_eq!(done.state, BulkState::Done);
        assert_eq!(done.jobs.len(), 6);
        assert!(max_in_flight.load(Ordering::SeqCst) <= DEFAULT_BULK_CONCURRENCY);

        let ok_count = done
            .jobs
            .iter()
            .filter(|j| j.state == ActionState::Ok)
            .count();
        let err_count = done
            .jobs
            .iter()
            .filter(|j| j.state == ActionState::Error)
            .count();
        assert_eq!(ok_count, 5);
        assert_eq!(err_count, 1);

        // 6 repos * 2 progress events each (running + ok/error) = 12
        assert_eq!(progress_events.lock().unwrap().len(), 12);

        let _ = fs::remove_dir_all(&root);
    }
}
