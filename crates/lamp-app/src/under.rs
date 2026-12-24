//! What goes in small letters under the lyrics: what a line means, or how it's said, for songs in another language.

use crate::*;
use serde_json::Value;

/// Languages to read it in: Google's code, and its own name for itself.
pub(crate) const TONGUES: [(&str, &str); 14] = [("en", "English"), ("ar", "العربية"), ("fr", "Français"), ("es", "Español"), ("de", "Deutsch"), ("pt", "Português"), ("tr", "Türkçe"), ("ur", "اردو"), ("hi", "हिन्दी"), ("fil", "Filipino"), ("id", "Indonesia"), ("ko", "한국어"), ("ja", "日本語"), ("ru", "Русский")];

/// One line under each line. `sound`: in Latin letters, the way it's said; otherwise what it means in `to`.
/// None when there's nothing to add: it's already in that language, or already in those letters.
fn ask(lines: &[String], sound: bool, to: &str) -> anyhow::Result<Option<Vec<String>>> {
    if sound && lines.iter().flat_map(|l| l.chars()).filter(|c| c.is_alphabetic() && !latin(*c)).count() < 8 {
        return Ok(None);
    }
    if sound && lines.iter().flat_map(|l| l.chars()).any(hangul) {
        // the letters say it all, and better than the translator does
        if !lines.iter().flat_map(|l| l.chars()).any(|c| ('\u{3040}'..='\u{9fff}').contains(&c)) {
            return Ok(Some(lines.iter().map(|l| if l.chars().any(hangul) { korean(l) } else { String::new() }).collect()));
        }
    }
    // songs repeat themselves: every line once, a screenful at a time
    let mut each: Vec<&str> = vec![];
    for l in lines {
        let l = l.trim();
        if !l.is_empty() && !each.contains(&l) {
            each.push(l);
        }
    }
    let mut known = HashMap::<&str, String>::new();
    let mut from = String::new();
    let mut at = 0;
    while at < each.len() {
        let mut n = 0;
        let mut size = 0;
        while at + n < each.len() && n < 40 && size < 1800 {
            size += each[at + n].len() + 1;
            n += 1;
        }
        let part = &each[at..at + n];
        at += n;
        // asked how it's said, it runs lines together, but leaves a mark between them alone
        let mark = if sound { " \u{a6} " } else { "\n" };
        let raw = ureq::post("https://translate.googleapis.com/translate_a/single")
            .query("client", "gtx")
            .query("sl", "auto")
            .query("tl", if sound { "en" } else { to })
            .query("dt", if sound { "rm" } else { "t" })
            .config()
            .timeout_global(Some(Duration::from_secs(12)))
            .build()
            .send_form([("q", part.join(mark))])?
            .into_body()
            .read_to_string()?;
        let (lang, got) = answer(&raw, sound)?;
        if from.is_empty() {
            from = lang;
        }
        if !sound && from == to {
            return Ok(None);
        }
        anyhow::ensure!(got.len() == part.len(), "asked for {} lines, got {}", part.len(), got.len());
        for (l, g) in part.iter().zip(got) {
            known.insert(l, g);
        }
    }
    let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    // a line that comes back as it was has nothing to say twice
    let out: Vec<String> = lines.iter().map(|l| known.get(l.trim()).filter(|g| plain(g) != plain(l)).cloned().unwrap_or_default()).collect();
    Ok(out.iter().any(|l| !l.is_empty()).then_some(out))
}
/// The language it was in, and the lines that came back.
fn answer(raw: &str, sound: bool) -> anyhow::Result<(String, Vec<String>)> {
    let v: Value = serde_json::from_str(raw)?;
    let all: String = v[0].as_array().into_iter().flatten().filter_map(|p| p[if sound { 3 } else { 0 }].as_str()).collect();
    Ok((v[2].as_str().unwrap_or_default().to_string(), all.trim_end_matches('\n').split(if sound { '\u{a6}' } else { '\n' }).map(|l| l.trim().to_string()).collect()))
}
fn latin(c: char) -> bool {
    c < '\u{250}' || ('\u{1e00}'..'\u{1f00}').contains(&c)
}
fn hangul(c: char) -> bool {
    ('\u{ac00}'..='\u{d7a3}').contains(&c)
}

