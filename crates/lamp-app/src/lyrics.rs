//! Lyrics. Best are Apple Music's, timed word by word, when you're signed in there (whoever plays the song); then
//! lrclib.net's (free, no key), timed line by line, where lamp works out the words itself; then YouTube Music's plain ones.

use lamp_shelf::verse::{Verse, Word};

#[derive(Debug, Clone, Default)]
pub struct Line {
    pub at: f64,
    pub text: String,
    /// when it's over, and when each word is sung, if whoever wrote it down says so
    pub end: Option<f64>,
    pub words: Vec<Word>,
    pub back: Vec<Word>,
    /// the second singer's
    pub right: bool,
}

#[derive(Debug, Clone)]
pub enum Lyrics {
    Synced(Vec<Line>),
    Plain(String),
    None,
}

impl Lyrics {
    /// The line being sung at `pos` seconds.
    pub fn current(&self, pos: f64) -> Option<usize> {
        let Lyrics::Synced(lines) = self else { return None };
        // a little early, so the line lights up as it starts rather than just after
        let p = pos + 0.25;
        lines.iter().rposition(|l| l.at <= p)
    }
}

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Runs on a blocking thread. `None` if lrclib has nothing synced for the song.
pub fn lrclib(title: &str, artist: &str, album: Option<&str>, secs: Option<f64>) -> Option<(Lyrics, String)> {
    let mut url = format!("https://lrclib.net/api/get?track_name={}&artist_name={}", enc(title), enc(artist));
    if let Some(a) = album {
        url.push_str(&format!("&album_name={}", enc(a)));
    }
    if let Some(d) = secs {
        url.push_str(&format!("&duration={}", d.round() as u64));
    }
    let body = ureq::get(&url)
        .header("User-Agent", "midnite lamp (https://github.com/lx0gt/lamp)")
        .call()
        .ok()?
        .into_body()
        .read_to_string()
        .ok()?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    if let Some(s) = v["syncedLyrics"].as_str() {
        let lines = parse_lrc(s);
        if !lines.is_empty() {
            return Some((Lyrics::Synced(lines), s.to_string()));
        }
    }
    v["plainLyrics"].as_str().filter(|s| !s.trim().is_empty()).map(|s| (Lyrics::Plain(s.to_string()), String::new()))
}

/// "[01:23.45] words" lines.
pub fn parse_lrc(s: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for raw in s.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            let tag = &r[..end];
            if let Some((m, sec)) = tag.split_once(':') {
                if let (Ok(m), Ok(sec)) = (m.parse::<f64>(), sec.parse::<f64>()) {
                    stamps.push(m * 60.0 + sec);
                }
            }
            rest = r[end + 1..].trim_start();
        }
        for at in stamps {
            let (text, words) = inner(rest);
            out.push(Line { at, text, words, ..Default::default() });
        }
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// Some files time the words too: "<00:12.30>like <00:12.80>this".
fn inner(s: &str) -> (String, Vec<Word>) {
    if !s.contains('<') {
        return (s.to_string(), vec![]);
    }
    let (mut text, mut words) = (String::new(), Vec::<Word>::new());
    for part in s.split('<').skip(1) {
        let Some((stamp, w)) = part.split_once('>') else { continue };
        let Some(at) = clock(stamp) else { continue };
        if let Some(l) = words.last_mut() {
            l.end = at as f32;
        }
        text.push_str(w);
        if !w.trim().is_empty() {
            words.push(Word { text: w.trim().into(), at: at as f32, end: at as f32 + 0.4, ..Default::default() });
        }
    }
    (text.trim().to_string(), words)
}

/// "12.3", "1:02.3" or "1:02:03.4", in seconds.
fn clock(s: &str) -> Option<f64> {
    s.trim().trim_end_matches('s').split(':').try_fold(0., |t, p| p.parse::<f64>().ok().map(|p| t * 60. + p))
}

