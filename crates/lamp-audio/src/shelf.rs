//! Finds the songs in your folders and reads what they say about themselves. What was read is kept, so only new and
//! changed files are opened the next time.

use crate::player::Song;
use lamp_core::{Service, Track};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use symphonia::core::meta::{MetadataRevision, StandardTagKey, StandardVisualKey};

/// What lamp plays.
pub const KINDS: [&str; 11] = ["mp3", "flac", "m4a", "m4b", "mp4", "aac", "ogg", "oga", "wav", "aiff", "aif"];
const MOST: usize = 50_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileSong {
    pub track: Track,
    /// who the whole album is by, and where in it this one comes
    pub by: String,
    pub disc: u32,
    pub number: u32,
    pub year: Option<u16>,
    /// without anything lost in it: flac, alac, wav, aiff
    pub lossless: bool,
    size: u64,
    changed: u64,
}

impl FileSong {
    #[doc(hidden)]
    pub fn for_test(track: Track, by: &str) -> Self {
        Self { track, by: by.into(), disc: 0, number: 0, year: None, lossless: false, size: 0, changed: 0 }
    }
}

pub fn is_song(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| KINDS.contains(&e.to_lowercase().as_str()))
}

/// Every song in there, folders in folders too.
fn walk(dir: &Path, deep: usize, out: &mut Vec<PathBuf>) {
    let Ok(l) = std::fs::read_dir(dir) else { return };
    let mut l: Vec<_> = l.flatten().collect();
    l.sort_by_key(|e| e.file_name());
    for e in l {
        if out.len() >= MOST {
            return;
        }
        let (p, Ok(kind)) = (e.path(), e.file_type()) else { continue };
        // a link could lead back to where it is
        if kind.is_dir() && deep < 12 && !e.file_name().to_string_lossy().starts_with(['.', '$']) {
            walk(&p, deep + 1, out);
        } else if (kind.is_file() || kind.is_symlink() && p.is_file()) && is_song(&p) {
            out.push(p);
        }
    }
}

/// `keep`: a folder of lamp's own, for what was read and the covers found inside the files.
pub fn scan(folders: &[PathBuf], keep: &Path) -> Vec<FileSong> {
    let _ = std::fs::create_dir_all(keep.join("covers"));
    let index = keep.join("songs.json");
    let old: Vec<FileSong> = std::fs::read(&index).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let known: HashMap<&str, &FileSong> = old.iter().map(|s| (s.track.id.as_str(), s)).collect();
    let mut paths = vec![];
    for f in folders {
        walk(f, 0, &mut paths);
    }
    paths.sort();
    paths.dedup();
    let todo = std::sync::atomic::AtomicUsize::new(0);
    let found = std::sync::Mutex::new(Vec::with_capacity(paths.len()));
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 4) {
            s.spawn(|| loop {
                let i = todo.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(p) = paths.get(i) else { return };
                let Ok(m) = p.metadata() else { continue };
                let changed = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                let id = p.to_string_lossy();
                let song = match known.get(id.as_ref()) {
                    Some(k) if k.size == m.len() && k.changed == changed => Some((*k).clone()),
                    _ => read(p, keep).map(|s| FileSong { size: m.len(), changed, ..s }),
                };
                if let Some(s) = song {
                    found.lock().unwrap().push((i, s));
                }
            });
        }
    });
    let mut out = found.into_inner().unwrap();
    out.sort_by_key(|s| s.0);
    let mut out: Vec<FileSong> = out.into_iter().map(|s| s.1).collect();
    out.sort_by_cached_key(|s| (s.by.is_empty(), s.by.to_lowercase(), s.year, s.track.album.clone().unwrap_or_default().to_lowercase(), s.disc, s.number));
    if out != old {
        if let Ok(b) = serde_json::to_vec(&out) {
            let part = index.with_extension("part");
            if std::fs::write(&part, b).is_ok() {
                let _ = std::fs::rename(part, index);
            }
        }
    }
    out
}
/// What the last look found, without looking.
pub fn kept(keep: &Path) -> Vec<FileSong> {
    std::fs::read(keep.join("songs.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[derive(Default)]
struct Says {
    title: String,
    artist: Vec<String>,
    album: String,
    by: String,
    disc: u32,
    number: u32,
    year: Option<u16>,
    cover: Option<Vec<u8>>,
}
impl Says {
    fn hear(&mut self, r: &MetadataRevision) {
        let first = |s: &str| s.split(['/', ' ']).next().and_then(|n| n.trim().parse().ok()).unwrap_or(0);
        for t in r.tags() {
            // one line, whatever somebody pasted in there
            let v = t.value.to_string().trim_matches('\0').split_whitespace().collect::<Vec<_>>().join(" ");
            if v.is_empty() {
                continue;
            }
            match t.std_key {
                Some(StandardTagKey::TrackTitle) => self.title = v,
                Some(StandardTagKey::Artist) => {
                    for a in v.split([';', '\0']).flat_map(|a| a.split(" / ")).map(|a| a.trim().to_string()) {
                        if !a.is_empty() && !self.artist.contains(&a) {
                            self.artist.push(a);
                        }
                    }
                }
                Some(StandardTagKey::Album) => self.album = v,
                Some(StandardTagKey::AlbumArtist) => self.by = v,
                Some(StandardTagKey::DiscNumber) => self.disc = first(&v),
                Some(StandardTagKey::TrackNumber) => self.number = first(&v),
                Some(StandardTagKey::Date | StandardTagKey::OriginalDate | StandardTagKey::ReleaseDate) if self.year.is_none() => self.year = v.get(..4).and_then(|y| y.parse().ok()).filter(|y| *y > 1000),
                _ => {}
            }
        }
        // the front of it, or whatever there is
        let best = r.visuals().iter().max_by_key(|v| (v.usage == Some(StandardVisualKey::FrontCover), v.data.len()));
        if let Some(v) = best.filter(|v| !v.data.is_empty() && self.cover.is_none()) {
            self.cover = Some(v.data.to_vec());
        }
    }
}

/// Playlist files in your folders (m3u), and the songs they name.
pub fn lists(folders: &[PathBuf]) -> Vec<(PathBuf, Vec<PathBuf>)> {
    fn look(dir: &Path, deep: usize, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let (p, Ok(kind)) = (e.path(), e.file_type()) else { continue };
            if kind.is_dir() && deep < 12 && !e.file_name().to_string_lossy().starts_with(['.', '$']) {
                look(&p, deep + 1, out);
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("m3u") || e.eq_ignore_ascii_case("m3u8")) && out.len() < 500 {
                out.push(p);
            }
        }
    }
    let mut l = vec![];
    folders.iter().for_each(|f| look(f, 0, &mut l));
    l.sort();
    l.dedup();
    l.into_iter()
        .filter_map(|p| {
            let b = std::fs::read(&p).ok()?;
            let dir = p.parent()?.to_path_buf();
            let songs = String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(|l| plain(&dir.join(l.replace('\\', std::path::MAIN_SEPARATOR_STR)))).collect();
            Some((p, songs))
        })
        .collect()
}
/// The same path without `..` in it, the way the folders are walked.
fn plain(p: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop().then_some(())?;
            }
            std::path::Component::CurDir => {}
            c => out.push(c),
        }
    }
    Some(out)
}

