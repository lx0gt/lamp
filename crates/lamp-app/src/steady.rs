//! Where the song is, between what the players say now and then. They're a little late, each time by a different
//! amount (Apple's only counts whole seconds), so going by every word of theirs made lyrics and bars run ahead and
//! back. This one only ever goes forward, a touch faster or slower until it's right; a real jump is believed once it's
//! said twice, or at once when lamp asked for it.

use std::collections::VecDeque;
use std::time::Instant;

/// Further off than this isn't a late report any more.
const FAR: f64 = 1.15;

pub struct Steady {
    born: Instant,
    run: bool,
    rate: f64,
    /// where it stands while it's stopped
    held: f64,
    /// song = time × rate + `a`, and `a` is on its way to `goal` since `since`
    a: f64,
    goal: f64,
    since: f64,
    haste: f64,
    said: VecDeque<(f64, f64)>,
    last: f64,
    odd: u8,
    asked: f64,
    fresh: bool,
}

impl Default for Steady {
    fn default() -> Self {
        Self { born: Instant::now(), run: false, rate: 1., held: 0., a: 0., goal: 0., since: 0., haste: 0., said: VecDeque::new(), last: 0., odd: 0, asked: -9., fresh: true }
    }
}

impl Steady {
    fn lean(&self, w: f64) -> f64 {
        let step = self.haste * self.rate * (w - self.since).max(0.);
        self.a + (self.goal - self.a).clamp(-step, step)
    }
    fn pos(&self, w: f64) -> f64 {
        if self.run {
            // nothing heard for a while: it's probably stuck
            let w = w.min(self.last + 4.);
            (w * self.rate + self.lean(w)).max(0.)
        } else {
            self.held
        }
    }
    fn stand(&mut self, w: f64, at: f64) {
        self.held = at;
        (self.a, self.goal, self.since, self.haste) = (at - w * self.rate, at - w * self.rate, w, 0.);
        self.said.clear();
        (self.odd, self.last) = (0, w);
    }
    fn state(&mut self, w: f64, run: bool, rate: f64) {
        if (run, rate) != (self.run, self.rate) {
            let p = self.pos(w);
            (self.run, self.rate) = (run, rate);
            self.stand(w, p);
        }
    }
    fn hear(&mut self, w: f64, x: f64) {
        self.last = w;
        let off = x - self.pos(w);
        if !self.run {
            // stopped: it's where it stopped, unless it's clearly somewhere else
            if off.abs() > FAR && w - self.asked > 0.9 {
                self.held = x;
            }
            return;
        }
        if std::mem::take(&mut self.fresh) && off.abs() < 20. && !(-0.6..0.).contains(&off) {
            self.stand(w, x);
        } else if off.abs() > if w - self.asked < 0.9 { 0.4 } else { FAR } {
            // once is a report from before a seek, twice is the truth
            self.odd += 1;
            if self.odd < 2 {
                return;
            }
            self.stand(w, x);
        }
        self.odd = 0;
        self.said.push_back((w, x - w * self.rate));
        while self.said.front().is_some_and(|s| w - s.0 > 3.) {
            self.said.pop_front();
        }
        // late is the only way they're wrong: the one furthest along is the nearest to the truth
        let best = self.said.iter().map(|s| s.1).fold(f64::MIN, f64::max);
        self.a = self.lean(w);
        (self.since, self.goal) = (w, best);
        self.haste = 0.04 + 0.16 * (best - self.a).abs().min(1.);
    }

    fn now(&self) -> f64 {
        self.born.elapsed().as_secs_f64()
    }
    /// A player says where it is.
    pub fn told(&mut self, x: f64) {
        self.hear(self.now(), x);
    }
    /// lamp puts it there: a seek, or a song that starts.
    pub fn put(&mut self, x: f64, new: bool) {
        let w = self.now();
        self.stand(w, x);
        (self.asked, self.fresh) = (w, new);
    }
    pub fn at(&mut self, run: bool, rate: f64) -> f64 {
        let w = self.now();
        self.state(w, run, rate);
        self.pos(w)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Plays `secs` with reports every half second put through `says`; the worst step back, and how far off it ended.
    fn run(says: impl Fn(f64, usize) -> f64) -> (f64, f64) {
        let mut s = Steady::default();
        s.state(0., true, 1.);
        let (mut was, mut back, mut n) = (0f64, 0f64, 0);
        for k in 0..60 * 20 {
            let w = k as f64 / 60.;
            if k % 31 == 7 {
                s.hear(w, says(w, n));
                n += 1;
            }
            let p = s.pos(w);
            back = back.max(was - p);
            was = p;
        }
        (back, was - 20.)
    }
    #[test]
    fn never_backwards() {
        // whole seconds only, the way Apple counts
        let (back, off) = run(|w, _| w.floor());
        assert!(back < 1e-9 && off.abs() < 0.3, "{back} {off}");
        // late by anything up to a third of a second
        let (back, off) = run(|w, n| w - [0.02, 0.3, 0.11, 0.25, 0.05][n % 5]);
        assert!(back < 1e-9 && off.abs() < 0.06, "{back} {off}");
        // one nonsense report
        let (back, _) = run(|w, n| if n == 9 { 0. } else { w });
        assert!(back < 1e-9);
    }
    #[test]
    fn a_seek_is_a_seek() {
        let mut s = Steady::default();
        s.state(0., true, 1.);
        s.hear(0.5, 0.5);
        s.stand(1., 60.);
        (s.asked, s.fresh) = (1., false);
        s.hear(1.1, 1.1); // still from before it
        assert!((s.pos(1.2) - 60.2).abs() < 0.01);
        s.hear(1.6, 60.55);
        assert!((s.pos(2.) - 61.).abs() < 0.1);
        // somebody seeks in the player itself
        s.hear(4., 100.);
        s.hear(4.5, 100.5);
        assert!((s.pos(4.6) - 100.6).abs() < 0.01);
        // stopping doesn't move it
        let p = s.pos(5.);
        s.state(5., false, 1.);
        s.hear(5.2, p - 0.4);
        assert_eq!(s.pos(9.), p);
    }
}