/// Korean the way it's said (Revised Romanization): endings run into what follows, and soften before n and m.
fn korean(s: &str) -> String {
    const FIRST: [&str; 19] = ["g", "kk", "n", "d", "tt", "r", "m", "b", "pp", "s", "ss", "", "j", "jj", "ch", "k", "t", "p", "h"];
    const MID: [&str; 21] = ["a", "ae", "ya", "yae", "eo", "e", "yeo", "ye", "o", "wa", "wae", "oe", "yo", "u", "wo", "we", "wi", "yu", "eu", "ui", "i"];
    // how an ending sounds by itself, what's left of it when a vowel follows, and what goes over to that vowel
    const LAST: [(&str, &str, &str); 28] = [
        ("", "", ""), ("k", "", "g"), ("k", "", "kk"), ("k", "k", "s"), ("n", "", "n"), ("n", "n", "j"), ("n", "", "n"), ("t", "", "d"), ("l", "", "r"), ("k", "l", "g"), ("m", "l", "m"), ("l", "l", "b"), ("l", "l", "s"), ("l", "l", "t"), ("p", "l", "p"), ("l", "", "r"), ("m", "", "m"), ("p", "", "b"), ("p", "p", "s"), ("t", "", "s"), ("t", "", "ss"), ("ng", "ng", ""), ("t", "", "j"), ("t", "", "ch"), ("k", "", "k"), ("t", "", "t"), ("p", "", "p"), ("t", "", ""),
    ];
    let cs: Vec<char> = s.chars().collect();
    let part = |c: char| { let n = c as usize - 0xac00; (n / 588, n / 28 % 21, n % 28) };
    let mut out = String::new();
    let mut carry: Option<&str> = None;
    for (i, &c) in cs.iter().enumerate() {
        if !hangul(c) {
            out.push(c);
            carry = None;
            continue;
        }
        let (a, m, z) = part(c);
        let before = i.checked_sub(1).map(|j| cs[j]).filter(|c| hangul(*c)).map(|c| part(c).2);
        out.push_str(match (carry.take(), before) {
            (Some(x), _) => x,
            // l and r meet as l, and after a nasal r turns to n
            (_, Some(8)) if a == 5 => "l",
            (_, Some(8)) if a == 2 => "l",
            (_, Some(16 | 21)) if a == 5 => "n",
            // h breathes on what's before it
            (_, Some(1 | 7 | 17 | 22)) if a == 18 => "",
            _ => FIRST[a],
        });
        out.push_str(MID[m]);
        let next = cs.get(i + 1).filter(|c| hangul(**c)).map(|c| part(*c).0);
        let (alone, stay, go) = LAST[z];
        out.push_str(match next {
            Some(11) if z != 0 => {
                carry = Some(go);
                stay
            }
            Some(2 | 6) => match alone { "k" => "ng", "t" => "n", "p" => "m", a => a },
            Some(18) => match z { 1 => "k", 7 => "t", 17 => "p", 22 => "ch", _ => alone },
            _ => alone,
        });
    }
    out
}

impl Lamp {
    /// Look up what goes under this song's lyrics, if you want something there.
    pub(crate) fn load_under(&mut self, cx: &mut Context<Self>) {
        let want = (self.settings.under.clone(), self.settings.under_in.clone());
        let Some((id, lyrics::Lyrics::Synced(l))) = &mut self.lyrics else { return };
        let is = format!("{} {} {id} {}", want.0, want.1, l.len());
        if self.under_is == is {
            return;
        }
        self.under_is = is.clone();
        l.iter_mut().for_each(|l| l.under.clear());
        if want.0.is_empty() {
            return cx.notify();
        }
        let (id, text) = (id.clone(), l.iter().map(|l| l.text.clone()).collect::<Vec<_>>());
        let key = format!("{} {} {}", want.0, want.1, text.join("\n"));
        let look = rt().spawn_blocking(move || {
            if let Some(k) = store::get::<Option<Vec<String>>>("under", &key, 24 * 365) {
                return k;
            }
            match ask(&text, want.0 == "sound", &want.1) {
                Ok(u) => {
                    store::put("under", &key, &u);
                    u
                }
                Err(e) => {
                    tracing::warn!("under the lyrics: {e:#}");
                    None
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let Ok(Some(u)) = look.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.under_is != is {
                    return;
                }
                if let Some((i, lyrics::Lyrics::Synced(l))) = &mut this.lyrics {
                    if *i == id && l.len() == u.len() {
                        l.iter_mut().zip(u).for_each(|(l, u)| l.under = u);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
        cx.notify();
    }
    pub(crate) fn set_under(&mut self, k: &str, cx: &mut Context<Self>) {
        self.settings.under = k.into();
        self.settings.save();
        self.load_under(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn korean_as_it_is_said() {
        for (k, r) in [("사랑해요", "saranghaeyo"), ("보고 싶어", "bogo sipeo"), ("한국어", "hangugeo"), ("신라", "sinra"), ("말로", "mallo"), ("입니다", "imnida"), ("좋아", "joa"), ("있어", "isseo"), ("없어", "eopseo"), ("난 rock star야", "nan rock starya"), ("같이", "gati"), ("읽어", "ilgeo"), ("영원히", "yeongwonhi"), ("축하", "chuka"), ("꽃잎", "kkochip")] {
            assert_eq!(korean(k), r, "{k}");
        }
    }
    #[test]
    fn reads_an_answer() {
        let raw = r#"[[["My love\n","حبيبي\n",null,null,3],["O light","يا نور",null,null,3],[null,null,null,"habibi ¦ ya nur"]],null,"ar"]"#;
        assert_eq!(answer(raw, false).unwrap(), ("ar".into(), vec!["My love".to_string(), "O light".into()]));
        assert_eq!(answer(raw, true).unwrap().1, ["habibi", "ya nur"]);
    }
    #[test]
    #[ignore = "asks the real service"]
    fn asks_for_real() {
        let l: Vec<String> = ["حبيبي يا نور العين", "يا ساكن خيالي", "", "حبيبي يا نور العين", "Hello (oh)"].map(Into::into).to_vec();
        println!("{:?}", ask(&l, false, "en"));
        println!("{:?}", ask(&l, true, "en"));
        println!("{:?}", ask(&l, false, "ar"));
        let j: Vec<String> = ["夜に駆ける", "沈むように溶けてゆくように", "二人だけの空が広がる夜に"].map(Into::into).to_vec();
        println!("{:?}\n{:?}", ask(&j, true, "en"), ask(&j, false, "ar"));
        println!("{:?}", ask(&["just english here my friend".into()], false, "en"));
    }
}
