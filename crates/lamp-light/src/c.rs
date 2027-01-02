//! What the phone sees: plain C. Everything can be called from any thread; what takes a while (`lamp_song`, `lamp_sound`,
//! `lamp_heard`, `lamp_remember`) belongs on one that isn't drawing. Text is UTF-8, times are seconds.
//!
//! See `phone/Lamp/Light/lamp_light.h`.

use crate::{
    ears::Ears,
    place::{Place, Spot},
    show::{Lit, Look, Show},
    song::{About, Heard, Known, Taker},
};
use std::{
    ffi::{c_char, CStr, CString},
    sync::{Arc, Mutex, MutexGuard},
};

struct Stage {
    show: Show,
    ears: Option<Ears>,
    /// when something was last heard, on the show's own clock
    heard: f64,
    now: f64,
    /// the song's time, and whether it's running
    t: f64,
    playing: bool,
    /// how much sooner the lamps get it than the ears
    early: f32,
    /// only this lamp, so you can see which one it is
    point: Option<u8>,
    #[cfg(not(target_arch = "wasm32"))]
    line: Option<crate::line::Line>,
    state: State,
    /// goes up with every line that's opened or closed: a slow one that's no longer wanted can tell
    turn: u32,
    stop: bool,
}
#[derive(Clone, Default)]
struct State {
    /// 0 no line, 1 opening one, 2 it's open, 3 it didn't work
    code: i32,
    why: String,
}
struct Mic {
    taker: Taker,
    rate: f32,
}
pub struct Lamp {
    known: Arc<Mutex<(Known, Option<Mic>)>>,
    stage: Arc<Mutex<Stage>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
impl Stage {
    /// The next moment, `dt` later.
    fn go(&mut self, dt: f32) {
        self.now += dt as f64;
        if self.playing {
            self.t += dt as f64;
        }
        let (t, playing) = (self.t as f32 + self.early, self.playing);
        // nobody has listened for a second: there are no ears
        let ears = self.ears.as_ref().filter(|_| self.now - self.heard < 1.);
        let on = playing || ears.is_some_and(|e| e.now().on && self.show.song().about.key.is_empty());
        self.show.step(t, dt, on, ears);
    }
    fn lit(&self) -> Vec<Lit> {
        match self.point {
            Some(id) => {
                let up = 0.55 + 0.35 * (self.now as f32 * 5.).sin();
                self.show.place.lamps.iter().map(|l| if l.spot.id == id { Lit { col: [1., 0.72, 0.42], lev: up } } else { Lit { col: [1., 0.6, 0.3], lev: 0.03 } }).collect()
            }
            None => self.show.lit().to_vec(),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run(stage: Arc<Mutex<Stage>>) {
    use std::time::{Duration, Instant};
    let mut last = Instant::now();
    let mut next = last;
    loop {
        next += Duration::from_millis(20);
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            // it was away for a while (the phone slept): don't run after what's gone
            next = now;
        }
        let now = Instant::now();
        let dt = (now - last).as_secs_f32();
        last = now;
        let mut s = lock(&stage);
        if s.stop {
            return;
        }
        // what was missed still counts for the song's time
        if dt > 0.2 && s.playing {
            s.t += (dt - 0.2) as f64;
        }
        s.go(dt.min(0.2));
        let lit = s.lit();
        let s = &mut *s;
        if let Some(l) = &mut s.line {
            if l.show(&s.show.place, &lit).is_err() || l.over() {
                s.line = None;
                s.state = State { code: 3, why: "the bridge hung up".into() };
            }
        }
    }
}

/// # Safety
/// `p` is null or a C string.
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}
macro_rules! lamp {
    ($p:expr) => {
        match unsafe { $p.as_ref() } {
            Some(l) => l,
            None => return Default::default(),
        }
    };
}
impl Lamp {
    /// The show gets what's known by now.
    fn tell(&self) {
        let song = Arc::new(lock(&self.known).0.work_out());
        lock(&self.stage).show.play(song);
    }
}

#[no_mangle]
pub extern "C" fn lamp_new() -> *mut Lamp {
    let stage = Stage {
        show: Show::new(Place::five(0)),
        ears: None,
        heard: -9.,
        now: 0.,
        t: 0.,
        playing: false,
        early: 0.,
        point: None,
        #[cfg(not(target_arch = "wasm32"))]
        line: None,
        state: State::default(),
        turn: 0,
        stop: false,
    };
    let stage = Arc::new(Mutex::new(stage));
    #[cfg(not(target_arch = "wasm32"))]
    {
        let s = stage.clone();
        let _ = std::thread::Builder::new().name("lamp-show".into()).spawn(move || run(s));
    }
    Box::into_raw(Box::new(Lamp { known: Arc::new(Mutex::new((Known::default(), None))), stage }))
}
/// # Safety
/// `p` comes from `lamp_new` and isn't used again.
#[no_mangle]
pub unsafe extern "C" fn lamp_free(p: *mut Lamp) {
    if !p.is_null() {
        let l = unsafe { Box::from_raw(p) };
        lock(&l.stage).stop = true;
    }
}
/// Where the lamps are: `[{"id":0,"x":-0.5,"y":-0.5,"strip":false}, …]`.
/// # Safety
/// Like every one of these: `p` from `lamp_new`, text as C strings.
#[no_mangle]
pub unsafe extern "C" fn lamp_room(p: *const Lamp, json: *const c_char) -> bool {
    let l = lamp!(p);
    let Ok(s) = serde_json::from_str::<Vec<Spot>>(&unsafe { text(json) }) else { return false };
    lock(&l.stage).show.room(Place::new(&s));
    true
}
/// How you like it, see `show::Look`.
/// # Safety
/// See `lamp_room`.
#[no_mangle]
pub unsafe extern "C" fn lamp_look(p: *const Lamp, json: *const c_char, early: f32) -> bool {
    let l = lamp!(p);
    let Ok(look) = serde_json::from_str::<Look>(&unsafe { text(json) }) else { return false };
    let mut s = lock(&l.stage);
    (s.show.look, s.early) = (look, early.clamp(-2., 2.));
    true
}
/// Another song (`fresh`), or more about this one, see `song::About`.
/// # Safety
/// See `lamp_room`.
#[no_mangle]
pub unsafe extern "C" fn lamp_song(p: *const Lamp, json: *const c_char, fresh: bool) -> bool {
    let l = lamp!(p);
    let Ok(about) = serde_json::from_str::<About>(&unsafe { text(json) }) else { return false };
    {
        let mut k = lock(&l.known);
        if fresh || k.0.about.key != about.key {
            *k = (Known::new(about), None);
        } else {
            k.0.about = about;
        }
    }
    l.tell();
    true
}
/// Some of the song itself, one channel, as loud as it was made. `at`: where in the song it's from; below zero: nobody
/// knows.
/// # Safety
/// `s` points to `n` floats.
#[no_mangle]
pub unsafe extern "C" fn lamp_sound(p: *const Lamp, s: *const f32, n: usize, rate: f32, at: f32) -> bool {
    let l = lamp!(p);
    if s.is_null() || !(8000. ..=192000.).contains(&rate) {
        return false;
    }
    let s = unsafe { std::slice::from_raw_parts(s, n) };
    {
        let mut k = lock(&l.known);
        if at < 0. {
            k.0.adrift();
        }
        Taker::new(rate, at.max(0.), true).take(&mut k.0, s, |_, _| {});
    }
    l.tell();
    true
}
/// What Apple's ear heard, see `song::Heard`.
/// # Safety
/// See `lamp_room`.
#[no_mangle]
pub unsafe extern "C" fn lamp_heard(p: *const Lamp, json: *const c_char) -> bool {
    let l = lamp!(p);
    let Ok(h) = serde_json::from_str::<Heard>(&unsafe { text(json) }) else { return false };
    lock(&l.known).0.apple(h);
    l.tell();
    true
}
/// What the microphone hears. `at`: the song's time at the first of these; below zero: there's no song.
/// Returns true when that made the song whole: every bit of it has been heard now.
/// # Safety
/// `s` points to `n` floats.
#[no_mangle]
pub unsafe extern "C" fn lamp_mic(p: *const Lamp, s: *const f32, n: usize, rate: f32, at: f32) -> bool {
    let l = lamp!(p);
    if s.is_null() || !(8000. ..=192000.).contains(&rate) {
        return false;
    }
    let s = unsafe { std::slice::from_raw_parts(s, n) };
    let mut spec: Vec<(f32, [f32; 32])> = vec![];
    let whole = {
        let k = &mut *lock(&l.known);
        let was = k.0.whole();
        let go_on = k.1.as_ref().is_some_and(|m| m.rate == rate && (at < 0. || (m.taker.now() - at).abs() < 0.3));
        if !go_on {
            k.1 = Some(Mic { taker: Taker::new(rate, at.max(0.), false), rate });
        }
        let Some(m) = &mut k.1 else { return false };
        let also = |t: f32, b: &[f32; 32]| spec.push((t, *b));
        if at < 0. || was {
            // it's only for now, nobody keeps it
            m.taker.take(&mut Known::default(), s, also);
        } else {
            m.taker.take(&mut k.0, s, also);
        }
        !was && k.0.whole()
    };
    {
        let mut st = lock(&l.stage);
        let now = st.now;
        st.heard = now;
        let e = st.ears.get_or_insert_with(Ears::default);
        spec.iter().for_each(|(t, b)| e.hear(*t, b));
    }
    if whole {
        l.tell();
    }
    whole
}
/// Where the song is right now. Call it as often as you like; small differences are evened out.
/// # Safety
/// See `lamp_room`.
#[no_mangle]
pub unsafe extern "C" fn lamp_clock(p: *const Lamp, t: f32, playing: bool) {
    let l = lamp!(p);
    let mut s = lock(&l.stage);
    let d = t as f64 - s.t;
    s.t += if d.abs() > 0.3 || !s.playing || !playing { d } else { d * 0.15 };
    s.playing = playing;
}
/// Only this lamp, so you can see which one it is. Below zero: all of them again.
/// # Safety
/// See `lamp_room`.
#[no_mangle]
pub unsafe extern "C" fn lamp_point(p: *const Lamp, id: i32) {
    lock(&lamp!(p).stage).point = u8::try_from(id).ok();
}
/// Four numbers for each lamp: red, green, blue, how bright. Returns how many lamps there are.
/// # Safety
/// `out` has room for `lamps` times four floats.
#[no_mangle]
pub unsafe extern "C" fn lamp_lit(p: *const Lamp, out: *mut f32, lamps: usize) -> usize {
    let l = lamp!(p);
    let lit = lock(&l.stage).lit();
    if !out.is_null() {
        let out = unsafe { std::slice::from_raw_parts_mut(out, lamps * 4) };
        for (o, v) in out.chunks_exact_mut(4).zip(&lit) {
            o[..3].copy_from_slice(&v.col);
            o[3] = v.lev;
        }
    }
    lit.len()
}
/// One step by hand, for whoever has a clock of their own.
/// # Safety
/// See `lamp_room`.
#[no_mangle]
pub unsafe extern "C" fn lamp_step(p: *const Lamp, t: f32, dt: f32, playing: bool) {
    let mut s = lock(&lamp!(p).stage);
    (s.t, s.playing) = (t as f64 - if playing { dt as f64 } else { 0. }, playing);
    s.go(dt);
}
/// What's known about the song, as JSON. Give it back with `lamp_text_free`.
/// # Safety
/// See `lamp_room`.
#[no_mangle]
pub unsafe extern "C" fn lamp_facts(p: *const Lamp) -> *mut c_char {
    let Some(l) = (unsafe { p.as_ref() }) else { return std::ptr::null_mut() };
    let s = lock(&l.stage);
    let g = s.show.song();
    let j = serde_json::json!({
        "key": g.about.key, "bpm": g.beats.bpm, "name": g.name(), "tender": g.tender, "happy": g.happy, "sure": g.sure, "parts": g.parts, "drops": g.drops,
        "colours": g.palette.0.map(|c| c.iter().fold(0u32, |a, v| a << 8 | (v * 255.) as u32)), "doing": s.show.doing,
        "acts": g.said.iter().map(|s| s.at).collect::<Vec<_>>(), "line": s.state.code, "why": s.state.why, "seconds": g.about.seconds,
    });
    CString::new(j.to_string()).map_or(std::ptr::null_mut(), CString::into_raw)
}
/// # Safety
/// `s` comes from `lamp_facts`.
#[no_mangle]
pub unsafe extern "C" fn lamp_text_free(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}
/// What's worth keeping of a song that was heard all the way: how many bytes, and with room for them, the bytes.
/// # Safety
/// `out` has room for `room` bytes, or is null.
#[no_mangle]
pub unsafe extern "C" fn lamp_keep(p: *const Lamp, out: *mut u8, room: usize) -> usize {
    let l = lamp!(p);
    let b = lock(&l.known).0.bytes();
    if !out.is_null() && room >= b.len() {
        unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), out, b.len()) };
    }
    b.len()
}
/// And back, the next time it plays.
/// # Safety
/// `b` points to `n` bytes.
#[no_mangle]
pub unsafe extern "C" fn lamp_remember(p: *const Lamp, b: *const u8, n: usize) -> bool {
    let l = lamp!(p);
    if b.is_null() || !lock(&l.known).0.remember(unsafe { std::slice::from_raw_parts(b, n) }) {
        return false;
    }
    l.tell();
    true
}

