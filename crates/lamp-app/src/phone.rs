//! Your phone as a remote: lamp shows a code, the phone opens a page from lamp itself. Only on the same network, and only
//! with the word that's in the code.

use crate::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex};

/// What the phone wants.
pub(crate) enum Ask {
    Now,
    Words,
    Find(String),
    /// what to do, a number that goes with it, or a name
    Do(String, f64, String),
}
type Answer = mpsc::Sender<Value>;

/// Pictures the phone was told about, by number.
type Arts = Arc<Mutex<HashMap<String, String>>>;

pub(crate) struct Remote {
    pub address: String,
    pub code: Arc<gpui::RenderImage>,
    alive: Arc<AtomicBool>,
    port: u16,
    arts: Arts,
    /// the songs it searched for last
    found: Vec<Track>,
}
impl Drop for Remote {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
        // wakes the door up, so it sees that it's closed
        let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, self.port).into(), Duration::from_millis(200));
    }
}

/// This PC's address on the network it's on. Nothing is sent.
fn here() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:80").ok()?;
    s.local_addr().ok().map(|a| a.ip()).filter(|a| !a.is_loopback() && !a.is_unspecified())
}
fn near(a: IpAddr) -> bool {
    match a {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local(),
        IpAddr::V6(a) => a.is_loopback() || a.to_ipv4_mapped().is_some_and(|a| near(IpAddr::V4(a))),
    }
}
fn plain(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() && s.is_char_boundary(i + 1) && s.is_char_boundary(i + 3) => {
                match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    Ok(v) => out.push(v),
                    Err(_) => out.push(b'%'),
                }
                i += if u8::from_str_radix(&s[i + 1..i + 3], 16).is_ok() { 3 } else { 1 };
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `word` and `port` stay the same from one time to the next, so the phone can keep the page.
fn start(word: String, want: u16, ask: impl Fn(Ask, Answer) + Send + Sync + 'static) -> anyhow::Result<Remote> {
    let ip = here().ok_or_else(|| anyhow::anyhow!("this PC isn't on a network"))?;
    let door = TcpListener::bind((Ipv4Addr::UNSPECIFIED, want)).or_else(|_| TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)))?;
    let port = door.local_addr()?.port();
    let address = format!("http://{ip}:{port}/{word}/");
    let code = picture(&address)?;
    let (alive, arts): (Arc<AtomicBool>, Arts) = (Arc::new(AtomicBool::new(true)), Default::default());
    let (alive2, arts2, ask) = (alive.clone(), arts.clone(), Arc::new(ask));
    std::thread::Builder::new().name("lamp-phone".into()).spawn(move || {
        let busy = Arc::new(());
        for s in door.incoming() {
            if !alive2.load(Ordering::Relaxed) {
                return;
            }
            let Ok(s) = s else { continue };
            // a phone needs a handful at once; a hundred is somebody else
            if !s.peer_addr().is_ok_and(|a| near(a.ip())) || Arc::strong_count(&busy) > 24 {
                continue;
            }
            let (word, arts, ask, busy) = (word.clone(), arts2.clone(), ask.clone(), busy.clone());
            let _ = std::thread::Builder::new().name("lamp-phone-one".into()).spawn(move || {
                let _busy = busy;
                let _ = one(s, &word, &arts, &*ask);
            });
        }
    })?;
    Ok(Remote { address, code, alive, port, arts, found: vec![] })
}
fn one(s: TcpStream, word: &str, arts: &Arts, ask: &(dyn Fn(Ask, Answer) + Send + Sync)) -> anyhow::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(4)))?;
    s.set_write_timeout(Some(Duration::from_secs(8)))?;
    let mut out = s.try_clone()?;
    let mut say = |code: &str, kind: &str, keep: &str, body: &[u8]| -> anyhow::Result<()> {
        write!(out, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: {keep}\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n", body.len())?;
        out.write_all(body)?;
        Ok(out.flush()?)
    };
    let mut lines = BufReader::new(s.take(16 << 10)).lines();
    let first = lines.next().ok_or_else(|| anyhow::anyhow!("nothing"))??;
    // the rest of what it says about itself doesn't matter
    while lines.next().is_some_and(|l| l.is_ok_and(|l| !l.is_empty())) {}
    let mut parts = first.split(' ');
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let Some(path) = path.strip_prefix('/').and_then(|p| p.strip_prefix(word)).and_then(|p| p.strip_prefix('/')) else {
        return say("404 Not Found", "text/plain", "no-store", b"");
    };
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let q = |k: &str| query.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| plain(p.1)).unwrap_or_default();
    let asked = |a: Ask| {
        let (tx, rx) = mpsc::channel();
        ask(a, tx);
        rx.recv_timeout(Duration::from_secs(12)).unwrap_or(Value::Null).to_string()
    };
    const JSON: &str = "application/json; charset=utf-8";
    match (method, path) {
        ("GET", "") => say("200 OK", "text/html; charset=utf-8", "no-store", include_bytes!("../assets/phone.html")),
        ("GET", "hand.ttf") => say("200 OK", "font/ttf", "max-age=604800", include_bytes!("../assets/fonts/GochiHand_400Regular.ttf")),
        ("GET", "icon.png") => say("200 OK", "image/png", "max-age=604800", include_bytes!("../assets/phone.png")),
        ("GET", "now") => say("200 OK", JSON, "no-store", asked(Ask::Now).as_bytes()),
        ("GET", "words") => say("200 OK", JSON, "no-store", asked(Ask::Words).as_bytes()),
        ("GET", "find") => say("200 OK", JSON, "no-store", asked(Ask::Find(q("q"))).as_bytes()),
        ("POST", p) if p.starts_with("do/") => say("200 OK", JSON, "no-store", asked(Ask::Do(p[3..].into(), q("v").parse().unwrap_or(0.), q("n"))).as_bytes()),
        ("GET", p) if p.starts_with("look/") => match desk::visual_jpeg(&p[5..]) {
            Some(b) => say("200 OK", "image/jpeg", "max-age=86400", b),
            None => say("404 Not Found", "text/plain", "no-store", b""),
        },
        ("GET", p) if p.starts_with("art/") => {
            let url = arts.lock().unwrap().get(&p[4..]).cloned();
            match url.map(|u| art::bytes(&art::sized(&u, 600))) {
                Some(Ok(b)) => {
                    let kind = match image::guess_format(&b) {
                        Ok(image::ImageFormat::Png) => "image/png",
                        Ok(image::ImageFormat::WebP) => "image/webp",
                        _ => "image/jpeg",
                    };
                    say("200 OK", kind, "max-age=86400", &b)
                }
                _ => say("404 Not Found", "text/plain", "no-store", b""),
            }
        }
        _ => say("404 Not Found", "text/plain", "no-store", b""),
    }
}
/// The address as a square code, dark on paper so any camera reads it.
fn picture(address: &str) -> anyhow::Result<Arc<gpui::RenderImage>> {
    let c = qrcode::QrCode::with_error_correction_level(address, qrcode::EcLevel::M)?;
    let (n, k, edge) = (c.width(), 8, 3);
    let side = (n + edge * 2) * k;
    let m = c.to_colors();
    let mut px = vec![0u8; side * side * 4];
    for y in 0..side {
        for x in 0..side {
            let at = |v: usize| (v / k).checked_sub(edge).filter(|v| *v < n);
            let dark = matches!((at(x), at(y)), (Some(a), Some(b)) if m[b * n + a] == qrcode::Color::Dark);
            px[(y * side + x) * 4..][..4].copy_from_slice(if dark { &[0x17, 0x14, 0x15, 255] } else { &[0xe2, 0xec, 0xf1, 255] });
        }
    }
    art::from_bgra(px, side as u32, side as u32).ok_or_else(|| anyhow::anyhow!("no picture"))
}

