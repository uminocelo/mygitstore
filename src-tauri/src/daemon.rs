use crate::actions::{ActionKind, ActionState, ActionTracker};
use crate::bulk::{
    execute_bulk_run, prepare_bulk_run, run_git_command, BulkTracker, DEFAULT_BULK_CONCURRENCY,
};
use crate::prefs::{load_prefs_from_path, now_iso8601, record_last_sync_in_file, CommandError};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

pub const APP_IDENTIFIER: &str = "com.uminocelo.mygitstore";
pub const LAUNCH_AGENT_LABEL: &str = "com.uminocelo.mygitstore.sync";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyncSummary {
    pub workspaces_synced: usize,
    pub repos_ok: usize,
    pub repos_failed: usize,
    pub finished_at: String,
}

/// Resolves the default `prefs.json` path for headless CLI `--sync-once` runs.
pub fn default_prefs_path() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")?;
        Some(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_IDENTIFIER)
                .join("prefs.json"),
        )
    }

    #[cfg(not(target_os = "macos"))]
    {
        let home = std::env::var_os("HOME")?;
        Some(
            PathBuf::from(home)
                .join(".local")
                .join("share")
                .join(APP_IDENTIFIER)
                .join("prefs.json"),
        )
    }
}

/// Fetches all repositories across all configured workspaces (or `root_path` fallback).
pub fn sync_all_workspaces(
    prefs_path: &Path,
    action_tracker: &ActionTracker,
    bulk_tracker: &Arc<BulkTracker>,
) -> Result<SyncSummary, CommandError> {
    let (prefs, _) = load_prefs_from_path(prefs_path);

    let mut roots: Vec<PathBuf> = prefs
        .workspaces
        .iter()
        .map(|w| PathBuf::from(&w.root_path))
        .collect();
    if roots.is_empty() {
        if let Some(ref root) = prefs.root_path {
            roots.push(PathBuf::from(root));
        }
    }

    let mut workspaces_synced = 0usize;
    let mut repos_ok = 0usize;
    let mut repos_failed = 0usize;

    for root in roots {
        if !root.is_dir() {
            continue;
        }
        let prepared = prepare_bulk_run(bulk_tracker, &root, ActionKind::Fetch, None, false);
        let (initial, _guard) = match prepared {
            Ok(pair) => pair,
            Err(err) if err.error.code == "library_empty" => continue,
            Err(err) => return Err(err),
        };

        let done = execute_bulk_run(
            action_tracker,
            &root,
            initial,
            DEFAULT_BULK_CONCURRENCY,
            run_git_command,
            |_| {},
        );

        workspaces_synced += 1;
        repos_ok += done
            .jobs
            .iter()
            .filter(|j| j.state == ActionState::Ok)
            .count();
        repos_failed += done
            .jobs
            .iter()
            .filter(|j| j.state == ActionState::Error)
            .count();
    }

    let finished_at = now_iso8601();
    let _ = record_last_sync_in_file(prefs_path, &finished_at);

    Ok(SyncSummary {
        workspaces_synced,
        repos_ok,
        repos_failed,
        finished_at,
    })
}

/// Generates a macOS `launchd` property list XML string for periodic `--sync-once` execution.
pub fn generate_launch_agent_plist(
    executable_path: &Path,
    interval_secs: u64,
    log_path: &Path,
) -> String {
    let exe = executable_path.to_string_lossy();
    let log = log_path.to_string_lossy();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{LAUNCH_AGENT_LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
        <string>--sync-once</string>
    </array>
    <key>StartInterval</key>
    <integer>{interval_secs}</integer>
    <key>RunAtLoad</key>
    <false/>
    <key>StandardOutPath</key>
    <string>{log}</string>
    <key>StandardErrorPath</key>
    <string>{log}</string>
</dict>
</plist>
"#
    )
}

#[cfg(target_os = "macos")]
fn launch_agent_plist_path() -> Result<PathBuf, CommandError> {
    let home = std::env::var_os("HOME").ok_or_else(|| {
        CommandError::new("launch_agent_failed", "HOME environment variable is unset.")
    })?;
    Ok(PathBuf::from(home)
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{LAUNCH_AGENT_LABEL}.plist")))
}

#[cfg(target_os = "macos")]
fn sync_log_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    home.join("Library")
        .join("Logs")
        .join("myplaystore-sync.log")
}

