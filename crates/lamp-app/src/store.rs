//! What lamp keeps on this PC: covers and lists it has already fetched (so it opens at once), what you've played
//! (for your stats), and playlists made inside lamp. Nothing here leaves the computer.

use lamp_core::Track;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::PathBuf;

pub fn dir() -> PathBuf {
    let d = lamp_ytm::YouTubeMusic::default_storage_dir().parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let _ = std::fs::create_dir_all(d.join("cache"));
    d
}
fn hash(s: &str) -> String {
    // FNV-1a, twice with different seeds: plenty for file names
    let f = |seed: u64| s.bytes().fold(seed, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{:016x}{:016x}", f(0xcbf29ce484222325), f(0x84222325cbf29ce4))
}
fn cache_path(kind: &str, key: &str) -> PathBuf {
    dir().join("cache").join(format!("{kind}-{}", hash(key)))
}

pub fn get_bytes(kind: &str, key: &str) -> Option<Vec<u8>> {
    std::fs::read(cache_path(kind, key)).ok()
}
pub fn put_bytes(kind: &str, key: &str, b: &[u8]) {
    let p = cache_path(kind, key);
    let tmp = p.with_extension("part");
    if std::fs::write(&tmp, b).is_ok() {
        let _ = std::fs::rename(tmp, p);
    }
}
/// `max_age` in hours.
pub fn get<T: DeserializeOwned>(kind: &str, key: &str, max_age: u64) -> Option<T> {
    let p = cache_path(kind, key);
    let age = p.metadata().ok()?.modified().ok()?.elapsed().unwrap_or_default();
    (age.as_secs() < max_age * 3600).then(|| std::fs::read(p).ok()).flatten().and_then(|b| serde_json::from_slice(&b).ok())
}
pub fn put<T: Serialize>(kind: &str, key: &str, v: &T) {
    if let Ok(b) = serde_json::to_vec(v) {
        put_bytes(kind, key, &b);
    }
}

/// Keep the cache under `limit` bytes: the files untouched longest go first. Runs on a blocking thread.
pub fn tidy(limit: u64) {
    let Ok(rd) = std::fs::read_dir(dir().join("cache")) else { return };
    let mut files: Vec<_> = rd.flatten().filter_map(|e| e.metadata().ok().map(|m| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path()))).collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, len, p) in files {
        if total <= limit {
            break;
        }
        if std::fs::remove_file(p).is_ok() {
            total -= len;
        }
    }
}

// ---------- history ----------

#[derive(Clone, Serialize, Deserialize)]
pub struct Play {
    /// unix seconds
    pub at: i64,
    pub secs: u32,
    pub track: Track,
}

pub fn add_play(p: &Play) {
    use std::io::Write;
    if let (Ok(line), Ok(mut f)) = (serde_json::to_string(p), std::fs::OpenOptions::new().create(true).append(true).open(dir().join("history.jsonl"))) {
        let _ = writeln!(f, "{line}");
    }
}
pub fn plays() -> Vec<Play> {
    std::fs::read_to_string(dir().join("history.jsonl")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// The numbers behind the "your lamp" page.
#[derive(Default, Clone)]
pub struct Stats {
    pub plays: usize,
    pub minutes: u64,
    pub days: usize,
    /// days in a row, up to today
    pub streak: usize,
    pub songs: Vec<(Track, usize)>,
    pub artists: Vec<(String, usize, Option<String>)>,
    /// how many different artists, beyond the ones listed
    pub people: usize,
    /// plays in each hour of the day
    pub hours: [usize; 24],
}

pub fn stats(plays: &[Play], now: chrono::DateTime<chrono::Local>, since: i64) -> Stats {
    use chrono::{Datelike, TimeZone, Timelike};
    use std::collections::{BTreeSet, HashMap};
    let mut s = Stats::default();
    let mut songs: HashMap<String, (Track, usize)> = HashMap::new();
    let mut artists: HashMap<String, (String, usize, Option<String>)> = HashMap::new();
    let mut days = BTreeSet::new();
    let mut secs = 0u64;
    for p in plays.iter().filter(|p| p.at >= since) {
        s.plays += 1;
        secs += p.secs as u64;
        if let Some(t) = chrono::Local.timestamp_opt(p.at, 0).single() {
            s.hours[t.hour() as usize] += 1;
            days.insert(t.num_days_from_ce());
        }
        songs.entry(crate::matching::key(&p.track)).or_insert_with(|| (p.track.clone(), 0)).1 += 1;
        if let Some(a) = p.track.artists.first() {
            let e = artists.entry(a.to_lowercase()).or_insert_with(|| (a.clone(), 0, p.track.artwork.clone()));
            e.1 += 1;
        }
    }
    s.minutes = secs / 60;
    s.days = days.len();
    let mut d = now.num_days_from_ce();
    if !days.contains(&d) {
        d -= 1; // today isn't over yet
    }
    while days.contains(&d) {
        s.streak += 1;
        d -= 1;
    }
    s.songs = songs.into_values().collect();
    s.songs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.title.cmp(&b.0.title)));
    s.songs.truncate(50);
    s.artists = artists.into_values().collect();
    s.artists.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    s.people = s.artists.len();
    s.artists.truncate(20);
    s
}

// ---------- favourites kept in lamp ----------

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Favs {
    /// kept here, newest first
    pub add: Vec<Track>,
    /// liked on a service, but let go of here (see `matching::key`)
    pub hide: Vec<String>,
    /// when a song was liked, in thousandths since 1970 (see `matching::by_date`)
    #[serde(default)]
    pub when: std::collections::HashMap<String, i64>,
}
pub fn favs() -> Favs {
    std::fs::read(dir().join("favourites.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
pub fn save_favs(f: &Favs) {
    if let Ok(b) = serde_json::to_vec(f) {
        let tmp = dir().join("favourites.part");
        if std::fs::write(&tmp, b).is_ok() {
            let _ = std::fs::rename(tmp, dir().join("favourites.json"));
        }
    }
}

// ---------- lamp's own playlists ----------

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct OwnList {
    pub id: String,
    pub name: String,
    pub tracks: Vec<Track>,
}
pub fn own_lists() -> Vec<OwnList> {
    std::fs::read(dir().join("playlists.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
pub fn save_own_lists(l: &[OwnList]) {
    if let Ok(b) = serde_json::to_vec_pretty(l) {
        let tmp = dir().join("playlists.part");
        if std::fs::write(&tmp, b).is_ok() {
            let _ = std::fs::rename(tmp, dir().join("playlists.json"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    #[test]
    fn counts_and_streaks() {
        let t = |title: &str, artist: &str| Track { id: title.into(), service: lamp_core::Service::Spotify, title: title.into(), artists: vec![artist.into()], album: None, duration_ms: None, artwork: None };
        let now = chrono::Local.with_ymd_and_hms(2026, 12, 22, 21, 0, 0).unwrap();
        let day = 86400;
        let at = now.timestamp();
        let plays = vec![
            Play { at: at - day * 3, secs: 60, track: t("A", "X") },
            Play { at: at - day, secs: 120, track: t("A", "x") },
            Play { at, secs: 180, track: t("B", "Y") },
        ];
        let s = stats(&plays, now, 0);
        assert_eq!((s.plays, s.minutes, s.days, s.streak), (3, 6, 3, 2));
        assert_eq!(s.songs[0].1, 2);
        assert_eq!(s.artists[0].1, 2); // X and x are one artist
        assert_eq!(stats(&plays, now, at - 10).plays, 1);
    }
}
