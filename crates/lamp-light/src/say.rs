//! Some words can be done with lamps: someone sings "red" and it's red, "lights off" and they're off, "one, two, three"
//! and the dice counts along.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Colour(u32),
    Dark,
    Up,
    Fire,
    Water,
    Stars,
    Sun,
    Moon,
    Bolt,
    Heart,
    Face(u8),
    Roll,
    Spin,
    Jump,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Said {
    pub at: f32,
    pub act: Act,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub at: f32,
    pub text: String,
    /// when each word starts and ends, and how many letters come before it, where that's known
    pub words: Vec<(f32, f32, usize)>,
    /// when it's over, if somebody said
    pub end: Option<f32>,
}

/// Two words that belong together come before the ones that stand alone.
const TWO: &[(&str, &str, Act)] = &[
    ("lights", "off", Act::Dark), ("lights", "out", Act::Dark), ("lights", "down", Act::Dark), ("lights", "low", Act::Dark), ("light", "off", Act::Dark), ("black", "out", Act::Dark),
    ("lights", "on", Act::Up), ("lights", "up", Act::Up), ("light", "up", Act::Up), ("it", "up", Act::Up),
    ("roll", "it", Act::Roll), ("the", "dice", Act::Roll), ("blinding", "lights", Act::Up),
];
fn one(w: &str) -> Option<Act> {
    Some(match w {
        "red" | "crimson" | "scarlet" | "blood" | "أحمر" | "احمر" | "حمراء" => Act::Colour(0xff0c14),
        "blue" | "أزرق" | "ازرق" | "زرقاء" => Act::Colour(0x1430ff),
        "green" | "emerald" | "أخضر" | "اخضر" | "خضراء" => Act::Colour(0x10e040),
        "gold" | "golden" | "ذهب" | "ذهبي" => Act::Colour(0xffa414),
        "yellow" | "أصفر" | "اصفر" => Act::Colour(0xffc810),
        "orange" => Act::Colour(0xff6a08),
        "purple" | "violet" | "lavender" | "بنفسجي" => Act::Colour(0x8a1cff),
        "pink" | "rose" | "roses" | "وردي" => Act::Colour(0xff3c96),
        "white" | "snow" | "ice" | "أبيض" | "ابيض" | "ثلج" => Act::Colour(0xdce8ff),
        "dark" | "darkness" | "blackout" | "shadow" | "shadows" | "ظلام" | "الظلام" => Act::Dark,
        "fire" | "flame" | "flames" | "burn" | "burning" | "burnin" | "burned" | "lava" | "نار" | "النار" | "ناري" => Act::Fire,
        "rain" | "raining" | "ocean" | "sea" | "water" | "underwater" | "river" | "wave" | "waves" | "drown" | "drowning" | "tears" | "بحر" | "البحر" | "مطر" | "المطر" | "موج" | "دموع" | "دموعي" => Act::Water,
        "star" | "stars" | "diamond" | "diamonds" | "sparkle" | "glitter" | "galaxy" | "نجوم" | "النجوم" | "نجمة" => Act::Stars,
        "sun" | "sunshine" | "sunlight" | "sunrise" | "sunset" | "شمس" | "الشمس" => Act::Sun,
        "moon" | "moonlight" | "midnight" | "قمر" | "القمر" | "يا قمر" => Act::Moon,
        "lightning" | "thunder" | "electric" | "برق" | "رعد" => Act::Bolt,
        "heartbeat" | "heartbeats" | "نبض" | "نبضي" => Act::Heart,
        "one" | "واحد" => Act::Face(1),
        "two" | "اثنين" => Act::Face(2),
        "three" | "ثلاثة" => Act::Face(3),
        "four" | "أربعة" | "اربعة" => Act::Face(4),
        "five" | "خمسة" => Act::Face(5),
        "dice" => Act::Roll,
        "spin" | "spinning" | "spinnin" => Act::Spin,
        "jump" | "jumpin" | "bounce" | "boom" | "bang" => Act::Jump,
        _ => return None,
    })
}