/// One file. None when there's no sound in it lamp can play.
pub fn read(p: &Path, keep: &Path) -> Option<FileSong> {
    let mut says = Says::default();
    let song = Song::with(p, |r| says.hear(r)).ok()?;
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if says.title.is_empty() {
        // "03 - Someone - Some Song"
        let s = stem.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['.', '-', '_', ' ']);
        let s = if s.is_empty() { stem.as_str() } else { s };
        match s.split_once(" - ") {
            Some((a, t)) if says.artist.is_empty() => (says.artist, says.title) = (vec![a.trim().into()], t.trim().into()),
            _ => says.title = s.replace('_', " "),
        }
    }
    let cover = match says.cover.take() {
        Some(b) => {
            let mut h = std::hash::DefaultHasher::new();
            b.hash(&mut h);
            let to = keep.join("covers").join(format!("{:016x}", h.finish()));
            if !to.exists() {
                let _ = std::fs::create_dir_all(keep.join("covers"));
                let _ = std::fs::write(&to, b);
            }
            Some(to)
        }
        None => p.parent().and_then(beside),
    };
    let by = if says.by.is_empty() { says.artist.first().cloned().unwrap_or_default() } else { says.by };
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    Some(FileSong {
        track: Track {
            id: p.to_string_lossy().into_owned(),
            service: Service::Files,
            title: says.title,
            artists: says.artist,
            album: Some(says.album).filter(|a| !a.is_empty()),
            duration_ms: song.secs.map(|s| (s * 1000.) as u64),
            artwork: cover.map(|c| format!("file:{}", c.display())),
        },
        by,
        disc: says.disc,
        number: says.number,
        year: says.year,
        lossless: matches!(ext.as_str(), "flac" | "wav" | "aiff" | "aif") || song.alac(),
        size: 0,
        changed: 0,
    })
}
/// The cover people leave next to the songs.
fn beside(dir: &Path) -> Option<PathBuf> {
    ["cover", "folder", "front", "album", "Cover", "Folder", "Front", "AlbumArt"].iter().flat_map(|n| ["jpg", "jpeg", "png"].map(|e| dir.join(format!("{n}.{e}")))).find(|p| p.is_file())
}
/// Lyrics that came with the song: a file of the same name next to it, or inside it.
pub fn lyrics(p: &Path) -> Option<String> {
    for e in ["lrc", "LRC", "txt"] {
        if let Ok(b) = std::fs::read(p.with_extension(e)) {
            let s = String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string();
            if !s.trim().is_empty() {
                return Some(s);
            }
        }
    }
    let mut l = None;
    let _ = Song::with(p, |r| {
        for t in r.tags().iter().filter(|t| t.std_key == Some(StandardTagKey::Lyrics)) {
            l = Some(t.value.to_string()).filter(|s| !s.trim().is_empty());
        }
    });
    l
}
