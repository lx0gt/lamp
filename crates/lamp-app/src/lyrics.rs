//! Synced lyrics from lrclib.net (free, no key), falling back to YouTube Music's plain lyrics.

#[derive(Debug, Clone)]
pub struct Line {
    pub at: f64,
    pub text: String,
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
            out.push(Line { at, text: rest.to_string() });
        }
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

#[cfg(test)]
mod tests {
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
