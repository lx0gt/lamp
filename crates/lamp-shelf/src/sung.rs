//! What a song says, for the visuals: its hook goes on the big screen, two or three words at a time and as large as they
//! go, and some words make things happen when they're sung.

use crate::verse::Verse;
use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// What a word sets off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// flames
    Fire = 0,
    /// money comes down
    Money = 1,
    /// every light at once
    Lights = 2,
    /// everybody jumps
    Jump = 3,
    /// all of it goes out for a beat
    Dark = 4,
}
/// Something on the screen, from `at` until `till`.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub at: f32,
    pub till: f32,
    pub text: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sung {
    pub cards: Vec<Card>,
    pub cues: Vec<(f32, Cue)>,
}

/// Which words do what, as they're sung. Several words: exactly those, one after the other.
const CUES: [(Cue, &str); 5] = [
    (Cue::Fire, "fire|burn|burning|burns|flame|flames|flamin|blaze|blazing|inferno|on fire|gasoline|lava|explode|explosion|نار|النار|ناري|حريق|fuego|огонь|пожар"),
    (Cue::Money, "money|cash|bands|racks|dollar|dollars|millions|millionaire|billionaire|hundreds|moolah|guap|cheddar|paper chasin|make it rain|فلوس|الفلوس|مصاري|dinero|plata|деньги"),
    (Cue::Lights, "lights|spotlight|lightning|shine|shining|electric|strobe|flashing|light it up|light em up|light 'em up|turn it up|الانوار|الأنوار|نور|luces"),
    (Cue::Jump, "jump|jumping|jumpin|bounce|bouncing|bouncin|hands up|put your hands up|salta|прыгай|jumpman|نط|طير"),
    (Cue::Dark, "lights out|lights off|lights go out|lights are off|blackout|in the dark|darkness|turn off the lights|turn the lights off|الظلام|ظلام"),
];
/// Seconds before the same thing happens again.
const AGAIN: f32 = 6.;

fn plain(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}
/// A line without what's sung behind it, its words with their times; parts of a word put back together.
fn whole(v: &Verse) -> Vec<(f32, f32, String)> {
    let mut out: Vec<(f32, f32, String)> = vec![];
    let mut aside = false;
    for w in &v.words {
        let t = w.text.trim();
        aside |= t.starts_with(['(', '[', '（']);
        if !aside && !t.is_empty() {
            match out.last_mut().filter(|_| w.glue) {
                Some(l) => {
                    l.1 = w.end;
                    l.2 += t;
                }
                None => out.push((w.at, w.end, t.into())),
            }
        }
        aside &= !t.ends_with([')', ']', '）', ',']);
    }
    out
}

