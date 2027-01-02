//! Finding the same song on another service.

use lamp_core::Track;

/// A title without the parts services disagree about: "(feat. …)", "[Official Video]", "- 2011 Remaster".
pub fn core_title(s: &str) -> String {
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

/// How well a song answers what was typed, about -0.2..0.2. The plain song beats a live take, a sped-up edit, a
/// cover or a karaoke track, unless that was asked for. (The idea is lx0's.)
pub fn fits(q: &str, t: &Track) -> f32 {
    const VARIANT: [&str; 20] = ["live", "slowed", "reverb", "sped", "nightcore", "remix", "cover", "karaoke", "instrumental", "acoustic", "8d", "mashup", "tribute", "lofi", "boosted", "edit", "demo", "session", "concert", "version"];
    let words = |s: &str| s.to_lowercase().replace(['\'', '\u{2019}'], "").split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
    let (q, title, by) = (words(q), words(&t.title), words(&t.artist_line()));
    if q.is_empty() {
        return 0.;
    }
    let hit = |w: &String| title.contains(w) || by.contains(w) || (w.len() > 2 && title.iter().chain(&by).any(|x| x.starts_with(w.as_str())));
    let got = q.iter().filter(|w| hit(w)).count() as f32 / q.len() as f32;
    let extra = VARIANT.iter().filter(|v| title.iter().any(|w| w == *v) && !q.iter().any(|w| w == *v)).count() as f32;
    let more = title.iter().filter(|w| !q.contains(w)).count() as f32;
    0.12 * got + if got == 1. { 0.06 } else { 0. } - 0.11 * extra.min(2.) - (0.006 * more).min(0.04)
}

/// Every word of a song's title is in the video's title.
pub fn same_title(song: &str, video: &str) -> bool {
    let have = video.to_lowercase();
    let have: Vec<&str> = have.split(|c: char| !c.is_alphanumeric()).collect();
    core_title(song).split_whitespace().all(|w| have.contains(&w) || have.concat().contains(w))
}

/// A name without what services write differently: "Beyoncé" and "Beyonce", "A$AP Rocky" and "ASAP Rocky", "SZA - Topic".
fn plain(s: &str) -> String {
    let s: String = s
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
            'ì'..='ï' | 'ī' | 'ı' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ś' | 'š' | 'ş' | '$' => 's',
            'ź' | 'ž' | 'ż' => 'z',
            'ğ' => 'g',
            'ł' => 'l',
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            '\'' | '\u{2019}' | '.' => '\u{0}',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .filter(|c| *c != '\u{0}')
        .collect();
    s.split_whitespace().filter(|w| !matches!(*w, "the" | "and" | "topic" | "official" | "vevo")).collect::<Vec<_>>().join(" ")
}
/// Which alphabet it's written in: Latin 0, Arabic 1, anything else 2.
fn alphabet(s: &str) -> u8 {
    match s.chars().find(|c| c.is_alphabetic()) {
        Some(c) if ('\u{0600}'..='\u{06ff}').contains(&c) => 1,
        Some(c) if c as u32 > 0x024f => 2,
        _ => 0,
    }
}
/// Is it by the same people? None: that can't be told, one of them doesn't say or writes it in another alphabet.
pub fn same_artist(a: &Track, b: &Track) -> Option<bool> {
    let names = |t: &Track| t.artists.iter().map(|n| plain(n)).filter(|n| !n.is_empty()).collect::<Vec<_>>();
    let (x, y) = (names(a), names(b));
    if x.is_empty() || y.is_empty() {
        return None;
    }
    let within = |l: &[String], all: &[String]| {
        let line = format!(" {} ", all.join(" "));
        l.iter().any(|n| line.contains(&format!(" {n} ")) || all.iter().any(|m| { let m = m.replace(' ', ""); m == n.replace(' ', "") || m.strip_suffix("vevo") == Some(&n.replace(' ', "")) }))
    };
    if within(&x, &y) || within(&y, &x) {
        return Some(true);
    }
    let all = |l: &[String]| l.iter().fold(0u8, |k, n| k | 1 << alphabet(n));
    if all(&x) & all(&y) == 0 { None } else { Some(false) }
}
/// Names of people who record other people's hits, for gyms, parties and karaoke.
fn copies(t: &Track) -> bool {
    const WORDS: [&str; 22] = ["karaoke", "tribute", "hits", "hitz", "originally performed", "in the style of", "made famous", "cover", "covers", "workout", "fitness", "party", "kids", "playlist", "chart", "charts", "lullaby", "piano tribute", "instrumental", "soundalike", "ringtone", "dj team"];
    let all = format!(" {} {} {} ", plain(&t.title), plain(&t.artist_line()), plain(t.album.as_deref().unwrap_or("")));
    WORDS.iter().any(|w| all.contains(&format!(" {w} ")))
}

/// 0..1: how alike they are, title, people and length, whoever it's by. Versions (live, remix, sped up…) must agree.
pub fn alike(a: &Track, b: &Track) -> f32 {
    let words = |s: &str| s.split_whitespace().map(String::from).collect::<std::collections::HashSet<_>>();
    let (x, y) = (words(&core_title(&a.title)), words(&core_title(&b.title)));
    let title = x.intersection(&y).count() as f32 / x.union(&y).count().max(1) as f32;
    let artist = match same_artist(a, b) {
        Some(true) => 0.3,
        None => 0.12,
        Some(false) => 0.,
    };
    let time = match (a.duration_ms, b.duration_ms) {
        (Some(p), Some(q)) => 1. - (p.abs_diff(q) as f32 / 1000. / 12.).min(1.),
        _ => 0.5,
    };
    let (la, lb) = (a.title.to_lowercase(), b.title.to_lowercase());
    let odd = VERSIONS.iter().filter(|w| la.contains(**w) != lb.contains(**w)).count();
    (title * 0.5 + artist + time * 0.2 - 0.25 * odd as f32).clamp(0., 1.)
}
/// 0..1: how sure we are that `b` is the song `a`. The same title by somebody else is a cover, or another song.
pub fn score(a: &Track, b: &Track) -> f32 {
    let s = alike(a, b);
    if same_artist(a, b) == Some(false) { s.min(0.4) } else { s }
}

/// The best match in a list of search results, if any is good enough to play in its place.
pub fn best<'a>(want: &Track, found: &'a [Track]) -> Option<&'a Track> {
    let mut top: Option<(f32, &Track)> = None;
    for t in found {
        let s = score(want, t);
        // of two that fit as well, the one the service put first
        if s >= 0.6 && top.is_none_or(|b| s > b.0) {
            top = Some((s, t));
        }
    }
    top.map(|t| t.1)
}
/// Nothing in it goes by the same name. Then it may be written differently (another alphabet, an artist who changed
/// names): what the search put right on top, as long as it's exactly as long and not one of the copies.
pub fn perhaps<'a>(want: &Track, found: &'a [Track]) -> Option<&'a Track> {
    found.iter().take(3).enumerate().find(|(i, t)| {
        let long = matches!((want.duration_ms, t.duration_ms), (Some(a), Some(b)) if a.abs_diff(b) < 2500);
        let title = core_title(&want.title) == core_title(&t.title);
        long && !copies(t) && alike(want, t) >= 0.12 && (title && *i == 0 || alphabet(&want.title) != alphabet(&t.title))
    }).map(|(_, t)| t)
}

