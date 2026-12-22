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
    /// the welcome was shown
    pub welcomed: bool,
    /// signed in to YouTube Music / Spotify: come back by itself
    pub yt_linked: bool,
    pub spotify_linked: bool,
    /// "youtube" or "spotify": where Search and Library look.
    pub source: String,
    /// Apple Developer (MusicKit) token, if this lamp wasn't built with one.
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
    /// on its side with only the screen showing, and staying there
    pub pocket_side: bool,
    /// the earphone cable
    pub pocket_cable: bool,
    /// where along the edge of the screen the pocket player lives, 0 (top) .. 1
    pub pocket_y: f32,
    /// keep it out of the way while a game or video is full screen
    pub pocket_hide_full: bool,
    /// Library shows every connected service together.
    pub mixed: bool,
    /// a song its own service can't play is found on another one
    pub find_elsewhere: bool,
    pub endless: bool,
    pub room_wall: bool,
    pub room_edge: bool,
    pub room_mode: String,
    pub room_glow: f32,
    /// fewer frames, for laptops and while gaming
    pub easy: bool,
    pub lyric_style: String,
    pub cover_style: String,
    /// "beside", "words", "cover" or "video"
    pub stage: String,
    /// seconds added to a song's lyric timing, by song
    pub nudge: std::collections::HashMap<String, f64>,
    pub rail_small: bool,
    /// x, y, width, height, maximised
    pub window: Option<(f32, f32, f32, f32, bool)>,
    pub tray: bool,
    pub hue_ip: String,
    pub hue_key: String,
    pub hue_on: bool,
    pub name: String,
    pub relay: String,
    pub history: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            volume: 1.0,
            discord_app_id: String::new(),
            discord_on: false,
            island_on: false,
            welcomed: false,
            yt_linked: false,
            spotify_linked: false,
            source: "youtube".into(),
            apple_token: String::new(),
            seen_version: String::new(),
            shelf_look: "vhs".into(),
            pocket_body: "tall".into(),
            pocket_color: "graphite".into(),
            pocket_screen: "now".into(),
            pocket_click: true,
            pocket_side: false,
            pocket_cable: true,
            pocket_y: 0.42,
            pocket_hide_full: true,
            mixed: false,
            find_elsewhere: true,
            endless: true,
            room_wall: true,
            room_edge: true,
            room_mode: "aurora".into(),
            room_glow: 1.0,
            easy: false,
            lyric_style: "rise".into(),
            cover_style: "flow".into(),
            stage: "beside".into(),
            nudge: Default::default(),
            rail_small: false,
            window: None,
            tray: false,
            hue_ip: String::new(),
            hue_key: String::new(),
            hue_on: false,
            name: String::new(),
            relay: String::new(),
            history: true,
        }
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
            // written beside and swapped in, so a crash can't leave half a file
            let tmp = path().with_extension("part");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(tmp, path());
            }
        }
    }
}