/// When which word of a song does something. `gap`: seconds between two of the same kind.
pub fn acts(lines: &[Line], gap: f32) -> Vec<Said> {
    let mut out: Vec<Said> = vec![];
    for (i, l) in lines.iter().enumerate() {
        let low = l.text.to_lowercase();
        let words: Vec<(usize, &str)> = {
            let mut v = vec![];
            let mut from = None;
            for (k, c) in low.char_indices().chain([(low.len(), ' ')]) {
                match (c.is_alphanumeric() || c == '\'', from) {
                    (true, None) => from = Some(k),
                    (false, Some(a)) => {
                        v.push((a, &low[a..k]));
                        from = None;
                    }
                    _ => {}
                }
            }
            v
        };
        let n = low.chars().count().max(1) as f32;
        // how long it takes to sing it: until the next line, but nobody stretches one for ever
        let long = lines.get(i + 1).map_or(4., |x| x.at - l.at).clamp(0.4, 0.8 + n * 0.09);
        let when = |b: usize| {
            let k = low[..b].chars().count();
            l.words.iter().rev().find(|w| w.2 <= k).map_or(l.at + long * k as f32 / n, |w| w.0)
        };
        // a number only counts when it's counting: "one, two, three", not "you're the one"
        let faces: Vec<bool> = words.iter().map(|w| matches!(one(w.1), Some(Act::Face(_)))).collect();
        let counting = |k: usize| faces[k] && (k > 0 && faces[k - 1] || faces.get(k + 1) == Some(&true));
        let mut k = 0;
        while k < words.len() {
            let two = words.get(k + 1).and_then(|b| TWO.iter().find(|t| t.0 == words[k].1 && t.1 == b.1)).map(|t| t.2);
            let act = two.or_else(|| one(words[k].1)).filter(|a| !matches!(a, Act::Face(_)) || counting(k));
            if let Some(act) = act {
                let at = when(words[k].0);
                let same = |a: &Act, b: &Act| std::mem::discriminant(a) == std::mem::discriminant(b);
                let again = match act {
                    Act::Face(_) => false,
                    // another colour is news
                    Act::Colour(c) => out.iter().rev().any(|s| at - s.at < gap && s.act == Act::Colour(c)),
                    _ => out.iter().rev().any(|s| at - s.at < gap && same(&s.act, &act)),
                };
                if !again {
                    out.push(Said { at, act });
                }
            }
            k += if two.is_some() { 2 } else { 1 };
        }
    }
    out
}

