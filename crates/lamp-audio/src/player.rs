//! Plays songs that are files on this computer: mp3, m4a, flac, ogg, wav and aiff. One thread reads and prepares the sound a
//! fifth of a second ahead, the sound card takes it from there.

use crate::chain::{Chain, Sound, RATE};
use crate::resample::Resample;
use anyhow::{anyhow, Context};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use lamp_core::fine::Sieve;
use lamp_core::sound::{Ear, Eq, SPEC};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey};
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

#[derive(Debug, Clone)]
pub enum Event {
    Playing { id: String, secs: f64 },
    Paused { id: String, secs: f64 },
    /// how long it turned out to be
    Length { id: String, secs: f64 },
    Ended { id: String },
    Failed { id: String, why: String },
    /// how the song sounds further on, sixty times a second from `at`
    Ahead { id: String, at: f32, bands: Vec<[f32; SPEC]>, fine: (f32, Vec<u8>) },
}

enum Cmd {
    Load { id: String, at: f64 },
    /// this one comes right after, without a gap
    Ahead(Option<String>),
    Play,
    Pause,
    Seek(f64),
    Stop,
}

/// Shared with the sound card's own thread.
#[derive(Default)]
struct Pipe {
    ready: Mutex<VecDeque<[f32; 2]>>,
    /// a room still ringing after a pause
    tail: Mutex<VecDeque<[f32; 2]>>,
    held: AtomicBool,
    volume: AtomicU32,
    played: AtomicU64,
    broken: AtomicBool,
}
struct Out {
    _stream: cpal::Stream,
    pipe: Arc<Pipe>,
    rate: u32,
    name: String,
}

/// A song that's open.
pub(crate) struct Song {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track: u32,
    rate: u32,
    pub secs: Option<f64>,
    /// how much louder or quieter its own tags want it
    gain: f32,
    buf: Option<SampleBuffer<f32>>,
}
impl Song {
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        Self::with(path, |_| {})
    }
    /// `tags` is shown whatever the file says about itself.
    pub fn with(path: &Path, mut tags: impl FnMut(&MetadataRevision)) -> anyhow::Result<Self> {
        let file = std::fs::File::open(path).context("the file isn't there")?;
        let mut hint = Hint::new();
        if let Some(e) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(e);
        }
        let mut probed = symphonia::default::get_probe()
            .format(&hint, MediaSourceStream::new(Box::new(file), Default::default()), &FormatOptions { enable_gapless: true, ..Default::default() }, &MetadataOptions::default())
            .context("lamp can't read this kind of file")?;
        let mut gain = 0.;
        let mut look = |r: &MetadataRevision| {
            for t in r.tags().iter().filter(|t| t.std_key == Some(StandardTagKey::ReplayGainTrackGain)) {
                gain = t.value.to_string().trim().trim_end_matches(|c: char| c.is_alphabetic() || c == ' ').parse::<f32>().unwrap_or(0.).clamp(-15., 6.);
            }
            tags(r);
        };
        if let Some(r) = probed.metadata.get().as_ref().and_then(|m| m.current()) {
            look(r);
        }
        if let Some(r) = probed.format.metadata().current() {
            look(r);
        }
        let format = probed.format;
        let t = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL && t.codec_params.sample_rate.is_some()).or(format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL)).ok_or_else(|| anyhow!("there's no sound in this file"))?;
        let p = &t.codec_params;
        let decoder = symphonia::default::get_codecs().make(p, &DecoderOptions::default()).context("lamp can't play this kind of file")?;
        let rate = p.sample_rate.unwrap_or(44_100).max(1);
        let secs = p.n_frames.map(|n| n as f64 / rate as f64).filter(|s| *s > 0.);
        Ok(Self { track: t.id, rate, secs, gain: 10f32.powf(gain / 20.), format, decoder, buf: None })
    }
    /// The next bit of it, and when in the song that ends. None: that was all.
    fn next(&mut self, out: &mut Vec<[f32; 2]>) -> Option<f64> {
        out.clear();
        let mut bad = 0;
        loop {
            let p = self.format.next_packet().ok()?;
            if p.track_id() != self.track {
                continue;
            }
            let end = p.ts() + p.dur();
            let d = match self.decoder.decode(&p) {
                Ok(d) => d,
                Err(Error::DecodeError(_)) if bad < 200 => {
                    bad += 1; // a scratch
                    continue;
                }
                Err(_) => return None,
            };
            let spec = *d.spec();
            let ch = spec.channels.count().max(1);
            if self.buf.as_ref().is_none_or(|b| b.capacity() < d.capacity() * ch) {
                self.buf = Some(SampleBuffer::new(d.capacity() as u64, spec));
            }
            self.rate = spec.rate;
            let b = self.buf.as_mut().unwrap();
            b.copy_interleaved_ref(d);
            let g = self.gain;
            out.extend(b.samples().chunks_exact(ch).map(|f| match ch {
                1 => [f[0] * g; 2],
                2 => [f[0] * g, f[1] * g],
                // the middle and the sides folded into two
                3..=5 => [(f[0] + 0.7 * f[2]) * 0.7 * g, (f[1] + 0.7 * f[2]) * 0.7 * g],
                _ => [(f[0] + 0.7 * f[2] + 0.7 * f[4]) * 0.6 * g, (f[1] + 0.7 * f[2] + 0.7 * f[5]) * 0.6 * g],
            }));
            let base = self.format.tracks().iter().find(|t| t.id == self.track).and_then(|t| t.codec_params.time_base);
            let secs = base.map(|b| { let t = b.calc_time(end); t.seconds as f64 + t.frac }).unwrap_or(end as f64 / self.rate as f64);
            return Some(secs);
        }
    }
    pub fn alac(&self) -> bool {
        self.decoder.codec_params().codec == symphonia::core::codecs::CODEC_TYPE_ALAC
    }
    fn seek(&mut self, secs: f64) -> bool {
        let time = Time { seconds: secs.max(0.) as u64, frac: secs.max(0.).fract() };
        let ok = self.format.seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.track) }).is_ok();
        self.decoder.reset();
        ok
    }
}