/// Opens the line to the bridge, which has been told to listen. Doesn't wait: `lamp_line` says how it's going.
/// # Safety
/// See `lamp_room`.
#[no_mangle]
#[cfg(not(target_arch = "wasm32"))]
pub unsafe extern "C" fn lamp_open(p: *const Lamp, ip: *const c_char, port: u16, who: *const c_char, key: *const c_char, area: *const c_char) {
    let l = lamp!(p);
    let [ip, who, key, area] = [ip, who, key, area].map(|t| unsafe { text(t) });
    let turn = {
        let mut s = lock(&l.stage);
        s.turn += 1;
        s.line = None;
        s.state = State { code: 1, ..Default::default() };
        s.turn
    };
    let stage = l.stage.clone();
    let _ = std::thread::Builder::new().name("lamp-line".into()).spawn(move || {
        let got = ip.parse().map_err(|_| anyhow::anyhow!("that isn't an address")).and_then(|ip| crate::line::Line::open(ip, port, &who, &key, &area));
        let mut s = lock(&stage);
        if s.turn != turn || s.stop {
            return;
        }
        match got {
            Ok(line) => (s.line, s.state) = (Some(line), State { code: 2, ..Default::default() }),
            Err(e) => s.state = State { code: 3, why: e.to_string() },
        }
    });
}
/// # Safety
/// See `lamp_room`.
#[no_mangle]
#[cfg(not(target_arch = "wasm32"))]
pub unsafe extern "C" fn lamp_close(p: *const Lamp) {
    let mut s = lock(&lamp!(p).stage);
    s.turn += 1;
    s.line = None;
    s.state = State::default();
}
/// 0 no line, 1 opening one, 2 it's open, 3 it didn't work (`lamp_facts` says why).
/// # Safety
/// See `lamp_room`.
#[no_mangle]
pub unsafe extern "C" fn lamp_line(p: *const Lamp) -> i32 {
    lock(&lamp!(p).stage).state.code
}