/// Installs or removes the macOS `launchd` LaunchAgent for headless background syncing.
pub fn configure_launch_agent(enabled: bool, interval_mins: u64) -> Result<(), CommandError> {
    #[cfg(target_os = "macos")]
    {
        let plist_path = launch_agent_plist_path()?;
        if !enabled {
            if plist_path.exists() {
                let _ = Command::new("launchctl")
                    .args(["unload", "-w"])
                    .arg(&plist_path)
                    .status();
                let _ = fs::remove_file(&plist_path);
            }
            return Ok(());
        }

        let exe = std::env::current_exe().map_err(|err| {
            CommandError::new(
                "launch_agent_failed",
                format!("Could not locate MyPlaystore binary: {err}"),
            )
        })?;
        let interval_secs = interval_mins.max(1) * 60;
        let log_path = sync_log_path();

        if let Some(parent) = plist_path.parent() {
            fs::create_dir_all(parent).map_err(|err| {
                CommandError::new(
                    "launch_agent_failed",
                    format!("Could not create LaunchAgents directory: {err}"),
                )
            })?;
        }
        if let Some(log_parent) = log_path.parent() {
            let _ = fs::create_dir_all(log_parent);
        }

        if plist_path.exists() {
            let _ = Command::new("launchctl")
                .args(["unload", "-w"])
                .arg(&plist_path)
                .status();
        }

        let plist_xml = generate_launch_agent_plist(&exe, interval_secs, &log_path);
        fs::write(&plist_path, plist_xml).map_err(|err| {
            CommandError::new(
                "launch_agent_failed",
                format!("Could not write LaunchAgent plist: {err}"),
            )
        })?;

        let status = Command::new("launchctl")
            .args(["load", "-w"])
            .arg(&plist_path)
            .status()
            .map_err(|err| {
                CommandError::new(
                    "launch_agent_failed",
                    format!("Failed to run launchctl: {err}"),
                )
            })?;

        if !status.success() {
            return Err(CommandError::new(
                "launch_agent_failed",
                "launchctl load failed for MyPlaystore LaunchAgent.",
            ));
        }

        Ok(())
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = (enabled, interval_mins);
        if enabled {
            return Err(CommandError::new(
                "launch_agent_unsupported",
                "Background LaunchAgent scheduling is only supported on macOS.",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::add_workspace_to_file;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("myplaystore_daemon_{name}_{nanos}"))
    }

    #[test]
    fn generates_valid_launch_agent_plist() {
        let xml = generate_launch_agent_plist(
            Path::new("/Applications/MyPlaystore.app/Contents/MacOS/myplaystore"),
            900,
            Path::new("/Users/dev/Library/Logs/myplaystore-sync.log"),
        );
        assert!(xml.contains(LAUNCH_AGENT_LABEL));
        assert!(xml.contains("<string>--sync-once</string>"));
        assert!(xml.contains("<integer>900</integer>"));
    }

    #[test]
    fn sync_all_workspaces_fetches_across_multiple_profiles() {
        let base = temp_dir("sync_all");
        let remote = base.join("remote.git");
        let ws1 = base.join("ws1");
        let ws2 = base.join("ws2");
        fs::create_dir_all(&remote).unwrap();
        fs::create_dir_all(&ws1).unwrap();
        fs::create_dir_all(&ws2).unwrap();

        assert!(Command::new("git")
            .args(["init", "--bare"])
            .current_dir(&remote)
            .status()
            .unwrap()
            .success());

        for target in [ws1.join("repo-a"), ws2.join("repo-b")] {
            assert!(Command::new("git")
                .args([
                    "clone",
                    remote.to_string_lossy().as_ref(),
                    target.to_string_lossy().as_ref(),
                ])
                .status()
                .unwrap()
                .success());
        }

        let prefs_file = base.join("prefs.json");
        add_workspace_to_file(&prefs_file, &ws1.to_string_lossy(), Some("WS1")).unwrap();
        add_workspace_to_file(&prefs_file, &ws2.to_string_lossy(), Some("WS2")).unwrap();

        let action_tracker = ActionTracker::default();
        let bulk_tracker = Arc::new(BulkTracker::default());
        let summary = sync_all_workspaces(&prefs_file, &action_tracker, &bulk_tracker).unwrap();

        assert_eq!(summary.workspaces_synced, 2);
        assert_eq!(summary.repos_ok, 2);
        assert_eq!(summary.repos_failed, 0);

        let (loaded, _) = load_prefs_from_path(&prefs_file);
        assert!(loaded.last_sync_at.is_some());

        let _ = fs::remove_dir_all(&base);
    }
}
