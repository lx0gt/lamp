//! Decides what the lamps do now: which move fits this part of the song, in which of its colours, how bright. The room is
//! dark most of the time, and gets all it has where the song does.

use crate::{
    colour::{hex, mix, rgb, Palette, Rgb},
    ears::Ears,
    moves::{dice, hit, named, Cue, Move, ALL},
    place::Place,
    say::Act,
    song::{ease, Kind, Song},
};
use lamp_core::night::Night;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// How somebody likes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// the brightest it ever gets, 0..1
    pub bright: f32,
    /// how dark it is in between, 0 a glow .. 1 black
    pub dark: f32,
    /// how long a hit glows, 0 gone at once .. 1 long
    pub fade: f32,
    /// a move by its name, or empty: whatever fits
    pub only: String,
    /// colours of your own; empty: the cover's
    pub colours: Vec<u32>,
    /// words can change the lamps
    pub words: bool,
}
impl Default for Look {
    fn default() -> Self {
        Self { bright: 0.8, dark: 0.8, fade: 0.4, only: String::new(), colours: vec![], words: true }
    }
}
/// What one lamp gets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lit {
    pub col: Rgb,
    pub lev: f32,
}

/// At most three flashes a second, whatever the music does: more than that can make people ill.
#[derive(Default)]
struct Calm {
    /// when the last ones were
    at: Vec<f64>,
    low: f32,
    top: f32,
    up: bool,
    now: f64,
}
/// How much brighter the room has to get for it to count as a flash.
const FLASH: f32 = 0.16;
impl Calm {
    /// `m`: how bright the room would be. How bright it may be.
    fn may(&mut self, m: f32, dt: f32) -> f32 {
        self.now += dt as f64;
        self.at.retain(|t| self.now - t < 1.02);
        if self.up {
            self.top = self.top.max(m);
            if m < self.top - FLASH {
                (self.up, self.low) = (false, m);
            }
            return m;
        }
        self.low = self.low.min(m);
        if m > self.low + FLASH {
            if self.at.len() >= 3 {
                return self.low + FLASH * 0.95;
            }
            self.at.push(self.now);
            (self.up, self.top) = (true, m);
        }
        m
    }
}

pub struct Show {
    pub place: Place,
    pub look: Look,
    song: Arc<Song>,
    out: Vec<Lit>,
    /// how bright it has been lately
    mean: f32,
    calm: Calm,
    e: f32,
    /// how far the real beat is from the one that was worked out, in beats
    off: f32,
    /// 0 it plays .. 1 it's paused
    rest: f32,
    /// what it's doing, for whoever wants to show it
    pub doing: &'static str,
    voice: f32,
}

fn pool(kind: Kind, s: &Song, e: f32) -> (&'static [&'static str], f32) {
    use Kind::*;
    let slow = s.tender > 0.55;
    if slow {
        return match kind {
            Intro | Outro => (&["lone", "tide", "candle"], 32.),
            Verse | Build => (&["lone", "wander", "heart", "candle"], 16.),
            Chorus | Drop => (&["swell", "tide", "heart", "ripple"], 16.),
            Break => (&["stars", "tide", "wander"], 16.),
        };
    }
    let big = e > 0.85;
    match (kind, s.night) {
        (Intro, _) => (&["wander", "tide", "stars", "lone"], 16.),
        (Outro, _) => (&["tide", "stars", "candle"], 32.),
        (Break, Night::Rave | Night::Club | Night::Yard | Night::Meet) => (&["stars", "tide", "rain", "lone"], 16.),
        (Break, _) => (&["rain", "wander", "sweep", "tide"], 16.),
        (Verse | Build, Night::Rap | Night::Meet) => (&["lone", "roll", "slam", "heart", "wander"], 16.),
        (Chorus | Drop, Night::Rap | Night::Meet) => (&["roll", "slam", "burst", "cross", "quake"], if big { 8. } else { 16. }),
        (Verse | Build, Night::Gulf | Night::Wedding) => (&["swing", "wander", "sides", "count"], 16.),
        (Chorus | Drop, Night::Gulf | Night::Wedding) => (&["swing", "round", "sweep", "ripple", "burst"], 16.),
        (Verse | Build, Night::Band) => (&["sides", "cross", "lone", "count"], 16.),
        (Chorus | Drop, Night::Band) => (&["quake", "slam", "cross", "burst", "sides"], if big { 8. } else { 16. }),
        (_, Night::Hall) => (&["swell", "tide", "sweep", "ripple"], 16.),
        (Verse | Build, Night::Lounge | Night::Den | Night::Camp) => (&["candle", "wander", "tide", "heart"], 32.),
        (_, Night::Lounge | Night::Den | Night::Camp) => (&["sweep", "ripple", "wander", "swell"], 16.),
        (Verse | Build, _) => (&["wander", "count", "cross", "lone", "sides", "ripple"], 16.),
        (Chorus, _) => (&["ripple", "round", "sweep", "cross", "count", "sides"], if big { 8. } else { 16. }),
        (Drop, _) => (&["burst", "round", "roll", "cross", "slam", "ripple"], 8.),
    }
}