/// Nothing runs until the first song.
pub struct Player {
    tx: Mutex<Option<Sender<Cmd>>>,
    pub sound: Arc<Sound>,
    pipe: Arc<Pipe>,
    /// where in the song it is, as the bits of an f64
    at: Arc<AtomicU64>,
    on_event: Arc<dyn Fn(Event) + Send + Sync>,
}
impl Player {
    /// `on_event` is called from the player's own threads.
    pub fn new(on_event: impl Fn(Event) + Send + Sync + 'static) -> Self {
        let pipe = Arc::new(Pipe::default());
        pipe.volume.store(1f32.to_bits(), Relaxed);
        Self { tx: Mutex::new(None), sound: Default::default(), pipe, at: Default::default(), on_event: Arc::new(on_event) }
    }
    fn say(&self, c: Cmd) {
        let mut tx = self.tx.lock().unwrap();
        if tx.is_none() && !matches!(c, Cmd::Load { .. }) {
            return;
        }
        let tx = tx.get_or_insert_with(|| {
            let (tx, rx) = channel();
            let (sound, pipe, at, say) = (self.sound.clone(), self.pipe.clone(), self.at.clone(), self.on_event.clone());
            let _ = std::thread::Builder::new().name("lamp-files".into()).spawn(move || Engine::new(sound, pipe, at, say).run(rx));
            tx
        });
        let _ = tx.send(c);
    }
    /// `id` is the file's path.
    pub fn load(&self, id: &str, at: f64) {
        self.say(Cmd::Load { id: id.into(), at });
    }
    /// What comes after this one, so there's no gap. Load it as usual once this one has ended.
    pub fn ahead(&self, id: Option<&str>) {
        self.say(Cmd::Ahead(id.map(Into::into)));
    }
    pub fn play(&self) {
        self.say(Cmd::Play);
    }
    pub fn pause(&self) {
        self.say(Cmd::Pause);
    }
    pub fn stop(&self) {
        self.say(Cmd::Stop);
    }
    pub fn seek(&self, secs: f64) {
        self.say(Cmd::Seek(secs));
    }
    pub fn set_volume(&self, v: f64) {
        self.pipe.volume.store((v.clamp(0., 1.) as f32).to_bits(), Relaxed);
    }
    pub fn position(&self) -> f64 {
        f64::from_bits(self.at.load(Relaxed))
    }
}

