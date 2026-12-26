//! lamp's player model, shared by every part of the app.
//!
//! Each music service (YouTube Music, Spotify, Apple Music) implements [`Source`]. The UI only ever talks to
//! `Source`, `Track` and `Queue`, so it never needs to know which service a song came from.

pub mod mood;
pub mod night;
pub mod sound;
pub mod space;
pub mod drums;
pub mod fine;
pub mod grid;
pub mod keys;
pub mod shape;
pub mod tempo;
pub mod voice;
pub mod words;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// Which service a track belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Service {
    YouTubeMusic,
    Spotify,
    AppleMusic,
    /// songs that are files on this computer
    Files,
}

impl Service {
    pub fn name(self) -> &'static str {
        match self {
            Service::YouTubeMusic => "YouTube Music",
            Service::Spotify => "Spotify",
            Service::AppleMusic => "Apple Music",
            Service::Files => "This PC",
        }
    }
}

/// One song, as lamp shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// The service's own id for the song (a video id on YouTube Music, a track id on Spotify, ...).
    pub id: String,
    pub service: Service,
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u64>,
    /// The largest cover picture the service offers.
    pub artwork: Option<String>,
}

impl Track {
    /// "Artist A, Artist B", as shown under the title.
    pub fn artist_line(&self) -> String {
        self.artists.join(", ")
    }
}

/// An album or single, as a card.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Album {
    pub name: String,
    pub artist: String,
    pub artwork: Option<String>,
    pub year: Option<u16>,
    pub single: bool,
}
/// What an artist's page shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Artist {
    pub name: String,
    pub artwork: Option<String>,
    pub tracks: Vec<Track>,
    pub albums: Vec<Album>,
}

/// Where the audio for a track comes from.
/// Something on a [`Shelf`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Card {
    /// `wide`: its picture is a video's, 16:9. `sub`: what the service says under it.
    Song { track: Track, wide: bool, sub: String },
    List { id: String, name: String, sub: String, artwork: Option<String> },
    Album { album: Album, sub: String },
    Artist { name: String, sub: String, artwork: Option<String> },
}
/// A row of Home, as a service put it together for you.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shelf {
    pub title: String,
    /// a few words over the title, or nothing
    pub over: String,
    pub from: Service,
    /// a list of songs to read, not pictures to look at
    pub songs: bool,
    pub cards: Vec<Card>,
}

#[derive(Debug, Clone)]
pub enum Stream {
    /// An encoded file at a URL that lamp-audio fetches and decodes (YouTube Music).
    Url {
        url: String,
        /// e.g. `audio/mp4; codecs="mp4a.40.2"`
        mime: Option<String>,
        /// Loudness relative to the service's target, for volume levelling.
        loudness_db: Option<f32>,
    },
    /// The service plays the audio itself (librespot for Spotify, MusicKit for Apple Music);
    /// lamp only sends it commands.
    Managed,
}

/// Everything a music service has to provide.
#[async_trait]
pub trait Source: Send + Sync {
    fn service(&self) -> Service;
    async fn search_tracks(&self, query: &str) -> anyhow::Result<Vec<Track>>;
    async fn stream(&self, track: &Track) -> anyhow::Result<Stream>;
    /// An endless mix that starts from this track ("radio").
    async fn mix(&self, track: &Track) -> anyhow::Result<Vec<Track>>;
}

/// What the player is doing right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayState {
    #[default]
    Stopped,
    Loading,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

/// The play queue: a list of tracks and the one that is playing.
#[derive(Debug, Clone, Default)]
pub struct Queue {
    tracks: Vec<Track>,
    current: Option<usize>,
    pub repeat: Repeat,
}