impl Show {
    pub fn new(place: Place) -> Self {
        let mut s = Self { out: vec![], place: Place::default(), look: Look::default(), song: Arc::new(crate::song::Known::default().work_out()), mean: 0., calm: Calm::default(), e: 0.4, off: 0., rest: 1., doing: "", voice: 0. };
        s.room(place);
        s
    }
    pub fn room(&mut self, place: Place) {
        self.out = vec![Lit::default(); place.lamps.len()];
        self.place = place;
    }
    pub fn song(&self) -> &Arc<Song> {
        &self.song
    }
    /// Another song, or the same one better known.
    pub fn play(&mut self, song: Arc<Song>) {
        if song.about.key != self.song.about.key || song.sure != self.song.sure {
            self.off = 0.;
        }
        self.song = song;
    }
    pub fn lit(&self) -> &[Lit] {
        &self.out
    }
    fn palette(&self) -> Palette {
        let own: Vec<Rgb> = self.look.colours.iter().map(|c| hex(*c)).collect();
        match own.len() {
            0 => self.song.palette,
            n => Palette(std::array::from_fn(|i| own[i % n])),
        }
    }
    /// The move for beat `b` of a part: the same part of the song looks the same when it comes back.
    fn choose(&self, kind: Kind, nth: u32, b: f32, e: f32) -> (Move, u64) {
        if let Some(m) = named(&self.look.only) {
            return (m, self.song.own);
        }
        let (names, long) = pool(kind, &self.song, e);
        let n = names.len() as u64;
        let first = (dice(self.song.own, kind as i64, 1) * n as f32) as u64;
        let step = 1 + (dice(self.song.own, kind as i64, 2) * (n - 1) as f32) as u64;
        let k = (b / long).floor().max(0.) as u64;
        // the second verse isn't quite the first one
        let again = if kind == Kind::Verse || kind == Kind::Drop { nth as u64 } else { 0 };
        // steps that visit all of them before one comes again
        let step = (step..).find(|s| gcd(*s, n) == 1).unwrap_or(1);
        let i = (first + (k + again) * step) % n;
        (named(names[i as usize]).unwrap_or(ALL[4]), self.song.own ^ (kind as u64) << 8 ^ k << 16)
    }

