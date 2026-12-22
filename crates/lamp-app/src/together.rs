//! Listening together. One person hosts; friends type the room code and hear the same song at the same moment, each
//! from their own YouTube Music, Spotify or Apple Music.
//!
//! There's no lamp server. Messages go through ntfy (a public message relay, or your own if you set one), at an
//! address nobody can guess, and they're locked with a key that only exists in the room code: the relay sees noise.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use chacha20poly1305::{aead::Aead, KeyInit, XChaCha20Poly1305, XNonce};
use lamp_core::Track;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

pub const RELAY: &str = "https://ntfy.sh";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Msg {
    /// What the host is playing. `pos` was true at `at` (unix milliseconds).
    Play { track: Track, pos: f64, playing: bool, at: i64 },
    Hello { name: String },
    Bye { name: String },
}

/// Letters that can't be mistaken for each other.
const ABC: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz123456789";

pub fn new_code() -> String {
    let b: [u8; 20] = rand::random();
    let s: String = b.iter().map(|x| ABC[(*x & 31) as usize] as char).collect();
    s.as_bytes().chunks(5).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join("-")
}
/// What someone typed, tidied up; None if it can't be a room code.
pub fn clean(code: &str) -> Option<String> {
    let c: String = code.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    (c.len() == 20 && c.bytes().all(|b| ABC.contains(&b))).then_some(c)
}

struct Keys {
    topic: String,
    lock: XChaCha20Poly1305,
}
fn keys(code: &str) -> Option<Keys> {
    let c = clean(code)?;
    let h = |what: &str| Sha256::digest(format!("midnite lamp {what} {c}"));
    let topic: String = h("room").iter().take(16).map(|b| format!("{b:02x}")).collect();
    Some(Keys { topic: format!("lamp-{topic}"), lock: XChaCha20Poly1305::new(&h("key")) })
}
fn seal(k: &Keys, m: &Msg) -> Option<String> {
    let nonce: [u8; 24] = rand::random();
    let mut out = nonce.to_vec();
    out.extend(k.lock.encrypt(&XNonce::from(nonce), serde_json::to_vec(m).ok()?.as_slice()).ok()?);
    Some(B64.encode(out))
}
fn open(k: &Keys, s: &str) -> Option<Msg> {
    let b = B64.decode(s.trim()).ok()?;
    let nonce: [u8; 24] = b.get(..24)?.try_into().ok()?;
    serde_json::from_slice(&k.lock.decrypt(&XNonce::from(nonce), &b[24..]).ok()?).ok()
}

pub struct Room {
    pub code: String,
    pub hosting: bool,
    pub people: Vec<String>,
    tx: mpsc::Sender<Msg>,
    alive: Arc<AtomicBool>,
}

impl Room {
    /// `on` runs on another thread: a message from the room, or a line about what went wrong.
    pub fn join(relay: &str, code: &str, hosting: bool, name: &str, on: impl Fn(Result<Msg, String>) + Send + Sync + 'static) -> anyhow::Result<Self> {
        let k = Arc::new(keys(code).ok_or_else(|| anyhow::anyhow!("that doesn't look like a room code"))?);
        let relay = relay.trim_end_matches('/').to_string();
        anyhow::ensure!(relay.starts_with("https://") || relay.starts_with("http://127.0.0.1"), "the relay address has to start with https://");
        let alive = Arc::new(AtomicBool::new(true));
        let on = Arc::new(on);
        let (tx, rx) = mpsc::channel::<Msg>();
        {
            let (k, relay, on) = (k.clone(), relay.clone(), on.clone());
            std::thread::Builder::new().name("lamp-room-out".into()).spawn(move || {
                let post = |m: &Msg| {
                    let Some(s) = seal(&k, m) else { return };
                    if let Err(e) = ureq::post(format!("{relay}/{}", k.topic)).send(&s) {
                        on(Err(format!("couldn't reach the room: {e}")));
                    }
                };
                while let Ok(first) = rx.recv() {
                    // several skips in a row: only the last one matters
                    let (songs, rest): (Vec<Msg>, Vec<Msg>) = std::iter::once(first).chain(rx.try_iter()).partition(|x| matches!(x, Msg::Play { .. }));
                    rest.iter().for_each(&post);
                    songs.last().map(&post);
                }
            })?;
        }
        {
            let alive = alive.clone();
            std::thread::Builder::new().name("lamp-room-in".into()).spawn(move || {
                // start with the newest message, so someone joining mid-song lands in it
                let mut since = "latest".to_string();
                let mut wait = 1;
                while alive.load(Ordering::Relaxed) {
                    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(10))).timeout_recv_body(Some(Duration::from_secs(90))).build().into();
                    if let Ok(r) = agent.get(format!("{relay}/{}/json?since={since}", k.topic)).call() {
                        wait = 1;
                        for line in std::io::BufReader::new(r.into_body().into_reader()).lines() {
                            let Ok(line) = line else { break };
                            if !alive.load(Ordering::Relaxed) {
                                return;
                            }
                            let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                            if v["event"] == "message" {
                                if let Some(id) = v["id"].as_str() {
                                    since = id.to_string();
                                }
                                if let Some(m) = v["message"].as_str().and_then(|s| open(&k, s)) {
                                    on(Ok(m));
                                }
                            }
                        }
                    } else {
                        if wait == 4 {
                            on(Err("the room isn't answering. lamp keeps trying.".into()));
                        }
                        wait = (wait * 2).min(60);
                    }
                    std::thread::sleep(Duration::from_secs(wait));
                }
            })?;
        }
        let _ = tx.send(Msg::Hello { name: name.into() });
        Ok(Self { code: code.into(), hosting, people: Vec::new(), tx, alive })
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
    }
    pub fn leave(self, name: &str) {
        self.send(Msg::Bye { name: name.into() });
    }
}
impl Drop for Room {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn song() -> Track {
        Track { id: "x".into(), service: lamp_core::Service::YouTubeMusic, title: "Midnight City".into(), artists: vec!["M83".into()], album: None, duration_ms: Some(1), artwork: None }
    }

