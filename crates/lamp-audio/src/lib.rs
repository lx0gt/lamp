//! lamp's audio engine.
//!
//! Phase 0 version: fetch the whole file, decode it with symphonia on a worker thread, and feed the sound card
//! through cpal. Streaming while downloading, seeking, gapless and crossfade come in Phase 1.

use anyhow::{anyhow, Context};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Up to about two seconds of decoded sound waits between the decoder and the sound card.
const BUFFER_SAMPLES: usize = 48_000 * 2 * 2;

struct Shared {
    buf: Mutex<VecDeque<f32>>,
    room: Condvar,
    paused: AtomicBool,
    stopped: AtomicBool,
    decoder_done: AtomicBool,
    /// Volume as f32 bits, 0.0..=1.0
    volume: AtomicU32,
    /// Frames the sound card has played, for the clock.
    played_frames: AtomicU64,
}

/// One song playing. Dropping it stops the sound.
pub struct Playback {
    shared: Arc<Shared>,
    out_rate: u32,
    _stream: cpal::Stream,
}

impl Playback {
    pub fn pause(&self) {
        self.shared.paused.store(true, Ordering::Relaxed);
    }
    pub fn resume(&self) {
        self.shared.paused.store(false, Ordering::Relaxed);
    }
    pub fn is_paused(&self) -> bool {
        self.shared.paused.load(Ordering::Relaxed)
    }
    pub fn set_volume(&self, v: f32) {
        self.shared.volume.store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }
    /// How far into the song we are.
    pub fn position(&self) -> Duration {
        Duration::from_secs_f64(self.shared.played_frames.load(Ordering::Relaxed) as f64 / self.out_rate as f64)
    }
    /// True once the whole song has been played.
    pub fn finished(&self) -> bool {
        self.shared.decoder_done.load(Ordering::Relaxed) && self.shared.buf.lock().unwrap().is_empty()
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Relaxed);
        self.shared.room.notify_all();
    }
}

/// Download a song from a URL and start playing it.
pub fn play_url(url: &str) -> anyhow::Result<Playback> {
    let bytes = ureq::get(url)
        .call()
        .context("fetching the audio")?
        .into_body()
        .with_config()
        .limit(300 * 1024 * 1024)
        .read_to_vec()
        .context("reading the audio")?;
    play_bytes(bytes)
}

/// Start playing an encoded file (m4a, mp3, flac, ogg, wav) held in memory.
pub fn play_bytes(bytes: Vec<u8>) -> anyhow::Result<Playback> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or_else(|| anyhow!("no sound output device"))?;
    let config = device.default_output_config().context("reading the sound device's format")?;
    let out_rate = config.sample_rate().0;
    let out_channels = config.channels() as usize;

    let shared = Arc::new(Shared {
        buf: Mutex::new(VecDeque::with_capacity(BUFFER_SAMPLES)),
        room: Condvar::new(),
        paused: AtomicBool::new(false),
        stopped: AtomicBool::new(false),
        decoder_done: AtomicBool::new(false),
        volume: AtomicU32::new(1.0f32.to_bits()),
        played_frames: AtomicU64::new(0),
    });

    // Probe on this thread so a file we can't read is an error here, not silence later.
    let mss = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let probed = symphonia::default::get_probe()
        .format(&Hint::new(), mss, &FormatOptions::default(), &MetadataOptions::default())
        .context("this audio format isn't supported")?;
    let format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow!("the file has no audio track"))?;
    let in_rate = track.codec_params.sample_rate.unwrap_or(44_100);
    let decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .context("no decoder for this codec")?;
    let track_id = track.id;

    {
        let shared = shared.clone();
        thread::Builder::new()
            .name("lamp-decode".into())
            .spawn(move || decode_loop(format, decoder, track_id, in_rate, out_rate, out_channels, &shared))?;
    }

    let stream = build_stream(&device, &config, shared.clone(), out_channels)?;
    stream.play().context("starting the sound device")?;
    Ok(Playback { shared, out_rate, _stream: stream })
}

fn decode_loop(
    mut format: Box<dyn symphonia::core::formats::FormatReader>,
    mut decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    in_rate: u32,
    out_rate: u32,
    out_channels: usize,
    shared: &Shared,
) {
    let mut rs = Resampler::new(in_rate, out_rate, out_channels);
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut out = Vec::new();
    loop {
        if shared.stopped.load(Ordering::Relaxed) {
            break;
        }
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => break,
            Err(e) => {
                tracing::warn!("audio read error: {e}");
                break;
            }
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymError::DecodeError(e)) => {
                tracing::debug!("skipping a bad audio packet: {e}");
                continue;
            }
            Err(e) => {
                tracing::warn!("audio decode error: {e}");
                break;
            }
        };
        let spec = *decoded.spec();
        let sb = sample_buf.get_or_insert_with(|| SampleBuffer::new(decoded.capacity() as u64, spec));
        if sb.capacity() < decoded.capacity() * spec.channels.count() {
            *sb = SampleBuffer::new(decoded.capacity() as u64, spec);
        }
        sb.copy_interleaved_ref(decoded);
        out.clear();
        rs.push(sb.samples(), spec.channels.count(), &mut out);

        // Wait for room, then hand the sound over.
        let mut buf = shared.buf.lock().unwrap();
        while buf.len() + out.len() > BUFFER_SAMPLES && !shared.stopped.load(Ordering::Relaxed) {
            buf = shared.room.wait_timeout(buf, Duration::from_millis(50)).unwrap().0;
        }
        buf.extend(out.iter().copied());
    }
    shared.decoder_done.store(true, Ordering::Relaxed);
}

