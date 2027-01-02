//! What's known about a song, from wherever it comes: thirty seconds of it and where in the song those are, what Apple's
//! ear makes of it, its lyrics with their times, or the whole thing heard in the room. `Known` collects that; `Song` is
//! what follows from it: every beat, its parts, when it drops, what it's like.

use crate::{colour::Palette, say};
use lamp_core::{
    fine::{Fine, Sieve},
    grid::Grid,
    mood::Mood,
    night::{self, Night},
    shape::{thirds, Shape},
    sound::Ear,
    words::Words,
};
use serde::{Deserialize, Serialize};

/// What a shop says about a song.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct About {
    /// always the same for the same song
    pub key: String,
    pub title: String,
    pub who: String,
    pub genre: String,
    pub seconds: f32,
    /// the cover's colours, 0xrrggbb, the most important first
    pub cover: Vec<u32>,
    /// lyrics as `[mm:ss.xx] words`
    pub lyrics: String,
    /// lyrics with a time for every word (see `say::timed`)
    pub words: String,
}

/// What Apple's Music Understanding heard, times in seconds from the start of what it was given.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Heard {
    pub from: f32,
    pub seconds: f32,
    pub bpm: Option<f32>,
    pub beats: Vec<f32>,
    pub bars: Vec<f32>,
    /// starts and ends
    pub sections: Vec<[f32; 2]>,
    /// how busy it is: start, end, things a minute
    pub pace: Vec<[f32; 3]>,
    pub minor: Option<bool>,
    /// when somebody sings, starts and ends
    pub voice: Vec<[f32; 2]>,
    pub drums: Vec<[f32; 2]>,
    /// how loud, ten times a second, LUFS
    pub loud: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Intro,
    Verse,
    Build,
    Chorus,
    Drop,
    Break,
    Outro,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Part {
    pub from: f32,
    pub to: f32,
    pub kind: Kind,
    /// how big, 0..1
    pub size: f32,
    /// the how manieth of its kind, from 0
    pub nth: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Drop {
    pub at: f32,
    pub power: f32,
}

/// Every beat of it. Bars start on multiples of four.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Beats {
    pub at: Vec<f32>,
    /// the number of the first of them
    pub first: i32,
    pub bpm: f32,
}
impl Beats {
    /// Even ones, from one that's known on to both ends.
    fn even(one: f32, num: i32, long: f32, seconds: f32) -> Self {
        let back = (one / long).floor() as i32;
        let n = ((seconds - one) / long).ceil().max(1.) as i32 + back + 1;
        Self { at: (0..n).map(|k| one + (k - back) as f32 * long).collect(), first: num - back, bpm: 60. / long }
    }
    /// The beat at `t`: 64.5 is halfway through the first beat of a bar.
    pub fn at(&self, t: f32) -> Option<f32> {
        let n = self.at.len();
        if n < 4 {
            return None;
        }
        let m = self.at.partition_point(|x| *x <= t).clamp(1, n - 1);
        let (a, b) = (self.at[m - 1], self.at[m]);
        Some((self.first + m as i32 - 1) as f32 + (t - a) / (b - a).max(0.05))
    }
    pub fn when(&self, beat: f32) -> f32 {
        let k = beat - self.first as f32;
        let i = (k.floor().max(0.) as usize).min(self.at.len().saturating_sub(2));
        match (self.at.get(i), self.at.get(i + 1)) {
            (Some(a), Some(b)) => a + (k - i as f32) * (b - a),
            _ => beat * 60. / self.bpm.max(30.),
        }
    }
    /// Counted half as fast: a bar is as long as two were.
    fn half(self) -> Self {
        let at = self.at.iter().enumerate().filter(|(i, _)| (self.first + *i as i32).rem_euclid(2) == 0).map(|(_, t)| *t).collect();
        Self { at, first: (self.first + self.first.rem_euclid(2)).div_euclid(2), bpm: self.bpm / 2. }
    }
    /// The nearest first beat of a bar, if there's one close by.
    pub fn bar(&self, t: f32, near: f32) -> f32 {
        let Some(b) = self.at(t) else { return t };
        let w = self.when((b / 4.).round() * 4.);
        if (w - t).abs() <= near { w } else { t }
    }
}

