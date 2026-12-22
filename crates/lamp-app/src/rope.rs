//! The earphone cable. A chain of points with weight: it hangs from the player's jack, runs off the bottom of the
//! screen, remembers being coiled up (so it never hangs quite straight), and swings, snakes and goes taut when the
//! player moves, when the mouse brushes past, or when you grab it and pull.
//!
//! Everything is in window pixels; y goes down.

pub type P = (f32, f32);

const SEG: f32 = 13.;
const GRAVITY: f32 = 2600.;
const H: f32 = 1. / 240.;
/// A mouse slower than this is reaching for the cable, not brushing past it.
const SWISH: f32 = 650.;

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}
fn len(a: P) -> f32 {
    a.0.hypot(a.1)
}

pub struct Rope {
    pub p: Vec<P>,
    was: Vec<P>,
    /// how far each point likes to sit off the line between its neighbours: the kinks left by its packaging
    curl: Vec<f32>,
    left_over: f32,
    still: f32,
    jack: P,
    dir: P,
    end: P,
    /// a point held by the mouse
    pub held: Option<(usize, P)>,
}

impl Rope {
    /// `jack`: where it plugs in, leaving in direction `dir`. `end`: where it leaves, below the screen.
    pub fn new(jack: P, dir: P, end: P, length: f32) -> Self {
        let n = (length / SEG).ceil() as usize + 1;
        // start as a slack curve, so the first moments aren't a snap
        let p: Vec<P> = (0..n)
            .map(|i| {
                let t = i as f32 / (n - 1) as f32;
                (jack.0 + (end.0 - jack.0) * t + (t * 9.).sin() * 10. * (1. - t), jack.1 + (end.1 - jack.1) * t)
            })
            .collect();
        // two waves that don't line up, so it doesn't look like a spring; the plug end is stiff
        let curl = (0..n)
            .map(|i| {
                let x = i as f32 * SEG;
                ((x / 23.).sin() * 0.105 + (x / 58. + 1.3).sin() * 0.050) * ((i as f32 - 2.) / 5.).clamp(0., 1.)
            })
            .collect();
        Self { was: p.clone(), p, curl, left_over: 0., still: 0., jack, dir, end, held: None }
    }

    /// Move the world along by `dt`. `brush`: the mouse and how fast it's going. True while anything still moves.
    pub fn step(&mut self, dt: f32, jack: P, dir: P, end: P, brush: Option<(P, P)>) -> bool {
        let moved = len(sub(jack, self.jack)) + len(sub(end, self.end)) + len(sub(dir, self.dir)) * 20.;
        let brushed = brush.is_some_and(|(at, v)| len(v) > SWISH && self.near(at, 16.).is_some());
        if moved > 0.05 || brushed || self.held.is_some() {
            self.still = 0.;
        }
        if self.still > 0.7 {
            return false;
        }
        let dt = dt.clamp(0., 0.05);
        self.left_over += dt;
        let steps = (self.left_over / H) as usize;
        self.left_over -= steps as f32 * H;
        let (j0, d0, e0) = (self.jack, self.dir, self.end);
        // a jump across the screen (another monitor, waking from sleep) isn't a yank
        if moved > 1200. {
            let d = sub(jack, j0);
            for q in self.p.iter_mut().chain(self.was.iter_mut()) {
                *q = (q.0 + d.0, q.1 + d.1);
            }
        }
        // pulled tight, it slides through your fingers as long as there's slack below them
        if let Some((i, at)) = self.held {
            let far = len(sub(at, jack));
            if far > i as f32 * SEG * 1.03 && i + 14 < self.p.len() {
                self.held = Some((i + 1 + (far / (i as f32 * SEG) > 1.2) as usize, at));
            }
        }
        let mut fastest = 0f32;
        for s in 1..=steps {
            let k = s as f32 / steps as f32;
            let mix = |a: P, b: P| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
            fastest = self.tick(mix(j0, jack), mix(d0, dir), mix(e0, end), brush);
        }
        if steps > 0 {
            (self.jack, self.dir, self.end) = (jack, dir, end);
            self.still = if fastest < 5. { self.still + dt } else { 0. };
        }
        true
    }