/// Apple Music's lyrics.
pub fn parse_ttml(s: &str) -> Vec<Line> {
    let Ok(doc) = roxmltree::Document::parse(s) else { return vec![] };
    let named = |n: &roxmltree::Node, want: &str| n.is_element() && n.tag_name().name() == want;
    let attr = |n: &roxmltree::Node, want: &str| n.attributes().find(|a| a.name() == want).map(|a| a.value().to_string());
    let when = |n: &roxmltree::Node, want: &str| attr(n, want).and_then(|v| clock(&v));
    // whoever sings first is on the left; a group is everyone together
    let agents: Vec<(String, bool)> = doc.descendants().filter(|n| named(n, "agent")).filter_map(|n| Some((attr(&n, "id")?, attr(&n, "type").as_deref() == Some("person")))).collect();
    let first = doc.descendants().find(|n| named(n, "p")).and_then(|p| attr(&p, "agent"));
    fn words(n: roxmltree::Node, out: &mut Vec<Word>, back: &mut Vec<Word>, when: &dyn Fn(&roxmltree::Node, &str) -> Option<f64>) {
        let mut space = true;
        for c in n.children() {
            if c.is_text() {
                space |= c.text().is_some_and(|t| t.chars().any(char::is_whitespace));
                continue;
            }
            if c.attributes().any(|a| a.name() == "role" && a.value() == "x-bg") {
                words(c, back, &mut Vec::new(), when);
                space = true;
                continue;
            }
            let raw: String = c.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect();
            if let (Some(a), Some(b), false) = (when(&c, "begin"), when(&c, "end"), raw.trim().is_empty()) {
                out.push(Word { text: raw.trim().into(), at: a as f32, end: b as f32, glue: !space && !raw.starts_with(char::is_whitespace), key: false });
                space = raw.ends_with(char::is_whitespace);
            }
        }
    }
    let mut out: Vec<Line> = doc
        .descendants()
        .filter(|n| named(n, "p"))
        .filter_map(|p| {
            let (mut w, mut b) = (vec![], vec![]);
            words(p, &mut w, &mut b, &when);
            let text = if w.is_empty() { p.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ") } else { w.iter().enumerate().fold(String::new(), |t, (i, w)| if i > 0 && !w.glue { t + " " + &w.text } else { t + &w.text }) };
            let who = attr(&p, "agent");
            let right = who != first && who.as_ref().is_some_and(|w| agents.iter().any(|a| a.0 == *w && a.1));
            Some(Line { at: when(&p, "begin").or_else(|| w.first().map(|w| w.at as f64))?, end: when(&p, "end"), text, words: w, back: b, right })
        })
        .collect();
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// About how many syllables a word has: how long it takes to sing.
fn beats(w: &str) -> f32 {
    let l = w.to_lowercase();
    if matches!(l.trim_matches(|c: char| !c.is_alphanumeric()), "a" | "the" | "to" | "of" | "in" | "and" | "i" | "my" | "it" | "is" | "on" | "at" | "for" | "an") {
        return 0.65;
    }
    if w.chars().any(|c| ('\u{3040}'..'\u{9fff}').contains(&c) || ('\u{ac00}'..'\u{d7a3}').contains(&c)) {
        return w.chars().count() as f32 * 0.9;
    }
    if !w.is_ascii() && !w.chars().any(|c| c.is_ascii_alphabetic()) {
        return (w.chars().filter(|c| c.is_alphabetic()).count() as f32 * 0.48).max(0.8);
    }
    let (mut n, mut was) = (0., false);
    for c in l.chars() {
        let v = "aeiouyàáâäãèéêëìíîïòóôöõùúûü".contains(c);
        n += (v && !was) as u8 as f32;
        was = v;
    }
    if l.ends_with('e') && n > 1. {
        n -= 0.8;
    }
    n.max(0.8)
}

/// Ready to be sung: every word with its own moment. Where only the line is timed, words get as long as they take to
/// sing, and the last one holds.
pub fn verses(lines: &[Line], title: &str) -> Vec<Verse> {
    let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    // the words the song is named after are the ones that matter
    let name: Vec<String> = title.split(['(', '[', '-']).next().unwrap_or("").split_whitespace().map(plain).filter(|w| w.chars().count() > 3 && !matches!(w.as_str(), "with" | "that" | "this" | "your" | "from" | "what" | "when" | "have")).collect();
    let mut out = vec![];
    for (i, l) in lines.iter().enumerate() {
        if l.text.trim().is_empty() {
            continue;
        }
        let next = lines[i + 1..].iter().map(|n| n.at).find(|a| *a > l.at + 0.05).unwrap_or(l.at + 6.);
        let mut words = l.words.clone();
        if words.is_empty() {
            let parts: Vec<&str> = l.text.split_whitespace().collect();
            let mut len: Vec<f32> = parts.iter().map(|w| beats(w) + if w.ends_with([',', '.', '?', '!', ';']) { 0.45 } else { 0. }).collect();
            let sum: f32 = len.iter().sum();
            let room = (l.end.unwrap_or(next) - l.at) as f32 - 0.06;
            // sung at an ordinary speed it takes this long; what's left over goes to the last word
            let usual = sum * 0.30 + 0.25;
            let hold = ((room / usual - 1.) * 0.8).clamp(0., 1.8);
            if let Some(e) = len.last_mut() {
                *e += hold * 1.4 + 0.3;
            }
            let sum: f32 = len.iter().sum();
            let each = (room / sum).clamp(0.10, 0.42);
            let mut at = l.at as f32;
            words = parts.iter().zip(len).map(|(w, n)| { let a = at; at += n * each; Word { text: w.to_string(), at: a, end: at, ..Default::default() } }).collect();
        }
        for w in &mut words {
            let p = plain(&w.text);
            w.key = !p.is_empty() && name.contains(&p) && w.end - w.at > 0.22;
        }
        let end = words.iter().chain(&l.back).map(|w| w.end).fold(l.at as f32 + 0.4, f32::max);
        out.push(Verse { at: l.at as f32, end, words, back: l.back.clone(), right: l.right });
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn apple_music_words() {
        let t = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata" xmlns:itunes="http://music.apple.com/lyric-ttml-internal" itunes:timing="Word"><head><metadata><ttm:agent type="person" xml:id="v1"/><ttm:agent type="person" xml:id="v2"/></metadata></head><body><div begin="1.0" end="1:09.5"><p begin="1.0" end="3.0" ttm:agent="v1"><span begin="1.0" end="1.4">Made</span> <span begin="1.4" end="1.7">up</span><span begin="1.7" end="2.2">ward</span> <span ttm:role="x-bg"><span begin="2.3" end="2.9">(oh)</span></span></p><p begin="1:05.2" end="1:09.5" ttm:agent="v2"><span begin="1:05.2" end="1:06">Line</span></p></div></body></tt>"#;
        let l = parse_ttml(t);
        assert_eq!((l.len(), l[0].text.as_str(), l[0].words.len(), l[0].words[2].glue, l[0].back.len()), (2, "Made upward", 3, true, 1));
        assert!(l[1].right && !l[0].right && (l[1].at - 65.2).abs() < 1e-6);
        let v = verses(&l, "Upward");
        assert_eq!(v[0].back[0].text, "(oh)");
    }
    #[test]
    fn words_fit_their_line() {
        let l = parse_lrc("[00:10.00]nobody told me it was over\n[00:13.00]hello\n[00:30.00]again and again and again");
        let v = verses(&l, "Hello");
        assert!(v[0].words.windows(2).all(|w| w[0].end <= w[1].at + 1e-3) && v[0].end <= 13.01 && v[0].end > 11.5, "{:?}", v[0]);
        assert!(v[1].words[0].key && v[1].end < 17., "{:?}", v[1]);
    }

    use super::*;
    #[test]
    fn lrc() {
        let l = parse_lrc("[00:01.50] hi\n[00:03.00][00:10.00] again\n[ar: x]\nnope");
        assert_eq!(l.len(), 3);
        assert_eq!(l[1].text, "again");
        let ly = Lyrics::Synced(l);
        assert_eq!(ly.current(0.5), None);
        assert_eq!(ly.current(2.0), Some(0));
        assert_eq!(ly.current(11.0), Some(2));
    }
}