#[derive(Clone, Debug)]
pub struct Song {
    pub about: About,
    pub night: Night,
    pub beats: Beats,
    pub parts: Vec<Part>,
    pub drops: Vec<Drop>,
    pub said: Vec<say::Said>,
    /// when somebody sings
    pub voice: Vec<[f32; 2]>,
    /// when each word starts, where that's known
    pub sung: Vec<f32>,
    /// slow and tender, 0..1
    pub tender: f32,
    /// loud guitars, 0..1
    pub heavy: f32,
    /// sad -1 .. 1 happy
    pub happy: f32,
    pub palette: Palette,
    /// a number that belongs to it
    pub own: u64,
    /// it isn't guessed: all of it was heard
    pub sure: bool,
    /// how big it is ten times a second, where that's known
    size: Vec<f32>,
}

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}
/// 0 at `a`, 1 at `b`, smooth in between.
pub fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Song {
    pub fn part(&self, t: f32) -> Option<&Part> {
        let i = self.parts.partition_point(|p| p.from <= t + 0.02);
        self.parts.get(i.checked_sub(1)?)
    }
    /// How big it is at `t`, 0..1.
    pub fn size(&self, t: f32) -> f32 {
        let part = self.part(t).map_or(0.5, |p| p.size);
        let x = (t * 10. - 0.5).max(0.);
        let g = |i: usize| self.size.get(i).copied().filter(|v| *v >= 0.);
        match (g(x as usize), g(x as usize + 1)) {
            (Some(a), Some(b)) => (part + (a + (b - a) * x.fract())) / 2.,
            _ => part,
        }
    }
    /// The next drop, and the last one.
    pub fn drops_around(&self, t: f32) -> (Option<Drop>, Option<Drop>) {
        let i = self.drops.partition_point(|d| d.at <= t + 0.005);
        (self.drops.get(i).copied(), i.checked_sub(1).and_then(|i| self.drops.get(i)).copied())
    }
    pub fn sings(&self, t: f32) -> bool {
        self.voice.iter().any(|v| (v[0]..v[1]).contains(&t))
    }
    /// Seconds since a word started.
    pub fn word(&self, t: f32) -> Option<f32> {
        let i = self.sung.partition_point(|s| *s <= t);
        Some(t - self.sung.get(i.checked_sub(1)?)?)
    }
    /// What it is, in a few words, for people.
    pub fn name(&self) -> String {
        let n = match self.night {
            _ if self.tender > 0.6 && self.happy < -0.1 => "slow and sad",
            _ if self.tender > 0.6 => "slow and warm",
            Night::Rave => "dance",
            Night::Gulf => "khaleeji",
            Night::Wedding => "arabic party",
            Night::Pop => "pop",
            Night::Camp => "acoustic",
            n => n.name(),
        };
        n.to_string()
    }
}

/// Everything anybody has said about the song so far.
#[derive(Default)]
pub struct Known {
    pub about: About,
    shape: Shape,
    fine: Fine,
    mood: Mood,
    /// Apple's ear, once per piece it was given
    apple: Vec<Heard>,
    /// the seconds of the song that `fine` covers
    span: Option<[f32; 2]>,
    /// it's not known where in the song that is
    adrift: bool,
    /// its beats, where somebody has already counted them
    grid: Option<std::sync::Arc<Grid>>,
}

/// Puts sound into `Known`, a bit at a time.
pub struct Taker {
    rate: f32,
    ear: Ear,
    sieve: Sieve,
    grains: Vec<u8>,
    /// the song's time of the next sample, and of the first grain that's waiting
    at: f64,
    from: f64,
    /// the loudest lately, so a far away speaker counts like a near one
    top: f32,
    even: bool,
}
impl Taker {
    /// `even`: it's a file, as loud as it was made. Otherwise it comes through the air.
    /// (A grain is a hundredth of a second, so the rate has to be a multiple of a hundred: 44100, 48000, 24000.)
    pub fn new(rate: f32, at: f32, even: bool) -> Self {
        Self { rate, ear: Ear::new(rate), sieve: Sieve::new(rate as f64), grains: vec![], at: at as f64, from: at as f64, top: 0.02, even }
    }
    pub fn now(&self) -> f32 {
        self.at as f32
    }
    pub fn take(&mut self, k: &mut Known, s: &[f32], mut also: impl FnMut(f32, &[f32; 32])) {
        for c in s.chunks(2048) {
            let gain = if self.even {
                1.
            } else {
                let p = c.iter().fold(0f32, |a, v| a.max(v.abs()));
                self.top = (self.top * (1. - c.len() as f32 / self.rate / 14.)).max(p).max(0.004);
                0.8 / self.top
            };
            let two: Vec<f64> = c.iter().flat_map(|v| [(*v * gain) as f64; 2]).collect();
            let (at, rate) = (self.at, self.rate as f64);
            self.ear.listen(&two, 1., |i, h| {
                // the ear looks back a little
                let t = (at + i as f64 / rate) as f32 - 0.02;
                if t >= 0. {
                    k.shape.know(t, thirds(&h.spec));
                    // a microphone hears too little of the highs to say how a song feels
                    if self.even {
                        k.mood.hear(t, &h.spec);
                    }
                }
                also(t, &h.spec);
            });
            for v in c {
                if let Some(g) = self.sieve.push(*v as f64 * gain as f64) {
                    self.grains.extend(g);
                }
            }
            self.at += c.len() as f64 / rate;
        }
        self.settle(k);
    }
    fn settle(&mut self, k: &mut Known) {
        let n = self.grains.len() / 3;
        if n == 0 {
            return;
        }
        k.fine.put(self.from as f32, &self.grains);
        let to = self.from + n as f64 * 0.01;
        let s = k.span.get_or_insert([self.from as f32, to as f32]);
        (s[0], s[1]) = (s[0].min(self.from as f32), s[1].max(to as f32));
        self.from = to;
        self.grains.clear();
    }
}

