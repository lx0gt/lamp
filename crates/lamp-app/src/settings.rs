//! lamp's settings, kept in %APPDATA%\midnite lamp\settings.json.

use serde::{Deserialize, Serialize};

/// Everything about how lamp looks, under a name.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Look {
    pub name: String,
    pub covers: String,
    pub words: String,
    pub film: String,
    pub visual: String,
    pub room: String,
    pub glow: f32,
    pub tone: u32,
    /// lyrics, cover, music video, visuals
    pub show: [bool; 4],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub volume: f64,
    pub discord_on: bool,
    pub island_on: bool,
    /// the welcome was shown
    pub welcomed: bool,
    /// signed in to YouTube Music / Spotify: come back by itself
    pub yt_linked: bool,
    pub spotify_linked: bool,
    /// "youtube" or "spotify": where Search and Library look.
    pub source: String,
    pub apple_linked: bool,
    /// where your own songs are
    pub folders: Vec<String>,
    /// The version whose "what's new" card was dismissed.
    pub seen_version: String,
    /// Records page look: "vhs", "digicam" or "clean".
    /// ...or no store at all: just the covers
    pub shelf_list: bool,
    /// Pocket player: body, colour, screen; and whether the wheel clicks.
    /// out where you can see it, or tucked into the edge
    pub pocket_out: bool,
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
    pub endless: bool,
    /// leave out talking and intros when a music video plays as the song
    pub skip_talk: bool,
    /// a song you skip echoes away
    pub echo: bool,
    /// what lights the room: "warm" (the cover, kept warm), "cover" (its true colours) or "plain"
    pub room: String,
    pub room_glow: f32,
    /// fewer frames, for laptops and while gaming
    pub easy: bool,
    pub lyric_style: String,
    /// under the lyrics: "", "meaning" (in this language) or "sound"
    pub under: String,
    /// the line being sung over everything else on the screen: "", "top" or "bottom"
    pub float: String,
    pub under_in: String,
    pub cover_style: String,
    /// what's beside the cover, or over the picture: the words, the music video, the visuals (only full screen)
    pub show_words: bool,
    /// the cover stays on screen next to a video or a visual
    pub show_cover: bool,
    pub show_film: bool,
    pub show_vis: bool,
    /// the music video fills everything behind the rest
    pub film_big: bool,
    /// on the now playing page: the video behind everything, not in a frame
    pub film_behind: bool,
    /// the video now and then on the rave's big screen
    pub film_stage: bool,
    pub edge_light: bool,
    pub clock24: bool,
    /// the picture on its music video: "", "noir", "tint", "polaroid", "film", "vhs", "digicam" or "dream"
    pub film: String,
    /// which visual, "shuffle", or "auto" for one that goes with the song; how long each one stays then, in seconds
    pub visual: String,
    pub visual_secs: u32,
    /// the rave visual goes dark and bursts on the beat
    pub flashes: bool,
    /// the hook on the rave's big screen
    pub sing_along: bool,
    /// how much later the visuals should be, in thousandths of a second: for headphones that play late
    pub sound_late: i32,
    /// the equalizer: on, its bands in dB, and your own presets
    pub eq_on: bool,
    pub eq: [f32; 10],
    pub eq_own: Vec<(String, [f32; 10])>,
    /// highs filled in, 0..1; your headphones made even; a studio, and speakers around you (names from lamp_core::space)
    pub lift: f32,
    pub phones: Option<lamp_core::space::Phones>,
    pub studio: String,
    pub around: String,
    /// the library beside the pages: "lists", "albums" or "artists"; in which order: "" (as in your apps), "opened" or "name"; as covers
    pub lib_show: String,
    pub lib_order: String,
    pub lib_grid: bool,
    /// kept at the top, and when each was last opened
    pub pins: Vec<String>,
    pub opened: std::collections::HashMap<String, u64>,
    /// seconds added to a song's lyric timing, by song
    pub nudge: std::collections::HashMap<String, f64>,
    /// seconds a music video is moved against its song, by video
    pub clip_nudge: std::collections::HashMap<String, f64>,
    /// the colour of buttons and lines, 0 for the song's own
    pub tone: u32,
    pub looks: Vec<Look>,
    /// which of them goes on when an artist plays: their name in small letters, its name
    pub artist_looks: std::collections::HashMap<String, String>,
    /// yours, while an artist's is on
    pub own_look: Option<Look>,
    /// how much closer a music video is, by video
    pub clip_zoom: std::collections::HashMap<String, f32>,
    /// songs you said are slow ones, or aren't, for the rave
    pub slow_ones: std::collections::HashMap<String, bool>,
    /// songs you said to drift to at night, or by day
    pub late_ones: std::collections::HashMap<String, bool>,
    /// what kind of night a song makes of the rave, when lamp had it wrong
    pub nights: std::collections::HashMap<String, String>,
    /// (as it was called before there were more of them)
    #[serde(skip_serializing)]
    pub rock_ones: std::collections::HashMap<String, bool>,
    /// where the beat drops in a song and where it doesn't, says whoever listens: seconds, and which of the two
    pub drops: std::collections::HashMap<String, Vec<(f32, bool)>>,
    /// The build the sliders and marks were set in. From before drops were found exactly, they'd only pull them off again.
    #[serde(default)]
    pub tuned_in: u32,
    /// what was changed about the visuals with the sliders
    pub tune: std::collections::HashMap<String, f32>,
    pub rail_small: bool,
    /// x, y, width, height, maximised
    pub window: Option<(f32, f32, f32, f32, bool)>,
    pub tray: bool,
    /// lamp was only to be opened, not put on this PC
    pub portable: bool,
    /// the phone remote, and the word its address has in it
    pub phone_on: bool,
    pub phone_word: String,
    pub hue: crate::hue::Bridge,
    /// from before lamp kept all of it in one place
    #[serde(skip_serializing)]
    pub hue_ip: String,
    #[serde(skip_serializing)]
    pub hue_key: String,
    pub hue_on: bool,
    /// how bright it gets at most, in percent
    pub hue_bright: u32,
    /// the song on the keyboard, mouse and headset
    pub rgb_on: bool,
    pub name: String,
    /// where YouTube Music says you are
    pub country: String,
    pub relay: String,
    pub history: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            volume: 1.0,
            discord_on: false,
            island_on: false,
            welcomed: false,
            yt_linked: false,
            spotify_linked: false,
            source: "youtube".into(),
            apple_linked: false,
            folders: Vec::new(),
            seen_version: String::new(),
            shelf_list: false,
            pocket_out: true,
            pocket_color: "graphite".into(),
            pocket_screen: "now".into(),
            pocket_click: true,
            pocket_side: false,
            pocket_cable: true,
            pocket_y: 0.42,
            pocket_hide_full: true,
            mixed: false,
            endless: true,
            skip_talk: true,
            echo: true,
            room: "warm".into(),
            room_glow: 1.0,
            easy: false,
            lyric_style: "rise".into(),
            under: String::new(),
            float: String::new(),
            under_in: "en".into(),
            cover_style: "flow".into(),
            show_words: true,
            show_cover: false,
            show_film: false,
            show_vis: false,
            film_big: false,
            film_behind: true,
            film_stage: true,
            edge_light: true,
            clock24: false,
            film: String::new(),
            visual: "auto".into(),
            visual_secs: 25,
            flashes: true,
            sing_along: true,
            sound_late: 0,
            eq_on: false,
            eq: [0.; 10],
            eq_own: Vec::new(),
            lift: 0.,
            phones: None,
            studio: String::new(),
            around: String::new(),
            lib_show: "lists".into(),
            lib_order: String::new(),
            lib_grid: false,
            pins: Vec::new(),
            opened: Default::default(),
            nudge: Default::default(),
            clip_nudge: Default::default(),
            clip_zoom: Default::default(),
            tone: 0,
            looks: vec![],
            artist_looks: Default::default(),
            own_look: None,
            slow_ones: Default::default(),
            late_ones: Default::default(),
            nights: Default::default(),
            rock_ones: Default::default(),
            drops: Default::default(),
            tuned_in: TUNED,
            tune: Default::default(),
            rail_small: false,
            window: None,
            tray: false,
            portable: false,
            phone_on: false,
            phone_word: String::new(),
            hue: Default::default(),
            hue_ip: String::new(),
            hue_key: String::new(),
            hue_on: false,
            hue_bright: 80,
            rgb_on: false,
            name: String::new(),
            country: String::new(),
            relay: String::new(),
            history: true,
        }
    }
}