/// For the page that shows this in a browser: somewhere to put text and sound.
#[no_mangle]
pub extern "C" fn lamp_room_for(n: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(s: &str) -> CString {
        CString::new(s).unwrap()
    }
    #[test]
    fn from_the_outside() {
        unsafe {
            let p = lamp_new();
            assert!(lamp_room(p, c(r#"[{"id":3,"x":0,"y":0},{"id":4,"x":1,"y":1,"strip":true}]"#).as_ptr()));
            assert!(!lamp_room(p, c("nonsense").as_ptr()) && lamp_look(p, c(r#"{"bright":0.5}"#).as_ptr(), 0.05));
            assert!(lamp_song(p, c(r#"{"key":"k","title":"t","seconds":180,"genre":"Dance","lyrics":"[00:10.00] fire"}"#).as_ptr(), true));
            lamp_clock(p, 40., true);
            std::thread::sleep(std::time::Duration::from_millis(300));
            let mut o = [0f32; 12];
            assert_eq!(lamp_lit(p, o.as_mut_ptr(), 3), 2);
            assert!(o[3] > 0. && o[7] > 0. && o[8..] == [0.; 4], "{o:?}");
            let f = lamp_facts(p);
            let j: serde_json::Value = serde_json::from_str(CStr::from_ptr(f).to_str().unwrap()).unwrap();
            lamp_text_free(f);
            assert!(j["key"] == "k" && j["parts"].as_array().unwrap().len() > 3 && j["acts"].as_array().unwrap().len() == 1, "{j}");
            // the clock ran on by itself
            let t = lock(&(*p).stage).t;
            assert!((40.25..40.6).contains(&t), "{t}");
            // two seconds of sound, and what's kept of it
            let s = vec![0.1f32; 88200];
            assert!(lamp_sound(p, s.as_ptr(), s.len(), 44100., 0.) && !lamp_mic(p, s.as_ptr(), 4410, 44100., 2.));
            let n = lamp_keep(p, std::ptr::null_mut(), 0);
            let mut b = vec![0u8; n];
            assert_eq!(lamp_keep(p, b.as_mut_ptr(), n), n);
            assert!(n > 100 && lamp_remember(p, b.as_ptr(), n) && !lamp_remember(p, b.as_ptr(), 3));
            // nobody's there
            lamp_open(p, c("127.0.0.1").as_ptr(), 9, c("a").as_ptr(), c("0011").as_ptr(), c("x").as_ptr());
            assert_eq!(lamp_line(p), 1);
            lamp_close(p);
            assert_eq!(lamp_line(p), 0);
            lamp_free(p);
            assert_eq!(lamp_line(std::ptr::null()), 0);
        }
    }
}