/// The same beats, measured to a thousandth: half a minute has to tell where they are three minutes later. Slides an even
/// row of beats over everything that starts in there until most of it falls on one.
fn steady(f: &Fine, [a, z]: [f32; 2], step: f32, from: f32) -> (f32, f32) {
    let (a, z) = ((a * 100.) as usize, ((z * 100.) as usize).min(f.grains()));
    if z < a + 400 {
        return (step, from);
    }
    let mut up = vec![0f32; z - a];
    for (b, w) in [1., 0.7, 0.6].into_iter().enumerate() {
        let p: Vec<f32> = (a..z).map(|i| f.power(i, b)).collect();
        let loud = p.iter().copied().fold(0., f32::max).max(1e-9);
        let db: Vec<f32> = p.iter().map(|v| 10. * (v / loud + 2e-3).log10()).collect();
        for i in 3..db.len() - 2 {
            up[i] += w * ((db[i] + db[i + 1]) / 2. - (db[i - 1] + db[i - 2] + db[i - 3]) / 3.).clamp(0., 14.);
        }
    }
    let at = |x: f32| {
        let i = x.floor();
        let g = |k: f32| up.get(k.max(0.) as usize).copied().unwrap_or(0.);
        g(i) + (g(i + 1.) - g(i)) * (x - i)
    };
    // turned around its middle, so how long a beat is and where they are can be found one after the other
    let mid = (a + z) as f32 / 2. - a as f32;
    let (s0, m0) = (step * 100., { let f = from * 100. - a as f32; f + ((mid - f) / (step * 100.)).round() * step * 100. });
    let n = (mid / s0) as i32 - 1;
    let fit = |s: f32, m: f32| (-n..=n).map(|k| at(m + k as f32 * s)).sum::<f32>();
    let mut best = (fit(s0, m0) * 1.02, s0, m0);
    for (wide, late) in [(0.012, 7.), (0.0012, 1.)] {
        let (_, s, m) = best;
        for i in -40..=40 {
            for j in -7..=7 {
                let (p, q) = (s * (1. + wide * i as f32 / 40.), m + late * j as f32 / 7.);
                let v = fit(p, q);
                if v > best.0 {
                    best = (v, p, q);
                }
            }
        }
    }
    // what's made on a computer goes at a whole number of beats a minute
    let bpm = 6000. / best.1;
    let step = if (bpm - bpm.round()).abs() < 0.09 { 6000. / bpm.round() } else { best.1 };
    (step / 100., (best.2 + a as f32) / 100.)
}

impl Known {
    pub fn new(about: About) -> Self {
        let mut shape = Shape::default();
        shape.lasts(about.seconds);
        Self { about, shape, ..Default::default() }
    }
    /// From somebody who has ears of his own: what he knows of the song so far.
    pub fn of(about: About, shape: &Shape, fine: &Fine, mood: &Mood, grid: std::sync::Arc<Grid>) -> Self {
        let mut shape = shape.clone();
        shape.lasts(about.seconds);
        let (all, heard) = (fine.grains() as f32 / 100., fine.seconds());
        // a few holes don't matter; if it's only the end of it, then it's that
        let span = (heard > 4.).then_some([if heard > all * 0.8 { 0. } else { all - heard }, all]);
        Self { about, shape, fine: fine.clone(), mood: mood.clone(), span, grid: Some(grid), ..Default::default() }
    }
    /// What comes next is from somewhere in the song, nobody knows where.
    pub fn adrift(&mut self) {
        self.adrift = true;
    }
    /// How many seconds of it were heard.
    pub fn seconds(&self) -> f32 {
        self.shape.seconds()
    }
    pub fn apple(&mut self, h: Heard) {
        self.apple.push(h);
    }
    /// All of it, or nearly: worth keeping, and nothing's guessed any more.
    pub fn whole(&self) -> bool {
        !self.adrift && self.about.seconds > 30. && self.shape.seconds() > self.about.seconds * 0.88
    }
    pub fn bytes(&self) -> Vec<u8> {
        let (s, f, m) = (self.shape.bytes(), self.fine.bytes(), self.mood.bytes());
        let [a, z] = self.span.unwrap_or([0., 0.]);
        let mut out = b"lamp2".to_vec();
        out.push(self.adrift as u8);
        out.extend([a, z].iter().flat_map(|v| v.to_le_bytes()));
        for p in [&s, &f, &m] {
            out.extend((p.len() as u32).to_le_bytes());
            out.extend(p.iter());
        }
        out
    }
    /// What was kept from the last time.
    pub fn remember(&mut self, b: &[u8]) -> bool {
        let Some((head, mut b)) = b.strip_prefix(b"lamp2").and_then(|b| b.split_first_chunk::<9>()) else { return false };
        let at = |i: usize| f32::from_le_bytes(head[i..i + 4].try_into().unwrap());
        let (adrift, span) = (head[0] != 0, [at(1), at(5)]);
        let mut next = || -> Option<Vec<u8>> {
            let (n, r) = b.split_first_chunk::<4>()?;
            let n = u32::from_le_bytes(*n) as usize;
            let v = r.get(..n)?.to_vec();
            b = &r[n..];
            Some(v)
        };
        let (Some(s), Some(f), Some(m)) = (next(), next(), next()) else { return false };
        self.shape = Shape::from_bytes(&s);
        self.shape.lasts(self.about.seconds);
        self.fine = Fine::from_bytes(&f);
        self.mood = Mood::from_bytes(&m).unwrap_or_default();
        self.span = (span[1] > span[0]).then_some(span);
        self.adrift = adrift;
        true
    }