    /// One small step of time. Returns the speed of the fastest point.
    fn tick(&mut self, jack: P, dir: P, end: P, brush: Option<(P, P)>) -> f32 {
        let n = self.p.len();
        let dl = len(dir).max(1e-3);
        let second = (jack.0 + dir.0 / dl * SEG, jack.1 + dir.1 / dl * SEG);
        let mut fastest = 0f32;
        for i in 2..n - 1 {
            let (mut v, q) = (sub(self.p[i], self.was[i]), self.p[i]);
            // the air, and the cable's own friction
            v = (v.0 * 0.9905, v.1 * 0.9905);
            if let Some((at, bv)) = brush.filter(|b| len(b.1) > SWISH) {
                let d = len(sub(q, at));
                if d < 16. {
                    let k = (1. - d / 16.) * 0.10;
                    v = (v.0 + (bv.0 * H - v.0) * k, v.1 + (bv.1 * H - v.1) * k);
                }
            }
            // nothing here goes faster than a flick
            let l = len(v);
            let cap = 5200. * H;
            if l > cap {
                v = (v.0 * cap / l, v.1 * cap / l);
            }
            fastest = fastest.max(l / H);
            self.was[i] = q;
            self.p[i] = (q.0 + v.0, q.1 + v.1 + GRAVITY * H * H);
        }
        for _ in 0..22 {
            self.p[0] = jack;
            self.p[1] = second;
            self.p[n - 1] = end;
            if let Some((i, at)) = self.held {
                self.p[i] = at;
            }
            let fixed = |i: usize, held: &Option<(usize, P)>| i < 2 || i == n - 1 || held.is_some_and(|h| h.0 == i);
            // back toward its kinks
            for i in 2..n - 1 {
                let (a, b, c) = (self.p[i - 1], self.p[i], self.p[i + 1]);
                let across = sub(c, a);
                let want = ((a.0 + c.0) / 2. - across.1 * self.curl[i], (a.1 + c.1) / 2. + across.0 * self.curl[i]);
                let d = sub(want, b);
                const K: f32 = 0.16;
                for (j, w) in [(i - 1, -0.25), (i, 0.5), (i + 1, -0.25)] {
                    if !fixed(j, &self.held) {
                        self.p[j] = (self.p[j].0 + d.0 * K * w, self.p[j].1 + d.1 * K * w);
                    }
                }
            }
            // it doesn't stretch
            for i in 1..n - 1 {
                let d = sub(self.p[i + 1], self.p[i]);
                let l = len(d).max(1e-4);
                let e = (l - SEG) / l;
                let (fa, fb) = (fixed(i, &self.held), fixed(i + 1, &self.held));
                let (wa, wb) = match (fa, fb) {
                    (true, true) => (0., 0.),
                    (true, false) => (0., 1.),
                    (false, true) => (1., 0.),
                    _ => (0.5, 0.5),
                };
                self.p[i] = (self.p[i].0 + d.0 * e * wa, self.p[i].1 + d.1 * e * wa);
                self.p[i + 1] = (self.p[i + 1].0 - d.0 * e * wb, self.p[i + 1].1 - d.1 * e * wb);
            }
        }
        for i in [0, 1, n - 1] {
            self.was[i] = self.p[i];
        }
        fastest
    }