impl Queue {
    pub fn new(tracks: Vec<Track>) -> Self {
        let current = if tracks.is_empty() { None } else { Some(0) };
        Self { tracks, current, repeat: Repeat::Off }
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// To fill in what wasn't known about a song yet. Its place and its id stay.
    pub fn each_mut(&mut self) -> impl Iterator<Item = &mut Track> {
        self.tracks.iter_mut()
    }

    pub fn current(&self) -> Option<&Track> {
        self.current.and_then(|i| self.tracks.get(i))
    }

    pub fn current_index(&self) -> Option<usize> {
        self.current
    }

    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    /// The song that follows this one if nobody presses anything.
    pub fn upcoming(&self) -> Option<&Track> {
        let i = self.current?;
        match self.repeat {
            Repeat::One => None,
            Repeat::All if i + 1 >= self.tracks.len() => self.tracks.first(),
            _ => self.tracks.get(i + 1),
        }
    }

    /// Jump straight to a song in the queue.
    pub fn jump(&mut self, index: usize) -> Option<&Track> {
        if index < self.tracks.len() {
            self.current = Some(index);
        }
        self.current()
    }

    /// Add to the end (an endless mix keeps calling this).
    pub fn extend(&mut self, more: impl IntoIterator<Item = Track>) {
        self.tracks.extend(more);
        if self.current.is_none() && !self.tracks.is_empty() {
            self.current = Some(0);
        }
    }

    /// Play this one next, right after the current song.
    pub fn play_next(&mut self, track: Track) {
        let at = self.current.map_or(0, |i| i + 1);
        self.tracks.insert(at, track);
        if self.current.is_none() {
            self.current = Some(0);
        }
    }

    /// Move to the next song. `ended` is true when the song finished by itself, so "repeat one" replays it;
    /// pressing next always moves on.
    pub fn advance(&mut self, ended: bool) -> Option<&Track> {
        let i = self.current?;
        if ended && self.repeat == Repeat::One {
            return self.current();
        }
        self.current = if i + 1 < self.tracks.len() {
            Some(i + 1)
        } else if self.repeat != Repeat::Off {
            Some(0)
        } else {
            None
        };
        self.current()
    }

    pub fn back(&mut self) -> Option<&Track> {
        let i = self.current?;
        self.current = Some(i.saturating_sub(1));
        self.current()
    }

    /// Shuffle everything after the current song, so what is playing keeps playing.
    pub fn shuffle(&mut self) {
        use rand::seq::SliceRandom;
        let from = self.current.map_or(0, |i| i + 1);
        if from < self.tracks.len() {
            self.tracks[from..].shuffle(&mut rand::rng());
        }
    }

    pub fn insert(&mut self, index: usize, track: Track) {
        let at = index.min(self.tracks.len());
        self.tracks.insert(at, track);
        self.current = match self.current {
            Some(c) if at <= c => Some(c + 1),
            None => Some(0),
            c => c,
        };
    }

    /// Drag a song from one place to another; what's playing keeps playing.
    pub fn move_to(&mut self, from: usize, to: usize) {
        if from >= self.tracks.len() || to >= self.tracks.len() || from == to {
            return;
        }
        let t = self.tracks.remove(from);
        self.tracks.insert(to, t);
        self.current = self.current.map(|c| match c {
            c if c == from => to,
            c if from < c && to >= c => c - 1,
            c if from > c && to <= c => c + 1,
            c => c,
        });
    }

    /// Forget everything after the current song.
    pub fn clear_upcoming(&mut self) {
        let n = self.current.map_or(0, |c| c + 1);
        self.tracks.truncate(n);
    }

    pub fn remove(&mut self, index: usize) {
        if index >= self.tracks.len() {
            return;
        }
        self.tracks.remove(index);
        self.current = match self.current {
            _ if self.tracks.is_empty() => None,
            Some(c) if index < c => Some(c - 1),
            Some(c) if c >= self.tracks.len() => Some(self.tracks.len() - 1),
            other => other,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str) -> Track {
        Track {
            id: id.into(),
            service: Service::YouTubeMusic,
            title: id.into(),
            artists: vec![],
            album: None,
            duration_ms: None,
            artwork: None,
        }
    }

    #[test]
    fn advance_and_repeat() {
        let mut q = Queue::new(vec![t("a"), t("b")]);
        assert_eq!(q.advance(true).unwrap().id, "b");
        assert!(q.advance(true).is_none());
        let mut q = Queue::new(vec![t("a"), t("b")]);
        q.repeat = Repeat::One;
        assert_eq!(q.advance(true).unwrap().id, "a");
        assert_eq!(q.advance(false).unwrap().id, "b");
        q.repeat = Repeat::All;
        assert_eq!(q.advance(false).unwrap().id, "a");
    }

    #[test]
    fn play_next_and_remove() {
        let mut q = Queue::new(vec![t("a"), t("c")]);
        q.play_next(t("b"));
        assert_eq!(q.tracks().iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        q.jump(2);
        q.remove(0);
        assert_eq!(q.current().unwrap().id, "c");
        q.remove(1);
        assert_eq!(q.current().unwrap().id, "b");
    }

    #[test]
    fn moving_keeps_the_song() {
        for (from, to) in [(0, 3), (3, 0), (2, 0), (2, 4), (4, 2), (1, 1)] {
            let mut q = Queue::new((0..5).map(|i| t(&i.to_string())).collect());
            q.jump(2);
            q.move_to(from, to);
            assert_eq!(q.current().unwrap().id, "2", "{from} -> {to}");
            assert_eq!(q.tracks()[to].id, from.to_string());
        }
        let mut q = Queue::new(vec![t("a")]);
        q.insert(0, t("b"));
        assert_eq!(q.current().unwrap().id, "a");
    }

    #[test]
    fn shuffle_keeps_current() {
        let mut q = Queue::new((0..20).map(|i| t(&i.to_string())).collect());
        q.jump(5);
        q.shuffle();
        assert_eq!(q.current().unwrap().id, "5");
        assert_eq!(q.len(), 20);
    }
}
