//! The last stop before the speakers for Spotify's songs: lamp's own sound (see lamp-audio), then librespot's way out.

use lamp_audio::chain::{Chain, RATE};
use lamp_core::sound::Eq;
use librespot_playback::audio_backend::{Sink, SinkBuilder, SinkResult};
use librespot_playback::config::AudioFormat;
use librespot_playback::convert::Converter;
use librespot_playback::decoder::AudioPacket;
use librespot_playback::mixer::VolumeGetter;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use lamp_audio::Sound;

pub struct Tap {
    inner: Box<dyn Sink>,
    volume: Box<dyn VolumeGetter + Send>,
    chain: Chain,
    /// when the sound handed over so far will have been played
    end: Instant,
    /// opens another way to the speakers, for what still rings after a pause
    more: SinkBuilder,
    playing: bool,
}
impl Tap {
    pub fn new(more: SinkBuilder, sound: Arc<Sound>, volume: Box<dyn VolumeGetter + Send>) -> Self {
        Self { inner: more(None, AudioFormat::default()), more, playing: false, volume, chain: Chain::new(sound), end: Instant::now() }
    }
}
impl Sink for Tap {
    fn start(&mut self) -> SinkResult<()> {
        self.end = Instant::now();
        self.playing = true;
        self.chain.sound.forget();
        self.inner.start()
    }
    fn stop(&mut self) -> SinkResult<()> {
        self.chain.sound.stopped();
        // the song stops, the room it was in rings on
        if std::mem::take(&mut self.playing) && self.chain.warp.rings() {
            let (mut warp, mut eq, more) = (self.chain.warp.clone(), Eq::new(RATE as f32), self.more);
            eq.set(*self.chain.sound.eq.lock().unwrap());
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
        let AudioPacket::Samples(s) = packet else { return self.inner.write(packet, converter) };
        let mut s = self.chain.bend(s);
        let from = self.end.max(Instant::now());
        self.end = from + Duration::from_secs_f64(s.len() as f64 / 2. / RATE);
        // it was already turned down to lamp's volume: the ear hears it as it was
        let gain = (1. / self.volume.attenuation_factor().max(0.004)) as f32;
        let heard = self.chain.hear(&s, gain);
        self.chain.sound.say(heard.into_iter().map(|(i, h)| (from + Duration::from_secs_f64(i as f64 / RATE), h)));
        self.chain.finish(&mut s);
        self.chain.sound.keep(&s, self.end);
        self.inner.write(AudioPacket::Samples(s), converter)
    }
}
