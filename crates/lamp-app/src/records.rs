//! The record store: lamp-shelf's 3D scene, run on its own thread and shown as frames in lamp's window.

use gpui::RenderImage;
use lamp_core::Track;
use lamp_shelf::{Album, Event, Input, Look, Shelf};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

/// One record: an album made from your songs, or a playlist (its songs load when you touch it).
#[derive(Clone)]
pub struct Rec {
    pub title: String,
    pub artist: String,
    pub art: Option<String>,
    pub tracks: Vec<Track>,
    pub playlist: Option<crate::List>,
    /// its songs couldn't be loaded
    pub failed: bool,
    /// the divider card it stands behind
    pub section: String,
}

pub enum Cmd {
    Albums(Vec<Album>),
    Art { i: usize, bytes: image::RgbaImage, color: [u8; 3] },
    Input(Input),
    /// walk to this one and pick it up
    Open(usize),
    Size(u32, u32),
    Look(Look),
    Playing(bool),
    Deck(Option<usize>),
    Active(bool),
    Accent(u32),
    Beat(f32),
    /// what the clock says, 0..24: it's day or night outside the store's window
    Hour(f32),
    /// the window is behind others
    Behind(bool),
}

#[derive(Clone)]
pub struct Frame {
    pub image: Arc<RenderImage>,
    pub size: (u32, u32),
    pub hovered: Option<usize>,
}

pub struct ShelfThread {
    tx: mpsc::Sender<Cmd>,
    latest: Arc<Mutex<Option<Frame>>>,
    error: Arc<Mutex<Option<String>>>,
}

impl ShelfThread {
    /// `on_frame` is called when a new frame is waiting and the last one has been taken.
    pub fn start(on_event: impl Fn(Event) + Send + 'static, on_frame: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel::<Cmd>();
        let latest: Arc<Mutex<Option<Frame>>> = Arc::default();
        let error: Arc<Mutex<Option<String>>> = Arc::default();
        let (out, err) = (latest.clone(), error.clone());
        let _ = std::thread::Builder::new().name("lamp-shelf".into()).spawn(move || {
            if let Err(e) = run(rx, out, on_event, on_frame) {
                tracing::error!("record shelf: {e:#}");
                *err.lock().unwrap() = Some(format!("{e:#}"));
            }
        });
        Self { tx, latest, error }
    }
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
    /// The newest frame, if there's one we haven't shown yet.
    pub fn take(&self) -> Option<Frame> {
        self.latest.lock().unwrap().take()
    }
    pub fn error(&self) -> Option<String> {
        self.error.lock().unwrap().clone()
    }
}

fn run(rx: mpsc::Receiver<Cmd>, out: Arc<Mutex<Option<Frame>>>, on_event: impl Fn(Event), on_frame: impl Fn()) -> anyhow::Result<()> {
    let mut shelf = Shelf::new(960, 540)?;
    let mut active = false;
    let mut behind = false;
    let mut last = Instant::now();
    loop {
        // asleep while the page is closed; otherwise take whatever is waiting
        let mut next = if active { rx.try_recv().ok() } else { Some(rx.recv()?) };
        while let Some(c) = next {
            match c {
                Cmd::Albums(a) => shelf.set_albums(a),
                Cmd::Art { i, bytes, color } => {
                    shelf.set_color(i, color);
                    shelf.set_art(i, bytes.as_raw(), bytes.width(), bytes.height());
                }
                Cmd::Input(i) => shelf.input(i),
                Cmd::Open(i) => {
                    shelf.input(Input::Show(i));
                    shelf.open(i);
                }
                Cmd::Size(w, h) => shelf.resize(w, h),
                Cmd::Look(l) => shelf.set_look(l),
                Cmd::Playing(p) => shelf.set_playing(p),
                Cmd::Deck(d) => shelf.set_on_deck(d),
                Cmd::Accent(c) => shelf.set_accent(c),
                Cmd::Beat(b) => shelf.set_beat(b),
                Cmd::Hour(h) => shelf.set_hour(h),
                Cmd::Behind(b) => behind = b,
                Cmd::Active(a) => {
                    if a && !active {
                        last = Instant::now();
                        shelf.enter();
                    }
                    active = a;
                }
            }
            next = rx.try_recv().ok();
        }
        if !active {
            continue;
        }
        let t0 = Instant::now();
        let dt = (t0 - last).as_secs_f32();
        last = t0;
        let px = shelf.render(dt)?.to_vec();
        let size = shelf.size();
        for e in shelf.take_events() {
            on_event(e);
        }
        let buf = image::RgbaImage::from_raw(size.0, size.1, px).ok_or_else(|| anyhow::anyhow!("frame size mismatch"))?;
        let image = Arc::new(RenderImage::new(vec![image::Frame::new(buf)]));
        if out.lock().unwrap().replace(Frame { image, size, hovered: shelf.hovered() }).is_none() {
            on_frame();
        }
        // smooth while things move; when it's just the room breathing, a third of that is plenty
        let pace = match (behind, shelf.animating()) {
            (true, _) => 120_000,
            (_, true) => 16_400,
            _ => 45_000,
        };
        if let Some(rest) = Duration::from_micros(pace).checked_sub(t0.elapsed()) {
            std::thread::sleep(rest);
        }
    }
}

