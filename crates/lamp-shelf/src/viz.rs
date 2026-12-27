//! Pictures made of sound. Each scene is a small shader that sees the music's bands and wave, the song's colours and
//! cover, and its own last picture, so light can linger, drift and pile up. Everything is worked out in high range
//! and only squeezed to the screen's at the end.

use crate::gpu::{gpu, Readback};
use crate::skin::{skin, Skin, STREET};
use crate::cat::{Cat, Spin};
use crate::drift::Drift;
use crate::drive::Keys;
use crate::dance::Dance;
use crate::field::Field;
use crate::beast::Beast;
use crate::walker::Walker;
use bytemuck::{Pod, Zeroable};
use crate::tune::{self, Knobs};
use lamp_core::drums::{Drums, Playing};
use lamp_core::night::Night;
use lamp_core::shape::Plan;
use lamp_core::tempo::{Beat, Size, Tempo};
use std::collections::HashMap;

/// id, what it is
pub const SCENES: [(&str, &str); 17] = [
    ("rave", "in the crowd"),
    ("embers", "a ring of fire"),
    ("void", "a black hole"),
    ("sea", "the cover for a moon"),
    ("field", "too much light"),
    ("glass", "liquid glass"),
    ("lava", "a lava lamp"),
    ("tunnel", "down the cover"),
    ("mirror", "kaleidoscope"),
    ("record", "the song's record"),
    ("acid", "loops from the rave"),
    ("rain", "on the window"),
    ("walk", "LX22 in the city"),
    ("cat", "it spins"),
    ("drift", "arrows or WASD drive"),
    ("highway", "a city at night"),
    ("bones", "he can dance"),
];
macro_rules! night {
    ($n:literal, $pit:literal) => { night!($n, $pit, 0) };
    ($n:literal, $pit:literal, $rig:literal) => { concat!("const NIGHT: i32 = ", $n, ";\nconst RIG: i32 = ", $rig, ";\nconst PIT: vec3<f32> = vec3<f32>(", $pit, ");\n", include_str!("viz/vj.wgsl"), include_str!("viz/rave.wgsl"), include_str!("viz/nights.wgsl")) };
}
/// The rave as this song has it. `own`: a number from 0 to 1 only this song has; it says what stands around the stage.
/// (A program for each of those: all in one took the graphics card twice as long to get ready.)
fn scene_of(n: Night, own: f32) -> &'static str {
    match n {
        Night::Rave => ["rave", "rave: arch", "rave: columns", "rave: wings", "rave: sun", "rave: wires"][((own * 3.77).fract() * 5.999) as usize],
        Night::Band => "gig",
        Night::Rap => "rap",
        Night::Gulf => "gulf",
        Night::Disco => "disco",
        Night::Pop => "pop",
        Night::Yard => "yard",
        Night::Meet => "meet",
        Night::Club => "club",
        Night::Hall => "hall",
        Night::Lounge => "lounge",
        Night::Den => "den",
        Night::Camp => "camp",
        Night::Beach => "beach",
        Night::Wedding => "wedding",
    }
}
/// What the skeleton puts on for it (bones.wgsl knows them by number).
fn outfit(n: lamp_core::night::Night) -> u8 {
    use lamp_core::night::Night::*;
    match n {
        Gulf => 1,
        Rap => 2,
        Rave | Club | Meet => 3,
        Band => 4,
        Disco => 5,
        Hall => 6,
        Lounge => 7,
        Den => 8,
        Camp => 9,
        Beach => 10,
        Wedding => 11,
        Yard => 12,
        Pop => 14,
    }
}
/// Those with a big screen.
/// How big the pictures of a music video are for `Viz::film`.
pub const FILM: (u32, u32) = (256, 144);
/// Whether it's the video's turn, so many beats into the song.
fn film_turn(beats: f32, own: f32) -> bool {
    ((beats + 0.5) / 16.).floor() as i64 % 2 == ((own * 97.) as i64 + 1) % 2
}
/// A night whose stage has a screen to put a music video on.
pub fn has_screen(n: Night) -> bool {
    big(scene_of(n, 0.))
}
/// The nights with a real stage, and a big screen on it.
fn big(scene: &str) -> bool {
    scene.starts_with("rave") || matches!(scene, "gig" | "pop")
}
fn is_rave(scene: &str) -> bool {
    big(scene) || matches!(scene, "rap" | "gulf" | "disco") || elsewhere(scene)
}
/// Nights that aren't in front of a stage with a crowd between: they draw everything themselves.
fn elsewhere(scene: &str) -> bool {
    matches!(scene, "yard" | "meet" | "club" | "hall" | "lounge" | "den" | "camp" | "beach" | "wedding")
}
macro_rules! place {
    ($n:literal) => { concat!(include_str!("viz/vj.wgsl"), include_str!("viz/folks.wgsl"), include_str!(concat!("viz/", $n, ".wgsl"))) };
}
fn source(name: &str) -> &'static str {
    match name {
        "rave" => night!(0, "3.85, 2.55, 1.85"),
        "rave: arch" => night!(0, "3.85, 2.55, 1.85", 1),
        "rave: columns" => night!(0, "3.85, 2.55, 1.85", 2),
        "rave: wings" => night!(0, "3.85, 2.55, 1.85", 3),
        "rave: sun" => night!(0, "3.85, 2.55, 1.85", 4),
        "rave: wires" => night!(0, "3.85, 2.55, 1.85", 5),
        // the same for other music; nobody asks for these by name, the song does. Last: where the crowd opens, and how far
        "gig" => night!(1, "3.85, 2.55, 1.85"),
        "rap" => night!(2, "3.85, 2.55, 1.85"),
        "gulf" => night!(3, "4.50, 1.75, 1.30"),
        "disco" => night!(4, "3.85, 2.55, 1.85"),
        "pop" => night!(5, "3.85, 2.55, 1.85"),
        "yard" => concat!(include_str!("viz/vj.wgsl"), include_str!("viz/yard.wgsl")),
        "meet" => place!("meet"),
        "club" => place!("club"),
        "hall" => place!("hall"),
        "lounge" => place!("lounge"),
        "den" => place!("den"),
        "camp" => place!("camp"),
        "beach" => place!("beach"),
        "wedding" => place!("wedding"),
        "glass" => include_str!("viz/glass.wgsl"),
        "void" => include_str!("viz/void.wgsl"),
        "sea" => include_str!("viz/sea.wgsl"),
        "field" => include_str!("viz/field.wgsl"),
        "lava" => include_str!("viz/lava.wgsl"),
        "tunnel" => include_str!("viz/tunnel.wgsl"),
        "mirror" => include_str!("viz/mirror.wgsl"),
        "record" => include_str!("viz/record.wgsl"),
        "acid" => concat!(include_str!("viz/vj.wgsl"), include_str!("viz/acid.wgsl")),
        "rain" => include_str!("viz/rain.wgsl"),
        "bones" => include_str!("viz/bones.wgsl"),
        "walk" => include_str!("viz/walk/walk.wgsl"),
        "cat" => include_str!("viz/cat/cat.wgsl"),
        "drift" => include_str!("viz/drift/drift.wgsl"),
        "highway" => include_str!("viz/highway.wgsl"),
        _ => include_str!("viz/embers.wgsl"),
    }
}

include!("viz/crowd/hops.rs");
pub const COVER: u32 = 512;
const ROWS: u32 = 128;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct U {
    res: [f32; 4],
    now: [f32; 4],
    beat: [f32; 4],
    run: [f32; 4],
    rave: [f32; 4],
    show: [f32; 4],
    cam: [f32; 4],
    /// the walk: nothing yet, metres, rain, seconds walked (for the cat, see cat.rs)
    road: [f32; 4],
    /// him: which layer is the earlier picture, how far to the next, how far his head goes till then
    gait: [f32; 4],
    /// the leap before a drop: how high, how tender the song is, how far into the move, how much of it is on. For the walk:
    /// how far into the zone he is, seconds in it
    more: [f32; 4],
    /// set by hand: smoke, lights
    tune: [f32; 4],
    /// how far everyone in the crowd moves from one of their pictures to the next
    hops: [[f32; 4]; 64],
    c: [[f32; 4]; 3],
    spec: [f32; 32],
    wave: [f32; 128],
    odds: [[f32; 4]; 32],
    /// the pit at a rock show, see pit.rs
    pit: [[f32; 4]; 34],
    /// words on the big screen, see sung.rs: how much, for how long already, the how manieth
    say: [f32; 4],
    /// seconds since they sang of fire, money, lights, jumping
    cue: [f32; 4],
}

struct Views {
    size: (u32, u32),
    /// two that take turns, and the last of the scene before
    hdr: [(wgpu::Texture, wgpu::TextureView); 3],
    /// the spill round bright things: ever smaller pictures, then back up through the second set
    glow: Vec<[(wgpu::Texture, wgpu::TextureView); 2]>,
    out: (wgpu::Texture, wgpu::TextureView),
    rb: Readback,
}

/// What the music sounds like now (see lamp-core's `Heard`).
#[derive(Clone, Debug)]
pub struct Sound {
    pub spec: [f32; 32],
    pub wave: [f32; 128],
    pub bass: f32,
    pub mid: f32,
    pub high: f32,
    pub level: f32,
}
impl Sound {
    /// Something to look at when lamp can't hear the song: a slow swell with made-up bands, calm because it's a guess.
    pub fn pretend(t: f32) -> Self {
        let beat = (-(t * 1.9).fract() * 4.).exp();
        let spec = std::array::from_fn(|k| {
            let x = k as f32 / 31.;
            ((0.24 + 0.12 * (t * (0.7 + x) + x * 9.).sin() + 0.08 * (t * 2.3 + x * 23.).sin()) * (1. - 0.35 * x) + 0.08 * beat * (1. - x * 3.).max(0.)).clamp(0., 1.)
        });
        let wave = std::array::from_fn(|k| {
            let x = k as f32 / 127. * std::f32::consts::TAU;
            0.30 * (x * 2. + t).sin() + 0.16 * (x * 5. - t * 1.7).sin() + 0.06 * (x * 13. + t * 3.).sin()
        });
        Self { spec, wave, bass: 0.8 + 0.3 * beat, mid: 1., high: 1., level: 0.35 }
    }
}

