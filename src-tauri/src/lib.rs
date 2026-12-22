pub mod prefs;

use prefs::Prefs;
use tauri::Manager;

/// Returns the persisted app preferences, or defaults with `root_path: null` if unset.
#[tauri::command]
fn get_prefs(app: tauri::AppHandle) -> Result<Prefs, String> {
    let app_dir = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Failed to resolve app data directory: {err}"))?;
    let prefs_path = app_dir.join("prefs.json");
    let (prefs, _warning) = prefs::load_prefs_from_path(&prefs_path);
    Ok(prefs)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![get_prefs])
        .run(tauri::generate_context!())
        .expect("error while running MyPlaystore");
}

#[cfg(test)]
mod tests {
    use super::prefs::{Prefs, PREFS_VERSION};

    #[test]
    fn smoke_default_prefs_has_v1_schema() {
        let prefs = Prefs::default();
        assert_eq!(prefs.version, PREFS_VERSION);
        assert!(prefs.root_path.is_none());
    }
}
