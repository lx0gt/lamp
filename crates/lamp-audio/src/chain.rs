//! Speed and room, the filled-in highs, headphones and speakers, the equalizer, and an ear for the lights and visuals.

use lamp_core::sound::{Ear, Eq, Heard, Warp};
use lamp_core::space::{Lift, Response, Space};
use lamp_core::voice::Hush;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Everything in here runs at this rate.
pub const RATE: f64 = 44_100.;

/// What lamp wants it to sound like, and what has been heard so far.
#[derive(Default)]
pub struct Sound {
    /// speed and room, as offsets from untouched: how much faster, how much room
    pub warp: Mutex<(f32, f32)>,
    pub eq: Mutex<Option<[f32; 10]>>,
    /// headphones, room and speakers as one, and which one that is; how much the highs are filled in
    pub space: Mutex<(u32, Option<Arc<Response>>)>,
    pub lift: Mutex<f32>,
    /// how far the singer is turned down, 0..1
    pub hush: Mutex<f32>,
    /// heard on its way out, and when it reaches the speakers
    coming: Mutex<VecDeque<(Instant, Heard)>>,
}
impl Sound {
    /// Bands in dB, 31 Hz to 16 kHz, or none.
    pub fn set_eq(&self, gains: Option<[f32; 10]>) {
        *self.eq.lock().unwrap() = gains;
    }
    /// How fast it plays (its pitch goes along), and how much of a room it rings in, 0..1.
    pub fn set_warp(&self, speed: f32, room: f32) {
        *self.warp.lock().unwrap() = (speed - 1., room);
    }
    /// How loud the singer is, 0..1.
    pub fn set_voice(&self, v: f32) {
        *self.hush.lock().unwrap() = 1. - v.clamp(0., 1.);
    }
    /// Where it seems to play (made for 44.1 kHz) and which one that is, 0 for none; how much its highs are filled in, 0..1.
    pub fn set_space(&self, id: u32, r: Option<Arc<Response>>, lift: f32) {
        *self.space.lock().unwrap() = (id, r);
        *self.lift.lock().unwrap() = lift;
    }
    pub fn now(&self) -> Option<Heard> {
        let mut q = self.coming.lock().unwrap();
        let (t, mut last, mut beat) = (Instant::now(), None, false);
        while q.front().is_some_and(|f| f.0 <= t) {
            last = q.pop_front().map(|f| f.1);
            beat |= last.as_ref().is_some_and(|h| h.beat);
        }
        last.map(|h| Heard { beat, ..h })
    }
    pub fn forget(&self) {
        self.coming.lock().unwrap().clear();
    }
    /// This will be heard then.
    pub fn say(&self, l: impl IntoIterator<Item = (Instant, Heard)>) {
        let mut q = self.coming.lock().unwrap();
        q.extend(l);
        while q.len() > 240 {
            q.pop_front(); // nobody is looking
        }
    }
}

pub struct Chain {
    pub sound: Arc<Sound>,
    pub warp: Warp,
    hush: Hush,
    lift: Lift,
    space: Space,
    space_is: u32,
    eq: Eq,
    ear: Ear,
}
impl Chain {
    pub fn new(sound: Arc<Sound>) -> Self {
        Self { sound, warp: Warp::new(RATE as f32), hush: Hush::new(RATE as f32), lift: Lift::new(RATE as f32), space: Space::default(), space_is: 0, eq: Eq::new(RATE as f32), ear: Ear::new(RATE as f32) }
    }
    /// Speed and room. There may be more of it afterwards, or less.
    pub fn bend(&mut self, s: Vec<f64>) -> Vec<f64> {
        let (faster, room) = *self.sound.warp.lock().unwrap();
        self.warp.set(1. + faster, room);
        self.warp.run(s)
    }
    /// How it sounds, before headphones and equalizer have their say. `gain` undoes the volume.
    pub fn hear(&mut self, s: &[f64], gain: f32) -> Vec<(usize, Heard)> {
        let mut out = vec![];
        self.ear.listen(s, gain, |i, h| out.push((i, h)));
        out
    }
    pub fn finish(&mut self, s: &mut [f64]) {
        self.hush.set(*self.sound.hush.lock().unwrap());
        self.hush.run(s);
        self.lift.set(*self.sound.lift.lock().unwrap());
        self.lift.run(s);
        {
            let want = self.sound.space.lock().unwrap();
            if want.0 != self.space_is {
                self.space_is = want.0;
                self.space.set(want.1.as_deref());
            }
        }
        self.space.run(s);
        self.eq.set(*self.sound.eq.lock().unwrap());
        self.eq.run(s);
    }
}