struct Engine {
    chain: Chain,
    pipe: Arc<Pipe>,
    at: Arc<AtomicU64>,
    say: Arc<dyn Fn(Event) + Send + Sync>,
    song: Option<(String, Song)>,
    ahead: Option<(String, Song)>,
    /// the song before is still heard up to this sample; `song` is already the one after it
    turn: Option<(u64, String)>,
    /// already playing: loading it changes nothing
    carried: bool,
    playing: bool,
    done: bool,
    out: Option<Out>,
    tried: Instant,
    to_ours: Resample,
    ours_from: u32,
    to_card: Resample,
    /// how many samples will have been played, and where in the song that is
    marks: VecDeque<(u64, f64)>,
    sent: u64,
    from: (u64, f64),
    look: Arc<AtomicU64>,
}
impl Engine {
    fn new(sound: Arc<Sound>, pipe: Arc<Pipe>, at: Arc<AtomicU64>, say: Arc<dyn Fn(Event) + Send + Sync>) -> Self {
        Self { chain: Chain::new(sound), pipe, at, say, song: None, ahead: None, turn: None, carried: false, playing: false, done: false, out: None, tried: Instant::now() - Duration::from_secs(9), to_ours: Resample::new(1, 1), ours_from: 0, to_card: Resample::new(1, 1), marks: VecDeque::new(), sent: 0, from: (0, 0.), look: Default::default() }
    }
    fn run(mut self, rx: Receiver<Cmd>) {
        let mut raw = vec![];
        let mut checked = Instant::now();
        loop {
            let busy = self.playing && self.song.is_some();
            let full = self.pipe.ready.lock().unwrap().len() as f64 > self.out.as_ref().map_or(48_000, |o| o.rate) as f64 * 0.20;
            let c = if busy && !full && !self.done {
                match rx.try_recv() {
                    Ok(c) => Some(c),
                    Err(TryRecvError::Empty) => None,
                    Err(TryRecvError::Disconnected) => return,
                }
            } else {
                match rx.recv_timeout(Duration::from_millis(if busy { 12 } else { 400 })) {
                    Ok(c) => Some(c),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            };
            if let Some(c) = c {
                self.command(c);
                continue;
            }
            if !busy {
                continue;
            }
            // headphones plugged in, or the sound card went away
            if checked.elapsed() > Duration::from_secs(2) || self.pipe.broken.load(Relaxed) {
                checked = Instant::now();
                let now = cpal::default_host().default_output_device().and_then(|d| d.name().ok());
                if self.pipe.broken.swap(false, Relaxed) || (now.is_some() && now != self.out.as_ref().map(|o| o.name.clone())) {
                    self.out = None;
                    self.tried = Instant::now() - Duration::from_secs(9);
                }
            }
            self.open_card();
            self.clock();
            if self.out.is_none() {
                std::thread::sleep(Duration::from_millis(60));
                continue;
            }
            if self.done {
                if self.pipe.ready.lock().unwrap().is_empty() {
                    self.playing = false;
                    if let Some((id, _)) = self.song.take() {
                        (self.say)(Event::Ended { id });
                    }
                }
                continue;
            }
            if full {
                continue;
            }
            let Some((_, song)) = &mut self.song else { continue };
            match song.next(&mut raw) {
                Some(end) => {
                    if self.ours_from != song.rate {
                        self.ours_from = song.rate;
                        self.to_ours = Resample::new(song.rate, RATE as u32);
                    }
                    let mut s = vec![];
                    self.to_ours.run(&raw, &mut s);
                    self.send(s, Some(end));
                }
                None => match self.ahead.take() {
                    // straight on into the next one
                    Some(next) => {
                        let old = self.song.replace(next).unwrap();
                        self.turn = Some((self.sent, old.0));
                        self.marks.push_back((self.sent, 0.));
                    }
                    None => self.done = true,
                },
            }
        }
    }
    /// Through everything lamp does to it, and on to the sound card.
    fn send(&mut self, s: Vec<[f32; 2]>, end: Option<f64>) {
        let s = self.chain.bend(s.iter().flat_map(|f| [f[0] as f64, f[1] as f64]).collect());
        let rate = self.out.as_ref().map_or(48_000, |o| o.rate) as f64;
        let wait = Duration::from_secs_f64(self.pipe.ready.lock().unwrap().len() as f64 / rate);
        let from = Instant::now() + wait;
        let heard = self.chain.hear(&s, 1.);
        self.chain.sound.say(heard.into_iter().map(|(i, h)| (from + Duration::from_secs_f64(i as f64 / RATE), h)));
        let mut s = s;
        self.chain.finish(&mut s);
        self.chain.sound.keep(&s, from + Duration::from_secs_f64(s.len() as f64 / 2. / RATE));
        let mut out = vec![];
        self.to_card.run(&s.chunks_exact(2).map(|f| [f[0] as f32, f[1] as f32]).collect::<Vec<_>>(), &mut out);
        self.sent += out.len() as u64;
        if let Some(e) = end {
            self.marks.push_back((self.sent, e));
        }
        self.pipe.ready.lock().unwrap().extend(out);
    }
    fn clock(&mut self) {
        let n = self.pipe.played.load(Relaxed);
        while self.marks.front().is_some_and(|m| m.0 <= n) {
            self.from = self.marks.pop_front().unwrap();
        }
        let secs = match self.marks.front() {
            Some(to) if to.0 > self.from.0 => self.from.1 + (to.1 - self.from.1) * (n.saturating_sub(self.from.0)) as f64 / (to.0 - self.from.0) as f64,
            _ => self.from.1,
        };
        self.at.store(secs.to_bits(), Relaxed);
        if self.turn.as_ref().is_some_and(|t| t.0 <= n) {
            self.carried = true;
            let (_, id) = self.turn.take().unwrap();
            (self.say)(Event::Ended { id });
        }
    }
    fn empty(&mut self, at: f64) {
        self.pipe.ready.lock().unwrap().clear();
        self.marks.clear();
        self.sent = self.pipe.played.load(Relaxed);
        self.from = (self.sent, at);
        self.at.store(at.to_bits(), Relaxed);
        self.chain.sound.forget();
    }
    fn command(&mut self, c: Cmd) {
        match c {
            Cmd::Load { id, at } => {
                self.look.fetch_add(1, Relaxed);
                self.ahead = None;
                if std::mem::take(&mut self.carried) && at < 0.05 && self.song.as_ref().is_some_and(|s| s.0 == id) {
                    if let Some(secs) = self.song.as_ref().and_then(|s| s.1.secs) {
                        (self.say)(Event::Length { id: id.clone(), secs });
                    }
                    self.look_through(&id);
                    self.playing = true;
                    self.pipe.held.store(false, Relaxed);
                    return (self.say)(Event::Playing { id, secs: f64::from_bits(self.at.load(Relaxed)) });
                }
                self.turn = None;
                self.empty(at);
                self.done = false;
                match Song::open(Path::new(&id)) {
                    Ok(mut s) => {
                        if at > 0.05 {
                            s.seek(at);
                        }
                        if let Some(secs) = s.secs {
                            (self.say)(Event::Length { id: id.clone(), secs });
                        }
                        self.look_through(&id);
                        (self.playing, self.song) = (true, Some((id.clone(), s)));
                        self.pipe.tail.lock().unwrap().clear();
                        self.pipe.held.store(false, Relaxed);
                        (self.say)(Event::Playing { id, secs: at });
                    }
                    Err(e) => {
                        (self.playing, self.song) = (false, None);
                        (self.say)(Event::Failed { id, why: format!("{e:#}") });
                    }
                }
            }
            Cmd::Ahead(id) => {
                self.ahead = id.and_then(|id| Song::open(Path::new(&id)).ok().map(|s| (id, s)));
            }
            Cmd::Play => {
                if let Some(id) = self.turn.as_ref().map(|t| &t.1).or(self.song.as_ref().map(|s| &s.0)) {
                    self.playing = true;
                    self.pipe.tail.lock().unwrap().clear();
                    self.pipe.held.store(false, Relaxed);
                    (self.say)(Event::Playing { id: id.clone(), secs: f64::from_bits(self.at.load(Relaxed)) });
                }
            }
            Cmd::Pause => {
                self.clock();
                if self.playing {
                    self.ring_on();
                }
                self.playing = false;
                self.pipe.held.store(true, Relaxed);
                self.chain.sound.forget();
                if let Some(id) = self.turn.as_ref().map(|t| &t.1).or(self.song.as_ref().map(|s| &s.0)) {
                    (self.say)(Event::Paused { id: id.clone(), secs: f64::from_bits(self.at.load(Relaxed)) });
                }
            }
            Cmd::Seek(to) => {
                // the next one had begun, but isn't what's heard yet
                if let Some((_, id)) = self.turn.take() {
                    self.song = Song::open(Path::new(&id)).ok().map(|s| (id, s));
                }
                let Some((_, s)) = &mut self.song else { return };
                let to = to.clamp(0., s.secs.map_or(f64::MAX, |l| (l - 0.2).max(0.)));
                s.seek(to);
                self.done = false;
                self.empty(to);
            }
            Cmd::Stop => {
                self.look.fetch_add(1, Relaxed);
                (self.playing, self.song, self.ahead, self.turn) = (false, None, None, None);
                self.empty(0.);
                self.out = None;
            }
        }
    }
    /// The song stops, the room it was in rings on.
    fn ring_on(&mut self) {
        if !self.chain.warp.rings() || self.out.is_none() {
            return;
        }
        let (mut warp, mut eq) = (self.chain.warp.clone(), Eq::new(RATE as f32));
        eq.set(*self.chain.sound.eq.lock().unwrap());
        let mut to = Resample::new(RATE as u32, self.out.as_ref().unwrap().rate);
        let mut out = vec![];
        for _ in 0..(RATE as usize * 4 / 2048) {
            let mut s = warp.run(vec![0.; 4096]);
            eq.run(&mut s);
            if s.iter().fold(0f64, |m, v| m.max(v.abs())) < 2e-5 {
                break;
            }
            to.run(&s.chunks_exact(2).map(|f| [f[0] as f32, f[1] as f32]).collect::<Vec<_>>(), &mut out);
        }
        *self.pipe.tail.lock().unwrap() = out.into();
    }
    fn open_card(&mut self) {
        if self.out.is_some() || self.tried.elapsed() < Duration::from_secs(1) {
            return;
        }
        self.tried = Instant::now();
        match card(self.pipe.clone()) {
            Ok(o) => {
                self.to_card = Resample::new(RATE as u32, o.rate);
                self.out = Some(o);
                // what was ready was made for the other card
                let at = f64::from_bits(self.at.load(Relaxed));
                self.empty(at);
                if let Some((_, s)) = &mut self.song {
                    s.seek(at);
                }
            }
            Err(e) => tracing::warn!("no sound output: {e:#}"),
        }
    }
    /// Listen to all of it now, much faster than it plays, so the visuals know what's coming.
    fn look_through(&self, id: &str) {
        let (id, say, look, turn) = (id.to_string(), self.say.clone(), self.look.clone(), self.look.load(Relaxed));
        let _ = std::thread::Builder::new().name("lamp-look".into()).spawn(move || {
            std::thread::sleep(Duration::from_millis(700)); // skipping through songs shouldn't read them all
            let Ok(mut s) = Song::open(Path::new(&id)) else { return };
            s.gain = 1.;
            let (mut ear, mut re, mut from) = (Ear::new(RATE as f32), Resample::new(1, 1), 0);
            let (mut raw, mut ours, mut bands, mut n, mut start) = (vec![], vec![], Vec::with_capacity(600), 0u64, 0f32);
            let mut frames = 0u64;
            let (mut sieve, mut close, mut grains) = (Sieve::new(RATE), vec![], 0u64);
            loop {
                if look.load(Relaxed) != turn {
                    return;
                }
                let more = s.next(&mut raw).is_some();
                if more {
                    if from != s.rate {
                        from = s.rate;
                        re = Resample::new(from, RATE as u32);
                    }
                    ours.clear();
                    re.run(&raw, &mut ours);
                    let flat: Vec<f64> = ours.iter().flat_map(|f| [f[0] as f64, f[1] as f64]).collect();
                    for c in ours.iter().filter_map(|f| sieve.push((f[0] as f64 + f[1] as f64) / 2.)) {
                        close.extend(c);
                    }
                    ear.listen(&flat, 1., |_, h| {
                        bands.push(h.spec);
                        n += 1;
                    });
                    frames += ours.len() as u64;
                }
                if bands.len() >= 600 || !more {
                    let b = std::mem::replace(&mut bands, Vec::with_capacity(600));
                    let f = std::mem::take(&mut close);
                    let from = grains as f32 * lamp_core::fine::GRAIN;
                    grains += f.len() as u64 / 3;
                    say(Event::Ahead { id: id.clone(), at: start, bands: b, fine: (from, f) });
                    start = (n as f64 * (RATE / 60.).floor() / RATE) as f32;
                    std::thread::sleep(Duration::from_millis(4));
                }
                if !more {
                    if s.secs.is_none() {
                        say(Event::Length { id, secs: frames as f64 / RATE });
                    }
                    return;
                }
            }
        });
    }
}

fn card(pipe: Arc<Pipe>) -> anyhow::Result<Out> {
    let d = cpal::default_host().default_output_device().ok_or_else(|| anyhow!("there is none"))?;
    let c = d.default_output_config()?;
    let (rate, ch) = (c.sample_rate().0, c.channels() as usize);
    let cfg: cpal::StreamConfig = c.clone().into();
    let bad = pipe.clone();
    let err = move |e| {
        tracing::warn!("sound output: {e}");
        bad.broken.store(true, Relaxed);
    };
    // how open the tap is: volume changes, pauses and starts all glide, so nothing clicks
    let mut open = 0f32;
    let step = 1. / (rate as f32 * 0.012);
    macro_rules! stream {
        ($t:ty, $conv:expr) => {{
            let pipe = pipe.clone();
            d.build_output_stream(
                &cfg,
                move |data: &mut [$t], _| {
                    let held = pipe.held.load(Relaxed);
                    let to = if held { 0. } else { f32::from_bits(pipe.volume.load(Relaxed)) };
                    let vol = f32::from_bits(pipe.volume.load(Relaxed));
                    let (mut ready, mut tail) = (pipe.ready.lock().unwrap(), pipe.tail.lock().unwrap());
                    let mut n = 0;
                    for f in data.chunks_mut(ch.max(1)) {
                        open += (to - open).clamp(-step, step);
                        let mut s = [0f32; 2];
                        // a pause ends with what's needed to close the tap
                        if !held || open > 0. {
                            if let Some(x) = ready.pop_front() {
                                s = [x[0] * open, x[1] * open];
                                n += 1;
                            }
                        }
                        if let Some(t) = tail.pop_front() {
                            s = [s[0] + t[0] * vol, s[1] + t[1] * vol];
                        }
                        let conv = $conv;
                        for (k, o) in f.iter_mut().enumerate() {
                            *o = conv(match (ch, k) { (1, _) => (s[0] + s[1]) * 0.5, (_, 0 | 1) => s[k], _ => 0. }.clamp(-1., 1.));
                        }
                    }
                    pipe.played.fetch_add(n, Relaxed);
                },
                err,
                None,
            )?
        }};
    }
    let s = match c.sample_format() {
        cpal::SampleFormat::F32 => stream!(f32, |s: f32| s),
        cpal::SampleFormat::I16 => stream!(i16, |s: f32| (s * i16::MAX as f32) as i16),
        cpal::SampleFormat::I32 => stream!(i32, |s: f32| (s as f64 * i32::MAX as f64) as i32),
        cpal::SampleFormat::U16 => stream!(u16, |s: f32| ((s * 0.5 + 0.5) * u16::MAX as f32) as u16),
        cpal::SampleFormat::U8 => stream!(u8, |s: f32| ((s * 0.5 + 0.5) * u8::MAX as f32) as u8),
        o => return Err(anyhow!("this sound card wants {o:?}")),
    };
    s.play()?;
    Ok(Out { _stream: s, pipe: pipe.clone(), rate, name: d.name().unwrap_or_default() })
}
impl Drop for Out {
    fn drop(&mut self) {
        self.pipe.broken.store(false, Relaxed);
    }
}
