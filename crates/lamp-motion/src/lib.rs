//! An artist's own lettering and film, and an album's moving cover, as Apple Music shows them on its public pages.
//! The films are short loops without sound; lamp decodes them itself, so it can draw over them.

mod find;
mod mp4;
pub use find::{album, artist, Film, Found, Pic};

use openh264::formats::YUVSource;
use std::io::Read;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Where films are kept once they've been fetched.
pub trait Keep: Send + 'static {
    fn get(&self, key: &str) -> Option<Vec<u8>>;
    fn put(&self, key: &str, film: &[u8]);
}
impl Keep for () {
    fn get(&self, _: &str) -> Option<Vec<u8>> {
        None
    }
    fn put(&self, _: &str, _: &[u8]) {}
}

/// One picture, BGRA.
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

#[derive(Default)]
struct State {
    pieces: Vec<Arc<Vec<u8>>>,
    whole: bool,
    failed: bool,
    on: bool,
    gone: bool,
    cut: Cut,
    /// pictures nobody took
    unseen: u32,
    out: Option<Frame>,
}
/// What part of the picture is kept: how wide for its height (0: all of it), and how much of its lower end melts away.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Cut {
    pub shape: f32,
    pub melt: f32,
}
impl Cut {
    /// x, y, w, h. Heads are in the upper half, so more goes from below.
    fn of(&self, w: usize, h: usize) -> (usize, usize, usize, usize) {
        if self.shape <= 0. || w < 4 || h < 4 {
            return (0, 0, w & !1, h & !1);
        }
        let cw = ((h as f32 * self.shape) as usize).clamp(2, w) & !1;
        let ch = ((w as f32 / self.shape) as usize).clamp(2, h) & !1;
        ((w - cw) / 2 & !1, ((h - ch) as f32 * 0.36) as usize & !1, cw, ch)
    }
    /// How much of a line is there, and how bright (of 256): it darkens first, so what's written on it can be read.
    fn line(&self, y: usize, h: usize) -> (u8, i32) {
        if self.melt <= 0. {
            return (255, 256);
        }
        let up = 1. - (y as f32 + 0.5) / h as f32;
        let soft = |t: f32| t * t * (3. - 2. * t);
        ((soft((up / self.melt).clamp(0., 1.)) * 255.) as u8, (256. - 130. * soft((1. - up / (self.melt * 1.7)).clamp(0., 1.))) as i32)
    }
}
/// The same for a photo.
pub fn cut(rgba: &[u8], w: usize, h: usize, c: Cut) -> Frame {
    let (x0, y0, cw, ch) = c.of(w, h);
    let mut px = Vec::with_capacity(cw * ch * 4);
    for y in 0..ch {
        let (a, k) = c.line(y, ch);
        let dim = |v: u8| ((v as i32 * k) >> 8) as u8;
        for p in rgba[((y0 + y) * w + x0) * 4..][..cw * 4].chunks_exact(4) {
            px.extend_from_slice(&[dim(p[2]), dim(p[1]), dim(p[0]), (p[3] as u16 * a as u16 / 255) as u8]);
        }
    }
    Frame { w: cw as u32, h: ch as u32, px }
}

/// A window that's put away draws nothing: after this many pictures the film waits for it.
const UNSEEN: u32 = 45;
type Shared = Arc<(Mutex<State>, Condvar)>;

/// Plays a film over and over on a thread of its own, while it's on.
pub struct Player(Shared);

impl Player {
    /// `wide`: about how many pixels across it's shown. `ready` is called whenever there's a new picture to [`take`](Self::take).
    pub fn start(film: &str, wide: u32, keep: impl Keep, ready: impl Fn() + Send + 'static) -> Self {
        let s: Shared = Arc::new((Mutex::new(State { on: true, ..Default::default() }), Condvar::new()));
        let (s1, s2, at) = (s.clone(), s.clone(), film.to_string());
        let _ = std::thread::Builder::new().name("lamp-film-in".into()).spawn(move || {
            let r = fetch(&at, wide, &keep, &s1);
            let mut g = s1.0.lock().unwrap();
            g.whole = true;
            if let Err(e) = r {
                g.failed = true;
                tracing::info!("no moving picture: {e:#}");
            }
            s1.1.notify_all();
        });
        let _ = std::thread::Builder::new().name("lamp-film".into()).spawn(move || {
            if let Err(e) = play(&s2, ready) {
                tracing::warn!("the moving picture stopped: {e:#}");
            }
        });
        Self(s)
    }
    pub fn set_on(&self, on: bool) {
        let mut g = self.0 .0.lock().unwrap();
        if g.on != on {
            g.on = on;
            self.0 .1.notify_all();
        }
    }
    pub fn set_cut(&self, c: Cut) {
        self.0 .0.lock().unwrap().cut = c;
    }
    pub fn take(&self) -> Option<Frame> {
        let mut g = self.0 .0.lock().unwrap();
        if std::mem::take(&mut g.unseen) > UNSEEN {
            self.0 .1.notify_all();
        }
        g.out.take()
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.0 .0.lock().unwrap().gone = true;
        self.0 .1.notify_all();
    }
}