/// `[01:23.45] words`, the way lyrics with times are written everywhere.
pub fn lrc(text: &str) -> Vec<Line> {
    let mut out = vec![];
    for l in text.lines() {
        let mut rest = l.trim();
        let mut ats = vec![];
        while let Some((t, r)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(at) = t.split_once(':').and_then(|(m, s)| Some(m.trim().parse::<f32>().ok()? * 60. + s.trim().replace(',', ".").parse::<f32>().ok()?)) else { break };
            ats.push(at);
            rest = r.trim();
        }
        out.extend(ats.into_iter().map(|at| Line { at, text: rest.to_string(), words: vec![], end: None }));
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

/// Lyrics with a time for every single word, the way LRCLIB writes them down (its "lyricsfile").
pub fn timed(text: &str) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    let mut inside = false;
    for l in text.lines() {
        let word = l.starts_with("  ") && l.trim_start().starts_with("- text:");
        let t = l.trim_start().trim_start_matches("- ").trim();
        if t == "lines:" {
            inside = true;
        }
        if !inside {
            continue;
        }
        let ms = |s: &str| s.trim().parse::<f32>().ok().map(|v| v / 1000.);
        if let Some(s) = t.strip_prefix("text:") {
            let s = s.trim();
            let s = s.strip_prefix(['"', '\'']).and_then(|s| s.strip_suffix(['"', '\''])).unwrap_or(s).replace("\\\"", "\"");
            if word {
                if let Some(l) = out.last_mut() {
                    // (what counts is how long it is: that says where the next one starts)
                    l.words.push((l.at, l.at, s.chars().count()));
                }
            } else {
                out.push(Line { at: 0., text: s, words: vec![], end: None });
            }
        } else if let (Some(v), Some(l)) = (t.strip_prefix("start_ms:").and_then(ms), out.last_mut()) {
            match l.words.last_mut() {
                Some(w) => (w.0, w.1) = (v, v),
                None => l.at = v,
            }
        } else if let (Some(v), Some(l)) = (t.strip_prefix("end_ms:").and_then(ms), out.last_mut()) {
            match l.words.last_mut() {
                Some(w) => w.1 = v,
                None => l.end = Some(v),
            }
        }
    }
    for l in &mut out {
        let mut k = 0;
        for w in &mut l.words {
            k += std::mem::replace(&mut w.2, k);
        }
        l.words.retain(|w| w.0 >= l.at - 1.);
        // most don't say when a word is over: when the next one starts
        for i in 0..l.words.len() {
            if l.words[i].1 <= l.words[i].0 {
                l.words[i].1 = l.words.get(i + 1).map(|w| w.0).or(l.end).unwrap_or(l.words[i].0 + 0.4);
            }
        }
    }
    out.retain(|l| l.at > 0. && !l.text.trim().is_empty());
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn on(s: &str) -> Vec<Act> {
        acts(&lrc(s), 10.).into_iter().map(|s| s.act).collect()
    }
    #[test]
    fn words_do_what_they_say() {
        assert_eq!(on("[00:10.00] turn the lights off, everything is red"), [Act::Dark, Act::Colour(0xff0c14)]);
        assert_eq!(on("[00:10.00] one, two, three\n[00:14.00] you're the one for me"), [Act::Face(1), Act::Face(2), Act::Face(3)]);
        assert_eq!(on("[00:10.00] يا نار قلبي والبحر البحر"), [Act::Fire, Act::Water]);
        assert_eq!(on("[00:10.00] fire fire fire\n[00:12.00] fire\n[00:25.00] fire"), [Act::Fire, Act::Fire]);
        assert_eq!(on("[00:10.00] nothing to see here"), []);
    }
    #[test]
    fn at_the_moment_they_are_sung() {
        let a = acts(&lrc("[00:10.00] we go down down down in the dark\n[00:13.00] x"), 10.);
        assert!((12.2..13.).contains(&a[0].at), "{a:?}");
        // a line before a long pause isn't sung for all of it
        let a = acts(&lrc("[00:10.00] into the dark\n[00:40.00] x"), 10.);
        assert!(a[0].at < 12., "{a:?}");
    }
    #[test]
    fn every_word_at_its_own_time() {
        let f = "version: \"1.0\"\nmetadata:\n  title: a text\nlines:\n- text: \"it is all red \"\n  start_ms: 9000\n  end_ms: 12500\n  words:\n  - text: \"it \"\n    start_ms: 9000\n    end_ms: 9100\n  - text: \"is all \"\n    start_ms: 9100\n    end_ms: 9500\n  - text: \"red \"\n    start_ms: 11800\n- text: 'no words'\n  start_ms: 14000\n  end_ms: 15000\n";
        let l = timed(f);
        assert_eq!((l.len(), l[0].words.len(), l[0].words[2], l[1].at, l[1].end), (2, 3, (11.8, 12.5, 10), 14., Some(15.)));
        assert_eq!(acts(&l, 10.), [Said { at: 11.8, act: Act::Colour(0xff0c14) }]);
        assert!(timed("rubbish: 3\n- text:").is_empty() && timed("lines:\n- text: \"").is_empty());
    }
    #[test]
    fn reads_what_people_write() {
        let l = lrc("[ar: x]\n[00:01.50] a\n\n[00:20.1][00:05.25] b\nno time");
        assert_eq!(l.iter().map(|l| (l.at, l.text.as_str())).collect::<Vec<_>>(), [(1.5, "a"), (5.25, "b"), (20.1, "b")]);
    }
}
