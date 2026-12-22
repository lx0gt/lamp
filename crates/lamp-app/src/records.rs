//! The Records page: lamp-shelf's 3D shelf, run on its own thread and shown as frames in lamp's window.

use gpui::RenderImage;
use lamp_core::{Service, Track};
use lamp_shelf::{Album, Event, Input, Look, Shelf};
use lamp_ytm::PlaylistSummary;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

/// One record: an album made from your songs, or a playlist (its songs load when you touch it).
#[derive(Clone)]
pub struct Rec {
    pub title: String,
    pub artist: String,
    pub art: Option<String>,
    pub tracks: Vec<Track>,
    pub playlist: Option<PlaylistSummary>,
    pub service: Service,
    /// its songs couldn't be loaded
    pub failed: bool,
}

pub enum Cmd {
    Albums(Vec<Album>),
    Art { i: usize, bytes: Vec<u8>, color: [u8; 3] },
    Input(Input),
    Size(u32, u32),
    Look(Look),
    Playing(bool),
    Deck(Option<usize>),
    Active(bool),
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
    pub fn start(on_event: impl Fn(Event) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel::<Cmd>();
        let latest: Arc<Mutex<Option<Frame>>> = Arc::default();
        let error: Arc<Mutex<Option<String>>> = Arc::default();
        let (out, err) = (latest.clone(), error.clone());
        let _ = std::thread::Builder::new().name("lamp-shelf".into()).spawn(move || {
            if let Err(e) = run(rx, out, on_event) {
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

fn run(rx: mpsc::Receiver<Cmd>, out: Arc<Mutex<Option<Frame>>>, on_event: impl Fn(Event)) -> anyhow::Result<()> {
    let mut shelf = Shelf::new(960, 540)?;
    let mut active = false;
    let mut last = Instant::now();
    loop {
        // asleep while the page is closed; otherwise take whatever is waiting
        let mut next = if active { rx.try_recv().ok() } else { Some(rx.recv()?) };
        while let Some(c) = next {
            match c {
                Cmd::Albums(a) => shelf.set_albums(a),
                Cmd::Art { i, bytes, color } => {
                    if let Ok(img) = image::load_from_memory(&bytes) {
                        // covers from video thumbnails are wide: use the middle square
                        let s = img.width().min(img.height());
                        let sq = img.crop_imm((img.width() - s) / 2, (img.height() - s) / 2, s, s).to_rgba8();
                        shelf.set_color(i, color);
                        shelf.set_art(i, sq.as_raw(), s, s);
                    }
                }
                Cmd::Input(i) => shelf.input(i),
                Cmd::Size(w, h) => shelf.resize(w, h),
                Cmd::Look(l) => shelf.set_look(l),
                Cmd::Playing(p) => shelf.set_playing(p),
                Cmd::Deck(d) => shelf.set_on_deck(d),
                Cmd::Active(a) => {
                    if a && !active {
                        last = Instant::now();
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
        *out.lock().unwrap() = Some(Frame { image, size, hovered: shelf.hovered() });
        // 60 frames a second is plenty
        if let Some(rest) = Duration::from_micros(16_400).checked_sub(t0.elapsed()) {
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
                out.push(Rec { title, artist, art: t.artwork.clone(), tracks: vec![t.clone()], playlist: None, service: t.service, failed: false });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(id: &str, album: Option<&str>) -> Track {
        Track { id: id.into(), service: Service::YouTubeMusic, title: format!("song {id}"), artists: vec!["A".into()], album: album.map(Into::into), duration_ms: None, artwork: None }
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