fn build_stream(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    shared: Arc<Shared>,
    channels: usize,
) -> anyhow::Result<cpal::Stream> {
    let err = |e| tracing::error!("sound device error: {e}");
    let cfg: cpal::StreamConfig = config.clone().into();
    macro_rules! stream_of {
        ($t:ty, $conv:expr) => {{
            let shared = shared.clone();
            device.build_output_stream(
                &cfg,
                move |data: &mut [$t], _| {
                    let conv = $conv;
                    fill(&shared, data.len(), channels, |i, s| data[i] = conv(s));
                },
                err,
                None,
            )?
        }};
    }
    Ok(match config.sample_format() {
        cpal::SampleFormat::F32 => stream_of!(f32, |s: f32| s),
        cpal::SampleFormat::I16 => stream_of!(i16, |s: f32| (s * i16::MAX as f32) as i16),
        cpal::SampleFormat::U16 => stream_of!(u16, |s: f32| ((s * 0.5 + 0.5) * u16::MAX as f32) as u16),
        other => return Err(anyhow!("unsupported sound device format {other:?}")),
    })
}

/// Fill one block for the sound card. Silence while paused or when the decoder hasn't caught up.
fn fill(shared: &Shared, len: usize, channels: usize, mut put: impl FnMut(usize, f32)) {
    let vol = f32::from_bits(shared.volume.load(Ordering::Relaxed));
    let mut taken = 0;
    if !shared.paused.load(Ordering::Relaxed) {
        let mut buf = shared.buf.lock().unwrap();
        while taken < len {
            match buf.pop_front() {
                Some(s) => put(taken, s * vol),
                None => break,
            }
            taken += 1;
        }
    }
    for i in taken..len {
        put(i, 0.0);
    }
    shared.played_frames.fetch_add((taken / channels.max(1)) as u64, Ordering::Relaxed);
    shared.room.notify_one();
}

/// Converts the song's sample rate and channel count to the sound card's. Linear for now; a proper sinc
/// resampler (rubato) replaces it in Phase 1.
struct Resampler {
    step: f64,
    pos: f64,
    out_channels: usize,
    last: Vec<f32>,
}

impl Resampler {
    fn new(in_rate: u32, out_rate: u32, out_channels: usize) -> Self {
        Self { step: in_rate as f64 / out_rate as f64, pos: 0.0, out_channels, last: Vec::new() }
    }

    fn push(&mut self, input: &[f32], in_ch: usize, out: &mut Vec<f32>) {
        let frames: Vec<Vec<f32>> = input.chunks_exact(in_ch).map(|f| self.map_channels(f)).collect();
        if frames.is_empty() {
            return;
        }
        if self.last.is_empty() {
            self.last = frames[0].clone();
        }
        // frame -1 is `last`, frames 0.. are the new ones
        let n = frames.len() as f64;
        while self.pos < n {
            let i = self.pos.floor();
            let t = (self.pos - i) as f32;
            let a = if i < 1.0 { &self.last } else { &frames[i as usize - 1] };
            let b = &frames[(i as usize).min(frames.len() - 1)];
            for c in 0..self.out_channels {
                out.push(a[c] + (b[c] - a[c]) * t);
            }
            self.pos += self.step;
        }
        self.pos -= n;
        self.last = frames[frames.len() - 1].clone();
    }

    fn map_channels(&self, f: &[f32]) -> Vec<f32> {
        (0..self.out_channels)
            .map(|c| match f.len() {
                1 => f[0],
                _ if c < f.len() => f[c],
                _ => f[c % 2],
            })
            .collect()
    }
}

/// Fetch a song and decode all of it without a sound card: returns (sample rate, channels, seconds).
/// Used by the test tools to prove a stream works on machines with no audio output.
pub fn decode_check_url(url: &str) -> anyhow::Result<(u32, usize, f64)> {
    let bytes = ureq::get(url)
        .call()
        .context("fetching the audio")?
        .into_body()
        .with_config()
        .limit(300 * 1024 * 1024)
        .read_to_vec()
        .context("reading the audio")?;
    let mss = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let mut format = symphonia::default::get_probe()
        .format(&Hint::new(), mss, &FormatOptions::default(), &MetadataOptions::default())?
        .format;
    let track = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or_else(|| anyhow!("no audio track"))?;
    let (id, rate) = (track.id, track.codec_params.sample_rate.unwrap_or(44_100));
    let mut dec = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    let (mut frames, mut channels) = (0u64, 0usize);
    while let Ok(p) = format.next_packet() {
        if p.track_id() != id {
            continue;
        }
        if let Ok(d) = dec.decode(&p) {
            frames += d.frames() as u64;
            channels = d.spec().channels.count();
        }
    }
    Ok((rate, channels, frames as f64 / rate as f64))
}