impl Sung {
    pub fn of(lines: &[Verse], title: &str) -> Self {
        let name = plain(title.split(['(', '[', '-']).next().unwrap_or(""));
        let words: Vec<Vec<(f32, f32, String)>> = lines.iter().map(whole).collect();
        let says: Vec<String> = words.iter().map(|w| w.iter().map(|w| plain(&w.2)).collect::<Vec<_>>().join(" ")).collect();
        // the hook: lines that come back, and the ones with the song's name in them
        let hook = |i: usize| {
            let s = &says[i];
            s.chars().count() > 3 && (says.iter().filter(|o| *o == s).count() > 1 || name.chars().count() > 3 && s.replace(' ', "").contains(&name))
        };
        let mut cards: Vec<Card> = vec![];
        for (i, w) in words.iter().enumerate().filter(|(i, _)| hook(*i)) {
            let mut k = 0;
            while k < w.len() {
                // as many as can be read in the time there is
                let mut n = 1;
                let long = |n: usize| w[k..k + n].iter().map(|w| w.2.chars().count() + 1).sum::<usize>();
                while k + n < w.len() && n < 4 && long(n + 1) <= 16 && (w[k + n].0 - w[k].0 < 0.55 || long(n) < 4) && !w[k + n - 1].2.ends_with([',', '.', '?', '!', '،', '؟']) {
                    n += 1;
                }
                // one short word doesn't stand alone at the end
                if k + n + 1 == w.len() && long(n + 1) <= 19 && w[k + n].2.chars().count() < 4 {
                    n += 1;
                }
                let text = w[k..k + n].iter().map(|w| w.2.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’' && c != '?' && c != '!')).collect::<Vec<_>>().join(" ").to_uppercase();
                let till = w.get(k + n).map_or(w[k + n - 1].1 + 0.35, |n| n.0);
                if !text.is_empty() {
                    cards.push(Card { at: w[k].0, till, text });
                }
                k += n;
            }
            // held until the next line, when that's soon
            let next = words[i + 1..].iter().find_map(|w| w.first()).map_or(f32::MAX, |w| w.0);
            if let Some(c) = cards.last_mut() {
                c.till = if next - c.till < 0.6 { next } else { c.till.min(next) };
            }
        }
        cards.retain(|c| c.till - c.at > 0.05);
        cards.sort_by(|a, b| a.at.total_cmp(&b.at));

        let mut cues: Vec<(f32, Cue)> = vec![];
        for w in &words {
            let p: Vec<String> = w.iter().map(|w| plain(&w.2)).collect();
            for (cue, list) in CUES {
                for (k, a) in w.iter().enumerate() {
                    let is = list.split('|').any(|c| { let mut n = 0; c.split(' ').all(|c| { n += 1; p.get(k + n - 1).is_some_and(|p| *p == plain(c)) }) });
                    if is {
                        cues.push((a.0, cue));
                    }
                }
            }
        }
        cues.sort_by(|a, b| a.0.total_cmp(&b.0));
        // "lights out" is dark, not bright
        let dark: Vec<f32> = cues.iter().filter(|c| c.1 == Cue::Dark).map(|c| c.0).collect();
        cues.retain(|c| c.1 != Cue::Lights || dark.iter().all(|d| (d - c.0).abs() > 1.5));
        let mut last = [f32::MIN; 5];
        cues.retain(|(t, c)| { let l = &mut last[*c as usize]; let ok = t - *l > AGAIN; if ok { *l = *t; } ok });
        Self { cards, cues }
    }
    /// What's on at `t`: which card it is.
    pub fn at(&self, t: f32) -> Option<usize> {
        let k = self.cards.partition_point(|c| c.at <= t).checked_sub(1)?;
        (t < self.cards[k].till).then_some(k)
    }
}

/// The screen itself: which card is on it, and what the words have set off.
pub struct Board {
    sung: Arc<Sung>,
    /// drawn before they're needed, somewhere else: one for each card
    signs: Arc<Mutex<HashMap<String, Option<Arc<Vec<u8>>>>>>,
    card: Option<usize>,
    /// how many there have been, how long this one has been up, how much of it there is
    pub n: f32,
    pub age: f32,
    pub on: f32,
    was: f32,
    /// seconds since each of the cues
    pub since: [f32; 5],
}
impl Default for Board {
    fn default() -> Self {
        Self { sung: Default::default(), signs: Default::default(), card: None, n: 0., age: 9., on: 0., was: 0., since: [99.; 5] }
    }
}
impl Board {
    pub fn sing(&mut self, s: Arc<Sung>) {
        if Arc::ptr_eq(&s, &self.sung) || *s == *self.sung {
            return;
        }
        (self.sung, self.signs, self.card) = (s.clone(), Default::default(), None);
        if !s.cards.is_empty() {
            let to = self.signs.clone();
            let _ = std::thread::Builder::new().name("lamp-signs".into()).spawn(move || {
                for c in &s.cards {
                    if Arc::strong_count(&to) < 2 {
                        return; // another song already
                    }
                    if !to.lock().unwrap().contains_key(&c.text) {
                        let p = sign(&c.text).map(Arc::new);
                        to.lock().unwrap().insert(c.text.clone(), p);
                    }
                }
            });
        }
    }
    /// `t`: seconds into the song. `up`: the big screen has room for words now. Returns letters that have to go on it.
    pub fn step(&mut self, dt: f32, t: f32, up: bool, playing: bool) -> Option<Arc<Vec<u8>>> {
        self.age += dt;
        self.since.iter_mut().for_each(|s| *s += dt);
        if playing && (0. ..0.5).contains(&(t - self.was)) {
            for (_, c) in self.sung.cues.iter().filter(|c| c.0 > self.was && c.0 <= t) {
                self.since[*c as usize] = 0.;
            }
        }
        self.was = t;
        let mut new = None;
        let now = self.sung.at(t).filter(|_| up);
        if now != self.card {
            self.card = now;
            if let Some(i) = now {
                new = self.signs.lock().unwrap().get(&self.sung.cards[i].text).cloned().flatten();
                match new {
                    Some(_) => (self.age, self.n, self.on) = (0., self.n + 1., 1.),
                    None => self.on = 0.,
                }
            }
        }
        if self.card.is_none() {
            self.on *= (-dt * 9.).exp();
        }
        new
    }
}

/// The last ten seconds of a year and the first of the next, zero being midnight.
pub fn countdown(year: i32) -> Sung {
    let mut cards: Vec<Card> = (1..=10).rev().map(|k| Card { at: -(k as f32), till: 1. - k as f32, text: k.to_string() }).collect();
    for k in 0..15 {
        let at = k as f32 * 2.;
        cards.push(Card { at, till: at + 2., text: if k % 2 == 0 { year.to_string() } else { "HAPPY NEW YEAR".into() } });
    }
    Sung { cards, cues: vec![(0.01, Cue::Fire), (4., Cue::Fire), (8., Cue::Fire)] }
}

/// How large the picture of a card is, and how many of its pixels its edge can be seen from.
pub const SIZE: (u32, u32) = (512, 240);
const REACH: f32 = 16.;
/// A card as letters that fill it: how far each pixel is inside of them (128 is the edge).
pub fn sign(text: &str) -> Option<Vec<u8>> {
    static T: OnceLock<Mutex<(FontSystem, SwashCache)>> = OnceLock::new();
    let t = T.get_or_init(|| {
        let mut f = FontSystem::new();
        f.db_mut().load_font_data(include_bytes!("../../lamp-app/assets/fonts/Anton_400Regular.ttf").to_vec());
        f.db_mut().load_font_data(include_bytes!("../../lamp-app/assets/fonts/Alexandria_700Bold.ttf").to_vec());
        Mutex::new((f, SwashCache::new()))
    });
    let (fonts, glyphs) = &mut *t.lock().unwrap_or_else(|e| e.into_inner());
    let (w, h) = (SIZE.0 as usize, SIZE.1 as usize);
    let arabic = text.chars().any(|c| matches!(c, '\u{600}'..='\u{77f}' | '\u{fb50}'..='\u{feff}'));
    let attrs = Attrs::new().family(Family::Name(if arabic { "Alexandria" } else { "Anton" })).weight(if arabic { Weight::BOLD } else { Weight::NORMAL });
    let shape = |fonts: &mut FontSystem, text: &str, size: f32| {
        let mut b = Buffer::new(fonts, Metrics::new(size, size * 1.2));
        let mut b2 = b.borrow_with(fonts);
        b2.set_wrap(Wrap::None);
        b2.set_size(None, None);
        b2.set_text(text, &attrs, Shaping::Advanced, None);
        b2.shape_until_scroll(true);
        b
    };
    let wide = |b: &Buffer| b.layout_runs().map(|r| r.line_w).fold(0., f32::max);
    // in one row or two, whichever makes them larger
    let words: Vec<&str> = text.split_whitespace().collect();
    let (row, room) = (if arabic { 1.05 } else { 1.0 }, (w as f32 * 0.94, h as f32 * 0.90));
    let mut best: Option<(f32, Vec<String>)> = None;
    for cut in 0..words.len().max(1) {
        let rows: Vec<String> = if cut == 0 { vec![words.join(" ")] } else { vec![words[..cut].join(" "), words[cut..].join(" ")] };
        let long = rows.iter().map(|r| wide(&shape(fonts, r, 100.))).fold(1., f32::max);
        let size = (room.0 / long * 100.).min(room.1 / rows.len() as f32 / row);
        if best.as_ref().is_none_or(|b| size > b.0) {
            best = Some((size, rows));
        }
    }
    let (size, rows) = best?;
    let mut a = vec![0u8; w * h];
    let mut missing = false;
    let mut found: Vec<(i32, i32, u8)> = vec![];
    for (k, r) in rows.iter().enumerate() {
        let b = shape(fonts, r, size);
        let x0 = (w as f32 - wide(&b)) / 2.;
        let y0 = k as f32 * size * row;
        for run in b.layout_runs() {
            for g in run.glyphs {
                missing |= g.glyph_id == 0;
                let p = g.physical((x0, y0 + run.line_y), 1.);
                glyphs.with_pixels(fonts, p.cache_key, cosmic_text::Color::rgb(255, 255, 255), |x, y, c| found.push((p.x + x, p.y + y, c.a())));
            }
        }
    }
    if missing || found.is_empty() {
        return None; // a script nobody here can write
    }
    // in the middle, going by the letters themselves
    let (lo, hi) = found.iter().filter(|p| p.2 > 100).fold((i32::MAX, i32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
    let down = (h as i32 - (lo + hi)) / 2;
    for (x, y, v) in found {
        let y = y + down;
        if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
            let i = y as usize * w + x as usize;
            a[i] = a[i].max(v);
        }
    }
    Some(far(&a, w, h))
}
/// How far from the edge, in and out.
fn far(a: &[u8], w: usize, h: usize) -> Vec<u8> {
    const FAR: f32 = 1e9;
    let one = |inside: bool| -> Vec<f32> {
        let mut d: Vec<f32> = a.iter().map(|v| { let c = *v as f32 / 255.; let c = if inside { 1. - c } else { c }; if c >= 1. { 0. } else if c <= 0. { FAR } else { (0.5 - c).max(0.).powi(2) } }).collect();
        // the nearest one along each column, then along each row (Felzenszwalb and Huttenlocher)
        let line = |f: &[f32], out: &mut [f32], v: &mut [usize], z: &mut [f32]| {
            let n = f.len();
            let mut k = 0;
            (v[0], z[0], z[1]) = (0, -FAR, FAR);
            for q in 1..n {
                let at = |p: usize| ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2 * (q - p)) as f32;
                let mut s = at(v[k]);
                while s <= z[k] && k > 0 {
                    k -= 1;
                    s = at(v[k]);
                }
                k += 1;
                (v[k], z[k], z[k + 1]) = (q, s, FAR);
            }
            k = 0;
            for (q, o) in out.iter_mut().enumerate() {
                while z[k + 1] < q as f32 {
                    k += 1;
                }
                *o = (q as f32 - v[k] as f32).powi(2) + f[v[k]];
            }
        };
        let n = w.max(h);
        let (mut v, mut z, mut col, mut out) = (vec![0; n], vec![0.; n + 1], vec![0.; h], vec![0.; h]);
        for x in 0..w {
            (0..h).for_each(|y| col[y] = d[y * w + x]);
            line(&col, &mut out, &mut v, &mut z);
            (0..h).for_each(|y| d[y * w + x] = out[y]);
        }
        let mut out = vec![0.; w];
        for r in d.chunks_exact_mut(w) {
            line(r, &mut out, &mut v, &mut z);
            r.copy_from_slice(&out);
        }
        d
    };
    let (to, from) = (one(false), one(true));
    to.iter().zip(from).map(|(o, i)| (128. + (i.sqrt() - o.sqrt()) / REACH * 127.).clamp(0., 255.) as u8).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verse::Word;
    fn line(at: f32, text: &str) -> Verse {
        let words: Vec<Word> = text.split(' ').enumerate().map(|(i, w)| Word { text: w.into(), at: at + i as f32 * 0.3, end: at + i as f32 * 0.3 + 0.28, ..Default::default() }).collect();
        Verse { at, end: words.last().unwrap().end, words, ..Default::default() }
    }
    #[test]
    fn the_hook_goes_up_and_the_verse_does_not() {
        let l = [line(1., "walking home alone again"), line(5., "over the hills we go tonight, (oh yeah)"), line(9., "nobody said a thing"), line(13., "over the hills we go tonight,"), line(17., "this one is called Paper Moon")];
        let s = Sung::of(&l, "Paper Moon (Live)");
        let all: Vec<&str> = s.cards.iter().map(|c| c.text.as_str()).collect();
        assert!(all.contains(&"OVER THE"), "{all:?}");
        assert!(all.iter().any(|c| c.contains("PAPER")) && !all.iter().any(|c| c.contains("NOBODY") || c.contains("OH")), "{all:?}");
        assert!(s.at(1.5).is_none() && s.at(5.1).is_some() && s.at(12.).is_none());
        assert!(s.cards.windows(2).all(|w| w[0].till <= w[1].at + 1e-3));
    }
    #[test]
    fn words_that_do_something() {
        let s = Sung::of(&[line(0., "set it on fire fire"), line(10., "turn off the lights now"), line(20., "see the lights")], "x");
        let has = |c: Cue| s.cues.iter().filter(|q| q.1 == c).count();
        assert_eq!((has(Cue::Fire), has(Cue::Dark), has(Cue::Lights)), (1, 1, 1), "{:?}", s.cues);
    }
    #[test]
    fn a_year_ends_on_time() {
        let s = countdown(2027);
        let at = |t: f32| s.at(t).map(|i| s.cards[i].text.clone()).unwrap_or_default();
        assert_eq!((at(-10.5), at(-9.7), at(-0.2), at(0.1), at(2.5)), ("".into(), "10".into(), "1".into(), "2027".into(), "HAPPY NEW YEAR".into()));
    }
    #[test]
    fn letters_fill_the_card() {
        let d = sign("OVER THE").unwrap();
        assert_eq!(d.len(), (SIZE.0 * SIZE.1) as usize);
        let much = d.iter().filter(|v| **v > 128).count() as f32 / d.len() as f32;
        assert!((0.25..0.75).contains(&much), "{much}");
        assert!(sign("حبيبي").is_some());
    }
}