impl Lamp {
    pub(crate) fn use_phone(&mut self, on: bool, cx: &mut Context<Self>) {
        self.phone = None;
        self.settings.phone_on = on;
        if on {
            if self.settings.phone_word.len() < 8 {
                self.settings.phone_word = (0..2).map(|_| format!("{:08x}", rand::random::<u32>())).collect();
            }
            let tx = self.msg_tx.clone();
            match start(self.settings.phone_word.clone(), 51_227, move |a, back| {
                let _ = tx.try_send(Msg::Phone(a, back));
            }) {
                Ok(r) => self.phone = Some(r),
                Err(e) => {
                    tracing::warn!("phone remote: {e:#}");
                    self.toast(format!("the phone remote couldn't start: {e}"), cx);
                }
            }
        }
        cx.notify();
    }
    fn for_phone(&self, t: &Track) -> Value {
        use std::hash::{Hash, Hasher};
        let art = t.artwork.clone().unwrap_or_else(|| art::BLANK.into());
        let mut h = std::hash::DefaultHasher::new();
        art.hash(&mut h);
        let id = format!("{:x}", h.finish());
        if let Some(r) = &self.phone {
            let mut a = r.arts.lock().unwrap();
            if a.len() > 2000 {
                a.clear();
            }
            a.insert(id.clone(), art);
        }
        json!({ "title": t.title, "by": t.artist_line(), "art": id })
    }
    pub(crate) fn on_phone(&mut self, a: Ask, back: Answer, cx: &mut Context<Self>) {
        match a {
            Ask::Now => {}
            Ask::Words => {
                let l: Vec<Value> = match &self.lyrics {
                    Some((id, lyrics::Lyrics::Synced(l))) if self.queue.current().is_some_and(|t| &t.id == id) => l.iter().map(|l| json!([l.at, l.text])).collect(),
                    _ => vec![],
                };
                let _ = back.send(json!({ "id": self.phone_song(), "lines": l }));
                return;
            }
            Ask::Find(q) => {
                let files = self.disk.search(&q);
                let job = self.ask_search(Service::YouTubeMusic, &q);
                cx.spawn(async move |this, cx| {
                    let more = job.await.unwrap_or_default();
                    let _ = this.update(cx, |this, _| {
                        let l: Vec<Track> = files.into_iter().take(4).chain(more).take(24).collect();
                        let out: Vec<Value> = l.iter().map(|t| this.for_phone(t)).collect();
                        if let Some(r) = &mut this.phone {
                            r.found = l;
                        }
                        let _ = back.send(json!(out));
                    });
                })
                .detach();
                return;
            }
            Ask::Do(what, v, name) => {
                let found = self.phone.as_ref().and_then(|r| r.found.get(v as usize)).cloned();
                match what.as_str() {
                    "toggle" => self.toggle(cx),
                    "next" => self.next(false, cx),
                    "back" => self.previous(cx),
                    "volume" => self.set_volume(v),
                    "seek" => {
                        self.seek(v.clamp(0., self.dur.max(0.)));
                        self.tell_room();
                    }
                    "shuffle" => self.toggle_shuffle(cx),
                    "like" => {
                        if let Some(t) = self.queue.current().cloned() {
                            self.fav(&t, cx);
                        }
                    }
                    "jump" => {
                        let i = self.queue.current_index().unwrap_or(0) + v as usize;
                        if i < self.queue.len() {
                            self.queue.jump(i);
                            self.start_current(cx);
                        }
                    }
                    "play" => {
                        if let Some(t) = found {
                            self.play_one(t, cx);
                        }
                    }
                    "later" => {
                        if let Some(t) = found {
                            self.queue.play_next(t);
                        }
                    }
                    "visual" => {
                        if let Some(k) = lamp_shelf::viz::SCENES.iter().map(|s| s.0).chain(["shuffle"]).find(|k| *k == name) {
                            self.choose_visual(k);
                            self.settings.save();
                            // it takes the window to fill the screen: the next redraw does that
                            self.want_visuals = !(self.im.on && self.settings.show_vis);
                        }
                    }
                    "close" => self.leave_immersive(),
                    _ => {}
                }
                cx.notify();
            }
        }
        let _ = back.send(self.phone_now());
    }
    fn phone_song(&self) -> String {
        self.queue.current().map(|t| t.id.clone()).unwrap_or_default()
    }
    fn phone_now(&self) -> Value {
        let i = self.queue.current_index().unwrap_or(0);
        let now = self.queue.current().map(|t| self.for_phone(t));
        let next: Vec<Value> = self.queue.tracks().iter().skip(i + 1).take(30).map(|t| self.for_phone(t)).collect();
        let c = self.accent;
        json!({
            "id": self.phone_song(), "now": now, "next": next, "playing": self.playing || self.loading, "at": self.clock(), "long": self.dur, "rate": if self.playing && !self.loading { self.rate() } else { 0. },
            "volume": self.volume, "liked": self.queue.current().is_some_and(|t| self.likes(t)), "shuffled": self.shuffled, "accent": format!("#{:06x}", theme::mix(c, 0xffffff, 0.15)),
            "words": matches!(&self.lyrics, Some((id, lyrics::Lyrics::Synced(_))) if *id == self.phone_song()), "nudge": self.lyric_clock() - self.clock(),
            "visual": if self.im.on && self.settings.show_vis { self.settings.visual.as_str() } else { "" }, "visuals": lamp_shelf::viz::SCENES.iter().map(|s| s.0).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn get(port: u16, head: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(s, "{head} HTTP/1.1\r\nHost: x\r\nUser-Agent: a phone\r\n\r\n").unwrap();
        let mut b = vec![];
        s.read_to_end(&mut b).unwrap();
        String::from_utf8_lossy(&b).into_owned()
    }
    #[test]
    fn only_with_the_word_and_only_the_right_way() {
        let Ok(r) = start("secretword".into(), 0, |a, back| {
            let _ = back.send(match a {
                Ask::Now => json!({ "title": "ليل" }),
                Ask::Find(q) => json!(q),
                Ask::Do(w, v, n) => json!([w, v, n]),
                Ask::Words => json!(null),
            });
        }) else {
            return; // no network here
        };
        let p = r.port;
        assert!(get(p, "GET /secretword/").contains("<html"));
        assert!(get(p, "GET /secretword/now").ends_with("{\"title\":\"ليل\"}"));
        assert!(get(p, "GET /secretword/find?q=%D9%84%D9%8A%D9%84+a%26b").ends_with("\"ليل a&b\""));
        assert!(get(p, "POST /secretword/do/volume?v=0.5").ends_with("[\"volume\",0.5,\"\"]"));
        // a link somebody clicks can't do anything, and without the word there's nothing here at all
        assert!(get(p, "GET /secretword/do/volume?v=1").starts_with("HTTP/1.1 404"));
        assert!(get(p, "GET /").starts_with("HTTP/1.1 404"));
        assert!(get(p, "GET /wrongword/now").starts_with("HTTP/1.1 404"));
        assert!(get(p, "GET /secretword/art/../../settings.json").starts_with("HTTP/1.1 404"));
        assert_eq!(plain("100%"), "100%");
        assert!(near("192.168.1.4".parse().unwrap()) && !near("8.8.8.8".parse().unwrap()));
        drop(r);
        std::thread::sleep(Duration::from_millis(100));
        assert!(TcpStream::connect(("127.0.0.1", p)).is_err());
    }
}