/// Follows a song like someone running the lights would: how hard it goes, where the beat is, when it drops.
#[derive(Clone, Debug)]
pub struct Show {
    /// 0 calm .. 1 as hard as this song gets
    pub energy: f32,
    /// where in the beat, 0..1
    pub phase: f32,
    pub bpm: f32,
    pub flash: f32,
    pub dark: f32,
    pub drop: f32,
    /// whole beats since it started
    pub count: f32,
    /// how open the camera is: it closes on a flash and takes a moment to recover
    pub iris: f32,
    /// seconds since the last drop
    pub since_drop: f32,
    /// lamps with a filament go out slowly
    warm: f32,
    lights: f32,
    crowd: f32,
    /// how big this part of the song is, against the rest of it
    pub size: f32,
    /// how suddenly it got louder, see lamp-core's `Size`
    pub lift: f32,
    slow: f32,
    /// the tempo is known, so beats are counted and not waited for
    pub locked: bool,
    /// a slow song, counted double: its own beats are the even ones
    pub double: bool,
    /// a beat came in this step
    pub hit: bool,
    /// the song's own plan, as far as it's known, and where in the song this is (seconds, and how fast they go by)
    pub plan: std::sync::Arc<Plan>,
    pub at: f32,
    pub rate: f32,
    /// the drop that was last, or was jumped over
    past: f32,
    /// the song is going, says who plays it; the last place it said, and how long ago
    pub playing: bool,
    spot: f32,
    said: f32,
    /// how much of its colour the show has: none to begin with, all of it when it goes off
    pub hue: f32,
    /// how much of the lights are on: none while it's calm
    pub lit: f32,
    /// how many of the crowd only jump on every other beat: everybody after a drop, until they've got their breath back
    pub breath: f32,
    dropped: u32,
    /// a drop is known to be coming: 0 to 1 over the last seconds before it
    pub build: f32,
    /// how big the last one was
    pub power: f32,
    /// how much there is to nod to: 0 when nobody is drumming or hardly anything goes on
    pub groove: f32,
    hits: f32,
    /// the lows as they are, and how much the bass makes everyone move: nothing in a build-up, all of it on the drop
    pub low: f32,
    deep: f32,
    pub stomp: f32,
    /// it has dropped and is still going: only now everybody loses it
    pub party: f32,
    /// how big this drop got: once it's clearly smaller than that, it's over
    crest: f32,
    /// what the bass does to the dust: how far it has been blown, and how hard right now
    wind: f32,
    gust: f32,
    /// the biggest moment of the song: when it starts, how much of it is on, and for how long it has been
    pub top: Option<f32>,
    pub beast: f32,
    beast_for: f32,
    /// a slow, tender song: nobody jumps
    pub tender: f32,
    slow_song: bool,
    /// how much this part of a rock song has its guitars and drums in it
    heavy: f32,
    /// and whether it's one of its high points
    top_now: f32,
    /// everybody goes up before a drop and lands on it: how high they are, how far into the move, how much of it is on
    pub leap: [f32; 3],
    /// falling: how fast
    falls: Option<f32>,
    /// how far the clock still has to lean toward the beat that was heard
    lean: f32,
    /// it dropped: from the next beat on they count from one again
    afresh: bool,
    /// how fast they are coming down
    sinks: f32,
    /// how loud it is right now, how loud it usually is, and for how long there's been next to nothing
    loud: f32,
    often: f32,
    hush: f32,
    /// a drop lamp only expects, because the lows went away a while ago: beats since then, and how long ago one was expected
    thin: f32,
    usual: f32,
    guessed: f32,
    /// how much earlier than it's heard everything is drawn, in seconds
    ahead: f32,
    /// every beat of the song is known; and how many the count is off by
    on_grid: bool,
    skip: f32,
    /// set by hand, see tune.rs
    pub knobs: Knobs,
    /// is somebody drumming? And how much of it is in how he moves
    pub drums: Playing,
    drumming: f32,
    guess: Option<f32>,
    /// the song tells them to jump, and to turn the lights off: seconds left of it
    pub told: f32,
    pub out: f32,
    /// since the song asked for all the lights
    lamps: f32,
    pub flashes: bool,
    gaps: Vec<f32>,
    since: f32,
    last_flash: f32,
}
impl Default for Show {
    fn default() -> Self {
        Self { energy: 0., phase: 0., bpm: 110., flash: 0., dark: 0., drop: 0., count: 0., iris: 1., since_drop: 99., warm: 0., lights: 0., crowd: 0., size: 0.3, lift: 0., slow: 0., locked: false, double: false, hit: false, plan: Default::default(), at: 0., rate: 1., past: 0., playing: true, spot: 0., said: 99., hue: 0., lit: 0., breath: 0.4, dropped: 0, build: 0., power: 1., groove: 0., hits: 0., low: 0., deep: 0., stomp: 0., party: 0., crest: 0., wind: 0., gust: 0., top: None, beast: 0., beast_for: 9999., tender: 0., slow_song: false, heavy: 0., top_now: 0., leap: [0.; 3], falls: None, lean: 0., afresh: false, sinks: 0., loud: 0., often: 0., hush: 0., thin: 0., usual: 0., guessed: 99., guess: None, ahead: SCREEN, on_grid: false, skip: 0., knobs: tune::usual(), drums: Default::default(), drumming: 0., told: 0., out: 0., lamps: 99., flashes: true, gaps: vec![], since: 9., last_flash: 9. }
    }
}
impl Show {
    /// What the music is doing: its tempo and where in the beat it is, and how big this part of it is.
    pub fn follow(&mut self, b: Beat, size: f32) {
        self.size = size;
        self.hits = b.hits;
        if self.on_grid {
            return; // every beat of this song is known already
        }
        self.locked = b.sure > if self.locked { 0.16 } else { 0.30 };
        if !self.locked {
            return;
        }
        self.double = b.bpm < if self.double { 92. } else { 86. };
        let n = if self.double { 2. } else { 1. };
        let bpm = b.bpm * n;
        self.bpm = if (bpm / self.bpm).ln().abs() > 0.08 { bpm } else { self.bpm + (bpm - self.bpm) * 0.15 };
        // where it should be by the time the picture is on the screen
        let want = (b.phase + self.ahead * b.bpm / 60.) * n;
        let mut d = (want - self.count - self.phase - self.lean).rem_euclid(n);
        if d > n / 2. {
            d -= n;
        }
        self.lean += d * if d.abs() > 0.3 { 0.06 } else { 0.16 };
    }
    /// The whole song is known, and with it every beat: nothing to wait for or to guess. `t`: by the time it's on the screen.
    fn counted(&mut self, t: f32, dt: f32) {
        let here = self.plan.grid.at(t);
        self.on_grid = here.is_some();
        let Some(h) = here else { return };
        self.locked = true;
        let bpm = h.bpm * self.rate; // slowed or sped up
        self.double = bpm < if self.double { 92. } else { 86. };
        let n = if self.double { 2. } else { 1. };
        self.bpm = bpm * n;
        // beats it's off by are put right on the next one; the rest by going a little faster or slower
        // (what this step adds by itself doesn't count)
        let off = h.beat * n - self.count - self.phase - dt * self.bpm / 60.;
        self.skip = off.round();
        self.lean = off - self.skip;
    }
    /// How far the beat goes on in `dt`. A clock that's off goes a little faster or slower until it's right: if it
    /// jumped, so would everybody who's in the air.
    fn stride(&self, dt: f32, on: f32) -> (f32, f32) {
        let go = dt * self.bpm / 60. * on;
        let lean = (self.lean * (1. - (-dt * 14.).exp())).clamp(-0.60 * go, 0.75 * go);
        (go + lean, lean)
    }
    /// Where in the song this is, says whoever plays it.
    pub fn place(&mut self, at: f32) {
        if (at - self.at).abs() > 0.8 {
            (self.at, self.past) = (at, at); // jumped: what was skipped isn't made up for
        } else if !self.playing {
            return; // whoever plays it takes a moment to stop, and says so all the while
        }
        (self.spot, self.said) = (at, 0.);
    }
    /// The song goes on, evenly: whoever plays it says where it is a little early or late every time, so this only hurries
    /// or takes its time, and it never goes back.
    fn tick(&mut self, dt: f32) {
        if !self.playing {
            return;
        }
        self.said += dt;
        let off = if self.said < 1. { self.spot + self.said.min(0.25) * self.rate - self.at } else { 0. };
        self.at += dt * self.rate * (1. + (off * 7.).clamp(-0.7, 2.5));
    }
    /// A thump was heard. Until the tempo is known, that's all there is to go by.
    pub fn beat(&mut self) {
        let gap = std::mem::replace(&mut self.since, 0.);
        if self.locked {
            return;
        }
        if (0.24..1.6).contains(&gap) {
            self.gaps.push(gap);
            if self.gaps.len() > 12 {
                self.gaps.remove(0);
            }
            // a beat that was missed or a half one heard is still the same song: all of them as the usual gap, then
            // evened out, so a beat heard a little early and the next one late make up for each other
            let mut s = self.gaps.clone();
            s.sort_by(f32::total_cmp);
            let usual = s[s.len() / 2];
            let mut g = s.iter().map(|g| (g * (usual / g).log2().round().exp2()).clamp(usual * 0.7, usual * 1.3)).sum::<f32>() / s.len() as f32;
            while g > 60. / 88. {
                g /= 2.;
            }
            while g < 60. / 176. {
                g *= 2.;
            }
            // right between counting it single and double, it stays with what it was
            for other in [g / 2., g * 2.] {
                if (0.32..0.73).contains(&other) && (other * self.bpm / 60.).ln().abs() < 0.22 {
                    g = other;
                }
            }
            self.bpm += (60. / g - self.bpm) * 0.35;
        }
        // lean toward the beat that was heard, instead of jumping there
        let p = (self.phase + self.lean).rem_euclid(1.);
        self.lean += if p < 0.5 { -p * 0.55 } else { (1. - p) * 0.55 };
    }
    /// `flashes`: false keeps the lights on instead of blacking out and bursting.
    pub fn step(&mut self, dt: f32, bass: f32, on: f32, flashes: bool) {
        let f = |k: f32| 1. - (-dt * k).exp();
        self.since += dt;
        self.last_flash += dt;
        let s = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) };
        self.tick(dt);
        // by the time the picture is on the screen
        let t = self.at + self.ahead * self.rate;
        self.counted(t, if self.playing { dt } else { 0. });
        let known = self.plan.size(t + 0.10);
        // one that turns up after it was, is history
        while let Some(d) = self.plan.next(self.past + 1.).filter(|d| d.at < t - 0.30) {
            self.past = d.at;
        }
        // (a drop that's found stays found, even when the seconds after it aren't there yet)
        let next = self.plan.next(self.past + 1.).filter(|d| known.is_some() || d.at - t < 5.);
        let left = next.map(|d| (d.at + self.knobs[tune::SHIFT] / 1000. - t) / self.rate.max(0.1));
        let beat = 60. / self.bpm;
        let coming = left.map(|l| s(0., 1., 1. - l / (beat * 16.).clamp(5., 9.))).unwrap_or(0.);
        self.build += (coming * on - self.build) * f(if coming > self.build { 6. } else { 14. });
        let mut want = known.unwrap_or(self.size) * on;
        // slow and tender: it swells, but it never goes off
        // (as this part of the song is. Once a drop is on its way it's about what comes after it: the lighters go out)
        let ahead = next.filter(|_| left.is_some_and(|l| l < (beat * 16.).clamp(5., 9.))).map(|d| d.at + 0.1);
        if let Some(m) = self.plan.mood_at(ahead.unwrap_or(t).max(t)) {
            self.slow_song = m > if self.slow_song { -0.35 } else { 0.35 };
        }
        self.tender += (self.slow_song as u8 as f32 - self.tender) * f(if self.slow_song { 0.9 } else { 1.8 });
        want *= 1. - 0.42 * self.tender;
        if self.since > 2.5 && !self.locked && known.is_none() {
            want = want.min(0.42); // no beat, nothing to jump to
        }
        want = (want + 0.10 * (bass - 1.).clamp(-1., 1.) * want).clamp(0., 1.);
        if left.is_some_and(|l| l > 0.) {
            // the best is kept for the drop. But what a drop started goes on until that part is over, whatever still comes
            let going = self.plan.part(t).is_some_and(|p| p.drop) && self.dropped > 0;
            want = want.min(if going || self.plan.night == Night::Band { 1. - 0.64 * self.build } else { 0.60 - 0.24 * self.build });
        }
        self.energy += (want - self.energy) * f(if want > self.energy { 6. } else { 2.6 });
        self.slow += (self.energy - self.slow) * f(0.35);
        self.since_drop = (self.since_drop + dt * (0.2 + 0.8 * on)).min(99.);
        self.drop *= (-dt * 0.75).exp();
        let lands = self.locked && self.phase + self.stride(dt, on).0 >= 1.;
        let burst = match (left, next) {
            // it's written down: on the beat closest to it
            (Some(l), Some(d)) => {
                // (none close to it? then what's written down is right)
                let wait = !d.exact && self.locked && !lands && l + CLOSE > 0. && ((1. - self.phase) * beat - l).abs() < CLOSE;
                let now = on > 0.5 && (lands && l < CLOSE && !d.exact || l < 0.01 && !wait);
                if now {
                    (self.past, self.power) = (d.at, d.power);
                }
                now
            }
            // nothing is coming, that's known too
            _ if known.is_some() || next.is_some() => false,
            // out of a quiet part, or suddenly louder than anything for a while
            _ => {
                // they're up there for it, and there's the bass again
                let back = self.guess.is_some_and(|g| g < beat * 2.2) && self.low > self.usual * 0.78 && self.low > 0.30 && on > 0.5;
                let b = back || self.locked && on > 0.5 && self.lift > 0.085 && self.since_drop > 7. || self.energy > 0.66 && self.energy - self.slow > 0.30 && self.drop < 0.05 && self.since_drop > 7.;
                if b {
                    (self.past, self.power) = (self.at, 0.9);
                }
                b
            }
        };
        let burst = burst && self.tender < 0.5;
        if burst && self.leap[2] > 0.3 {
            self.stomp = 1.; // they were in the air already
        }
        self.fly(dt, left, lands, beat, on, known.is_some() || next.is_some(), burst);
        if burst {
            self.energy = self.energy.max(0.92);
            self.drop = 1.;
            self.since_drop = 0.;
            self.build = 0.;
            self.party = 1.;
            self.gust = 2.6;
            self.dropped += 1;
            // it lands on a beat, and that one is the first of the bar
            if next.is_some_and(|d| d.exact) {
                if self.leap[2] > 0.9 || self.stomp < 0.15 {
                    let n = if self.double { 2. } else { 1. };
                    // (the drop's own beat, whether that's a moment ago or about to be)
                    self.count = match self.plan.grid.at(t + 0.4 * beat * n * self.rate) {
                        Some(h) => h.beat.floor() * n,
                        None => (self.count + self.phase).round(),
                    };
                    (self.phase, self.lean, self.skip) = (0., 0., 0.);
                } else {
                    self.lean = if self.phase < 0.5 { -self.phase } else { 1. - self.phase };
                }
            }
            // that changes who jumps on which beat: at once while they're all up there anyway, or else once their feet are down
            self.afresh = true;
            // only for the hardest hit there is, and not again for twenty minutes
            if self.beast_for > 1200. && self.top.is_some_and(|t| (t - self.past).abs() < 0.3) {
                (self.beast, self.beast_for) = (1., 0.);
            }
        }
        self.flashes = flashes;
        // the lights come up as it gets going and go out when it calms down; the colour comes with them, a little behind
        let go = s(0.34, 0.66, self.energy).max(0.85 * self.build * self.build) * (1. - 0.72 * self.tender);
        self.lit += (go - self.lit) * f(if go > self.lit { 2.2 } else { 1.1 });
        // slow songs: lamps low and warm, like what everybody holds up
        let hue = if self.party > 0.3 { 1. } else { (0.60 * s(0.30, 0.62, self.slow.min(self.energy + 0.1))).max(self.build).max(0.55 * self.tender) } * on;
        self.hue += (hue - self.hue).clamp(-dt * 0.30, dt * if burst { 60. } else { 0.55 });
        self.beast_for += dt * on;
        if self.beast_for > beat * 32. || self.beast_for > beat * 8. && self.energy < 0.6 || coming > 0.1 {
            self.beast *= (-dt * 4.).exp();
        }
        // a song that's just loud, with nothing on its way, gets them going too, only slower
        if self.energy > (self.crest * 0.84).max(0.64) && self.build < 0.02 && left.is_none_or(|l| l > beat * 16.) {
            self.party += (0.75 - self.party).max(0.) * f(if known.is_some() { 0.25 } else { 0.05 });
        }
        // the party goes on for as long as it stays loud, and it's over once the next build starts
        self.crest = if burst { self.energy } else { (self.crest * (-dt * 0.01).exp()).max(self.energy) };
        self.party *= (-dt * if self.build > 0.03 { 1.6 } else if self.energy < (self.crest * 0.70).max(0.46) { 1.1 } else { 0.012 }).exp();
        // kicks have gaps between them: what counts is how deep they go, for as long as a bar has them
        self.deep = if self.low > self.deep { self.deep + (self.low - self.deep) * f(18.) } else { self.deep * (-dt * 0.55).exp() };
        let mut stomp = s(0.24, 0.52, self.deep) * s(0.30, 0.55, self.energy) * on * (0.26 + 0.74 * self.party);
        if left.is_some_and(|l| l > 0.) {
            stomp *= 1. - 0.95 * self.build; // holding it in
        }
        if !self.plan.night.waits() {
            // nobody here waits for a drop: they dance as soon as there are drums
            stomp = stomp.max(s(0.28, 0.50, self.energy) * on * self.drumming.max(0.6 * self.party) * (0.70 + 0.30 * self.party) * (1. - 0.75 * self.build));
        }
        if self.plan.night == Night::Band {
            // no kick drum has to carry them: loud is enough. But it has to be loud, not breathing or one guitar
            // And the pit is for its high points: a build-up can be noisy too. Where it's one long high point they take turns
            let here = self.plan.part(t).map_or(0., |p| s(-3., 0., p.heavy));
            let mut top = self.plan.top(t, self.top_now > 0.5) * (1. - s(0.02, 0.2, self.build));
            if self.plan.flat && self.since_drop > beat * 32. && (self.count / 64.) as i32 % 2 == 0 {
                top = 0.;
            }
            if self.since_drop < beat * 32. {
                top = 1.; // a drop is one, however loud the rest is
            }
            self.heavy += (here - self.heavy) * f(1.5);
            self.top_now += (top - self.top_now) * f(if self.since_drop < 0.1 { 60. } else if top > self.top_now { 2.5 } else { 0.8 });
            stomp = s(0.48, 0.64, self.energy) * self.heavy * on * (0.45 + 0.55 * self.party.max(s(0.55, 0.75, self.energy))) * (1. - 0.6 * self.build) * (0.45 + 0.55 * self.top_now);
        }
        if self.since_drop < beat * 8. {
            stomp = stomp.max(on);
        }
        self.told -= dt * on;
        self.out -= dt * on;
        if self.told > 0. && self.build < 0.3 {
            stomp = stomp.max(0.9 * on);
        }
        stomp *= 1. - self.tender;
        self.stomp += (stomp - self.stomp) * f(if stomp > self.stomp { 14. } else { 2.6 });
        // nobody nods to a voice and a pad: only while there are drums, and a beat to nod to
        self.drums.step((self.phase - self.ahead * self.bpm / 60.).rem_euclid(1.));
        // (in a wall of sound a single drum can't be made out any more: there the bass says enough)
        let wall = self.deep > self.usual * 0.80 && self.energy > 0.55;
        let drumming = (self.locked && (self.drums.on || wall)) as u8 as f32;
        self.drumming += (drumming - self.drumming) * f(if drumming > self.drumming { 9. } else { 5. });
        let groove = s(0.30, 0.62, self.energy).max(0.45 * s(0.10, 0.26, self.energy)) * s(0.10, 0.34, self.hits) * on * self.drumming;
        self.groove += (groove - self.groove) * f(if groove > self.groove { 5. } else { 1.8 });
        let e = self.energy;
        let (go, lean) = self.stride(dt, on);
        self.lean -= lean;
        let p = self.phase + go;
        let hit = p >= 1.;
        self.hit = hit;
        self.phase = p.fract();
        if hit {
            self.count += 1.;
            if self.on_grid && self.skip != 0. {
                // (`skip` was right before this step: a clock that's a little behind counts one less)
                self.count = (self.count + self.skip).max(0.);
                self.skip = 0.;
            }
        }
        if self.afresh && (hit || self.leap[2] > 0.9) {
            if !self.on_grid {
                self.count += self.count.rem_euclid(2.);
            }
            (self.breath, self.afresh) = (1., false);
        }
        if hit {
            // they get their breath back one by one, and only change step when both feet are down
            if self.count.rem_euclid(2.) == 0. && self.since_drop > beat * 14. {
                let some = if self.bpm > 138. { 1. } else { 0.30 };
                self.breath += (some - self.breath).clamp(-0.12, 0.12);
            }
            self.gust = self.gust.max(1.3 * self.low * (0.25 + 0.75 * self.stomp));
        }
        self.gust *= (-dt * 3.4).exp();
        // while they hang in the air, so does everything else
        let still = self.still();
        self.wind += dt * still * (0.018 + on * (0.030 + 0.05 * self.low + 0.42 * self.gust));
        // it takes a moment to be allowed to flash, but not on a drop
        let hard = if flashes { (1. - self.tender) * s(0.58, 0.80, e) * if known.is_some() { 1. } else { 0.4 + 0.6 * self.party.min(1.) } } else { 0. };
        // never more than three bursts a second, however fast the song: more can hurt people sensitive to it
        if (hit || burst) && hard > 0.05 && self.last_flash >= 0.334 {
            self.last_flash = 0.;
        }
        let light = if self.last_flash < 0.03 { self.last_flash / 0.03 } else { (-(self.last_flash - 0.03) * 7.5).exp() };
        let lit = (-self.lamps * 5.).exp() * 0.8 * on * (1. - self.tender);
        self.lamps += dt;
        self.flash = (light * hard).max(lit) * self.knobs[tune::FLASH];
        self.warm = (self.warm * (-dt * 5.).exp()).max(self.flash * self.flash);
        let want = 1.30 / (0.80 + 0.42 * self.energy + 1.7 * self.flash * self.flash + 0.5 * self.warm);
        self.iris += (want - self.iris) * f(if want < self.iris { 9. } else { 2.6 });
        // dark between the bursts, but only for half of the bars, so the lights get their turn
        let bar = ((self.count / 8.) as i32) % 2 == 0 && self.since_drop > beat * 4.;
        let breath = left.is_some_and(|l| (0. ..beat * 0.9).contains(&l)) && flashes && !burst;
        self.dark += ((hard * (bar as i32 as f32) * 0.95).max((self.out > 0. && flashes) as u8 as f32 * 0.92 * (1. - self.tender)).max(breath as u8 as f32 * (1. - 0.55 * self.leap[2])) - self.dark) * f(if breath { 22. } else { 12. });
        self.lights += dt * still * self.knobs[tune::SPEED] * (0.10 + 0.90 * on) * (0.35 + 2.5 * e * e * self.bpm / 120.);
        self.crowd += dt * still * self.knobs[tune::SPEED] * (0.15 + 0.85 * on) * (0.8 + 1.5 * e);
    }
    /// How much this part of a rock song asks for a pit.
    pub fn mosh(&self) -> f32 {
        let s = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) };
        s(0.50, 0.72, self.stomp) * s(0.56, 0.68, self.energy) * self.heavy * s(0.45, 0.8, self.top_now) * (1. - self.tender)
    }
    /// Seconds until the next drop, when it's written down.
    pub fn next_drop(&self) -> Option<f32> {
        let t = self.at + self.ahead * self.rate;
        self.plan.size(t + 0.10)?;
        self.plan.next(self.past + 1.).map(|d| (d.at + self.knobs[tune::SHIFT] / 1000. - t) / self.rate.max(0.1)).filter(|l| *l > 0. && self.tender < 0.5)
    }
    /// Midnight, once a year: as if it had just dropped.
    fn midnight(&mut self) {
        self.since_drop = 0.;
        (self.drop, self.party, self.gust, self.power) = (1., 1., 2.6, 1.);
        self.energy = self.energy.max(0.92);
        self.told = 30.;
        self.cue(crate::sung::Cue::Lights);
    }
    /// The song says something, and it happens.
    pub fn cue(&mut self, c: crate::sung::Cue) {
        use crate::sung::Cue::*;
        let beat = 60. / self.bpm;
        match c {
            Jump => self.told = beat * 8.,
            Dark => self.out = beat,
            // (still never more than three a second)
            Lights if self.flashes && self.last_flash >= 0.334 => (self.lamps, self.last_flash) = (0., 0.),
            _ => {}
        }
    }
    /// How high somebody in the crowd is right now, in metres: the same sum as in rave.wgsl, to check that nobody teleports.
    pub fn height(&self, h: f32, h2: f32, h3: f32) -> f32 {
        let s = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) };
        let two = ((self.count + self.phase) * 0.5).fract() * 2.;
        let slow = if two >= 1. { 0.20 + 0.80 * (two - 1.) } else { 0.20 * s(0., 1., two) };
        let b = (if (h3 * 7.31).fract() < self.breath { slow } else { self.phase } + (h2 - 0.5) * 0.13 + 1.).fract();
        let a = ((b - 0.22) / 0.68).clamp(0., 1.);
        let [fly, _, leap] = self.leap;
        let go = s(0., 0.20, self.stomp - 0.14 - 0.62 * h).max(leap);
        let hop = 0.20 * 4. * a * (1. - a) * (0.35 + 0.80 * self.stomp) * (0.7 + 0.5 * h3) * go;
        hop * (1. - leap) + fly * (0.80 + 0.45 * h3)
    }
    pub fn ahead(&self) -> f32 {
        self.ahead
    }
    /// How fast time goes for the lights, the smoke and the dust.
    pub fn still(&self) -> f32 {
        let s = |a: f32, b: f32| { let t = ((self.leap[1] - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) };
        1. - self.knobs[tune::SLOW] * s(0.26, 0.42) * (1. - s(0.62, 0.86)) * (self.leap[2] > 0.) as u8 as f32
    }
    /// The leap. A drop that's written down is met to the tenth of a second. One that isn't may still be expected: in dance
    /// music the lows leave for sixteen beats or more, and come back with the next sixteenth.
    #[allow(clippy::too_many_arguments)]
    fn fly(&mut self, dt: f32, left: Option<f32>, lands: bool, beat: f32, on: f32, known: bool, burst: bool) {
        self.guessed += dt * on;
        self.usual = if self.low > self.usual { self.usual + (self.low - self.usual) * (1. - (-dt * 3.).exp()) } else { self.usual * (-dt * 0.02).exp() };
        if self.deep > self.usual * 0.62 || on < 0.5 {
            self.thin = 0.;
        } else if lands {
            self.thin += 1.;
        }
        // seconds until the first beat that's close enough to `at` to be the drop
        let to_beat = |at: f32| {
            if !self.locked {
                return at;
            }
            let first = (1. - self.phase) * beat;
            let near = first + ((at - first) / beat).round().max(0.) * beat;
            if (near - at).abs() < CLOSE { near } else { at }
        };
        let long = (beat * 4.).clamp(1.5, 2.3) * self.knobs[tune::BEFORE] / 4.;
        let exact = self.plan.next(self.past + 1.).is_some_and(|d| d.exact);
        let sure = left.filter(|l| *l > -0.2 && *l < long + 0.5).map(|l| if exact { l } else { to_beat(l) });
        if !known && self.locked && self.guess.is_none() && self.thin >= 12. && self.thin % 16. == 12. && lands && self.hits > 0.40 && self.usual > 0.45 && self.bpm > 104. && self.guessed > 20. {
            self.guess = Some(beat * 4.);
            self.guessed = 0.;
        }
        // Everything stops for a moment: that's the breath before the drop. Whoever is in the air stays there until it's over
        self.often += (self.loud - self.often) * (1. - (-dt * on * 0.35).exp());
        let gone = on > 0.5 && self.often > 0.10 && self.loud < self.often * 0.30;
        self.hush = if gone { self.hush + dt } else { 0. };
        if !known && self.guess.is_none() && gone && self.hush < 0.10 && self.thin >= 6. && self.usual > 0.45 && self.guessed > 20. {
            (self.guess, self.guessed) = (Some(long * 0.62), 0.);
        }
        // it came early: down they go
        self.guess = self.guess.map(|g| if gone && self.hush < 1.6 { (g - dt).max(long * 0.20).min(g) } else { g - dt * on }).filter(|g| *g > -0.05 && !known && !burst);
        let to = sure.or(self.guess);
        if on < 0.5 && !burst {
            return; // paused: they stay up there until it goes on
        }
        let to = to.filter(|t| *t < long && self.tender < 0.5 && !burst && self.falls.is_none()).map(|t| 1. - t.max(0.) / long);
        let up = self.leap[2] > 0.;
        // (too late to go up for it? then it's just the drop)
        let Some(want) = to.filter(|x| up || *x < 0.40) else {
            // it's here before they are down, or it isn't coming after all: from up there they fall, like anybody would
            if self.leap[0] > 0. {
                let v = self.falls.unwrap_or(self.sinks) + dt * if burst || self.since_drop < 0.5 { 40. } else { 13. };
                let high = (self.leap[0] - v * dt).max(0.);
                self.falls = Some(v);
                self.leap = [high, self.leap[1].max(0.84 + 0.16 * (1. - (high / 0.8).min(1.))), 1.];
            } else {
                self.falls = None;
                self.leap = [0., if self.leap[2] > 0. { 1. } else { 0. }, (self.leap[2] - dt * 9.).max(0.)];
            }
            return;
        };
        // a hop in the clock isn't a hop of theirs: they hurry a little, or hang there a little longer
        let x = if up { self.leap[1] } else { 0. };
        let x = (x + (want - x).clamp(0.10 * dt / long, 1.35 * dt / long)).min(1.);
        let c = |a: f32, b: f32| ((x - a) / (b - a)).clamp(0., 1.);
        let up = 1. - (1. - c(0.16, 0.44)).powi(2);
        let hang = 0.94 + 0.06 * (c(0.44, 0.82) * std::f32::consts::PI).sin();
        let high = up * hang * (1. - c(0.82, 1.).powi(2)) * self.knobs[tune::HIGH];
        self.sinks = ((self.leap[0] - high) / dt.max(1e-3)).max(0.);
        self.leap = [high, x, c(0., 0.06).max(self.leap[2])];
    }
}

