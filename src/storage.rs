//! Pure Rust JSON state persistence (replaces Android DataStore Preferences).

use std::fs;
use std::path::{Path, PathBuf};

use crate::models::PersistedState;

const STATE_FILE_NAME: &str = "oxide_state.json";

pub fn state_file_path(base_dir: &Path) -> PathBuf {
    base_dir.join(STATE_FILE_NAME)
}

pub fn load_state(base_dir: &Path) -> PersistedState {
    let path = state_file_path(base_dir);
    match fs::read_to_string(&path) {
        Ok(content) => serde_json::from_str::<PersistedState>(&content).unwrap_or_else(|e| {
            log::warn!("Failed to parse {}: {e}", path.display());
            PersistedState::default()
        }),
        Err(_) => PersistedState::default(),
    }
}

pub fn save_state(base_dir: &Path, state: &PersistedState) {
    if let Err(e) = fs::create_dir_all(base_dir) {
        log::warn!("Failed to create state directory {}: {e}", base_dir.display());
        return;
    }
    let path = state_file_path(base_dir);
    match serde_json::to_string_pretty(state) {
        Ok(json) => {
            if let Err(e) = fs::write(&path, json) {
                log::warn!("Failed to save {}: {e}", path.display());
            }
        }
        Err(e) => log::warn!("Failed to serialize state: {e}"),
    }
}
