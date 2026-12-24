//! What plays after a song you picked by itself. YouTube Music's radio knows best what goes with a song, so that's
//! where it starts, whoever plays the sound; then it's put in order for you: artists you keep coming back to come
//! sooner, songs you've just had or skipped stay out, and nobody plays twice in a row.

use crate::matching;
use lamp_core::Track;
use std::collections::{HashMap, HashSet};

/// What you like, from every service and everything lamp has played, by `matching::key`.
#[derive(Default)]
pub struct Taste {
    pub liked: HashSet<String>,
    /// how often each artist comes up, in lower case
    pub artists: HashMap<String, f32>,
    /// heard a short while ago, or already lined up
    pub had: HashSet<String>,
    pub skipped: HashSet<String>,
}

fn by(t: &Track) -> String {
    t.artists.first().map(|a| a.to_lowercase()).unwrap_or_default()
}

pub fn order(seed: &Track, radio: Vec<Track>, taste: &Taste) -> Vec<Track> {
    let seed_key = matching::key(seed);
    let mut seen = HashSet::from([seed_key]);
    let mut l: Vec<(f32, Track)> = radio
        .into_iter()
        .filter(|t| {
            let k = matching::key(t);
            // one take of a song is enough, and an hour-long mix isn't a song
            !taste.skipped.contains(&k) && !taste.had.contains(&k) && t.duration_ms.is_none_or(|d| (45_000..780_000).contains(&d)) && seen.insert(k)
        })
        .enumerate()
        .map(|(i, t)| {
            let known = taste.artists.get(&by(&t)).copied().unwrap_or(0.);
            // where the radio put it matters most: that's how well it goes with the song
            (i as f32 - (1. + known).ln().min(3.) * 1.6 - taste.liked.contains(&matching::key(&t)) as u8 as f32 * 3., t)
        })
        .collect();
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Track> = Vec::with_capacity(l.len());
    let mut last = [by(seed), String::new()];
    while !l.is_empty() {
        let i = l.iter().take(12).position(|(_, t)| !last.contains(&by(t))).or_else(|| l.iter().take(12).position(|(_, t)| by(t) != last[0])).unwrap_or(0);
        let t = l.remove(i).1;
        last = [by(&t), std::mem::take(&mut last[0])];
        out.push(t);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(title: &str, artist: &str) -> Track {
        Track { id: title.into(), service: lamp_core::Service::YouTubeMusic, title: title.into(), artists: vec![artist.into()], album: None, duration_ms: Some(200_000), artwork: None }
    }
    #[test]
    fn keeps_the_radio_but_makes_it_yours() {
        let radio = vec![t("Song", "A"), t("Song (Live)", "A"), t("One", "A"), t("Two", "A"), t("Three", "B"), t("Four", "C"), t("Skipped", "D"), t("Five", "E"), t("Six", "F"), t("Seven", "G")];
        let mut taste = Taste::default();
        taste.skipped.insert(matching::key(&t("Skipped", "D")));
        taste.artists.insert("g".into(), 40.);
        let o = order(&t("Song", "A"), radio, &taste);
        let names: Vec<&str> = o.iter().map(|t| t.title.as_str()).collect();
        assert!(!names.contains(&"Song") && !names.contains(&"Song (Live)") && !names.contains(&"Skipped"), "{names:?}");
        assert!(names.iter().position(|n| *n == "Seven") < names.iter().position(|n| *n == "Six"), "{names:?}");
        assert!(o.windows(2).take(4).all(|w| w[0].artists != w[1].artists), "{names:?}");
        assert_eq!(o.len(), 7);
    }
}
