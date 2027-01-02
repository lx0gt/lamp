//! The song on your keyboard, mouse and headset (lamp-core's `keys.rs` decides what it looks like). SteelSeries GG and
//! Razer Synapse both take lights from other programs on the same PC, over plain HTTP: nothing leaves the PC, and when the
//! music stops they get their own lights back.

use lamp_core::keys::{Frame, Keys, COLS, REST, ROWS};
use lamp_core::{shape::Plan, sound::Heard};
use serde_json::{json, Value};
use std::net::{IpAddr, SocketAddr};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub enum Cmd {
    On(bool),
    Colours([u32; 3]),
    Playing(bool),
    /// how it sounds, how far into the song that is, how fast it goes, what's known of it, when it's heard
    Heard(Box<Heard>, f32, f32, Arc<Plan>, Instant),
    /// the lamps in the room, as keys: while they come the keyboard shows the same
    Room(Box<Frame>),
}
/// Pictures a second: more than the lights can show would only pile up.
const EVERY: Duration = Duration::from_millis(40);

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_millis(700))).build().into()
}
fn send(http: &ureq::Agent, put: bool, url: &str, body: &Value) -> anyhow::Result<String> {
    let r = if put { http.put(url) } else { http.post(url) };
    Ok(r.header("content-type", "application/json").send(body.to_string())?.into_body().read_to_string()?)
}

/// SteelSeries GG. It writes down where it listens.
struct Steel {
    http: ureq::Agent,
    at: String,
    rest: bool,
}
const GAME: &str = "MIDNITE_LAMP";
impl Steel {
    fn props() -> Option<String> {
        let d = std::env::var("PROGRAMDATA").ok()?;
        std::fs::read_to_string(std::path::Path::new(&d).join("SteelSeries").join("SteelSeries Engine 3").join("coreProps.json")).ok()
    }
    /// Only on this PC, whatever the file says.
    fn address(props: &str) -> Option<String> {
        let v: Value = serde_json::from_str(props).ok()?;
        let a: SocketAddr = v["address"].as_str()?.parse().ok()?;
        matches!(a.ip(), IpAddr::V4(ip) if ip.is_loopback()).then(|| format!("http://{a}"))
    }
    fn open(at: String) -> anyhow::Result<Self> {
        let http = agent();
        send(&http, false, &format!("{at}/game_metadata"), &json!({ "game": GAME, "game_display_name": "midnite lamp", "developer": "midnite", "deinitialize_timer_length_ms": 3000 }))?;
        let bind = |event: &str, handlers: Vec<Value>| send(&http, false, &format!("{at}/bind_game_event"), &json!({ "game": GAME, "event": event, "value_optional": true, "handlers": handlers }));
        bind("KEYS", vec![json!({ "device-type": "rgb-per-key-zones", "mode": "bitmap" })])?;
        // everything that isn't a keyboard with a light under each key. An older GG doesn't know all of these: then only
        // those that it does
        let one = |kind: &str, zone: &str, key: &str| json!({ "device-type": kind, "zone": zone, "mode": "context-color", "context-frame-key": key });
        let mut all = vec![one("mouse", "wheel", "mouse"), one("mouse", "logo", "mouse"), one("headset", "earcups", "headset"), one("indicator", "one", "other"), one("rgb-1-zone", "one", "other"), one("rgb-2-zone", "one", "mat"), one("rgb-2-zone", "two", "other")];
        for (kind, zones) in [("rgb-3-zone", 3), ("rgb-5-zone", 5), ("rgb-8-zone", 8)] {
            all.extend(["one", "two", "three", "four", "five", "six", "seven", "eight"].iter().take(zones).enumerate().map(|(i, z)| one(kind, z, ["mouse", "headset", "mat", "other"][i % REST])));
        }
        let mut rest = bind("REST", all.clone()).is_ok();
        if !rest {
            all.retain(|h| bind("TRY", vec![h.clone()]).is_ok());
            rest = !all.is_empty() && bind("REST", all).is_ok();
        }
        Ok(Self { http, at, rest })
    }
    fn show(&self, n: u32, f: &Frame) -> anyhow::Result<()> {
        // (the same value twice in a row is taken for nothing new)
        let value = n % 100 + 1;
        let go = |event: &str, frame: Value| send(&self.http, false, &format!("{}/game_event", self.at), &json!({ "game": GAME, "event": event, "data": { "value": value, "frame": frame } }));
        go("KEYS", json!({ "bitmap": f.keys.to_vec() }))?;
        // (keys are watched, a mouse isn't: that one gets every other picture)
        if self.rest && n % 2 == 0 {
            let c = |i: usize| json!({ "red": f.rest[i][0], "green": f.rest[i][1], "blue": f.rest[i][2] });
            go("REST", json!({ "mouse": c(0), "headset": c(1), "mat": c(2), "other": c(3) }))?;
        }
        Ok(())
    }
    fn close(self) {
        let _ = send(&self.http, false, &format!("{}/stop_game", self.at), &json!({ "game": GAME }));
    }
}