fn path() -> std::path::PathBuf {
    lamp_ytm::YouTubeMusic::default_storage_dir().with_file_name("settings.json")
}

const TUNED: u32 = 82;
impl Settings {
    pub fn load() -> Self {
        let mut s = std::fs::read_to_string(path()).ok().map(|s| Self::read(&s)).unwrap_or_default();
        s.fresh_sliders();
        for (k, rock) in std::mem::take(&mut s.rock_ones) {
            s.nights.entry(k).or_insert(if rock { "rock" } else { "rave" }.into());
        }
        let (ip, key) = (std::mem::take(&mut s.hue_ip), std::mem::take(&mut s.hue_key));
        if s.hue.user.is_empty() && !key.is_empty() {
            (s.hue.ip, s.hue.user) = (ip, key);
        }
        // closed while an artist's look was on
        if let Some(l) = s.own_look.take() {
            s.put_on(l);
        }
        s
    }
    fn fresh_sliders(&mut self) {
        if self.tuned_in < TUNED {
            self.tuned_in = TUNED;
            self.tune.clear();
            self.drops.clear();
        }
    }
    pub fn put_on(&mut self, l: Look) {
        (self.cover_style, self.lyric_style, self.film, self.visual, self.room, self.room_glow, self.tone) = (l.covers, l.words, l.film, l.visual, l.room, l.glow, l.tone);
        [self.show_words, self.show_cover, self.show_film, self.show_vis] = l.show;
    }
    /// One setting that can't be read goes back to normal. The rest stay as they were.
    fn read(s: &str) -> Self {
        if let Ok(all) = serde_json::from_str(s) {
            return all;
        }
        let mut good = serde_json::Map::new();
        if let Ok(serde_json::Value::Object(m)) = serde_json::from_str(s) {
            for (k, v) in m {
                let one = serde_json::Map::from_iter([(k.clone(), v.clone())]);
                match serde_json::from_value::<Self>(one.into()) {
                    Ok(_) => drop(good.insert(k, v)),
                    Err(e) => tracing::warn!("setting {k} couldn't be read: {e}"),
                }
            }
        }
        serde_json::from_value(good.into()).unwrap_or_default()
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_bad_setting_costs_only_itself() {
        let s = Settings::read(r#"{"name":"sultan","volume":"loud","visual_secs":25.5,"spotify_linked":true}"#);
        assert_eq!(s.name, "sultan");
        assert!(s.spotify_linked);
        assert_eq!(s.volume, Settings::default().volume);
        assert_eq!(s.visual_secs, Settings::default().visual_secs);
    }
    #[test]
    fn old_sliders_go_once() {
        let mut s = Settings::read(r#"{"tune":{"shift":-290.0},"drops":{"a":[[69.5,false]]}}"#);
        s.fresh_sliders();
        assert!(s.tune.is_empty() && s.drops.is_empty());
        s.tune.insert("shift".into(), 10.);
        let mut s = Settings::read(&serde_json::to_string(&s).unwrap());
        s.fresh_sliders();
        assert_eq!(s.tune.len(), 1);
        assert_eq!(Settings::default().tuned_in, TUNED);
    }
}
