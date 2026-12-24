//! The last stop before the speakers: the equalizer, and an ear for the lights and visuals.

use lamp_core::sound::{Ear, Eq, Heard, Warp};
use lamp_core::space::{Lift, Response, Space};
use librespot_playback::audio_backend::{Sink, SinkBuilder, SinkResult};
use librespot_playback::config::AudioFormat;
use librespot_playback::convert::Converter;
use librespot_playback::decoder::AudioPacket;
use librespot_playback::mixer::VolumeGetter;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const RATE: f64 = 44_100.;

#[derive(Default)]
pub struct Sound {
    /// speed and room, as offsets from untouched: how much faster, how much room
    pub warp: Mutex<(f32, f32)>,
    pub eq: Mutex<Option<[f32; 10]>>,
    /// headphones, room and speakers as one, and which one that is; how much the highs are filled in
    pub space: Mutex<(u32, Option<Arc<Response>>)>,
    pub lift: Mutex<f32>,
    /// heard on its way out, and when it reaches the speakers
    coming: Mutex<VecDeque<(Instant, Heard)>>,
}
impl Sound {
    pub fn now(&self) -> Option<Heard> {
        let mut q = self.coming.lock().unwrap();
        let (t, mut last, mut beat) = (Instant::now(), None, false);
        while q.front().is_some_and(|f| f.0 <= t) {
            last = q.pop_front().map(|f| f.1);
            beat |= last.as_ref().is_some_and(|h| h.beat);
        }
        last.map(|h| Heard { beat, ..h })
    }
}

pub struct Tap {
    inner: Box<dyn Sink>,
    sound: Arc<Sound>,
    volume: Box<dyn VolumeGetter + Send>,
    warp: Warp,
    lift: Lift,
    space: Space,
    space_is: u32,
    eq: Eq,
    ear: Ear,
    /// when the sound handed over so far will have been played
    end: Instant,
    /// opens another way to the speakers, for what still rings after a pause
    more: SinkBuilder,
    playing: bool,
}
impl Tap {
    pub fn new(more: SinkBuilder, sound: Arc<Sound>, volume: Box<dyn VolumeGetter + Send>) -> Self {
        Self { inner: more(None, AudioFormat::default()), more, playing: false, sound, volume, warp: Warp::new(RATE as f32), lift: Lift::new(RATE as f32), space: Space::default(), space_is: 0, eq: Eq::new(RATE as f32), ear: Ear::new(RATE as f32), end: Instant::now() }
    }
}
impl Sink for Tap {
    fn start(&mut self) -> SinkResult<()> {
        self.end = Instant::now();
        self.playing = true;
        self.sound.coming.lock().unwrap().clear();
        self.inner.start()
    }
    fn stop(&mut self) -> SinkResult<()> {
        // the song stops, the room it was in rings on
        if std::mem::take(&mut self.playing) && self.warp.rings() {
            let (mut warp, mut eq, more) = (self.warp.clone(), Eq::new(RATE as f32), self.more);
            eq.set(*self.sound.eq.lock().unwrap());
            let _ = std::thread::Builder::new().name("lamp-ring".into()).spawn(move || {
                let mut out = more(None, AudioFormat::default());
                let mut conv = Converter::new(None);
                if out.start().is_err() {
                    return;
                }
                for _ in 0..(RATE as usize * 4 / 2048) {
                    let mut s = warp.run(vec![0.; 4096]);
                    eq.run(&mut s);
                    let loud = s.iter().fold(0f64, |m, v| m.max(v.abs()));
                    if loud < 2e-5 || out.write(AudioPacket::Samples(s), &mut conv).is_err() {
                        break;
                    }
                }
                let _ = out.stop();
            });
        }
        self.inner.stop()
    }
    fn write(&mut self, packet: AudioPacket, converter: &mut Converter) -> SinkResult<()> {
        let AudioPacket::Samples(mut s) = packet else { return self.inner.write(packet, converter) };
        let (faster, room) = *self.sound.warp.lock().unwrap();
        self.warp.set(1. + faster, room);
        s = self.warp.run(s);
        let from = self.end.max(Instant::now());
        self.end = from + Duration::from_secs_f64(s.len() as f64 / 2. / RATE);
        {
            // it was already turned down to lamp's volume: the ear hears it as it was
            let gain = (1. / self.volume.attenuation_factor().max(0.004)) as f32;
            let mut q = self.sound.coming.lock().unwrap();
            self.ear.listen(&s, gain, |i, h| q.push_back((from + Duration::from_secs_f64(i as f64 / RATE), h)));
            while q.len() > 240 {
                q.pop_front(); // nobody is looking
            }
        }
        self.lift.set(*self.sound.lift.lock().unwrap());
        self.lift.run(&mut s);
        {
            let want = self.sound.space.lock().unwrap();
            if want.0 != self.space_is {
                self.space_is = want.0;
                self.space.set(want.1.as_deref());
            }
        }
        self.space.run(&mut s);
        self.eq.set(*self.sound.eq.lock().unwrap());
        self.eq.run(&mut s);
        self.inner.write(AudioPacket::Samples(s), converter)
    }
}
