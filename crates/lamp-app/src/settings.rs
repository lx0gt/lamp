//! lamp's settings, kept in %APPDATA%\midnite lamp\settings.json.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub volume: f64,
    /// Your own Discord application's ID (discord.com/developers/applications). Empty = off.
    pub discord_app_id: String,
    pub discord_on: bool,
    pub island_on: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { volume: 1.0, discord_app_id: String::new(), discord_on: false, island_on: false }
    }
}

fn path() -> std::path::PathBuf {
    lamp_ytm::YouTubeMusic::default_storage_dir().with_file_name("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        std::fs::read_to_string(path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path(), s);
        }
    }
}