type Made = (wgpu::RenderPipeline, (Option<Sheet>, Option<(String, Sheet)>), Option<Walker>, Option<Cat>, Option<Drift>);

/// How long a picture takes to reach the screen.
const SCREEN: f32 = 0.035;
/// How far a beat may be from a drop that's written down and still be the one it falls on.
const CLOSE: f32 = 0.10;

fn panes(fade: f32, lean: f32, w: u32, h: u32, p: &[[f32; 6]; 2], k: &Knobs) -> [[f32; 4]; 6] {
    let mut u = [[fade, w as f32, h as f32, lean], [0.; 4], [0.; 4], [0.; 4], [0.; 4], [k[tune::BRIGHT], k[tune::CONTRAST], k[tune::COLOUR], k[tune::GLOW]]];
    for (k, p) in p.iter().enumerate() {
        u[1 + k * 2] = [p[0] * w as f32, p[1] * h as f32, p[2] * w as f32, p[3] * h as f32];
        u[2 + k * 2] = [p[4] * h as f32, p[5], 0., 0.];
    }
    u
}

/// LX22 on his way through the city.
#[derive(Clone, Debug, Default)]
pub struct Walk {
    pub rain: f32,
    pub metres: f32,
    pub secs: f32,
    /// one nod for every two beats, kept until the speed has clearly changed
    half: bool,
    /// how far down a nod goes: 0 in quiet parts, where he just walks
    pub amp: f32,
    /// how many nods in he is; a whole number is his head at its lowest, on a beat
    nods: f32,
    /// with one nod for two beats: which of the two is really heard, and whether he's on the other one
    odd: f32,
    late: bool,
    /// how long a nod takes, in seconds
    long: f32,
    /// the street is gone and there's only the music: 0..1, and for how long
    pub zone: f32,
    pub inside: f32,
    deep: bool,
}
impl Walk {
    /// The drop of his head is as quick in slow songs as in fast ones.
    fn fall(&self) -> f32 {
        (0.17 / self.long.max(0.1)).clamp(0.17, 0.42)
    }
    fn step(&mut self, dt: f32, sho: &Show, on: f32) {
        self.half = sho.double || sho.bpm > if self.half { 126. } else { 134. };
        // his neck follows the beat, it doesn't snap to it: when the count is put right he hurries or takes his time
        let k = if self.half { 0.5 } else { 1. };
        // down when the drum is down, not when the drummer lifts his arm
        let at = sho.count + sho.phase - sho.knobs[tune::LANDS] / 1000. * sho.bpm / 60.;
        if sho.since <= dt * 1.01 {
            // slow songs are counted double, and only every other count has something to nod to
            self.odd = self.odd * 0.85 + if at.round() as i64 % 2 != 0 { 1. } else { -1. };
            self.late = self.odd > if self.late { -2. } else { 2. };
        }
        if sho.double {
            (self.odd, self.late) = (0., false);
        }
        let off = (at - (self.half && self.late) as u8 as f32) * k - self.nods;
        let off = off - off.round();
        self.nods += dt * on * (sho.bpm / 60. * k * (1. + (off * 1.8).clamp(-0.6, 0.7)));
        self.long = 60. / (sho.bpm * k).max(30.);
        self.amp += (sho.groove.min(1.) * sho.knobs[tune::NOD] - self.amp) * (1. - (-dt * 4.).exp());
        let want = ((sho.energy - 0.22) / 0.5).clamp(0., 1.);
        self.rain += (want * sho.knobs[tune::RAIN] - self.rain) * (1. - (-dt * 0.5).exp());
        // it takes the last second before a drop to pull the street in, or a moment when the song just got huge
        let left = sho.next_drop().filter(|l| *l < 1.3);
        self.deep = on > 0.3 && (sho.since_drop < 4. || sho.energy > if self.deep { 0.56 } else { 0.76 } && sho.party > 0.35);
        let to = left.map(|l| (1. - l / 1.3).clamp(0., 1.)).unwrap_or(0.).max(self.deep as u8 as f32);
        self.zone += (to - self.zone).clamp(-dt / 1.1, dt / if left.is_some() { 0.12 } else { 0.7 });
        self.inside = if self.zone > 0.02 { self.inside + dt * on } else { 0. };
        self.metres += dt * on * 1.25 * (sho.bpm / if self.half { 160. } else { 80. }).clamp(0.8, 1.5);
        self.secs += dt * on;
    }
}

