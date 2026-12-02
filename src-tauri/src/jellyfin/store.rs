//! Persists server list + active session as JSON in the app config dir.
//! M4-2: the access token never touches the JSON — it goes to the OS secret
//! vault (`crate::platform::credential_*`, Windows Credential Manager). Old
//! configs that still hold a token are migrated on the next save.
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerEntry {
    pub url: String,
    pub name: String,
    /// Last username used on this server (prefill for the edit/login form).
    /// Password/token never live here — those go to the OS vault only.
    #[serde(default)]
    pub username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub server_url: String,
    pub user_id: String,
    pub username: String,
    /// In memory always filled; on disk always empty (stored in the vault).
    pub access_token: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigStore {
    pub servers: Vec<ServerEntry>,
    pub session: Option<Session>,
    /// Stable Jellyfin DeviceId (M4-1). Generated once on first launch and
    /// reused forever — a random one per start used to pile up a new device /
    /// session entry on the server every time.
    #[serde(default)]
    pub device_id: String,
    /// M4.5-4: accept self-signed TLS certs (连接页勾选框，持久化）。
    #[serde(default)]
    pub insecure_tls: bool,
    /// 用户 2026-11-24：上次选择的播放倍速（重启软件后沿用）。
    /// 0 = 未设置过（视为 1.0）；mpv 的 speed 只在实例存活期跨 loadfile 保留。
    #[serde(default)]
    pub speed: f64,
    /// M4.6：AMD 补帧（AMF FRC，mpv amf_frc 滤镜）开关持久化。
    #[serde(default)]
    pub frc: bool,
    /// M4.6d：补帧低置信场景策略："blend"=帧混合（顺滑，运动处可糊）/
    /// "repeat"=重复帧（锐利，低置信处卡顿）。空串视为 blend。
    #[serde(default)]
    pub frc_mode: String,
}

/// Vault key for one server's token (pub: 切换/删除服务器命令也要用它)。
pub fn token_target(server_url: &str) -> String {
    format!("kineto:jellyfin:{server_url}")
}

impl ConfigStore {
    fn file(config_dir: &Path) -> std::path::PathBuf {
        config_dir.join("kineto.json")
    }

    pub fn load(config_dir: &Path) -> Self {
        let mut c: Self = fs::read_to_string(Self::file(config_dir))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        // Token lives in the vault; a token found in the file is legacy and is
        // pushed out by the next `save`.
        if let Some(s) = &mut c.session {
            if s.access_token.is_empty() {
                if let Some(secret) = crate::platform::credential_load(&token_target(&s.server_url))
                {
                    s.access_token = secret;
                }
            }
        }
        c
    }

    pub fn save(&self, config_dir: &Path) {
        let _ = fs::create_dir_all(config_dir);
        let mut out = self.clone();
        if let Some(s) = &mut out.session {
            if !s.access_token.is_empty() {
                if crate::platform::credential_store(
                    &token_target(&s.server_url),
                    &s.username,
                    &s.access_token,
                ) {
                    s.access_token = String::new();
                }
                // No vault on this platform -> keep the JSON fallback so the
                // user does not have to log in on every start.
            }
        }
        if let Ok(s) = serde_json::to_string_pretty(&out) {
            let _ = fs::write(Self::file(config_dir), s);
        }
    }

    /// Logout: drop the vault entry too (M4-2).
    pub fn clear_session(&mut self) {
        if let Some(s) = &self.session {
            crate::platform::credential_delete(&token_target(&s.server_url));
        }
        self.session = None;
    }
}