fn get(url: &str, range: Option<(usize, usize)>) -> anyhow::Result<Vec<u8>> {
    let mut r = ureq::get(url);
    if let Some((at, n)) = range {
        r = r.header("Range", format!("bytes={at}-{}", at + n - 1));
    }
    let mut b = vec![];
    r.config().timeout_global(Some(Duration::from_secs(60))).build().call()?.into_body().with_config().limit(64 * 1024 * 1024).reader().read_to_end(&mut b)?;
    if let Some((at, n)) = range.filter(|r| b.len() > r.1) {
        b = b.get(at..at + n).ok_or_else(|| anyhow::anyhow!("half a film"))?.to_vec(); // it sent the whole thing
    }
    Ok(b)
}
fn join(base: &str, to: &str) -> String {
    if to.starts_with("http") {
        return to.into();
    }
    format!("{}/{to}", base.rsplit_once('/').map(|b| b.0).unwrap_or(base))
}
fn attr<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let i = line.match_indices(name).find(|(i, _)| *i == 0 || matches!(line.as_bytes()[i - 1], b':' | b','))?.0 + name.len();
    let v = line[i..].strip_prefix('=')?;
    Some(match v.strip_prefix('"') { Some(q) => q.split('"').next()?, None => v.split(',').next()? })
}

/// The size to play: the smallest that's as wide as it's shown, and of that the best one that isn't wasteful.
fn choose(list: &str, wide: u32) -> Option<String> {
    let mut l = list.lines().filter(|l| !l.trim().is_empty());
    let mut all: Vec<(u32, u64, String)> = vec![];
    while let Some(line) = l.next() {
        if !line.starts_with("#EXT-X-STREAM-INF") {
            continue;
        }
        let Some(at) = l.next() else { break };
        // the kind every machine can play, and no HDR
        if !attr(line, "CODECS")?.starts_with("avc1") || attr(line, "VIDEO-RANGE").is_some_and(|r| r != "SDR") {
            continue;
        }
        let w = attr(line, "RESOLUTION")?.split('x').next()?.parse().ok()?;
        all.push((w, attr(line, "AVERAGE-BANDWIDTH").or(attr(line, "BANDWIDTH"))?.parse().ok()?, at.trim().into()));
    }
    let size = all.iter().map(|a| a.0).filter(|w| *w as f32 >= wide as f32 * 0.92).min().or(all.iter().map(|a| a.0).max())?;
    let mut same: Vec<_> = all.into_iter().filter(|a| a.0 == size).collect();
    same.sort_by_key(|a| a.1);
    let fair = size as u64 * 6000; // bits a second
    same.iter().rev().find(|a| a.1 <= fair).or(same.first()).map(|a| a.2.clone())
}

/// (address, where in it) of the start and of every piece after it.
#[allow(clippy::type_complexity)]
fn plan(list: &str, base: &str) -> Option<Vec<(String, Option<(usize, usize)>)>> {
    let mut last = 0;
    let mut part = |s: &str| {
        let (n, at) = s.split_once('@').map(|(n, a)| (n, a.parse().ok())).unwrap_or((s, None));
        let n: usize = n.trim().parse().ok()?;
        let at = at.unwrap_or(last);
        last = at + n;
        Some((at, n))
    };
    let mut out = vec![];
    let mut range = None;
    for l in list.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if l.starts_with("#EXT-X-KEY") && !l.contains("METHOD=NONE") {
            return None;
        } else if l.starts_with("#EXT-X-MAP") {
            out.push((join(base, attr(l, "URI")?), attr(l, "BYTERANGE").and_then(&mut part)));
        } else if let Some(r) = l.strip_prefix("#EXT-X-BYTERANGE:") {
            range = part(r);
        } else if !l.starts_with('#') {
            out.push((join(base, l), range.take()));
        }
    }
    (out.len() > 1).then_some(out)
}