    /// The point nearest to `at`, if it's within `r`.
    pub fn near(&self, at: P, r: f32) -> Option<usize> {
        let (i, d) = self.p.iter().enumerate().map(|(i, q)| (i, len(sub(*q, at)))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        (d < r + SEG * 0.5 && i > 1 && i < self.p.len() - 1).then_some(i)
    }

    /// How hard the player is being pulled by the hand on the cable: a direction, up to 1 long. None: let it slip.
    pub fn tug(&self) -> Option<P> {
        let Some((i, at)) = self.held else { return Some((0., 0.)) };
        let d = sub(at, self.jack);
        let (far, reach) = (len(d), i as f32 * SEG);
        let over = far / reach.max(1.);
        if over > 1.25 && far - reach > 90. && i + 14 >= self.p.len() {
            return None;
        }
        let k = ((over - 0.97) * 4.).clamp(0., 1.);
        Some((d.0 / far.max(1.) * k, d.1 / far.max(1.) * k))
    }
    pub fn let_go(&mut self) {
        self.held = None;
        self.still = 0.;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DOWN: P = (0., 1.);
    fn settle(r: &mut Rope, jack: P, end: P) -> f32 {
        let mut t = 0.;
        while r.step(1. / 60., jack, DOWN, end, None) {
            t += 1. / 60.;
            assert!(t < 25., "never comes to rest");
        }
        t
    }
    fn sane(r: &Rope) {
        assert!(r.p.iter().all(|q| q.0.is_finite() && q.1.is_finite() && q.0.abs() < 4000. && q.1.abs() < 5000.));
    }

    #[test]
    fn hangs_with_a_squiggle_then_rests() {
        let (jack, end) = ((480., 620.), (420., 1160.));
        let mut r = Rope::new(jack, DOWN, end, 1180.);
        let t = settle(&mut r, jack, end);
        sane(&r);
        assert_eq!(r.p[0], jack);
        // on screen it wiggles from side to side, a little
        let seen: Vec<P> = r.p.iter().copied().take_while(|q| q.1 < 1080.).collect();
        let n = seen.len();
        let (a, b) = (seen[0], seen[n - 1]);
        let off: Vec<f32> = seen.iter().map(|q| q.0 - (a.0 + (b.0 - a.0) * (q.1 - a.1) / (b.1 - a.1))).collect();
        let turns = off.windows(3).filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.).count();
        let wide = off.iter().fold(0f32, |m, x| m.max(x.abs()));
        println!("rests after {t:.1}s, {n} points seen, {turns} turns, {wide:.1}px wide");
        assert!(turns >= 3 && wide > 2. && wide < 60.);
        // and once it rests it costs nothing
        assert!(!r.step(1. / 60., jack, DOWN, end, None));
    }

    #[test]
    fn follows_the_player_and_swings() {
        let end = (420., 1160.);
        let mut r = Rope::new((480., 300.), DOWN, end, 1180.);
        settle(&mut r, (480., 300.), end);
        let before = r.p[25];
        // a quick shove to the left
        for i in 0..12 {
            r.step(1. / 60., (480. - i as f32 * 18., 300.), DOWN, end, None);
        }
        let lag = r.p[25].0 - before.0;
        assert!(lag > -190., "the cable should trail behind the player");
        let mut most = f32::MAX;
        for _ in 0..90 {
            r.step(1. / 60., (282., 300.), DOWN, end, None);
            most = most.min(r.p[25].0);
            sane(&r);
        }
        assert!(most < 330., "and then swing after it: {most}");
        // it never comes apart
        for w in r.p.windows(2).skip(1) {
            assert!((len(sub(w[1], w[0])) - SEG).abs() < SEG * 0.25, "stretched: {}", len(sub(w[1], w[0])));
        }
    }

    #[test]
    fn grabbed_pulled_and_thrown() {
        let (jack, end) = ((480., 300.), (420., 1160.));
        let mut r = Rope::new(jack, DOWN, end, 1180.);
        settle(&mut r, jack, end);
        let i = r.near(r.p[20], 9.).unwrap();
        assert_eq!(r.tug(), Some((0., 0.)));
        for k in 0..30 {
            r.held = Some((i, (480. - k as f32 * 10., 520.)));
            r.step(1. / 60., jack, DOWN, end, None);
            sane(&r);
        }
        let t = r.tug().unwrap();
        assert!(t.0 < -0.5, "pulled left: {t:?}");
        // far away it runs through the hand, and at the end of the slack it slips out
        for _ in 0..200 {
            r.held = r.held.map(|h| (h.0, (-1300., 520.)));
            r.step(1. / 60., jack, DOWN, end, None);
            sane(&r);
        }
        assert_eq!(r.tug(), None);
        r.let_go();
        settle(&mut r, jack, end);
        // odd moments: a stall, a jump to another screen, a zero step
        r.step(9., (4000., 10.), DOWN, (4000., 1160.), None);
        r.step(0., jack, (0., 0.), end, Some(((480., 500.), (90000., 0.))));
        for _ in 0..200 {
            r.step(1. / 60., jack, DOWN, end, None);
            assert!(r.p.iter().all(|q| q.0.is_finite() && q.1.is_finite()));
        }
    }
}
