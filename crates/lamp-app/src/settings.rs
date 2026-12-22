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
    /// Your own Spotify app's Client ID (developer.spotify.com). Empty = Spotify off.
    pub spotify_client_id: String,
    /// "youtube" or "spotify": where Search and Library look.
    pub source: String,
    /// Apple Developer (MusicKit) token for Apple Music. Empty = off.
    pub apple_token: String,
    /// The version whose "what's new" card was dismissed.
    pub seen_version: String,
    /// Records page look: "vhs", "digicam" or "clean".
    pub shelf_look: String,
    /// Pocket player: body, colour, screen; and whether the wheel clicks.
    pub pocket_body: String,
    pub pocket_color: String,
    pub pocket_screen: String,
    pub pocket_click: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { volume: 1.0, discord_app_id: String::new(), discord_on: false, island_on: false, spotify_client_id: String::new(), source: "youtube".into(), apple_token: String::new(), seen_version: String::new(), shelf_look: "vhs".into(), pocket_body: "tall".into(), pocket_color: "graphite".into(), pocket_screen: "now".into(), pocket_click: true }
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