/// Songs grouped into albums, in the order they first appear. Songs with no album become singles.
pub fn albums_of<'a>(tracks: impl Iterator<Item = &'a Track>) -> Vec<Rec> {
    let mut out: Vec<Rec> = Vec::new();
    let mut at = std::collections::HashMap::<String, usize>::new();
    for t in tracks {
        let artist = t.artists.first().cloned().unwrap_or_default();
        let title = t.album.clone().filter(|a| !a.trim().is_empty()).unwrap_or_else(|| t.title.clone());
        let key = format!("{}\u{1}{}", title.to_lowercase(), artist.to_lowercase());
        match at.get(&key) {
            Some(&i) => {
                if !out[i].tracks.iter().any(|x| x.id == t.id) {
                    out[i].tracks.push(t.clone());
                }
            }
            None => {
                at.insert(key, out.len());
                out.push(Rec { title, artist, art: t.artwork.clone(), tracks: vec![t.clone()], playlist: None, failed: false, section: String::new() });
            }
        }
    }
    out
}

fn initial(artist: &str) -> char {
    let a = artist.trim();
    let a = a.strip_prefix("The ").or(a.strip_prefix("the ")).unwrap_or(a);
    match a.chars().find(|c| c.is_alphanumeric()) {
        Some(c) if c.is_ascii_digit() => '0',
        Some(c) => c.to_uppercase().next().unwrap_or(c),
        None => '~',
    }
}

/// In a shop's order: albums by artist, then your playlists, with a divider card for every handful of letters.
pub fn shelve(albums: Vec<Rec>, playlists: Vec<Rec>) -> Vec<Rec> {
    let key = |r: &Rec| {
        let c = initial(&r.artist);
        // A to Z first, then everything written another way, then numbers
        (if c.is_ascii_alphabetic() { 0 } else if c.is_alphabetic() { 1 } else { 2 }, r.artist.trim_start_matches("The ").to_lowercase(), r.title.to_lowercase())
    };
    let mut l = albums;
    l.sort_by_cached_key(key);
    let least = (l.len() / 9).clamp(5, 22);
    let mut i = 0;
    while i < l.len() {
        let class = key(&l[i]).0;
        let first = initial(&l[i].artist);
        let mut j = i;
        while j < l.len() && key(&l[j]).0 == class && (j - i < least || (class == 0 && initial(&l[j].artist) == initial(&l[j - 1].artist))) {
            j += 1;
        }
        let last = initial(&l[j - 1].artist);
        let name = match class {
            2 => "0 \u{2013} 9".to_string(),
            _ if first == last => first.to_string(),
            _ => format!("{first} \u{2013} {last}"),
        };
        for r in &mut l[i..j] {
            r.section = name.clone();
        }
        i = j;
    }
    l.extend(playlists.into_iter().map(|mut r| {
        r.section = "playlists".into();
        r
    }));
    l
}

#[cfg(test)]
mod tests {
    use super::*;
    use lamp_core::Service;
    fn t(id: &str, album: Option<&str>) -> Track {
        Track { id: id.into(), service: Service::YouTubeMusic, title: format!("song {id}"), artists: vec!["A".into()], album: album.map(Into::into), duration_ms: None, artwork: None }
    }
    #[test]
    fn stands_in_order() {
        let r = |a: &str| Rec { title: "x".into(), artist: a.into(), art: None, tracks: vec![], playlist: None, failed: false, section: String::new() };
        let l = shelve(["Zola", "The Beatles", "Abba", "2Pac", "فيروز", "Beck"].map(r).to_vec(), vec![r("Playlist")]);
        assert_eq!(l.iter().map(|r| r.artist.as_str()).collect::<Vec<_>>(), ["Abba", "The Beatles", "Beck", "Zola", "فيروز", "2Pac", "Playlist"]);
        assert_eq!((l[0].section.as_str(), l[4].section.as_str(), l[5].section.as_str(), l[6].section.as_str()), ("A \u{2013} Z", "ف", "0 \u{2013} 9", "playlists"));
    }
    #[test]
    fn groups_albums() {
        let l = [t("1", Some("X")), t("2", None), t("3", Some("x")), t("1", Some("X"))];
        let r = albums_of(l.iter());
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].tracks.len(), 2); // same album whatever the case, no duplicates
        assert_eq!(r[1].title, "song 2");
    }
}