    /// The beats, from the best source there is.
    fn beats(&self, long: f32, drops: &[(f32, f32)], sung: Option<f32>) -> Beats {
        // even beats through a few that are known: how long one is, and where they are
        let line = |at: &[f32]| -> Option<(f32, f32)> {
            let n = at.len();
            if n < 8 {
                return None;
            }
            let mut d: Vec<f32> = at.windows(2).map(|w| w[1] - w[0]).collect();
            d.sort_by(f32::total_cmp);
            let mid = d[d.len() / 2];
            // number them by how far apart they are, so a missing one doesn't shift the rest
            let mut k = 0.;
            let p: Vec<(f32, f32)> = at.iter().enumerate().map(|(i, t)| { if i > 0 { k += ((t - at[i - 1]) / mid).round().max(0.); } (k, *t) }).collect();
            let m = p.len() as f32;
            let (sx, sy) = p.iter().fold((0., 0.), |a, v| (a.0 + v.0, a.1 + v.1));
            let (mx, my) = (sx / m, sy / m);
            let (a, b) = p.iter().fold((0., 0.), |s, v| (s.0 + (v.0 - mx) * (v.1 - my), s.1 + (v.0 - mx).powi(2)));
            let long = a / b.max(1e-6);
            (0.25..1.6).contains(&long).then_some((long, my - mx * long))
        };
        let near = |v: &[f32], t: f32| v.iter().copied().min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs()));
        if let Some(a) = self.apple.iter().max_by(|a, b| a.seconds.total_cmp(&b.seconds)).filter(|a| a.beats.len() >= 8) {
            let at: Vec<f32> = a.beats.iter().map(|b| b + a.from).collect();
            let one = near(&a.bars, a.bars.get(a.bars.len() / 2).copied().unwrap_or(0.)).and_then(|b| (0..a.beats.len()).find(|i| (a.beats[*i] - b).abs() < 0.06)).unwrap_or(0) as i32;
            if a.from < 2. && a.seconds > long * 0.88 {
                let bpm = line(&at).map_or(a.bpm.unwrap_or(120.), |l| 60. / l.0);
                return Beats { first: (-one).rem_euclid(4), at, bpm };
            }
            if let Some((step, from)) = line(&at) {
                return Beats::even(from + ((at[one as usize] - from) / step).round() * step, 0, step, long).tidy();
            }
        }
        let all = self.grid.clone().unwrap_or_else(|| std::sync::Arc::new(Grid::of(&self.fine, drops)));
        let [a, z] = self.span.unwrap_or([0., 0.]);
        let t: Vec<&lamp_core::grid::Tick> = all.ticks.iter().filter(|t| t.at >= a - 0.05 && t.at <= z).collect();
        if all.trust > 0.12 && t.len() >= 8 {
            if a < 3. && z > long * 0.88 {
                return Beats { at: t.iter().map(|t| t.at).collect(), first: t[0].num, bpm: all.at((a + z) / 2.).map_or(120., |h| h.bpm) };
            }
            let at: Vec<f32> = t.iter().map(|t| t.at).collect();
            if let Some((step, from)) = line(&at) {
                let one = t.iter().find(|t| t.of_bar == 0).unwrap_or(&t[0]).at;
                let (step, from) = steady(&self.fine, [a, z], step, from);
                return Beats::even(from + ((one - from) / step).round() * step, 0, step, long).tidy();
            }
        }
        // nothing: a calm pulse from the first word on
        let step = 60. / self.apple.iter().find_map(|a| a.bpm).filter(|b| (50. ..200.).contains(b)).unwrap_or(100.);
        Beats::even(sung.unwrap_or(0.), 0, step, long).tidy()
    }

    pub fn work_out(&self) -> Song {
        let about = self.about.clone();
        let mut lines = say::timed(&about.words);
        if lines.is_empty() {
            lines = say::lrc(&about.lyrics);
        }
        let text = if lines.is_empty() { about.lyrics.clone() } else { lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n") };
        let words = Words::read(&text);
        let long = about.seconds.max(self.shape.seconds()).max(lines.last().map_or(0., |l| l.at + 8.)).max(30.);
        let mut shape = self.shape.clone();
        let mut plan = shape.plan();
        if !self.adrift {
            plan = plan.sharpen(&self.fine);
        }
        let whole = plan.whole && !self.adrift;

        // what kind of night
        let raps = words.as_ref().and_then(|w| self.mood.raps(w));
        let rap = raps.is_some_and(|r| r > 0.);
        let genre = about.genre.to_lowercase();
        let rock = ["rock", "metal", "punk", "grunge", "alternative"].iter().any(|g| genre.contains(g));
        let tender = match &words {
            Some(w) if rap => self.mood.aches(w),
            _ if rock => self.mood.weeps(),
            _ => self.mood.tender(),
        }
        .map(|m| m + words.as_ref().map_or(0., |w| w.sad * 0.3))
        // people don't cry in a club, even if the bit that was heard is the quiet one
        .map(|m| if !["dance", "electro", "house", "techno", "edm", "trance", "dubstep"].iter().any(|g| genre.contains(g)) { m } else { m - 2.4 })
        // nothing heard yet: what it says has to do
        .or(words.as_ref().map(|w| w.sad * 0.8 - 0.6));
        let hints = if self.adrift { vec![] } else { plan.hints() };
        let sung = lines.iter().find(|l| !l.text.is_empty()).map(|l| l.at);
        let beats = self.beats(long, &hints, sung);
        let bpm = beats.bpm;
        let night = night::night(night::Ear { rock: self.mood.heavy(), rap: raps, slow: tender.is_some_and(|t| t > 0.), bpm }, &about.who, &about.title, Some(&about.genre).filter(|g| !g.is_empty()).map(|g| g.as_str()), Night::default());
        let slow_kind = matches!(night, Night::Camp | Night::Hall | Night::Lounge | Night::Den);
        let tender = ease(-1.4, 1.6, tender.unwrap_or(if slow_kind { 1. } else { -0.6 }));
        let heavy = if rock || self.mood.heavy().is_some() && night == Night::Band { ease(-1., 2., self.mood.heavy().unwrap_or(1.)) } else { 0. };
        // nobody nods twice as fast as they feel it
        let beats = if tender > 0.55 && bpm > 112. || night == Night::Rap && bpm > 122. || bpm > 178. { beats.half() } else { beats };
        let minor = self.apple.iter().find_map(|a| a.minor);
        let happy = (minor.map_or(0., |m| if m { -0.35 } else { 0.35 }) - words.map_or(0., |w| w.sad * 0.22) + if tender > 0.5 { -0.1 } else { 0.1 }).clamp(-1., 1.);

        // its parts
        let mut drops: Vec<Drop> = if self.adrift { vec![] } else { plan.drops.iter().map(|d| Drop { at: d.at, power: d.power }).collect() };
        let dance = matches!(night, Night::Rave | Night::Club | Night::Yard | Night::Meet);
        let mut parts = if whole { by_ear(&plan, &shape, &drops, long) } else { by_words(&lines, long, dance, &beats) };
        if !whole {
            // what thirty seconds have in them is still true
            for d in &mut drops {
                d.at = beats.bar(d.at, 0.25);
            }
            for p in parts.iter().filter(|p| p.kind == Kind::Drop || p.kind == Kind::Chorus && tender < 0.5) {
                if drops.iter().all(|d| (d.at - p.from).abs() > 6.) && p.from > 4. {
                    drops.push(Drop { at: p.from, power: if p.kind == Kind::Drop { 0.9 } else { 0.7 } });
                }
            }
            drops.sort_by(|a, b| a.at.total_cmp(&b.at));
        }
        if tender > 0.55 {
            // nobody drops anything in a ballad, it only opens up
            drops.iter_mut().for_each(|d| d.power *= 0.35);
            parts.iter_mut().filter(|p| p.kind == Kind::Drop).for_each(|p| p.kind = Kind::Chorus);
        }
        number(&mut parts);
        let voice = match self.apple.iter().max_by(|a, b| a.seconds.total_cmp(&b.seconds)).filter(|a| a.seconds > long * 0.88 && !a.voice.is_empty()) {
            Some(a) => a.voice.iter().map(|v| v.map(|t| t + a.from)).collect(),
            None => lines
                .iter()
                .enumerate()
                .filter(|(_, l)| !l.text.is_empty())
                .map(|(i, l)| [l.at, l.end.unwrap_or(l.at + 0.8 + l.text.chars().count() as f32 * 0.09).min(lines.get(i + 1).map_or(f32::MAX, |n| n.at))])
                .collect(),
        };
        let size: Vec<f32> = if whole { (0..(long * 10.) as usize).map(|i| plan.size(i as f32 / 10. + 0.05).unwrap_or(-1.)).collect() } else { vec![] };
        let own = hash(if about.key.is_empty() { &about.title } else { &about.key });
        let palette = Palette::of_cover(&about.cover).unwrap_or(if tender > 0.6 && happy < 0. { Palette::of_tears() } else { Palette::of_night(night) });
        let sung = lines.iter().flat_map(|l| l.words.iter().map(|w| w.0)).collect();
        Song { night, beats, parts, drops, said: say::acts(&lines, 11.), voice, sung, tender, heavy, happy, palette, own, sure: whole, size, about }
    }
}