    /// `t`: where in the song it is. `ears`: what's heard in the room, if somebody listens.
    pub fn step(&mut self, t: f32, dt: f32, playing: bool, ears: Option<&Ears>) -> &[Lit] {
        let song = self.song.clone();
        let dt = dt.clamp(0.001, 0.2);
        let near = |k: f32| 1. - (-dt * k).exp();
        self.rest += (if playing { 0. } else { 1. } - self.rest) * near(if playing { 8. } else { 1.6 });
        let live = ears.map(|e| (e.now(), e.beat())).filter(|(n, _)| n.on);
        let nobody = song.about.title.is_empty() && song.about.key.is_empty();

        // the beat
        let made = song.beats.at(t).unwrap_or(t * 2.);
        let mut bpm = song.beats.bpm.clamp(40., 220.);
        let mut beat = made + self.off;
        if let (Some((n, count)), false) = (&live, song.sure) {
            if nobody {
                (beat, bpm) = (*count, n.bpm.clamp(50., 200.));
            } else if n.sure > 0.5 {
                // twice as fast or half as fast is the same beat
                let r = n.bpm / bpm;
                if (r - 1.).abs() < 0.05 {
                    let d = (n.phase - beat.rem_euclid(1.) + 0.5).rem_euclid(1.) - 0.5;
                    self.off += d * near(0.7);
                    beat = made + self.off;
                }
            }
        }
        let spb = 60. / bpm;

        // the part it's in, and how big it is
        let part = song.part(t).copied();
        let mut want = song.size(t);
        if let (Some((n, _)), false) = (&live, song.sure) {
            want = if nobody { n.size } else { want * 0.5 + n.size * 0.5 };
        }
        self.e += (want - self.e) * near(if want > self.e + 0.12 { 25. } else { 3. });
        let e = self.e;
        let (mut kind, nth, from) = part.map_or((Kind::Verse, 0, 0.), |p| (p.kind, p.nth, p.from));
        if nobody {
            kind = if e > 0.7 { Kind::Chorus } else if e < 0.3 { Kind::Break } else { Kind::Verse };
        }
        let b0 = song.beats.at(from).unwrap_or(0.).round();

        // on the way to a drop, or right after one
        let (next, last) = song.drops_around(t);
        let mut left = next.filter(|d| d.power > 0.4).map(|d| (d.at - t) / spb).filter(|b| *b < 16. && !nobody);
        // there's nothing to build up to when it's already as big as it gets
        left = left.filter(|b| *b < 4. || self.e < 0.72);
        let since = last.map_or(1e3, |d| (t - d.at) / spb);
        let force = last.map_or(0., |d| d.power);

        // how long a hit may glow: never longer than there's time for it to go dark again
        let slow = song.tender;
        let secs = (0.16 + 0.42 * self.look.fade) * (1. + 1.4 * slow);
        let fade = (secs / spb).clamp(0.22, if self.look.fade > 0.85 { 1.3 } else { 0.86 });

        let voice = if song.voice.is_empty() { 0.5 + 0.3 * e } else { song.sings(t) as i32 as f32 };
        self.voice += (voice - self.voice) * near(if voice > self.voice { 20. } else { 7. });
        let word = song.word(t).map_or(0., |s| hit(s, 0.34));
        let (mv, seed) = match left {
            Some(_) if self.look.only.is_empty() => (named("climb").unwrap(), song.own),
            _ => self.choose(kind, nth, beat - b0, e),
        };
        self.doing = mv.name;
        let cue = Cue { place: &self.place, beat, e, fade, left, since, voice: self.voice, word, high: live.as_ref().map_or(1., |l| l.0.high), t, seed };

        // the colours of this part
        let pal = self.palette();
        let turn = match kind { Kind::Drop => 2, Kind::Chorus => 0, Kind::Break => 3, Kind::Intro => 4, _ => 1 } as f32 + if kind == Kind::Verse { nth as f32 } else { 0. };
        // a small song is a small light
        let mut top = 0.26 + 0.50 * ease(0.1, 0.95, e);
        // all it has, for a moment
        let pop = if (0. ..12.).contains(&since) { force * (-since / 3.5).exp() } else { 0. };
        top += (1. - top) * pop;
        // it's been bright for a while: less now, or nothing stands out any more
        let allow = (0.085 + 0.15 * e + 0.05 * slow) * (1. + 0.8 * pop);
        let tame = (allow / self.mean.max(1e-3)).powf(1.5).clamp(0.40, 1.);
        let floor = (1. - self.look.dark) * 0.16 + 0.012 * (1. - e);
        let own = song.said.iter().rev().find(|s| s.at <= t + 0.02 && self.look.words).filter(|s| t - s.at < 12.).copied();

        let mut new: Vec<Lit> = Vec::with_capacity(self.out.len());
        for l in &self.place.lamps {
            let d = (mv.go)(&cue, l);
            let k = d.col + turn;
            let col = if mv.soft { pal.flow(k) } else { pal.pick(k.floor()) };
            let hits = d.lev * top * tame;
            // underneath it all, the part's darkest colour, only just there
            let bed = floor * (0.7 + 0.3 * ((l.turn + beat / 32.) * std::f32::consts::TAU).cos());
            let mut lit = if hits > bed { Lit { col, lev: hits } } else { Lit { col: pal.pick(turn + 3.), lev: bed } };
            if hits > bed && bed > 0. {
                lit.col = mix(pal.pick(turn + 3.), col, ease(0., 1., (hits - bed) / (hits + bed)));
            }
            if let Some(s) = own.filter(|_| left.is_none_or(|b| b > 4.)) {
                lit = act(s.act, (t - s.at) / spb, t, &cue, l, lit, top, &self.place);
            }
            new.push(lit);
        }
        // the drop itself: everything, whatever the move does
        if (0. ..1.).contains(&since) && force > 0.5 && self.look.only.is_empty() {
            for (n, l) in new.iter_mut().zip(&self.place.lamps) {
                let h = hit(since, 0.9) * force * if l.spot.strip { 0.8 } else { 1. };
                if h > n.lev {
                    *n = Lit { col: pal.pick(turn + if l.r < 0.36 { 2. } else { 0. }), lev: h };
                }
            }
        }
        // it's paused: a low, even glow
        if self.rest > 0.001 {
            for (n, l) in new.iter_mut().zip(&self.place.lamps) {
                let still = 0.13 * if l.spot.strip { 0.8 } else { 1. };
                n.lev += (still - n.lev) * self.rest;
                n.col = mix(n.col, pal.flow(l.turn), self.rest);
            }
        }
        // how bright the room is: a strip and a bulb count the same
        let room = |v: &[Lit]| v.iter().map(|l| l.lev).sum::<f32>() / v.len().max(1) as f32;
        let m = room(&new);
        let may = self.calm.may(m, dt);
        if may < m {
            new.iter_mut().for_each(|l| l.lev *= may / m);
        }
        self.mean += (may.min(m) - self.mean) * near(0.45);
        for (o, n) in self.out.iter_mut().zip(new) {
            // up at once, down no faster than a bulb can
            let lev = n.lev * self.look.bright;
            let slew = if mv.name == "lone" { 22. } else if mv.soft { 9. } else { 60. };
            o.lev += (lev - o.lev) * near(if lev > o.lev { slew * 1.6 } else { slew });
            o.col = if o.lev < 0.03 || !mv.soft { n.col } else { mix(o.col, n.col, near(9.)) };
        }
        &self.out
    }
}
fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// What a word does, `b` beats after it was sung.
#[allow(clippy::too_many_arguments)]
fn act(a: Act, b: f32, t: f32, c: &Cue, l: &crate::place::Lamp, was: Lit, top: f32, place: &Place) -> Lit {
    let strip = if l.spot.strip { 0.6 } else { 1. };
    let noise = |hz: f32| dice(41, l.spot.id as i64, (t * hz) as i64);
    // it comes at once and leaves slowly
    let keep = |long: f32| 1. - ease(long * 0.7, long, b);
    let over = |k: f32, new: Lit| if k <= 0. { was } else { Lit { col: mix(was.col, new.col, k), lev: was.lev + (new.lev - was.lev) * k } };
    match a {
        Act::Colour(h) => {
            let k = keep(8.);
            Lit { col: if k > 0. { mix(was.col, hex(h), k) } else { was.col }, lev: was.lev.max(hit(b, 1.6) * top * 0.8 * strip) }
        }
        Act::Dark => over(keep(4.), Lit { col: was.col, lev: was.lev * 0.04 }),
        Act::Up => over(keep(1.6), Lit { col: was.col, lev: (hit(b - l.r * 0.3, 1.6) * strip).max(was.lev) }),
        Act::Fire => over(keep(8.), Lit { col: rgb(0.015 + 0.055 * noise(7.), 1., 1.), lev: (0.25 + 0.6 * noise(11.)) * top * strip }),
        Act::Water => {
            let w = 0.5 + 0.5 * ((b / 4. - (l.spot.x + l.spot.y) * 0.22) * std::f32::consts::TAU).sin();
            over(keep(8.) * ease(0., 0.4, b), Lit { col: rgb(0.53 + 0.09 * w, 1., 1.), lev: (0.12 + 0.6 * w * w) * top * strip })
        }
        Act::Stars => over(keep(8.) * ease(0., 0.3, b), Lit { col: rgb(0.6, 0.25, 1.), lev: if noise(5.) > 0.72 { 0.9 * top * strip } else { 0.03 } }),
        Act::Sun => over(keep(8.), Lit { col: rgb(0.075 + 0.03 * l.r, 0.95, 1.), lev: ease(0., 4., b) * (1. - 0.45 * l.r) * top.max(0.6) * strip }),
        Act::Moon => over(keep(8.) * ease(0., 0.5, b), Lit { col: rgb(0.62, 0.35, 1.), lev: if l.r < 0.36 || place.spots < 4 && l.nth == 0 { 0.6 * top.max(0.5) } else { 0.02 } }),
        Act::Bolt => over(keep(1.5), Lit { col: rgb(0.62, 0.2, 1.), lev: if dice(c.seed, l.spot.id as i64, 8) > 0.45 { hit(b, 0.3).max(0.8 * hit(b - 0.55, 0.7)) * strip } else { 0. } }),
        Act::Heart => over(keep(6.), Lit { col: rgb(0.965, 1., 1.), lev: { let x = b.rem_euclid(2.); hit(x, 0.5).max(0.7 * hit(x - 0.35, 0.8)) * top * if l.r < 0.36 { 1. } else { 0.25 } } }),
        Act::Face(k) => over(keep(1.4), Lit { col: was.col, lev: if place.face(l, k, false) { hit(b, 1.4) * top.max(0.55) * strip } else { 0. } }),
        Act::Roll => {
            let n = (b * 4.).floor().min(12.);
            let k = 1 + (dice(c.seed, 5, n as i64) * 5.) as u8;
            over(keep(4.5), Lit { col: was.col, lev: if place.face(l, k, n as i64 % 2 == 0) { hit(b - n / 4., if n < 12. { 0.3 } else { 1.4 }) * top.max(0.5) * strip } else { 0. } })
        }
        Act::Spin => {
            let n = place.lamps.iter().filter(|o| !o.spot.strip && o.r >= 0.36).count().max(1) as f32;
            let d = (b * 4. - (l.nth as f32).rem_euclid(n)).rem_euclid(n) / 4.;
            over(keep(4.), Lit { col: was.col, lev: if l.r < 0.36 { 0. } else { hit(d, 0.4) * top.max(0.5) * strip } })
        }
        Act::Jump => over(keep(1.2), Lit { col: was.col, lev: hit(b, 0.8) * top.max(0.7) * strip }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::{About, Known};
    fn song(genre: &str, lyrics: &str, key: &str) -> Arc<Song> {
        Known::new(About { key: key.into(), title: "x".into(), genre: genre.into(), seconds: 200., lyrics: lyrics.into(), ..Default::default() }).work_out().into()
    }
    /// How bright the room is, fifty times a second.
    fn run(s: &mut Show, from: f32, to: f32) -> Vec<Vec<Lit>> {
        (0..((to - from) * 50.) as usize).map(|i| s.step(from + i as f32 / 50., 0.02, true, None).to_vec()).collect()
    }
    fn mean(v: &[Lit]) -> f32 {
        v.iter().map(|l| l.lev).sum::<f32>() / v.len() as f32
    }
    #[test]
    fn dark_most_of_the_time_and_bright_when_it_counts() {
        for g in ["Dance", "Hip-Hop/Rap", "Rock", "Pop", "Khaleeji", "R&B/Soul", "Jazz"] {
            let mut s = Show::new(Place::five(7));
            s.play(song(g, "", g));
            let m: Vec<f32> = run(&mut s, 0., 200.).iter().map(|f| mean(f)).collect();
            let all = m.iter().sum::<f32>() / m.len() as f32;
            assert!((0.03..0.24).contains(&all), "{g}: {all}");
            let top = m.iter().copied().fold(0., f32::max);
            assert!(top > if g == "Jazz" { 0.28 } else { 0.42 }, "{g}: {top}");
        }
    }
    #[test]
    fn never_more_than_three_flashes_a_second() {
        let mut c = Calm::default();
        // ten a second are asked for
        let v: Vec<f32> = (0..500).map(|i| { let m = if i % 5 < 2 { 0.9 } else { 0. }; c.may(m, 0.02) }).collect();
        let mut n = vec![];
        let (mut low, mut up) = (0f32, false);
        for (i, m) in v.iter().enumerate() {
            if up && *m < 0.3 { up = false; low = *m }
            if !up && *m > low + FLASH { n.push(i); up = true }
        }
        assert!(n.windows(4).all(|w| w[3] - w[0] >= 50), "{n:?}");
        assert!(n.len() > 20);
    }
    #[test]
    fn a_chorus_looks_like_the_last_one() {
        let mut l = String::new();
        for t0 in [20, 80, 140] {
            for i in 0..5 {
                l += &format!("[{:02}:{:02}.00] nothing twice {t0} {i} here\n", (t0 + i * 4) / 60, (t0 + i * 4) % 60);
            }
            for (i, w) in ["we go up and up again", "nobody can stop us now", "we go up and up again tonight", "this is where it all begins"].iter().enumerate() {
                let t = t0 + 20 + i * 4;
                l += &format!("[{:02}:{:02}.00] {w}\n", t / 60, t % 60);
            }
        }
        let g = song("Pop", &l, "a");
        let c: Vec<_> = g.parts.iter().filter(|p| p.kind == Kind::Chorus).copied().collect();
        assert_eq!(c.len(), 3);
        let mut s = Show::new(Place::five(0));
        s.play(g);
        let does: Vec<&str> = c.iter().map(|p| { s.step(p.from + 2., 0.02, true, None); s.doing }).collect();
        assert!(does[0] == does[1] && does[1] == does[2], "{does:?}");
        // another song does it its own way: among a few there are different ones
        let all: std::collections::HashSet<&str> = (0..12).map(|i| { let g = song("Pop", &l, &format!("k{i}")); let at = g.parts.iter().find(|p| p.kind == Kind::Chorus).unwrap().from + 2.; s.play(g); s.step(at, 0.02, true, None); s.doing }).collect();
        assert!(all.len() > 3, "{all:?}");
    }
    #[test]
    fn it_counts_in_goes_dark_and_drops() {
        let mut s = Show::new(Place::five(0));
        let g = song("Dance", "", "d");
        let d = *g.drops.iter().find(|d| d.at > 20.).unwrap();
        let spb = 60. / g.beats.bpm;
        s.play(g);
        let f = run(&mut s, d.at - 8., d.at + 1.);
        let at = |t: f32| mean(&f[((t + 8.) * 50.) as usize]);
        assert!(at(-0.12 * spb) < 0.05 && at(0.06) > 0.4, "{} {}", at(-0.12 * spb), at(0.06));
        let lit = |b: f32| f[((8. - b * spb + 0.05) * 50.) as usize].iter().filter(|l| l.lev > 0.15).count();
        assert_eq!([lit(4.), lit(3.), lit(2.), lit(1.)], [1, 2, 3, 4]);
    }
    #[test]
    fn red_is_red() {
        let mut s = Show::new(Place::five(0));
        s.play(song("Pop", "[00:20.00] red", "w"));
        run(&mut s, 18., 20.1);
        let f = run(&mut s, 20.1, 20.4);
        let l = f.last().unwrap().iter().max_by(|a, b| a.lev.total_cmp(&b.lev)).unwrap();
        assert!(l.col[0] > 0.9 && l.col[2] < 0.35, "{l:?}");
        s.look.words = false;
    }
    #[test]
    fn paused_is_a_quiet_glow_and_jumps_are_fine() {
        let mut s = Show::new(Place::five(7));
        s.play(song("Dance", "", "p"));
        run(&mut s, 60., 63.);
        for _ in 0..250 {
            s.step(63., 0.02, false, None);
        }
        assert!(s.lit().iter().all(|l| (0.06..0.2).contains(&l.lev)), "{:?}", s.lit());
        for t in [0., 199., -4., 1e5, 3.] {
            assert!(s.step(t, 0.02, true, None).iter().all(|l| l.lev.is_finite() && l.lev <= 1.));
        }
        s.room(Place::new(&[]));
        assert!(s.step(1., 0.02, true, None).is_empty());
    }
}