/// What you like on every service in one list, the newest first, each song once. Every service keeps the order it has in
/// its own app. `when` knows the day of some songs; one without goes where songs like it would be: between the ones
/// around it, or as far down as it is in its own list.
pub fn by_date(lists: &[Vec<Track>], when: &std::collections::HashMap<String, i64>) -> Vec<Track> {
    let mut known: Vec<i64> = lists.iter().flatten().filter_map(|t| when.get(&key(t)).copied()).collect();
    known.sort_unstable_by(|a, b| b.cmp(a));
    let place = |k: f64| -> f64 {
        match known.len() {
            0 => -k,
            n => {
                let x = k * (n - 1) as f64;
                let (i, f) = (x as usize, x.fract());
                known[i] as f64 * (1. - f) + known[(i + 1).min(n - 1)] as f64 * f
            }
        }
    };
    let mut all: Vec<(f64, &Track)> = Vec::new();
    for l in lists {
        let day: Vec<Option<f64>> = l.iter().map(|t| when.get(&key(t)).map(|w| *w as f64)).collect();
        // the day of the next song that has one
        let mut below = vec![f64::MIN; l.len()];
        let mut d = f64::MIN;
        for i in (0..l.len()).rev() {
            d = day[i].unwrap_or(d);
            below[i] = d;
        }
        let mut above = f64::MAX;
        for (i, t) in l.iter().enumerate() {
            let w = day[i].unwrap_or_else(|| place(i as f64 / l.len() as f64).max(below[i]).min(above));
            above = above.min(w);
            all.push((w, t));
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut seen = std::collections::HashSet::new();
    all.into_iter().filter(|(_, t)| seen.insert(key(t))).map(|(_, t)| t.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_real_song_comes_first() {
        let t = |title: &str, by: &str| Track { id: title.into(), service: lamp_core::Service::YouTubeMusic, title: title.into(), artists: vec![by.into()], album: None, duration_ms: None, artwork: None };
        let best = |q: &str, l: &[Track]| l.iter().max_by(|a, b| fits(q, a).total_cmp(&fits(q, b))).unwrap().title.clone();
        let l = [t("Creep (sped up)", "Radiohead"), t("Creep (Live)", "Radiohead"), t("Creep", "Radiohead"), t("Creep (Karaoke Version)", "Sing King")];
        assert_eq!(best("radiohead creep", &l), "Creep");
        assert_eq!(best("creep live", &l), "Creep (Live)");
    }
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
    /// What YouTube Music gave for Ariana Grande's Break Free, on a day the real one was missing.
    #[test]
    fn never_somebody_elses_version() {
        let want = Track { artists: vec!["Ariana Grande".into(), "Zedd".into()], ..t("Break Free", "", 215) };
        let mut found = vec![t("Touch It", "Ariana Grande", 260), t("Break Free", "MIYAVI", 292), t("Break Free", "#1 Hip Hop Hits", 215), t("Break Free", "Chart Hitz", 218), t("Break Free", "Jessica Lowe", 214)];
        assert!(best(&want, &found).is_none() && perhaps(&want, &found).is_none());
        found.push(t("Break Free (feat. Zedd)", "Ariana Grande", 215));
        assert_eq!(best(&want, &found).unwrap().artists[0], "Ariana Grande");
        assert!(perhaps(&want, &[t("Break Free", "#1 Hip Hop Hits", 215)]).is_none());
    }
    #[test]
    fn the_same_people_written_differently() {
        let s = |a: &str, b: &str| same_artist(&t("x", a, 1), &t("x", b, 1));
        for (a, b) in [("Beyoncé", "Beyonce"), ("A$AP Rocky", "ASAP Rocky"), ("The Weeknd", "Weeknd"), ("Ariana Grande", "ArianaGrandeVEVO"), ("Ariana Grande", "Ariana Grande - Topic"), ("Tyler, The Creator", "Tyler The Creator"), ("أحلام", "احلام"), ("P!nk", "P!NK")] {
            assert_eq!(s(a, b), Some(true), "{a} {b}");
        }
        assert_eq!(s("MO", "Monsta X"), Some(false));
        assert_eq!(s("Hussain Al Jassmi", "حسين الجسمي"), None);
        // the same song under a name in another alphabet, right on top and just as long
        assert!(perhaps(&t("Boshret Kheir", "Hussain Al Jassmi", 252), &[t("بشرة خير", "حسين الجسمي", 251)]).is_some());
        assert!(perhaps(&t("Runaway", "Kanye West", 548), &[t("Runaway", "Ye", 547)]).is_some());
    }
    #[test]
    fn liked_songs_by_date() {
        let l = |s: &str| s.split(' ').map(|n| t(n, "x", 1)).collect::<Vec<_>>();
        let names = |v: Vec<Track>| v.iter().map(|t| t.title.clone()).collect::<Vec<_>>().join(" ");
        let day = |d: &[(&str, i64)]| d.iter().map(|(n, w)| (key(&t(n, "x", 1)), *w)).collect::<std::collections::HashMap<_, _>>();
        // Apple knows its days, YouTube only the order
        let out = names(by_date(&[l("a1 a2 a3"), l("y1 y2 y3")], &day(&[("a1", 300), ("a2", 200), ("a3", 100)])));
        assert_eq!(out, "a1 y1 y2 a2 y3 a3");
        // one that was just liked is on top, and its list stays in order
        let out = names(by_date(&[l("a1 a2 a3"), l("new y1 y2")], &day(&[("a1", 300), ("a2", 200), ("a3", 100), ("new", 900)])));
        assert!(out.starts_with("new a1") || out.starts_with("new y1"), "{out}");
        assert!(out.find("y1") < out.find("y2"));
        // no days at all: in turns; the same song twice: once
        assert_eq!(names(by_date(&[l("a b"), l("A c")], &day(&[]))), "a b c");
    }
}