/// Razer Synapse.
struct Razer {
    http: ureq::Agent,
    at: String,
    alive: Instant,
}
const CHROMA: &str = "http://localhost:54235/razer/chromasdk";
impl Razer {
    fn open(at: &str) -> anyhow::Result<Self> {
        let http = agent();
        let r = send(&http, false, at, &json!({
            "title": "midnite lamp",
            "description": "The song on your keyboard",
            "author": { "name": "midnite", "contact": "https://midnite.club" },
            "device_supported": ["keyboard", "mouse", "headset", "mousepad", "chromalink"],
            "category": "application",
        }))?;
        let v: Value = serde_json::from_str(&r)?;
        let at = v["uri"].as_str().filter(|u| u.starts_with("http://localhost:") || u.starts_with("http://127.0.0.1:")).ok_or_else(|| anyhow::anyhow!("Synapse said no"))?.to_string();
        Ok(Self { http, at, alive: Instant::now() })
    }
    fn show(&mut self, f: &Frame) -> anyhow::Result<()> {
        let c = |c: &[u8; 3]| (c[2] as u32) << 16 | (c[1] as u32) << 8 | c[0] as u32;
        let rows: Vec<Vec<u32>> = (0..ROWS).map(|r| f.keys[r * COLS..(r + 1) * COLS].iter().map(c).collect()).collect();
        send(&self.http, true, &format!("{}/keyboard", self.at), &json!({ "effect": "CHROMA_CUSTOM", "param": rows }))?;
        for (i, kind) in ["mouse", "headset", "mousepad", "chromalink"].iter().enumerate() {
            send(&self.http, true, &format!("{}/{kind}", self.at), &json!({ "effect": "CHROMA_STATIC", "param": { "color": c(&f.rest[i]) } }))?;
        }
        if self.alive.elapsed() > Duration::from_secs(1) {
            self.alive = Instant::now();
            send(&self.http, true, &format!("{}/heartbeat", self.at), &json!({}))?;
        }
        Ok(())
    }
    fn close(self) {
        let _ = self.http.delete(&self.at).call();
    }
}

