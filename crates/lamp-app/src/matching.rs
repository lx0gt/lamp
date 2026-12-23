//! Finding the same song on another service.

use lamp_core::Track;

/// A title without the parts services disagree about: "(feat. …)", "[Official Video]", "- 2011 Remaster".
fn core_title(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let cut = [" - ", " feat", " ft.", " ft "].iter().filter_map(|p| out.to_lowercase().find(p)).filter(|&i| i > 0).min();
    if let Some(i) = cut {
        if out.is_char_boundary(i) {
            out.truncate(i);
        }
    }
    let t: String = out.to_lowercase().chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.is_empty() { s.to_lowercase() } else { t }
}

/// The same for the same song, whatever service it came from.
pub fn key(t: &Track) -> String {
    format!("{}\u{1}{}", core_title(&t.title), t.artists.first().map(|a| a.to_lowercase()).unwrap_or_default())
}

const VERSIONS: [&str; 9] = ["live", "remix", "sped up", "slowed", "karaoke", "instrumental", "cover", "acoustic", "nightcore"];

/// Like [`key`], but a live version, a remix or a cover is its own song.
pub fn version(t: &Track) -> String {
    let title = t.title.to_lowercase();
    let v: Vec<&str> = VERSIONS.into_iter().filter(|w| title.split(|c: char| !c.is_alphanumeric() && c != ' ').any(|p| p.split_whitespace().collect::<Vec<_>>().join(" ").contains(w)) && title.contains(['(', '[', '-'])).collect();
    format!("{}\u{1}{}", key(t), v.join(" "))
}

/// Every word of a song's title is in the video's title.
pub fn same_title(song: &str, video: &str) -> bool {
    let have = video.to_lowercase();
    let have: Vec<&str> = have.split(|c: char| !c.is_alphanumeric()).collect();
    core_title(song).split_whitespace().all(|w| have.contains(&w) || have.concat().contains(w))
}

/// 0..1: how sure we are that `b` is the song `a`. Versions (live, remix, sped up…) must agree.
pub fn score(a: &Track, b: &Track) -> f32 {
    let words = |s: &str| s.split_whitespace().map(String::from).collect::<std::collections::HashSet<_>>();
    let (x, y) = (words(&core_title(&a.title)), words(&core_title(&b.title)));
    let title = x.intersection(&y).count() as f32 / x.union(&y).count().max(1) as f32;
    let (aa, ba) = (a.artist_line().to_lowercase(), b.artist_line().to_lowercase());
    let artist = a.artists.iter().any(|n| ba.contains(&n.to_lowercase())) || b.artists.iter().any(|n| !n.is_empty() && aa.contains(&n.to_lowercase()));
    let time = match (a.duration_ms, b.duration_ms) {
        (Some(p), Some(q)) => 1. - (p.abs_diff(q) as f32 / 1000. / 12.).min(1.),
        _ => 0.5,
    };
    let (la, lb) = (a.title.to_lowercase(), b.title.to_lowercase());
    let odd = VERSIONS.iter().filter(|w| la.contains(**w) != lb.contains(**w)).count();
    (title * 0.5 + artist as u8 as f32 * 0.3 + time * 0.2 - 0.25 * odd as f32).clamp(0., 1.)
}

/// The best match in a list of search results, if any is good enough to play in its place.
pub fn best<'a>(want: &Track, found: &'a [Track]) -> Option<&'a Track> {
    found.iter().map(|t| (score(want, t), t)).filter(|(s, _)| *s >= 0.6).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, t)| t)
}

/// Many libraries in one: taken in turns so no service buries the others, each song once.
pub fn merge(lists: Vec<Vec<Track>>) -> Vec<Track> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    let mut its: Vec<_> = lists.into_iter().map(|l| l.into_iter()).collect();
    loop {
        let mut any = false;
        for it in &mut its {
            if let Some(t) = it.next() {
                any = true;
                if seen.insert(key(&t)) {
                    out.push(t);
                }
            }
        }
        if !any {
            return out;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lamp_core::Service::*;
    fn t(title: &str, artist: &str, secs: u64) -> Track {
        Track { id: title.into(), service: Spotify, title: title.into(), artists: vec![artist.into()], album: None, duration_ms: Some(secs * 1000), artwork: None }
    }
    #[test]
    fn finds_the_right_version() {
        let want = t("Midnight City", "M83", 244);
        let found = [t("Midnight City (Live)", "M83", 290), t("Midnight City (Official Video)", "M83", 243), t("City", "Other", 244), t("Midnight City (sped up)", "M83", 190)];
        assert_eq!(best(&want, &found).unwrap().title, "Midnight City (Official Video)");
        assert!(best(&t("Nothing Like It", "Nobody", 200), &found).is_none());
        // asking for the live version finds the live version
        assert_eq!(best(&t("Midnight City - Live", "M83", 290), &found).unwrap().title, "Midnight City (Live)");
        // titles in other scripts survive the clean-up
        assert!(score(&t("نسم علينا الهوى", "فيروز", 200), &t("نسم علينا الهوى", "فيروز", 201)) > 0.9);
    }
    #[test]
    fn merges_without_doubles() {
        let m = merge(vec![vec![t("A", "x", 1), t("B", "x", 1)], vec![t("a (feat. y)", "X", 1), t("C", "z", 1)]]);
        assert_eq!(m.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["A", "B", "C"]);
    }
}