pub struct Viz {
    /// the rave may black out and flash
    pub flashes: bool,
    pub sho: Show,
    bgl: wgpu::BindGroupLayout,
    fbgl: wgpu::BindGroupLayout,
    scenes: HashMap<String, wgpu::RenderPipeline>,
    /// the scene asked for, the one being got ready, and those this graphics card can't do
    asked: String,
    making: Option<(String, std::thread::JoinHandle<Made>)>,
    broken: Vec<String>,
    end: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    uni: wgpu::Buffer,
    funi: wgpu::Buffer,
    cover: (wgpu::Texture, wgpu::TextureView),
    walker: Option<Walker>,
    cat: Option<Cat>,
    spin: Spin,
    drift: Option<Drift>,
    highway: crate::highway::Highway,
    /// a number only this song has: which stage it gets, and who comes
    own: f32,
    /// for the pictures the build looks at: 1 in a slow song, 2 as it builds up, 3 right on the drop, 4 the hardest one
    #[doc(hidden)]
    pub pose: u8,
    beast: Option<Beast>,
    keys: Keys,
    landed: bool,
    tempo: Tempo,
    drums: Drums,
    size: Size,
    /// since the last time something was heard
    quiet: f32,
    dance: Dance,
    field: Field,
    /// panes of glass over the picture: left, top, width, height, all 0..1 of the window; then the corners in pixels
    /// of a window 1000 high, and how much of it there is
    pub panes: [[f32; 6]; 2],
    pub walk: Walk,
    /// the people at the show; a single dot until someone needs them
    folk: Sheet,
    /// headbangers, moshers and the band
    mob: Option<(String, Sheet)>,
    props: crate::props::Props,
    donut: crate::donut::Donut,
    pit: crate::pit::Pit,
    mark: Sheet,
    /// the words on the big screen
    say: Sheet,
    /// the song's music video for the big screen, small; and how old its last picture is
    film: Sheet,
    film_age: f32,
    board: crate::sung::Board,
    /// the last seconds of a year: how long until midnight (below zero) or since
    year: Option<f32>,
    /// the night of New Year's Eve
    pub eve: bool,
    /// the words are on screen already, under the picture
    pub captions: bool,
    countdown: Option<crate::sung::Board>,
    past: (wgpu::Texture, wgpu::TextureView),
    rows: Vec<u8>,
    row_due: f32,
    clamp: wgpu::Sampler,
    mirror: wgpu::Sampler,
    views: Option<Views>,
    flip: usize,
    scene: String,
    fade: f32,
    time: f32,
    run: [f32; 4],
    pulse: f32,
    pulse_to: f32,
    beats: f32,
    beats_to: f32,
    s: Sound,
    want: Sound,
    colours: ([[f32; 3]; 3], [[f32; 3]; 3]),
    /// the cover's own colours, for the walk: now, and what they're turning into
    skin: (Skin, Skin),
    on: f32,
}