impl Beats {
    /// Bars start on multiples of four, and counting starts near nothing.
    fn tidy(mut self) -> Self {
        let low = self.first.div_euclid(4) * 4;
        self.first -= low;
        self
    }
}

fn number(parts: &mut [Part]) {
    let mut n = std::collections::HashMap::<u8, u32>::new();
    for p in parts {
        let k = n.entry(p.kind as u8).or_default();
        p.nth = *k;
        *k += 1;
    }
}

/// All of it was heard: where it turns into something else, and how big each part is.
fn by_ear(plan: &lamp_core::shape::Plan, shape: &Shape, drops: &[Drop], long: f32) -> Vec<Part> {
    let _ = shape;
    let mean = |a: f32, b: f32| {
        let v: Vec<f32> = (0..((b - a) * 5.).max(1.) as usize).filter_map(|i| plan.size(a + i as f32 / 5.)).collect();
        if v.is_empty() { None } else { Some(v.iter().sum::<f32>() / v.len() as f32) }
    };
    // where it gets a lot louder or quieter and stays that way
    let mut cuts: Vec<f32> = drops.iter().map(|d| d.at).collect();
    let mut by: Vec<(f32, f32)> = (0..(long * 4.) as usize)
        .map(|i| i as f32 / 4.)
        .filter_map(|t| Some(((mean(t, t + 5.)? - mean((t - 5.).max(0.), t)?).abs(), t)))
        .filter(|c| c.0 > 0.13)
        .collect();
    by.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, t) in by {
        if cuts.iter().all(|c| (c - t).abs() > 7.) && t > 4. && t < long - 5. {
            cuts.push(t);
        }
    }
    cuts.sort_by(f32::total_cmp);
    cuts.insert(0, 0.);
    let n = cuts.len();
    (0..n)
        .map(|i| {
            let (a, b) = (cuts[i], cuts.get(i + 1).copied().unwrap_or(long));
            let size = mean(a, b).unwrap_or(0.5);
            let drop = drops.iter().any(|d| (d.at - a).abs() < 0.3 && d.power > 0.5);
            let next = drops.iter().any(|d| (d.at - b).abs() < 0.3 && d.power > 0.5);
            let kind = match () {
                _ if i == 0 && size < 0.5 => Kind::Intro,
                _ if i + 1 == n && size < 0.45 && n > 1 => Kind::Outro,
                _ if drop && size > 0.5 => Kind::Drop,
                _ if next && b - a < 24. => Kind::Build,
                _ if size > 0.72 => Kind::Chorus,
                _ if size < 0.36 => Kind::Break,
                _ => Kind::Verse,
            };
            Part { from: a, to: b, kind, size, nth: 0 }
        })
        .collect()
}

