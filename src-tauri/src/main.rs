// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|arg| arg == "--sync-once") {
        let Some(prefs_path) = myplaystore_lib::daemon::default_prefs_path() else {
            eprintln!("MyPlaystore --sync-once: could not resolve preferences path.");
            std::process::exit(1);
        };
        let action_tracker = myplaystore_lib::actions::ActionTracker::default();
        let bulk_tracker = std::sync::Arc::new(myplaystore_lib::bulk::BulkTracker::default());

        match myplaystore_lib::daemon::sync_all_workspaces(
            &prefs_path,
            &action_tracker,
            &bulk_tracker,
        ) {
            Ok(summary) => {
                println!(
                    "MyPlaystore sync complete: {} workspaces, {} ok, {} failed ({})",
                    summary.workspaces_synced,
                    summary.repos_ok,
                    summary.repos_failed,
                    summary.finished_at
                );
                return;
            }
            Err(err) => {
                eprintln!(
                    "MyPlaystore --sync-once failed [{}]: {}",
                    err.error.code, err.error.message
                );
                std::process::exit(1);
            }
        }
    }

    myplaystore_lib::run()
}