fn texture(d: &wgpu::Device, w: u32, h: u32, mips: u32, f: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> (wgpu::Texture, wgpu::TextureView) {
    let t = d.create_texture(&wgpu::TextureDescriptor {
        label: Some("visuals"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: f,
        usage,
        view_formats: &[],
    });
    let v = t.create_view(&Default::default());
    (t, v)
}
fn read(b: &[u8]) -> Option<image::DynamicImage> {
    image::load_from_memory(b).ok()
}
macro_rules! pictures {
    ($($n:literal),*) => { [$([include_bytes!(concat!("viz/crowd/", $n, ".jpg")), include_bytes!(concat!("viz/crowd/", $n, "-a.jpg"))]),*] };
}
/// At a rave: jumping, swaying, and a few who do something else. When a band plays, also: heads going, the pit, the band.
const CROWD: [[&[u8]; 2]; 3] = pictures!("jump", "calm", "odd");
/// A rave has no colour until it gets going. A sunset does, and so does a room with a lamp on.
fn least_colour(scene: &str) -> f32 {
    match scene {
        "den" | "camp" => 1.,
        "lounge" | "beach" | "hall" | "wedding" => 0.85,
        "meet" => 0.45,
        "club" => 0.35,
        _ => 0.,
    }
}
/// Who comes to each of the other nights, and who's on the stage.
fn mob(scene: &str) -> &'static [[&'static [u8]; 2]] {
    match scene {
        "gig" => &pictures!("bang", "pit", "band"),
        "rap" => &pictures!("hoods", "crew", "ride"),
        "gulf" => &pictures!("gulf", "ayyala"),
        "disco" => &pictures!("disco"),
        "pop" => &pictures!("group"),
        "yard" => &pictures!("yard"),
        "club" => &pictures!("club"),
        "hall" => &pictures!("hall"),
        "den" | "camp" => &pictures!("lounge"),
        "lounge" => &pictures!("lounge"),
        "beach" => &pictures!("club", "disco"),
        "wedding" => &pictures!("disco", "feast"),
        "meet" => &pictures!("hoods", "donut", "donut2", "club"),
        _ => &[],
    }
}
/// The crowd's pictures (made by tools/crowd): one layer of people jumping, one of people swaying. Each row is
/// someone, each column a moment. Colour is how light from the stage, the left and the right falls on them.
fn people(g: &crate::gpu::Gpu, all: &[[&[u8]; 2]]) -> Option<Sheet> {
    let mut out = vec![];
    for [c, a] in all {
        let (c, a) = (read(c)?.to_rgb8(), read(a)?.to_luma8());
        let px = c.pixels().zip(a.pixels()).flat_map(|(c, a)| { let a = if a[0] < 6 { 0 } else { a[0] }; [c[0].min(a), c[1].min(a), c[2].min(a), a] }).collect();
        out.push((c.width(), c.height(), px));
    }
    Some(sheet(g, out, 6))
}
/// midnite's logo as the distance to its edge, half the picture's height being 1; more inside than out.
fn mark(g: &crate::gpu::Gpu) -> Option<Sheet> {
    let i = read(include_bytes!("viz/logo.png"))?.to_luma16();
    let px: Vec<u16> = i.pixels().map(|p| half_float(p[0] as f32 / 32767.5 - 1.)).collect();
    let t = texture(&g.device, i.width(), i.height(), 1, wgpu::TextureFormat::R16Float, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
    g.queue.write_texture(
        t.0.as_image_copy(),
        bytemuck::cast_slice(&px),
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(i.width() * 2), rows_per_image: Some(i.height()) },
        wgpu::Extent3d { width: i.width(), height: i.height(), depth_or_array_layers: 1 },
    );
    Some(t)
}
/// A number between -2 and 2 in the 16 bits a graphics card likes.
fn half_float(v: f32) -> u16 {
    let b = v.to_bits();
    let (sign, e) = (((b >> 16) & 0x8000) as u16, ((b >> 23) & 0xff) as i32 - 112);
    if e <= 0 { sign } else { sign | ((e as u16) << 10) | ((b >> 13) & 0x3ff) as u16 }
}
type Sheet = (wgpu::Texture, wgpu::TextureView);
/// Pictures of one size stacked into one texture, with smaller copies for far away.
fn sheet(g: &crate::gpu::Gpu, layers: Vec<(u32, u32, Vec<u8>)>, mips: u32) -> Sheet {
    let (w, h) = (layers[0].0, layers[0].1);
    let t = g.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sheet"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers.len() as u32 },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (z, (_, _, mut px)) in layers.into_iter().enumerate() {
        let (mut w, mut h) = (w, h);
        for mip in 0..mips {
            g.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &t, mip_level: mip, origin: wgpu::Origin3d { x: 0, y: 0, z: z as u32 }, aspect: wgpu::TextureAspect::All },
                &px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            if mip + 1 < mips {
                px = crate::spine::half(&px, w, h);
                (w, h) = (w / 2, h / 2);
            }
        }
    }
    let v = t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    (t, v)
}
fn pipeline(d: &wgpu::Device, label: &str, wgsl: &str, bgl: &wgpu::BindGroupLayout, f: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let sm = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(wgsl.into()) });
    let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: &[bgl], push_constant_ranges: &[] });
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&pl),
        vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(wgpu::FragmentState { module: &sm, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: f, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview: None,
        cache: None,
    })
}
/// As if the song were at that point, see `Viz::pose`.
fn posed(u: &mut U, pose: u8, rave: bool, goat: bool) {
    let hard = pose > 1;
    u.rave[0] = if hard { 1. } else { 0.2 };
    u.cam[1] = if pose > 2 { 0.12 } else { 30. };
    u.show[0] = 0.;
    u.show[2] = (pose > 2) as u8 as f32;
    u.rave[3] = (pose > 2) as u8 as f32 * 0.7;
    if !rave {
        return;
    }
    u.more[1] = (pose == 1) as u8 as f32;
    u.road[1] = (pose == 2) as u8 as f32;
    u.gait[1] = (pose > 3 && goat) as u8 as f32;
    if hard {
        u.cue = [0.4; 4];
    }
}
fn lin(c: u32) -> [f32; 3] {
    [16, 8, 0].map(|s| (((c >> s) & 0xff) as f32 / 255.).powf(2.2))
}