/// Only its words are known: what's sung more than once is the chorus, and where nobody sings for a while the music
/// speaks.
fn by_words(lines: &[say::Line], long: f32, dance: bool, beats: &Beats) -> Vec<Part> {
    let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let sung: Vec<(f32, String)> = lines.iter().map(|l| (l.at, plain(&l.text))).filter(|l| l.1.chars().count() > 3).collect();
    let bar = 240. / beats.bpm.max(40.);
    if sung.len() < 6 {
        // no words either: it grows, breathes, and comes back bigger, eight bars at a time
        let step = (bar * 8.).clamp(9., 24.);
        let n = (long / step).ceil().max(1.) as usize;
        const WAVE: [(Kind, f32); 8] = [(Kind::Verse, 0.45), (Kind::Verse, 0.55), (Kind::Build, 0.62), (Kind::Chorus, 0.85), (Kind::Chorus, 0.8), (Kind::Break, 0.38), (Kind::Build, 0.6), (Kind::Chorus, 0.92)];
        return (0..n)
            .map(|i| {
                let (kind, size) = match i {
                    0 => (Kind::Intro, 0.32),
                    i if i + 1 == n && n > 3 => (Kind::Outro, 0.3),
                    i => WAVE[(i - 1) % 8],
                };
                Part { from: beats.bar(i as f32 * step, bar), to: (i + 1) as f32 * step, kind, size, nth: 0 }
            })
            .collect::<Vec<_>>()
            .joined(long);
    }
    // how often each line comes back, not counting right after itself
    let back = |k: usize| sung.iter().any(|o| o.1 == sung[k].1 && (o.0 - sung[k].0).abs() > 22.);
    // verses: lines without a long pause between them, of one sort
    let mut st: Vec<(f32, f32, bool)> = vec![];
    let hook: Vec<bool> = (0..sung.len()).map(back).collect();
    // one odd line in a chorus is still the chorus, and one that comes back in a verse isn't one
    let smooth: Vec<bool> = (0..sung.len()).map(|i| { let (a, z) = (i.saturating_sub(1), (i + 2).min(sung.len())); hook[a..z].iter().filter(|h| **h).count() * 2 > z - a }).collect();
    for (i, (at, w)) in sung.iter().enumerate() {
        let end = at + (0.8 + w.chars().count() as f32 * 0.10).min(6.);
        let end = sung.get(i + 1).map_or(end, |n| if n.0 - at < bar * 2.2 { n.0 } else { end });
        match st.last_mut().filter(|s| at - s.1 < bar * 1.2 && s.2 == smooth[i]) {
            Some(s) => s.1 = end,
            None => st.push((*at, end, smooth[i])),
        }
    }
    // a chorus of one line isn't one
    st.retain(|s| s.1 - s.0 > 1.);
    let mut out: Vec<Part> = vec![];
    let mut put = |from: f32, kind: Kind, size: f32| out.push(Part { from, to: 0., kind, size, nth: 0 });
    if st[0].0 > bar * 1.5 {
        put(0., Kind::Intro, 0.34);
    }
    let last = st.len() - 1;
    for (i, s) in st.iter().enumerate() {
        let from = beats.bar(s.0 - 0.1, bar * 0.45);
        let long_one = s.1 - s.0 > bar * 2.5;
        if s.2 && long_one {
            put(from, Kind::Chorus, 0.82);
        } else {
            // right before the chorus it's going somewhere
            put(from, Kind::Verse, if i > last / 2 { 0.56 } else { 0.5 });
        }
        let next = st.get(i + 1).map_or(long, |n| n.0);
        if next - s.1 > bar * 3. {
            let at = beats.bar(s.1 + bar * 0.4, bar * 0.6);
            if i == last {
                put(at, if long - s.1 > 20. && dance { Kind::Drop } else { Kind::Outro }, if dance { 0.8 } else { 0.36 });
            } else if dance {
                put(at, Kind::Drop, 0.95);
            } else {
                put(at, Kind::Break, 0.55);
            }
        }
    }
    // the last chorus is the biggest
    if let Some(p) = out.iter_mut().rev().find(|p| p.kind == Kind::Chorus) {
        p.size = 0.95;
    }
    out.joined(long)
}
trait Joined {
    fn joined(self, long: f32) -> Self;
}
impl Joined for Vec<Part> {
    /// One after the other, without gaps, and none that's over before it starts.
    fn joined(mut self, long: f32) -> Self {
        self.sort_by(|a, b| a.from.total_cmp(&b.from));
        if let Some(p) = self.first_mut() {
            p.from = 0.;
        }
        self.retain(|p| p.from < long - 1.);
        let mut out: Vec<Part> = vec![];
        for p in self {
            match out.last_mut() {
                // too short to be a part, or just more of the same
                Some(o) if p.from - o.from <= 2. => {}
                Some(o) if o.kind == p.kind && matches!(p.kind, Kind::Verse | Kind::Chorus) && p.from - o.from < 13. => o.size = o.size.max(p.size),
                _ => out.push(p),
            }
        }
        for i in 0..out.len() {
            out[i].to = out.get(i + 1).map_or(long, |n| n.from);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;
    /// Kick, clap, hats and a bass note, as sound.
    pub fn track(bpm: f32, from: f32, secs: f32, big: impl Fn(f32) -> f32) -> Vec<f32> {
        let rate = 44100.;
        let mut seed = 1u32;
        (0..(secs * rate) as usize)
            .map(|i| {
                let t = i as f32 / rate;
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let hiss = (seed >> 16) as f32 / 32768. - 1.;
                let b = (t - from) * bpm / 60.;
                let since = |every: f32, at: f32| (b - at).rem_euclid(every) * 60. / bpm;
                let (k, c, h) = (since(1., 0.), since(2., 1.), since(0.5, 0.25));
                let g = big(t);
                let kick = (TAU * (48. * k + 5. * (1. - (-k * 30.).exp()))).sin() * (-k * 12.).exp() * g;
                let clap = hiss * (-c * 22.).exp() * 0.35 * g;
                let hat = hiss * (-h * 60.).exp() * 0.18 * g;
                let pad = ((TAU * 220. * t).sin() + (TAU * 277. * t).sin()) * 0.05;
                (kick * 0.7 + clap + hat + pad).clamp(-1., 1.)
            })
            .collect()
    }
    fn hear(about: About, s: &[f32], at: f32) -> Known {
        let mut k = Known::new(about);
        Taker::new(44100., at, true).take(&mut k, s, |_, _| {});
        k
    }
    #[test]
    fn thirty_seconds_tell_every_beat() {
        // half a minute out of the middle, a bar starts 1.3 seconds into it
        let s = track(124., 1.3, 30., |_| 1.);
        let k = hear(About { seconds: 200., ..Default::default() }, &s, 63.);
        let g = k.work_out();
        assert!((g.beats.bpm - 124.).abs() < 0.4, "{}", g.beats.bpm);
        for t in [2.0f32, 64.3, 120., 190.] {
            let (b, want) = (g.beats.at(t).unwrap(), (t - 64.3) * 124. / 60.);
            let d = (b - want).rem_euclid(1.);
            // two minutes away from what was heard it's still within a tenth of a beat
            assert!(d.min(1. - d) < 0.12, "at {t}: {b}, {want}");
        }
        assert!(!g.sure);
    }
    #[test]
    fn half_as_fast_is_the_same_bars() {
        let b = Beats { at: (0..64).map(|i| i as f32 * 0.4).collect(), first: 3, bpm: 150. };
        let h = b.clone().half();
        // the first of every other bar stays the first of one
        assert_eq!((h.bpm, h.at(b.when(8.)).unwrap().round(), h.at(b.when(16.)).unwrap().round()), (75., 4., 8.));
    }
    #[test]
    fn heard_all_of_it() {
        let s = track(126., 0.4, 100., |t| match t { t if t < 30. => 0.12, t if t < 60. => 1., t if t < 75. => 0.1, _ => 1. });
        let k = hear(About { seconds: 100., key: "x".into(), ..Default::default() }, &s, 0.);
        assert!(k.whole());
        let g = k.work_out();
        assert!(g.sure && g.drops.len() == 2 && (g.drops[0].at - 30.).abs() < 0.6 && (g.drops[1].at - 75.).abs() < 0.6, "{:?} {:?}", g.drops, g.parts);
        assert_eq!(g.part(40.).unwrap().kind, Kind::Drop);
        assert!(g.size(45.) > 0.7 && g.size(68.) < 0.45);
        // and it's the same after it was put away
        let mut again = Known::new(k.about.clone());
        assert!(again.remember(&k.bytes()));
        let h = again.work_out();
        assert_eq!((g.drops.len(), g.parts.len(), g.beats.at.len()), (h.drops.len(), h.parts.len(), h.beats.at.len()));
        assert!(!again.remember(b"rubbish") && !again.remember(b"lamp2\x00\x00\x00\x00\x00\x00\x00\x00\x00\xff\xff\xff\xff"));
    }
    #[test]
    fn the_chorus_is_what_comes_back() {
        let mut l = String::new();
        let mut line = |t: f32, s: &str| l.push_str(&format!("[{:02}:{:05.2}] {s}\n", (t / 60.) as i32, t % 60.));
        for (k, t0) in [15., 75., 135.].into_iter().enumerate() {
            for i in 0..6 {
                line(t0 + i as f32 * 4., &format!("something else is sung here {k} {i} every time"));
            }
            for (i, s) in ["take me to the river tonight", "we were never coming home", "hold me till the morning light", "we were never all alone"].iter().enumerate() {
                line(t0 + 24. + i as f32 * 4., s);
            }
        }
        let s = Known::new(About { seconds: 200., lyrics: l, genre: "Pop".into(), ..Default::default() }).work_out();
        assert_eq!(s.part(5.).unwrap().kind, Kind::Intro);
        assert_eq!(s.part(25.).unwrap().kind, Kind::Verse);
        for t in [45., 106., 168.] {
            assert_eq!(s.part(t).unwrap().kind, Kind::Chorus, "{t} {:#?}", s.parts);
        }
        assert_eq!(s.part(165.).unwrap().nth, 2);
        assert!(s.parts.windows(2).all(|w| w[0].to == w[1].from) && s.parts.last().unwrap().to == 200.);
    }
    #[test]
    fn apples_beats_count_the_most() {
        let mut k = Known::new(About { seconds: 180., ..Default::default() });
        let step = 60. / 98.;
        k.apple(Heard { from: 40., seconds: 30., bpm: Some(98.), beats: (0..48).map(|i| 0.2 + i as f32 * step).collect(), bars: (0..12).map(|i| 0.2 + (2 + i * 4) as f32 * step).collect(), minor: Some(true), ..Default::default() });
        let s = k.work_out();
        assert!((s.beats.bpm - 98.).abs() < 0.1);
        let b = s.beats.at(40.2 + 6. * step + 0.001).unwrap().rem_euclid(4.);
        assert!(b < 0.05 || b > 3.95, "{b}");
        assert!(s.happy < 0.);
    }
    #[test]
    fn knowing_nothing_is_fine() {
        let s = Known::new(About::default()).work_out();
        assert!(s.beats.at(3.).is_some() && !s.parts.is_empty());
        let _ = (s.size(1e6), s.part(-1.), s.name(), s.drops_around(9.));
    }
}
