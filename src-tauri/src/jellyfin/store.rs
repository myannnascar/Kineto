//! Persists server list + active session as JSON in the app config dir.
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerEntry {
    pub url: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub server_url: String,
    pub user_id: String,
    pub username: String,
    pub access_token: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigStore {
    pub servers: Vec<ServerEntry>,
    pub session: Option<Session>,
}

impl ConfigStore {
    fn file(config_dir: &Path) -> std::path::PathBuf {
        config_dir.join("kineto.json")
    }

    pub fn load(config_dir: &Path) -> Self {
        fs::read_to_string(Self::file(config_dir))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, config_dir: &Path) {
        let _ = fs::create_dir_all(config_dir);
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = fs::write(Self::file(config_dir), s);
        }
    }
}