    #[test]
    fn codes_and_locks() {
        let c = new_code();
        assert_eq!(clean(&c.to_uppercase()).unwrap().len(), 20);
        assert!(clean("hello").is_none());
        let (a, b) = (keys(&c).unwrap(), keys(&new_code()).unwrap());
        let m = Msg::Play { track: song(), pos: 3., playing: true, at: 5 };
        let s = seal(&a, &m).unwrap();
        assert!(!s.contains("Midnight"));
        assert_eq!(open(&a, &s).unwrap(), m);
        assert!(open(&b, &s).is_none(), "another room's key must not open it");
    }

    /// Two lamps through a tiny stand-in relay that speaks ntfy's two calls.
    #[test]
    fn a_friend_hears_the_host() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let relay = format!("http://{}", l.local_addr().unwrap());
        let log: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let (mut s, log) = (s.unwrap(), log.clone());
                std::thread::spawn(move || {
                    let mut buf = Vec::new();
                    let mut b = [0u8; 4096];
                    loop {
                        let n = s.read(&mut b).unwrap_or(0);
                        buf.extend_from_slice(&b[..n]);
                        let t = String::from_utf8_lossy(&buf).to_string();
                        if let Some((head, body)) = t.split_once("\r\n\r\n") {
                            let len = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                            if t.starts_with("GET") {
                                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"event\":\"open\"}\n");
                                let mut sent = 0;
                                for _ in 0..100 {
                                    let new: Vec<String> = log.lock().unwrap()[sent..].to_vec();
                                    for m in new {
                                        sent += 1;
                                        let _ = s.write_all(format!("{{\"id\":\"m{sent}\",\"event\":\"message\",\"message\":\"{m}\"}}\n").as_bytes());
                                    }
                                    std::thread::sleep(Duration::from_millis(30));
                                }
                                return;
                            }
                            if body.len() >= len {
                                log.lock().unwrap().push(body.to_string());
                                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}");
                                return;
                            }
                        }
                        if n == 0 {
                            return;
                        }
                    }
                });
            }
        });
        let code = new_code();
        let host = Room::join(&relay, &code, true, "sultan", |_| {}).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        host.send(Msg::Play { track: song(), pos: 12., playing: true, at: 1 });
        let (tx, rx) = mpsc::channel();
        let _friend = Room::join(&relay, &code, false, "friend", move |m| { let _ = tx.send(m); }).unwrap();
        let t0 = std::time::Instant::now();
        while t0.elapsed() < Duration::from_secs(5) {
            if let Ok(Ok(Msg::Play { track, pos, .. })) = rx.recv_timeout(Duration::from_secs(5)) {
                assert_eq!((track.title.as_str(), pos), ("Midnight City", 12.));
                return;
            }
        }
        panic!("the friend never heard the song");
    }
}