fn fetch(at: &str, wide: u32, keep: &impl Keep, s: &Shared) -> anyhow::Result<()> {
    let key = format!("{wide} {at}");
    let put = |b: Vec<u8>| {
        let mut g = s.0.lock().unwrap();
        g.pieces.push(Arc::new(b));
        s.1.notify_all();
        !g.gone
    };
    // kept as one: how long each piece is, then the pieces
    if let Some(b) = keep.get(&key) {
        let mut i = 0;
        while let Some(n) = b.get(i..i + 4).map(|n| u32::from_le_bytes(n.try_into().unwrap()) as usize) {
            let Some(p) = b.get(i + 4..i + 4 + n) else { break };
            put(p.to_vec());
            i += 4 + n;
        }
        if i == b.len() && i > 0 {
            return Ok(());
        }
        s.0.lock().unwrap().pieces.clear();
    }
    let list = String::from_utf8(get(at, None)?)?;
    let film = join(at, &choose(&list, wide).ok_or_else(|| anyhow::anyhow!("no size of it can be played"))?);
    let parts = plan(&String::from_utf8(get(&film, None)?)?, &film).ok_or_else(|| anyhow::anyhow!("not a film that can be played"))?;
    let mut all = vec![];
    for (url, range) in parts {
        let b = get(&url, range)?;
        all.extend_from_slice(&(b.len() as u32).to_le_bytes());
        all.extend_from_slice(&b);
        if !put(b) {
            return Ok(()); // nobody's watching any more
        }
    }
    keep.put(&key, &all);
    Ok(())
}

fn play(s: &Shared, ready: impl Fn()) -> anyhow::Result<()> {
    // the piece at `i`, once it's here; None at the end of the film
    let piece = |i: usize| {
        let mut g = s.0.lock().unwrap();
        loop {
            if g.gone || g.failed && g.pieces.len() < 2 {
                return Err(());
            }
            if g.on {
                if let Some(p) = g.pieces.get(i) {
                    return Ok(Some(p.clone()));
                }
                if g.whole {
                    return Ok(None);
                }
            }
            g = s.1.wait(g).unwrap();
        }
    };
    let Ok(Some(first)) = piece(0) else { return Ok(()) };
    let head = mp4::head(&first).ok_or_else(|| anyhow::anyhow!("its start makes no sense"))?;
    let mut feed = vec![];
    let mut due = Instant::now();
    let mut spare: Vec<u8> = vec![];
    loop {
        // Pictures aren't stored in the order they're shown. The decoder sorts them, as long as it isn't made to hand each
        // one over at once: then they come mixed up, and it runs out of room and loses some.
        let how = openh264::decoder::DecoderConfig::new().flush_after_decode(openh264::decoder::Flush::NoFlush);
        let mut dec = openh264::decoder::Decoder::with_api_config(openh264::OpenH264API::from_source(), how)?;
        let mut shown = 0usize;
        let mut show = |y: &openh264::decoder::DecodedYUV, ticks: u32| {
            let len = Duration::from_secs_f64((ticks.max(1) as f64 / head.scale as f64).clamp(0.01, 0.2));
            let (w, h) = y.dimensions();
            let mut px = std::mem::take(&mut spare);
            let c = s.0.lock().unwrap().cut;
            let (w, h) = bgra(y, c.of(w, h), |y, h| c.line(y, h), &mut px);
            // on time; after a pause it goes on from where it was
            let now = Instant::now();
            if due > now {
                std::thread::sleep(due - now);
            } else if now - due > Duration::from_millis(200) {
                due = now;
            }
            due += len;
            let mut g = s.0.lock().unwrap();
            g.unseen += g.out.is_some() as u32;
            spare = g.out.replace(Frame { w: w as u32, h: h as u32, px }).map(|f| f.px).unwrap_or_default();
            drop(g);
            ready();
            shown += 1;
        };
        let mut i = 1;
        let (mut ticks, mut lost) = (0, 0);
        loop {
            let p = match piece(i) { Ok(Some(p)) => p, Ok(None) => break, Err(()) => return Ok(()) };
            for x in mp4::samples(&p, &head) {
                {
                    // out of sight: stop right here
                    let mut g = s.0.lock().unwrap();
                    while (!g.on || g.unseen > UNSEEN) && !g.gone {
                        g = s.1.wait(g).unwrap();
                    }
                    if g.gone {
                        return Ok(());
                    }
                }
                ticks = x.ticks;
                mp4::feed(&p[x.at..x.at + x.size], &head, &mut feed);
                match dec.decode(&feed) {
                    Ok(Some(y)) => show(&y, x.ticks),
                    Ok(None) => {}
                    Err(e) => {
                        if lost == 0 {
                            tracing::info!("a moving picture lost a frame: {e}");
                        }
                        lost += 1;
                    }
                }
            }
            i += 1;
        }
        for y in dec.flush_remaining().unwrap_or_default() {
            show(&y, ticks);
        }
        anyhow::ensure!(shown > 0, "no pictures in it");
        if shown == 1 {
            return Ok(()); // that's all it'll ever be
        }
    }
}