impl Viz {
    pub fn new() -> anyhow::Result<Self> {
        let g = gpu()?;
        let d = &g.device;
        let uni_e = |b| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let tex_e = |b| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
        let smp_e = |b| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let arr_e = |b| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None };
        let bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("visuals"), entries: &[uni_e(0), tex_e(1), tex_e(2), tex_e(3), smp_e(4), smp_e(5), arr_e(6), tex_e(7), arr_e(8), arr_e(9), tex_e(10), tex_e(11)] });
        let fbgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("visuals end"), entries: &[uni_e(0), tex_e(1), tex_e(2), smp_e(3), tex_e(4)] });
        let end = pipeline(d, "visuals end", concat!(include_str!("full.wgsl"), include_str!("viz/final.wgsl")), &fbgl, wgpu::TextureFormat::Bgra8Unorm);
        let down = pipeline(d, "glow down", concat!(include_str!("full.wgsl"), include_str!("viz/down.wgsl")), &fbgl, HDR);
        let up = pipeline(d, "glow up", concat!(include_str!("full.wgsl"), include_str!("viz/up.wgsl")), &fbgl, HDR);
        let buf = |n: usize| d.create_buffer(&wgpu::BufferDescriptor { label: Some("visuals"), size: n as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = |m| d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: m, address_mode_v: m, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let use_ = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let c = [lin(0xffb86b), lin(0xff7a5c), lin(0x9b6bff)];
        Ok(Self {
            drums: Default::default(),
            end,
            down,
            up,
            scenes: HashMap::new(),
            uni: buf(std::mem::size_of::<U>()),
            funi: buf(96),
            cover: texture(d, COVER, COVER, 6, wgpu::TextureFormat::Rgba8Unorm, use_),
            walker: None,
            cat: None,
            spin: Spin::default(),
            drift: None,
            highway: Default::default(),
            own: 0.,
            pose: 0,
            beast: None,
            keys: Keys::default(),
            landed: false,
            tempo: Default::default(),
            size: Default::default(),
            quiet: 0.,
            dance: Default::default(),
            field: Default::default(),
            panes: Default::default(),
            walk: Walk::default(),
            folk: sheet(g, vec![(1, 1, vec![0; 4]); 2], 1),
            mob: None,
            props: Default::default(),
            donut: Default::default(),
            pit: Default::default(),
            mark: mark(g).ok_or_else(|| anyhow::anyhow!("no logo"))?,
            film: texture(d, FILM.0, FILM.1, 5, wgpu::TextureFormat::Rgba8Unorm, use_),
            film_age: 99.,
            say: texture(d, crate::sung::SIZE.0, crate::sung::SIZE.1, 1, wgpu::TextureFormat::R8Unorm, use_),
            board: Default::default(),
            year: None,
            eve: false,
            captions: false,
            countdown: None,
            past: texture(d, 32, ROWS, 1, wgpu::TextureFormat::Rgba8Unorm, use_),
            rows: vec![0; (32 * ROWS * 4) as usize],
            row_due: 0.,
            clamp: sampler(wgpu::AddressMode::ClampToEdge),
            mirror: sampler(wgpu::AddressMode::MirrorRepeat),
            bgl,
            fbgl,
            views: None,
            flip: 0,
            scene: String::new(),
            asked: String::new(),
            making: None,
            broken: vec![],
            fade: 1.,
            time: 0.,
            flashes: true,
            sho: Show::default(),
            run: [0.; 4],
            pulse: 0.,
            pulse_to: 0.,
            beats: 0.,
            beats_to: 0.,
            s: Sound { spec: [0.; 32], wave: [0.; 128], bass: 0., mid: 0., high: 0., level: 0. },
            want: Sound { spec: [0.; 32], wave: [0.; 128], bass: 0., mid: 0., high: 0., level: 0. },
            colours: (c, c),
            skin: (STREET, STREET),
            on: 0.,
        })
    }

    /// Change scene; the old one stays until the new one is ready and then fades into it. Unknown names are ignored.
    pub fn show(&mut self, name: &str) {
        let own = scene_of(self.sho.plan.night, self.sho.plan.own);
        let name = if name == "rave" && !self.broken.iter().any(|b| b == own) { own } else { name };
        if name == self.asked || !is_rave(name) && !SCENES.iter().any(|s| s.0 == name) {
            return;
        }
        self.asked = name.into();
        self.catch_up(false);
    }
    /// Is there something to draw? Getting a scene ready for the graphics card can take seconds, so that happens on
    /// the side.
    pub fn ready(&mut self) -> bool {
        self.catch_up(false);
        !self.scene.is_empty()
    }
    /// Wait for the scene that was asked for.
    pub fn finish(&mut self) {
        while self.scene != self.asked {
            self.catch_up(true);
        }
    }
    fn catch_up(&mut self, wait: bool) {
        if self.making.as_ref().is_some_and(|m| wait || m.1.is_finished()) {
            let (name, job) = self.making.take().unwrap();
            match job.join() {
                Ok((pipe, folk, walker, cat, drift)) => {
                    self.scenes.insert(name, pipe);
                    self.walker = walker.or(self.walker.take());
                    self.cat = cat.or(self.cat.take());
                    self.drift = drift.or(self.drift.take());
                    let (folk, mob) = folk;
                    if let Some(f) = folk {
                        self.folk = f;
                    }
                    self.mob = mob.or(self.mob.take());
                }
                Err(_) => {
                    tracing::error!("visual {name} doesn't work on this graphics card");
                    self.broken.push(name);
                }
            }
        }
        if self.broken.contains(&self.asked) {
            self.asked = if !self.scene.is_empty() { self.scene.clone() } else { SCENES.iter().map(|s| s.0).find(|s| !self.broken.iter().any(|b| b == s)).unwrap_or("").into() };
        }
        // another song: another stage, and other people in front of you
        let own = if self.sho.plan.own > 0. { self.sho.plan.own } else { self.own };
        if self.scene == self.asked {
            if own != self.own && is_rave(&self.scene) {
                self.dissolve();
            }
            self.own = own;
            return;
        }
        if self.scenes.contains_key(&self.asked) {
            self.dissolve();
            self.own = own;
            self.scene = self.asked.clone();
        } else if self.making.is_none() {
            let (name, bgl, crowd) = (self.asked.clone(), self.bgl.clone(), is_rave(&self.asked) && !elsewhere(&self.asked) && self.folk.0.width() == 1);
            let new = !mob(&self.asked).is_empty() && self.mob.as_ref().is_none_or(|m| m.0 != self.asked);
            let him = self.asked == "walk" && self.walker.is_none();
            let pet = self.asked == "cat" && self.cat.is_none();
            let road = self.asked == "drift" && self.drift.is_none();
            // some drivers need a lot of stack to get a big one ready
            let job = std::thread::Builder::new().name("lamp-visual".into()).stack_size(32 << 20).spawn(move || {
                let g = gpu().expect("it was there a moment ago");
                let t = std::time::Instant::now();
                let src = [include_str!("full.wgsl"), include_str!("viz/common.wgsl"), source(&name)].concat();
                let pipe = pipeline(&g.device, &name, &src, &bgl, HDR);
                let folk = (if crowd { people(g, &CROWD) } else { None }, if new { people(g, mob(&name)).map(|m| (name.clone(), m)) } else { None });
                tracing::info!("visual {name} ready in {:.1?}", t.elapsed());
                let walker = if him { Walker::new(g) } else { None };
                (pipe, folk, walker, if pet { Cat::new(g) } else { None }, if road { Drift::new(g) } else { None })
            });
            if let Ok(job) = job {
                self.making = Some((self.asked.clone(), job));
            }
        }
    }
    /// What's on now stays for a moment, and the next one comes through it.
    fn dissolve(&mut self) {
        if let (Ok(g), Some(v), false) = (gpu(), &self.views, self.scene.is_empty()) {
            let mut enc = g.device.create_command_encoder(&Default::default());
            enc.copy_texture_to_texture(v.hdr[self.flip].0.as_image_copy(), v.hdr[2].0.as_image_copy(), wgpu::Extent3d { width: v.size.0, height: v.size.1, depth_or_array_layers: 1 });
            g.queue.submit(Some(enc.finish()));
            self.fade = 0.;
        }
    }
    pub fn scene(&self) -> &str {
        if is_rave(&self.scene) { "rave" } else { &self.scene }
    }
    /// The next picture of the song's music video, RGBA, any size. The rave's big screen shows it now and then.
    pub fn film(&mut self, rgba: &[u8], w: u32, h: u32) {
        let Ok(g) = gpu() else { return };
        let mut level = if (w, h) == FILM { rgba.to_vec() } else { crate::spine::resize_rgba(rgba, w, h, FILM.0, FILM.1) };
        let (mut w, mut h) = FILM;
        for mip in 0..5 {
            g.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.film.0, mip_level: mip, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &level,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            level = crate::spine::half(&level, w, h);
            (w, h) = (w / 2, h / 2);
        }
        self.film_age = 0.;
    }
    /// It takes turns with the loops, four bars each. A video that stopped sending pictures doesn't stand there still.
    fn film_shows(&self) -> bool {
        self.film_age < 1. && big(&self.scene) && (self.pose > 0 || film_turn(self.sho.count, self.own))
    }
    /// RGBA, any size.
    pub fn set_cover(&mut self, rgba: &[u8], w: u32, h: u32) {
        let Ok(g) = gpu() else { return };
        let mut level = crate::spine::resize_rgba(rgba, w, h, COVER, COVER);
        self.skin.1 = skin(&level, COVER, COVER);
        let mut s = COVER;
        for mip in 0..6 {
            g.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.cover.0, mip_level: mip, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                &level,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(s * 4), rows_per_image: Some(s) },
                wgpu::Extent3d { width: s, height: s, depth_or_array_layers: 1 },
            );
            level = crate::spine::half(&level, s, s);
            s /= 2;
        }
    }
    pub fn set_colours(&mut self, c: [u32; 3]) {
        self.colours.1 = c.map(|c| {
            // dark colours still have to shine
            let l = lin(c);
            let m = l.iter().cloned().fold(0.02, f32::max);
            l.map(|v| v * (0.80 / m).clamp(1., 4.))
        });
    }
    /// The song's plan, when there is one or a better one.
    pub fn plan(&mut self, p: std::sync::Arc<Plan>) {
        self.sho.top = p.hardest();
        self.sho.plan = p;
        // a band, or not: the same place, another night
        if is_rave(&self.asked) {
            self.show("rave");
        }
    }
    /// What was set by hand.
    pub fn tune(&mut self, k: Knobs) {
        self.sho.knobs = k;
    }
    pub fn live(&self) -> tune::Live {
        let s = &self.sho;
        tune::Live { at: s.at, bpm: s.bpm, sure: s.locked, left: s.next_drop(), size: s.energy, beats: s.count + s.phase, since_drop: s.since_drop }
    }
    /// Where the basketball is, if it's in the air.
    pub fn ball(&self) -> Option<[f32; 3]> {
        let n = self.props.numbers(false);
        (n[2][3] > 0.5).then_some([n[2][0], n[2][1], n[2][2]])
    }
    /// Everything this many seconds earlier than it's heard.
    pub fn ahead(&mut self, s: f32) {
        self.sho.ahead = SCREEN + s;
    }
    /// Seconds into the song, and how fast they go by.
    pub fn place(&mut self, at: f32, rate: f32) {
        self.sho.rate = rate;
        self.sho.place(at);
    }
    pub fn hear(&mut self, s: Sound, beat: bool) {
        let dt = std::mem::take(&mut self.quiet);
        if !self.sho.playing {
            return; // the last of a song that was stopped says nothing about its beat
        }
        self.sho.follow(self.tempo.hear(&s.spec, dt), self.size.hear(&s.spec, dt));
        self.sho.lift = self.size.lift;
        let t = lamp_core::shape::thirds(&s.spec);
        (self.sho.low, self.sho.loud) = (t[0], lamp_core::shape::weight(t));
        if self.drums.hear(&s.spec, dt) {
            let p = self.sho.phase - self.sho.ahead * self.sho.bpm / 60.;
            self.sho.drums.hit(p.rem_euclid(1.));
        }
        self.want = s;
        if beat {
            self.sho.beat();
            let p = self.sho.phase;
            if !self.sho.locked {
                self.pulse_to = 1.;
                self.beats_to += 1.;
                self.landed = true;
            } else if (0.2..0.8).contains(&p) {
                // a thump between the beats still shows, only less
                self.pulse_to = self.pulse_to.max(0.5);
            }
        }
    }
    /// Another song: what was normal for the last one means nothing now.
    pub fn new_song(&mut self) {
        self.field.again();
        (self.tempo, self.size, self.drums, self.sho.drums) = Default::default();
        self.sho.plan = Default::default();
        (self.sho.at, self.sho.past, self.sho.build) = (0., 0., 0.);
        (self.sho.spot, self.sho.said, self.sho.dropped, self.sho.hue, self.sho.lit) = (0., 99., 0, 0., 0.);
        (self.sho.told, self.sho.out) = (0., 0.);
        (self.sho.slow_song, self.sho.party, self.sho.guess, self.sho.usual, self.sho.thin, self.sho.crest) = (false, 0., None, 0., 0., 0.);
    }
    /// The arrow keys, for the visual that can be driven.
    pub fn keys(&mut self, k: Keys) {
        self.keys = k;
    }

    /// What the song says, and when.
    pub fn sing(&mut self, s: std::sync::Arc<crate::sung::Sung>) {
        self.board.sing(s);
    }
    /// It's New Year's Eve and nearly midnight, or just past it: seconds from there, and which year begins.
    pub fn year(&mut self, t: Option<(f32, i32)>) {
        match t {
            Some((_, y)) if self.countdown.is_none() => {
                let mut b = crate::sung::Board::default();
                b.sing(std::sync::Arc::new(crate::sung::countdown(y)));
                self.countdown = Some(b);
            }
            None => self.countdown = None,
            _ => {}
        }
        // everything goes off at once
        if let (Some(was), Some((now, _)), true) = (self.year, t, self.sho.playing) {
            if was < 0. && now >= 0. {
                self.sho.midnight();
            }
        }
        self.year = t.map(|t| t.0);
    }
    /// The hook goes on the big screen while it's loud; some words make something happen.
    fn read(&mut self, dt: f32, playing: bool) {
        use crate::sung::{Cue, SIZE};
        let s = &self.sho;
        let up = (big(&self.scene) || self.scene == "highway" && !self.captions) && s.tender < 0.4 && s.energy > if self.board.on > 0.5 { 0.40 } else { 0.50 };
        // (a moment before it's sung: letters take longer to read than to hear)
        let t = s.at + (s.ahead + 0.06) * s.rate;
        let mut new = self.board.step(dt, t, up, playing);
        // (nothing they sing is more important than that)
        if let (Some(c), Some(t)) = (&mut self.countdown, self.year) {
            let there = big(&self.scene);
            let n = c.step(dt, t, there, playing);
            if c.on > 0.01 {
                new = n;
                (self.board.on, self.board.age, self.board.n) = (c.on, c.age, c.n);
                if c.since[0] == 0. {
                    self.board.since[0] = 0.;
                }
            }
        }
        for (k, c) in [Cue::Fire, Cue::Money, Cue::Lights, Cue::Jump, Cue::Dark].into_iter().enumerate() {
            if self.board.since[k] == 0. {
                self.sho.cue(c);
                if c == Cue::Money && self.scene == "rap" {
                    self.props.pay();
                }
                if c == Cue::Fire && self.scene == "meet" {
                    self.donut.spit();
                }
            }
        }
        if let (Some(p), Ok(g)) = (new, gpu()) {
            g.queue.write_texture(
                self.say.0.as_image_copy(),
                &p,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIZE.0), rows_per_image: Some(SIZE.1) },
                wgpu::Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 },
            );
        }
    }
    /// Move on by `dt` seconds. True while something can still be seen moving.
    pub fn step(&mut self, dt: f32, playing: bool) -> bool {
        self.film_age += dt * playing as u8 as f32;
        let dt = dt.clamp(0.001, 0.05);
        let f = |k: f32| 1. - (-dt * k).exp();
        self.on += (playing as u8 as f32 - self.on) * f(2.2);
        let on = self.on;
        self.time += dt;
        self.quiet += dt;
        self.sho.playing = playing;
        self.sho.step(dt, self.want.bass, on, self.flashes);
        self.read(dt, playing);
        if self.sho.locked && self.sho.hit {
            self.pulse_to = 1.;
            self.beats_to += 1.;
            self.landed = true;
        }
        self.fade = (self.fade + dt / 0.9).min(1.);
        self.pulse_to *= (-dt * 6.).exp();
        self.pulse += (self.pulse_to - self.pulse) * f(28.);
        self.beats += (self.beats_to - self.beats) * f(9.);
        for k in 0..32 {
            let w = self.want.spec[k] * on;
            let s = &mut self.s.spec[k];
            *s += (w - *s) * f(if w > *s { 34. } else { 9. });
        }
        for k in 0..128 {
            self.s.wave[k] += (self.want.wave[k] * on - self.s.wave[k]) * f(30.);
        }
        let g = |a: &mut f32, b: f32| *a += (b * on - *a) * f(16.);
        g(&mut self.s.bass, self.want.bass);
        g(&mut self.s.mid, self.want.mid);
        g(&mut self.s.high, self.want.high);
        g(&mut self.s.level, self.want.level);
        let s = &self.s;
        let slow = (0.10 + 0.90 * on) * self.sho.still() * self.sho.knobs[tune::SPEED];
        self.run[0] += dt * slow * (0.55 + 0.75 * s.level + 0.35 * self.pulse);
        self.run[1] += dt * slow * s.bass;
        self.run[2] += dt * slow * s.mid;
        self.run[3] += dt * slow * s.high;
        self.walk.step(dt, &self.sho, on);
        self.spin.step(dt * self.sho.knobs[tune::SPIN], &self.sho, self.pulse, on);
        self.dance.step(dt, &self.sho, on);
        if matches!(self.scene.as_str(), "rap" | "gulf" | "yard" | "beach") {
            let s = &self.sho;
            let (go, drop, beat) = (s.stomp * (1. - s.tender), s.since_drop < dt * 1.5, 60. / s.bpm);
            match self.scene.as_str() {
                "gulf" => self.props.yoola(dt, go, s.build * on * (1. - s.tender), drop, beat, s.hit, s.count, s.phase),
                _ => self.props.ball(dt, go, drop, beat, s.hit, s.count),
            }
        }
        if self.scene == "meet" {
            let s = &self.sho;
            self.donut.step(dt, s.energy * (1. - s.tender), s.build, s.since_drop < dt * 1.5, 60. / s.bpm, s.hit, on);
        }
        if self.scene == "gig" {
            let s = &self.sho;
            self.pit.step(dt, s.mosh(), s.build * on * (1. - s.tender), s.since_drop < dt * 1.5, s.hit, s.count);
        }
        let landed = std::mem::take(&mut self.landed);
        self.field.step(dt, &self.sho, self.pulse, landed, on);
        if self.scene == "highway" {
            let place = crate::highway::Place::of(self.sho.plan.night, self.sho.plan.own);
            if place != self.highway.place {
                self.dissolve();
                self.highway.place = place;
            }
            self.highway.step(dt, &self.sho, on);
        }
        if let (Some(d), "drift") = (&mut self.drift, self.scene.as_str()) {
            d.keys(self.keys);
            d.dark = self.sho.plan.late;
            d.step(dt, &self.sho, landed, on);
        }
        for k in 0..3 {
            for j in 0..3 {
                self.colours.0[k][j] += (self.colours.1[k][j] - self.colours.0[k][j]) * f(2.);
                self.skin.0[k][j] += (self.skin.1[k][j] - self.skin.0[k][j]) * f(1.2);
            }
        }
        // a new row of the past, twenty times a second
        self.row_due += dt * on;
        while self.row_due > 0.05 {
            self.row_due -= 0.05;
            self.rows.copy_within(0..(32 * (ROWS as usize - 1) * 4), 32 * 4);
            for k in 0..32 {
                let a = self.s.spec[k.max(1) - 1] + self.s.spec[k] * 2. + self.s.spec[(k + 1).min(31)];
                self.rows[k * 4..k * 4 + 4].copy_from_slice(&[(a * 63.75) as u8; 4]);
            }
        }
        let driving = self.scene == "drift" && self.drift.as_ref().is_some_and(|d| d.driven() || d.settling());
        playing || on > 0.01 || self.fade < 1. || self.scene != self.asked || driving
    }

    fn views(&mut self, w: u32, h: u32) -> anyhow::Result<()> {
        if self.views.as_ref().is_some_and(|v| v.size == (w, h)) {
            return Ok(());
        }
        let g = gpu()?;
        let u = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        let t = || texture(&g.device, w, h, 1, HDR, u);
        let small = |k: u32| texture(&g.device, (w >> k).max(1), (h >> k).max(1), 1, HDR, u);
        let glow = (1..=6).map(|k| [small(k), small(k)]).collect();
        self.views = Some(Views { size: (w, h), hdr: [t(), t(), t()], glow, out: texture(&g.device, w, h, 1, wgpu::TextureFormat::Bgra8Unorm, u), rb: Readback::new(g, w, h) });
        self.fade = 1.;
        Ok(())
    }

    /// One picture, BGRA.
    pub fn draw(&mut self, w: u32, h: u32, dt: f32) -> anyhow::Result<Vec<u8>> {
        let g = gpu()?;
        self.views(w, h)?;
        if self.asked.is_empty() {
            self.asked = SCENES[0].0.into();
        }
        self.catch_up(false);
        if self.scene.is_empty() {
            self.finish();
        }
        let now = match &mut self.walker {
            Some(w) if self.scene == "walk" => w.at(g, self.walk.nods, self.walk.amp, self.walk.fall()),
            _ => Default::default(),
        };
        let [road, gait] = if self.scene == "cat" {
            self.spin.numbers()
        } else if self.scene == "field" {
            self.field.numbers()
        } else if let (Some(d), "drift") = (&self.drift, self.scene.as_str()) {
            d.numbers(self.sho.drop)
        } else if is_rave(&self.scene) || matches!(self.scene.as_str(), "bones" | "highway") {
            let s = &self.sho;
            [[s.stomp * s.knobs[tune::STOMP], s.build, s.power, s.low], [s.wind, if matches!(self.scene.as_str(), "rap" | "gulf" | "disco") || elsewhere(&self.scene) { 0. } else { s.beast }, s.gust * s.knobs[tune::POWER], s.party * s.flashes as u8 as f32]]
        } else if self.scene == "walk" {
            [[0., self.walk.metres, self.walk.rain, self.walk.secs], [now.first_layer, now.between, now.go[0], now.go[1]]]
        } else {
            [[self.sho.stomp, self.sho.build, self.sho.power, self.sho.low], [0.; 4]]
        };
        let mut c = if self.scene == "walk" { self.skin.0 } else { self.colours.0 }.map(|c| [c[0], c[1], c[2], 1.]);
        c[0][3] = self.own;
        if self.scene == "bones" {
            c[1][3] = if self.eve { 13. } else { outfit(self.sho.plan.night) as f32 };
        }
        let (s, k) = (&self.s, self.sho.knobs);
        let mut u = U {
            res: [w as f32, h as f32, w as f32 / h as f32, self.time],
            now: [s.bass * k[tune::BASS], s.mid, s.high, s.level],
            beat: [(self.pulse * k[tune::BASS]).clamp(0., 1.5), self.beats, dt.clamp(0.001, 0.05), self.on],
            run: self.run,
            rave: [self.sho.energy, self.sho.phase, self.sho.lights, self.sho.flash],
            show: [self.sho.dark * k[tune::DARK], self.sho.count, self.sho.drop * k[tune::POWER], self.sho.crowd],
            cam: [self.sho.iris, self.sho.since_drop, self.sho.warm, if self.scene == "walk" { let x = crate::walker::snap(self.walk.nods.rem_euclid(1.), self.walk.fall()); 0.5 + (x - 0.5) * self.walk.amp } else { (self.sho.bpm > 165.) as u8 as f32 }],
            road,
            gait,
            more: if self.scene == "walk" { [self.walk.zone, self.walk.inside, 0., 0.] } else if matches!(self.scene.as_str(), "gig" | "rap" | "gulf" | "disco") || elsewhere(&self.scene) { [0., self.sho.tender, 0., 0.] } else { [self.sho.leap[0], self.sho.tender, self.sho.leap[1], self.sho.leap[2]] },
            tune: [k[tune::SMOKE], k[tune::BEAMS] * if is_rave(&self.scene) { self.sho.lit } else { 1. }, self.sho.breath, if self.scene == "drift" { self.drift.as_ref().map_or(0., |d| d.black()) } else { 0. }],
            hops: if self.scene == "bones" { let mut h = [[0.; 4]; 64]; h[..56].copy_from_slice(&self.dance.joints()); h } else if self.scene == "field" { self.field.lines() } else { HOPS },
            c,
            spec: s.spec,
            wave: s.wave,
            odds: ODDS,
            pit: match self.scene.as_str() {
                "gig" => self.pit.numbers(self.sho.bpm > 150.),
                "meet" => self.donut.numbers(),
                "highway" => self.highway.numbers(),
                "gulf" => self.props.numbers(true),
                "rap" | "yard" | "beach" => self.props.numbers(false),
                _ => [[0.; 4]; 34],
            },
            say: [self.board.on * self.on, self.board.age, self.board.n, self.film_shows() as u8 as f32],
            cue: [self.board.since[0], self.board.since[1], self.board.since[2], self.board.since[3]],
        };
        if self.pose > 0 {
            posed(&mut u, self.pose, is_rave(&self.scene), matches!(self.scene.as_str(), "rave" | "gig" | "pop") || self.scene.starts_with("rave:"));
        }
        g.queue.write_buffer(&self.uni, 0, bytemuck::bytes_of(&u));
        // the ones with a build-up and a drop of their own are left alone
        let own = is_rave(&self.scene) || matches!(self.scene.as_str(), "walk" | "cat" | "drift" | "bones" | "highway");
        let lean = if own { 0. } else {
            let x = &self.sho;
            let hit = (-x.since_drop * 3.2).exp() * x.power * self.on * x.flashes as u8 as f32 * k[tune::POWER].min(1.);
            if hit > 0.01 { -hit } else { x.build * x.build * self.on }
        };
        g.queue.write_buffer(&self.funi, 0, bytemuck::cast_slice(&panes(self.fade, lean, w, h, &self.panes, &{ let mut k = k; if is_rave(&self.scene) { k[tune::COLOUR] *= self.sho.hue.max(least_colour(&self.scene)); } k })));
        g.queue.write_texture(
            self.past.0.as_image_copy(),
            &self.rows,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(32 * 4), rows_per_image: Some(ROWS) },
            wgpu::Extent3d { width: 32, height: ROWS, depth_or_array_layers: 1 },
        );
        let v = self.views.as_ref().unwrap();
        let (from, to) = (self.flip, 1 - self.flip);
        let tv = wgpu::BindingResource::TextureView;
        if is_rave(&self.scene) {
            if self.beast.is_none() {
                self.beast = Beast::new(g);
            }
        }
        let film = match (&mut self.drift, self.scene.as_str()) {
            (Some(d), "drift") => {
                d.film(g, w as f32 / h as f32);
                d.view()
            }
            _ => None,
        };
        let [him, fog] = match (&self.walker, &self.cat, self.scene.as_str()) {
            (_, Some(c), "cat") => [c.view(), &self.folk.1],
            (_, _, "drift") => [film.as_ref().unwrap_or(&self.folk.1), &self.folk.1],
            (_, _, s) if is_rave(s) => [self.beast.as_ref().map_or(&self.folk.1, |b| b.view()), self.mob.as_ref().filter(|m| m.0 == s).map_or(&self.folk.1, |m| &m.1 .1)],
            (Some(w), _, _) => w.views(),
            _ => [&self.folk.1; 2],
        };
        let bg = g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visuals"),
            layout: &self.bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uni.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: tv(&v.hdr[from].1) },
                wgpu::BindGroupEntry { binding: 2, resource: tv(&self.cover.1) },
                wgpu::BindGroupEntry { binding: 3, resource: tv(&self.past.1) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.clamp) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&self.mirror) },
                wgpu::BindGroupEntry { binding: 6, resource: tv(&self.folk.1) },
                wgpu::BindGroupEntry { binding: 7, resource: tv(&self.mark.1) },
                wgpu::BindGroupEntry { binding: 8, resource: tv(him) },
                wgpu::BindGroupEntry { binding: 9, resource: tv(fog) },
                wgpu::BindGroupEntry { binding: 10, resource: tv(&self.say.1) },
                wgpu::BindGroupEntry { binding: 11, resource: tv(&self.film.1) },
            ],
        });
        let mut enc = g.device.create_command_encoder(&Default::default());
        let finish = |a: &wgpu::TextureView, glow: &wgpu::TextureView| g.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("visuals end"),
            layout: &self.fbgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.funi.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(a) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&v.hdr[2].1) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.clamp) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(glow) },
            ],
        });
        let last = v.glow.len() - 1;
        let mut passes = vec![(&self.scenes[&self.scene], bg, &v.hdr[to].1)];
        for k in 0..=last {
            let from = if k == 0 { &v.hdr[to].1 } else { &v.glow[k - 1][0].1 };
            passes.push((&self.down, finish(from, &self.cover.1), &v.glow[k][0].1));
        }
        for k in (0..last).rev() {
            let wider = &v.glow[k + 1][(k + 1 != last) as usize].1;
            passes.push((&self.up, finish(&v.glow[k][0].1, wider), &v.glow[k][1].1));
        }
        passes.push((&self.end, finish(&v.hdr[to].1, &v.glow[0][1].1), &v.out.1));
        for (pipe, bind, view) in &passes {
            let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("visuals"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            rp.set_pipeline(pipe);
            rp.set_bind_group(0, bind, &[]);
            rp.draw(0..3, 0..1);
        }
        drop(passes);
        v.rb.copy(&mut enc, &v.out.0);
        g.queue.submit(Some(enc.finish()));
        self.flip = to;
        v.rb.read(g)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Plays `secs` of a steady beat at one loudness; how many flashes there were.
    fn play(s: &mut Show, secs: f32, bpm: f32, level: f32) -> usize {
        let (dt, mut n, mut was, mut due) = (1. / 60., 0, s.last_flash, 0f32);
        for _ in 0..(secs * 60.) as usize {
            due -= dt;
            if due <= 0. {
                s.beat();
                due += 60. / bpm;
            }
            s.size = level;
            s.step(dt, 1., 1., true);
            n += (s.last_flash < was) as usize;
            was = s.last_flash;
        }
        n
    }
    /// `a % 6.0` is off by a hair on Windows, so nothing may hang on it: rest() is exact. Powers of two are fine.
    #[test]
    fn the_video_and_the_loops_take_turns() {
        let on = |own: f32| (0..640).filter(|b| film_turn(*b as f32, own)).count();
        assert_eq!((on(0.1), on(0.73)), (320, 320));
        // it changes on a bar, not in the middle of one
        assert!((1..640).filter(|b| film_turn(*b as f32, 0.3) != film_turn(*b as f32 - 1., 0.3)).all(|b| b % 16 == 0));
        assert!(has_screen(Night::Rave) && has_screen(Night::Band) && !has_screen(Night::Camp));
    }
    #[test]
    fn remainders_are_exact() {
        for name in SCENES.iter().map(|s| s.0).chain(["yard", "gig", "rap", "gulf", "disco", "pop", "meet", "club", "hall", "lounge", "den", "camp", "beach", "wedding"]) {
            for line in source(name).lines().map(|l| l.split("//").next().unwrap_or("")) {
                for by in line.split(" % ").skip(1) {
                    let n: String = by.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
                    let two = n.parse::<f32>().is_ok_and(|n| n > 0. && (n as u32).is_power_of_two());
                    assert!(two || !n.is_empty() && !n.contains('.'), "{name}: {line}");
                }
            }
        }
    }
    #[test]
    fn the_lights_follow_the_song() {
        let mut s = Show::default();
        assert_eq!(play(&mut s, 15., 126., 0.25), 0);
        assert!(s.energy < 0.35 && s.dark < 0.05, "{s:?}");
        let calm = s.lights;
        play(&mut s, 3., 126., 0.95);
        assert!(s.drop > 0.05 && s.energy > 0.8, "{s:?}");
        play(&mut s, 12., 126., 0.95);
        assert!((s.bpm - 126.).abs() < 4., "{}", s.bpm);
        assert!(s.lights - calm > calm * 2.);
        play(&mut s, 8., 126., 0.2);
        assert!(s.energy < 0.35, "{s:?}");
    }
    #[test]
    fn only_the_drop_sets_them_off() {
        let mut s = Show::default();
        s.low = 0.8;
        play(&mut s, 12., 126., 0.6);
        assert!(s.stomp < 0.4, "{}", s.stomp);
        play(&mut s, 2., 126., 0.98);
        assert!(s.stomp > 0.9 && s.party > 0.9, "{} {}", s.stomp, s.party);
        play(&mut s, 12., 126., 0.6);
        play(&mut s, 12., 126., 0.2);
        assert!(s.stomp < 0.1 && s.party < 0.2);
    }
    #[test]
    fn they_leap_into_a_drop_and_land_on_it() {
        let mut shape = lamp_core::shape::Shape::default();
        for i in 0..900 {
            let t = i as f32 * 0.1;
            shape.put(t + 0.05, if (30.0..60.).contains(&t) { [0.75, 0.45, 0.55] } else { [0.10, 0.30, 0.15] });
        }
        for (mood, jumps) in [(-3., true), (3., false)] {
            let mut s = Show::default();
            s.plan = std::sync::Arc::new(shape.plan().felt(Some(mood)));
            let (mut top, mut at_drop, mut down) = (0f32, None, 0f32);
            for i in 0..60 * 34 {
                s.place(i as f32 / 60.);
                s.step(1. / 60., 1., 1., true);
                if s.since_drop < 0.02 && at_drop.is_none() {
                    (at_drop, down) = (Some(i as f32 / 60.), s.leap[0]);
                }
                if at_drop.is_none() {
                    top = top.max(s.leap[0]);
                    assert!(i < 60 * 27 || jumps || s.leap[0] == 0.);
                }
            }
            assert_eq!(at_drop.is_some(), jumps);
            if jumps {
                assert!((at_drop.unwrap() - 30.).abs() < 0.25 && top > 0.95 * s.knobs[tune::HIGH] && down < 0.2, "{at_drop:?} {top} {down}");
            }
        }
    }
    /// The music holds its breath for `gap` seconds before it drops, and nobody knew: they hang there until it's back.
    #[test]
    fn they_hang_in_the_air_through_a_silence() {
        for (gap, beats) in [(0.25, 15), (0.5, 15), (0.5, 14), (0.9, 15), (0.5, 9)] {
            let mut s = Show { locked: true, bpm: 126., ..Default::default() };
            let (beat, dt) = (60. / 126., 1. / 60.);
            let (bare, quiet) = (30., 30. + beats as f32 * beat);
            let back = quiet + gap;
            let (mut was, mut then, mut land, mut worst) = (0f32, 0f32, None, 0f32);
            for i in 0..60 * 45 {
                let t = i as f32 * dt;
                (s.low, s.loud, s.size, s.hits) = if t < bare { (0.62, 0.45, 0.6, 0.6) } else if t < quiet { (0.05, 0.30, 0.55, 0.6) } else if t < back { (0., 0., 0.5, 0.5) } else { (0.68, 0.55, 0.9, 0.6) };
                s.place(t);
                s.step(dt, 1., 1., true);
                let high = s.leap[0];
                worst = worst.max((high - was).abs());
                was = high;
                if t < back { then = high } else if land.is_none() && high <= 0. { land = Some(t - back) }
            }
            println!("{gap} {beats}: {then} up, down after {land:?}, {worst}");
            assert!(then > 0.7 * s.knobs[tune::HIGH], "{gap} {beats}: only {then} up when it's back");
            assert!(land.is_some_and(|l| l < 0.27), "{gap} {beats}: {land:?}");
            assert!(worst < 0.16, "{gap} {beats}: {worst} in one picture");
        }
    }
    /// The drop turns out to be sooner, later, or not there at all while they're in the air.
    #[test]
    fn nobody_teleports_when_the_plan_changes() {
        let plan = |at: Option<f32>| {
            let mut shape = lamp_core::shape::Shape::default();
            for i in 0..900 {
                let t = i as f32 * 0.1;
                shape.put(t + 0.05, if at.is_some_and(|a| (a..a + 30.).contains(&t)) { [0.75, 0.45, 0.55] } else { [0.10, 0.30, 0.15] });
            }
            std::sync::Arc::new(shape.plan().felt(Some(-3.)))
        };
        for (when, new) in [(29.0, None), (29.3, Some(29.5)), (29.0, Some(31.)), (28.8, Some(29.6))] {
            let mut s = Show { plan: plan(Some(30.)), ..Default::default() };
            let (mut was, mut top) = (0f32, 0f32);
            for i in 0..60 * 36 {
                let t = i as f32 / 60.;
                if (t - when).abs() < 0.008 {
                    s.plan = plan(new);
                }
                s.place(t);
                s.step(1. / 60., 1., 1., true);
                assert!((s.leap[0] - was).abs() < 0.16, "{when} {new:?}: {was} to {} at {t}", s.leap[0]);
                was = s.leap[0];
                top = top.max(was);
            }
            assert!(top > 0.3 && was == 0.);
        }
    }
    #[test]
    fn it_counts_along_when_every_beat_is_known() {
        use lamp_core::grid::{Grid, Tick};
        for (bpm, rate) in [(128f32, 1f32), (76., 1.), (110., 0.82)] {
            let ticks: Vec<Tick> = (0..200).map(|m| Tick { at: 0.7 + m as f32 * 60. / bpm, of_bar: (m % 4) as u8, num: 64 + m }).collect();
            let grid = std::sync::Arc::new(Grid { sure: vec![1.; 200], ticks, trust: 1., ones: 1. });
            let mut s = Show { ..Default::default() };
            let n = if bpm * rate < 86. { 2. } else { 1. };
            let mut most = 0f32;
            for i in 0..60 * 40 {
                let t = i as f32 / 60. * rate;
                if i == 90 {
                    s.plan = std::sync::Arc::new((*s.plan).clone().with_grid(grid.clone())); // it's there after a moment
                }
                s.rate = rate;
                s.place(t);
                let was = s.count + s.phase;
                s.step(1. / 60., 1., 1., true);
                if t > 6. {
                    let want = (64. + (s.at + s.ahead * rate - 0.7) * bpm / 60.) * n;
                    most = most.max((s.count + s.phase - want).abs());
                    assert!(s.count + s.phase >= was, "it went back at {t}");
                }
            }
            assert!(most < 0.03, "{bpm} at {rate}: {most} beats off");
        }
    }
    #[test]
    fn he_nods_on_the_beat_without_jerking() {
        for bpm in [70., 80., 92., 104., 120., 150., 172.] {
            let (mut s, mut w) = (Show::default(), Walk::default());
            s.knobs[tune::LANDS] = 0.;
            let (dt, mut due, mut n, mut far, mut hits) = (1. / 60., 0f32, 0, 0f32, 0);
            for i in 0..60 * 40 {
                due -= dt;
                let heard = due <= 0.;
                if heard {
                    s.beat();
                    n += 1;
                    // heard up to 40 ms early or late, like a real song
                    due += 60. / bpm + [0.04, -0.04, 0.02, -0.03, 0.01][n % 5] - [0.04, -0.04, 0.02, -0.03, 0.01][(n + 4) % 5];
                }
                s.size = 0.5;
                s.step(dt, 1., 1., true);
                let was = w.nods;
                w.step(dt, &s, 1.);
                let rate = if bpm > 134. { bpm / 2. } else { bpm };
                let went = (w.nods - was) / dt / (rate / 60.);
                if i > 60 * 12 {
                    assert!((0.2..2.).contains(&went), "{went} times his speed at {bpm}");
                    if heard && (bpm < 134. || (w.nods - w.nods.round()).abs() < 0.25) {
                        far += (w.nods - w.nods.round()).abs();
                        hits += 1;
                    }
                }
            }
            println!("{bpm}: {:.3} off, counted at {:.0}", far / hits as f32, s.bpm);
            assert!(hits > 15 && far / (hits as f32) < 0.12, "{} off at {bpm}, {hits}", far / hits as f32);
        }
    }
    #[test]
    fn he_only_nods_to_drums() {
        let (mut s, mut w) = (Show::default(), Walk::default());
        s.locked = true;
        s.bpm = 120.;
        s.knobs[tune::NOD] = 1.;
        let mut amp = vec![];
        for i in 0..60 * 24 {
            (s.locked, s.hits, s.size, s.low) = (true, 0.5, 0.5, 0.1);
            // drums from second 8 to 16
            if i % 30 == 0 && (8 * 60..16 * 60).contains(&i) {
                let p = s.phase;
                s.drums.hit(p);
            }
            s.usual = 0.9; // the rest of the song has bass
            s.step(1. / 60., 1., 1., true);
            w.step(1. / 60., &s, 1.);
            amp.push(w.amp);
        }
        assert!(amp[7 * 60] < 0.02 && amp[14 * 60] > 0.5 && amp[20 * 60] < 0.05, "{} {} {}", amp[7 * 60], amp[14 * 60], amp[20 * 60]);
    }
    #[test]
    fn never_flashes_more_than_three_times_a_second() {
        for bpm in [90., 128., 150., 174., 200., 240.] {
            let mut s = Show::default();
            play(&mut s, 6., bpm, 0.9);
            let n = play(&mut s, 10., bpm, 0.9);
            assert!((10..=30).contains(&n), "{n} in ten seconds at {bpm}");
        }
    }
}