/// `say`: a line for the person who just switched it on.
pub fn start(say: impl Fn(String) + Send + 'static) -> mpsc::Sender<Cmd> {
    let (tx, rx) = mpsc::channel::<Cmd>();
    let _ = std::thread::Builder::new().name("lamp-rgb".into()).spawn(move || {
        let (mut on, mut playing, mut fresh) = (false, false, false);
        let mut colours = [0xffb86bu32, 0xff7a5c, 0x9b6bff];
        let (mut steel, mut razer): (Option<Steel>, Option<Razer>) = (None, None);
        let mut looked = None::<Instant>;
        let mut keys = Keys::default();
        let mut now = None::<(Box<Heard>, f32, f32, Arc<Plan>, Instant)>;
        let mut room = None::<(Box<Frame>, Instant)>;
        let (mut last, mut n) = (Instant::now(), 0u32);
        loop {
            // nothing plays, or nobody wants it: nothing to do until somebody says something
            let lamps = room.as_ref().is_some_and(|r| r.1.elapsed() < Duration::from_millis(700));
            let live = on && (lamps || playing && now.as_ref().is_some_and(|n| n.4.elapsed() < Duration::from_secs(3)));
            if !live {
                steel.take().into_iter().for_each(Steel::close);
                razer.take().into_iter().for_each(Razer::close);
            }
            let first = if live { rx.recv_timeout(EVERY.saturating_sub(last.elapsed())).map_err(|e| e == mpsc::RecvTimeoutError::Disconnected) } else { rx.recv().map_err(|_| true) };
            if matches!(first, Err(true)) {
                return; // lamp closed
            }
            let mut beat = false;
            for c in first.into_iter().chain(rx.try_iter()) {
                match c {
                    Cmd::On(o) => {
                        (fresh, looked) = (o && !on, None);
                        on = o;
                    }
                    Cmd::Colours(c) => colours = c,
                    Cmd::Playing(p) => playing = p,
                    Cmd::Room(f) => room = Some((f, Instant::now())),
                    Cmd::Heard(h, at, rate, plan, due) => {
                        beat |= h.beat;
                        playing = true;
                        now = Some((h, at, rate, plan, due));
                    }
                }
            }
            let lamps = room.as_ref().filter(|r| r.1.elapsed() < Duration::from_millis(700)).map(|r| r.0.clone());
            if !on || lamps.is_none() && (!playing || now.is_none()) {
                continue;
            }
            if let Some(n) = &mut now {
                n.0.beat |= beat;
            }
            if last.elapsed() < EVERY {
                continue;
            }
            if steel.is_none() && razer.is_none() {
                if looked.is_some_and(|l| l.elapsed() < Duration::from_secs(20)) {
                    continue;
                }
                looked = Some(Instant::now());
                steel = Steel::props().as_deref().and_then(Steel::address).and_then(|a| Steel::open(a).inspect_err(|e| tracing::info!("SteelSeries GG: {e}")).ok());
                razer = Razer::open(CHROMA).ok();
                if std::mem::take(&mut fresh) {
                    say(match (&steel, &razer) {
                        (None, None) => "SteelSeries GG or Razer Synapse has to be running".into(),
                        (s, r) => format!("lights on: {}", [s.as_ref().map(|_| "SteelSeries"), r.as_ref().map(|_| "Razer")].into_iter().flatten().collect::<Vec<_>>().join(" and ")),
                    });
                }
            }
            let dt = last.elapsed().as_secs_f32().min(0.1);
            last = Instant::now();
            let f = match (lamps, &mut now) {
                (Some(f), _) => *f,
                (None, Some((h, at, rate, plan, due))) => {
                    // (the lights take a moment as well)
                    let t = *at + (Instant::now().saturating_duration_since(*due).as_secs_f32() - due.saturating_duration_since(Instant::now()).as_secs_f32() + 0.03) * *rate;
                    let f = keys.step(dt, h, t, *rate, plan, colours);
                    h.beat = false;
                    f
                }
                _ => continue,
            };
            n = n.wrapping_add(1);
            if steel.as_ref().is_some_and(|s| s.show(n, &f).is_err()) {
                steel = None;
            }
            if razer.as_mut().is_some_and(|r| r.show(&f).is_err()) {
                razer = None;
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    /// Listens like GG or Synapse would, answers `ok`, and hands on what it was told.
    fn listener(reply: &'static str) -> (String, mpsc::Receiver<(String, Value)>) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap().to_string();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let (mut s, tx) = (s.unwrap(), tx.clone());
                std::thread::spawn(move || {
                    let mut b = vec![];
                    let mut k = [0u8; 4096];
                    loop {
                        let n = s.read(&mut k).unwrap_or(0);
                        if n == 0 {
                            return;
                        }
                        b.extend_from_slice(&k[..n]);
                        while let Some(h) = b.windows(4).position(|w| w == b"\r\n\r\n") {
                            let head = String::from_utf8_lossy(&b[..h]).to_string();
                            let long = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
                            if b.len() < h + 4 + long {
                                break;
                            }
                            let body = serde_json::from_slice(&b[h + 4..h + 4 + long]).unwrap_or(Value::Null);
                            let _ = tx.send((head.lines().next().unwrap().trim_end_matches(" HTTP/1.1").to_string(), body));
                            b.drain(..h + 4 + long);
                            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{reply}", reply.len()).as_bytes());
                        }
                    }
                });
            }
        });
        (at, rx)
    }
    #[test]
    fn steelseries_gets_a_grid_and_a_colour_for_the_rest() {
        let (at, rx) = listener("{}");
        let s = Steel::open(Steel::address(&format!("{{\"address\":\"{at}\"}}")).unwrap()).unwrap();
        let mut f = Frame::default();
        f.keys[COLS + 1] = [1, 2, 3];
        f.rest[1] = [9, 8, 7];
        s.show(4, &f).unwrap();
        s.close();
        let got: Vec<_> = rx.try_iter().collect();
        assert_eq!(got.iter().map(|g| g.0.as_str()).collect::<Vec<_>>(), ["POST /game_metadata", "POST /bind_game_event", "POST /bind_game_event", "POST /game_event", "POST /game_event", "POST /stop_game"]);
        let map = &got[3].1["data"]["frame"]["bitmap"];
        assert_eq!((map.as_array().unwrap().len(), &map[23]), (132, &json!([1, 2, 3])));
        assert_eq!(got[4].1["data"]["frame"]["headset"], json!({ "red": 9, "green": 8, "blue": 7 }));
        assert!(Steel::address("{\"address\":\"192.168.1.9:80\"}").is_none());
    }
    #[test]
    fn razer_gets_rows_of_colours() {
        let (at, rx) = listener("{\"sessionid\":1,\"uri\":\"http://localhost:1/chromasdk\"}");
        let mut r = Razer::open(&format!("http://{at}/razer/chromasdk")).unwrap();
        assert_eq!(r.at, "http://localhost:1/chromasdk");
        r.at = format!("http://{at}/chromasdk");
        let mut f = Frame::default();
        f.keys[COLS] = [255, 16, 1];
        r.show(&f).unwrap();
        r.close();
        let got: Vec<_> = rx.try_iter().collect();
        assert_eq!(got[0].1["category"], "application");
        assert_eq!(got[1].0, "PUT /chromasdk/keyboard");
        assert_eq!((got[1].1["param"].as_array().unwrap().len(), &got[1].1["param"][1][0]), (6, &json!(0x0110ff)));
        assert_eq!(got.last().unwrap().0, "DELETE /chromasdk");
    }
}