/// HD video's colours (BT.709, 16..235) as BGRA.
fn bgra(y: &impl YUVSource, (x0, y0, w, h): (usize, usize, usize, usize), line: impl Fn(usize, usize) -> (u8, i32), out: &mut Vec<u8>) -> (usize, usize) {
    out.resize(w * h * 4, 255);
    let (ys, us, vs) = y.strides();
    let (yp, up, vp) = (y.y(), y.u(), y.v());
    for (j, row) in out.chunks_exact_mut(w * 4).enumerate() {
        let (a, k) = line(j, h);
        let j = j + y0;
        let (yr, ur, vr) = (&yp[j * ys + x0..][..w], &up[j / 2 * us + x0 / 2..][..w / 2], &vp[j / 2 * vs + x0 / 2..][..w / 2]);
        for (((px, y2), u), v) in row.chunks_mut(8).zip(yr.chunks(2)).zip(ur).zip(vr) {
            let (u, v) = (*u as i32 - 128, *v as i32 - 128);
            let (r, g, b) = (1836 * v + 512, -218 * u - 546 * v + 512, 2163 * u + 512);
            for (p, y) in px.chunks_exact_mut(4).zip(y2) {
                let y = 1192 * (*y as i32 - 16);
                p[0] = ((((y + b) >> 10).clamp(0, 255) * k) >> 8) as u8;
                p[1] = ((((y + g) >> 10).clamp(0, 255) * k) >> 8) as u8;
                p[2] = ((((y + r) >> 10).clamp(0, 255) * k) >> 8) as u8;
                p[3] = a;
            }
        }
    }
    (w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_wide_strip_of_it() {
        let c = Cut { shape: 2.4, melt: 0.4 };
        let (x, y, w, h) = c.of(1280, 720);
        assert_eq!((x, w, h), (0, 1280, 532));
        assert!(y > 40 && y < 94);
        assert_eq!((c.line(0, h), c.line(h - 1, h).0), ((255, 256), 0));
        assert_eq!(Cut { shape: 1., melt: 0. }.of(1280, 720), (280, 0, 720, 720));
        let f = cut(&[9, 8, 7, 255].repeat(64 * 32), 64, 32, c);
        assert_eq!((f.w, f.h, &f.px[..4]), (64, 26, &[7u8, 8, 9, 255][..]));
    }
    #[test]
    fn the_size_that_fits() {
        let l = "#EXTM3U\n#EXT-X-I-FRAME-STREAM-INF:AVERAGE-BANDWIDTH=1,CODECS=\"avc1\",RESOLUTION=1280x720,URI=\"x\"\n#EXT-X-STREAM-INF:AVERAGE-BANDWIDTH=2000,BANDWIDTH=9,VIDEO-RANGE=SDR,CODECS=\"avc1.64\",RESOLUTION=640x360\nsmall\n#EXT-X-STREAM-INF:AVERAGE-BANDWIDTH=90000000,CODECS=\"avc1.64\",RESOLUTION=1280x720\nwaste\n#EXT-X-STREAM-INF:AVERAGE-BANDWIDTH=5000000,CODECS=\"avc1.64\",RESOLUTION=1280x720\ngood\n#EXT-X-STREAM-INF:AVERAGE-BANDWIDTH=4000000,CODECS=\"hvc1.2\",RESOLUTION=1280x720\nother\n";
        assert_eq!(choose(l, 1200).unwrap(), "good");
        assert_eq!(choose(l, 300).unwrap(), "small");
        assert_eq!(choose(l, 4000).unwrap(), "good");
    }
    #[test]
    fn the_pieces_of_a_film() {
        let l = "#EXTM3U\n#EXT-X-MAP:URI=\"f.mp4\",BYTERANGE=\"879@0\"\n#EXTINF:5.6,\n#EXT-X-BYTERANGE:100@879\nf.mp4\n#EXTINF:4,\n#EXT-X-BYTERANGE:50\nf.mp4\n#EXT-X-ENDLIST";
        let p = plan(l, "https://a/b/list.m3u8").unwrap();
        assert_eq!(p, vec![("https://a/b/f.mp4".into(), Some((0, 879))), ("https://a/b/f.mp4".into(), Some((879, 100))), ("https://a/b/f.mp4".into(), Some((979, 50)))]);
        assert!(plan("#EXT-X-KEY:METHOD=SAMPLE-AES\n#EXT-X-MAP:URI=\"f\"\nf\n", "https://a/b").is_none());
    }
}
