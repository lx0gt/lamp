//! Philips Hue: the show that `lamp-light` makes of a song, in your room, and on your keyboard at the same moment.
//! Talks straight to the bridge on your own network. What goes through the internet: the question where the bridge is
//! (Philips' own discovery page), and signing in with Hue, if you'd rather not press the bridge's button.

use crate::rgb;
use lamp_core::sound::Heard;
use lamp_light::{
    colour::xyb,
    ears::Ears,
    keys::keys,
    line::{Line, PORT},
    place::{around, Place, Spot},
    show::{Lit, Look, Show},
    song::Known,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// Where somebody signs in with Hue instead of pressing the button. See `signs_in`.
pub const SIGN_IN: &str = "https://midnite.club/lamp/hue";

/// A bridge lamp has a key to.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bridge {
    /// its address, with ports of its own only for something that pretends to be one: "127.0.0.1:8443:2100"
    pub ip: String,
    /// its number: how lamp knows it again at another address
    pub id: String,
    /// lamp's name for itself there, and the key that goes with it. Without one (from before), the lamps only follow
    /// slowly
    pub user: String,
    pub secret: String,
    /// what the bridge calls lamp when it streams
    pub app: String,
    /// which of your entertainment areas
    pub area: String,
}

pub enum Cmd {
    Link(Option<Bridge>),
    /// how bright it gets at most, 0..1
    Bright(f32),
    Song(Box<Known>),
    /// where in the song it will be at that moment, how fast it goes, and whether it does
    Clock(f32, f32, bool, Instant),
    Heard(Box<Heard>, f32),
}
/// What the thread has to say.
pub enum Note {
    /// for whoever just connected it
    Say(String),
    /// the bridge as it is now: it moved, or an area was picked
    Is(Bridge),
    /// the areas there are: id and name
    Areas(Vec<(String, String)>),
}

/// The bulbs take this much longer than a keyboard.
const AIR: f32 = 0.060;
const TICK: Duration = Duration::from_millis(20);

fn split(ip: &str) -> (&str, u16, u16) {
    let mut p = ip.trim().split(':');
    (p.next().unwrap_or_default(), p.next().and_then(|p| p.parse().ok()).unwrap_or(443), p.next().and_then(|p| p.parse().ok()).unwrap_or(PORT))
}
/// The bridge signs its own certificate, so it can't be checked the usual way. That's only accepted for addresses inside
/// your home network, never for anything on the internet.
fn agent(ip: &str) -> anyhow::Result<ureq::Agent> {
    let addr: IpAddr = split(ip).0.parse().map_err(|_| anyhow::anyhow!("that isn't an address like 192.168.1.20"))?;
    let home = matches!(addr, IpAddr::V4(a) if a.is_private() || a.is_link_local() || a.is_loopback());
    anyhow::ensure!(home, "the bridge has to be on your own network");
    Ok(ureq::Agent::config_builder()
        .tls_config(ureq::tls::TlsConfig::builder().disable_verification(true).build())
        .timeout_global(Some(Duration::from_secs(4)))
        .http_status_as_error(false)
        .build()
        .into())
}

// ---------- finding it ----------

/// Ask the network itself: bridges answer to "_hue._tcp". Every address that did, the quickest first.
fn shout(secs: f32) -> Vec<String> {
    let mut q = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for part in ["_hue", "_tcp", "local"] {
        q.push(part.len() as u8);
        q.extend(part.as_bytes());
    }
    // a pointer, please, and straight back to whoever asked
    q.extend([0, 0, 12, 0x80, 1]);
    let Ok(s) = UdpSocket::bind("0.0.0.0:0") else { return vec![] };
    let _ = (s.set_read_timeout(Some(Duration::from_millis(250))), s.set_multicast_ttl_v4(2));
    let (from, mut b, mut out) = (Instant::now(), [0u8; 2048], vec![]);
    let mut asked = 0;
    while from.elapsed().as_secs_f32() < secs {
        if from.elapsed().as_secs_f32() >= asked as f32 {
            asked += 1;
            let _ = s.send_to(&q, SocketAddr::from((Ipv4Addr::new(224, 0, 0, 251), 5353)));
        }
        if let Ok((n, who)) = s.recv_from(&mut b) {
            let ip = who.ip().to_string();
            if b[..n].windows(4).any(|w| w == b"_hue") && agent(&ip).is_ok() && !out.contains(&ip) {
                out.push(ip);
            }
        } else if !out.is_empty() {
            break;
        }
    }
    out
}
/// Bridges on this network: the network's own answer and Philips' list, whichever comes.
fn look() -> Vec<String> {
    let list = std::thread::spawn(|| -> anyhow::Result<Vec<String>> {
        let r = ureq::get("https://discovery.meethue.com/").config().timeout_global(Some(Duration::from_secs(5))).build().call()?.into_body().read_to_string()?;
        Ok(serde_json::from_str::<Value>(&r)?.as_array().into_iter().flatten().filter_map(|b| b["internalipaddress"].as_str()).filter(|ip| agent(ip).is_ok()).map(String::from).collect())
    });
    let mut all = shout(3.);
    if all.is_empty() {
        all = list.join().ok().and_then(Result::ok).unwrap_or_default();
    }
    all
}
fn ask(ip: &str, http: &ureq::Agent, how: &str, path: &str, user: &str, body: Option<Value>) -> anyhow::Result<(u16, Value, Option<String>)> {
    let (host, port, _) = split(ip);
    let u = format!("https://{host}:{port}{path}");
    let gone = |_| anyhow::anyhow!("can't reach the bridge");
    let mut r = match (how, body) {
        ("GET", _) => http.get(u).header("hue-application-key", user).call().map_err(gone)?,
        (how, body) => {
            let r = if how == "PUT" { http.put(u) } else { http.post(u) };
            r.header("hue-application-key", user).header("content-type", "application/json").send(body.unwrap_or_default().to_string()).map_err(gone)?
        }
    };
    let app = r.headers().get("hue-application-id").and_then(|v| v.to_str().ok()).map(String::from);
    Ok((r.status().as_u16(), serde_json::from_str(&r.body_mut().read_to_string()?).unwrap_or(Value::Null), app))
}
/// Its number, which anyone may ask for.
fn number(ip: &str) -> Option<String> {
    let http = agent(ip).ok()?;
    ask(ip, &http, "GET", "/api/0/config", "", None).ok()?.1["bridgeid"].as_str().map(|s| s.to_lowercase())
}

/// Where pairing is, for the button.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pair {
    Looking,
    /// somebody has to press the button now, or sign in
    Press,
}
/// Finds the bridge (unless `ip` says where it is) and waits until its button is pressed. `at`: how far that is.
pub fn pair(ip: &str, stop: &AtomicBool, at: impl Fn(Pair)) -> anyhow::Result<Bridge> {
    at(Pair::Looking);
    let ip = if ip.trim().is_empty() { look().into_iter().next().ok_or_else(|| anyhow::anyhow!("no Hue bridge found on this network"))? } else { ip.trim().to_string() };
    let http = agent(&ip)?;
    at(Pair::Press);
    let from = Instant::now();
    while from.elapsed() < Duration::from_secs(300) {
        anyhow::ensure!(!stop.load(Ordering::Relaxed), "");
        let (_, v, _) = ask(&ip, &http, "POST", "/api", "", Some(json!({ "devicetype": "midnite lamp#pc", "generateclientkey": true })))?;
        if let Some(user) = v[0]["success"]["username"].as_str() {
            let app = ask(&ip, &http, "GET", "/auth/v1", user, None).ok().and_then(|a| a.2);
            return Ok(Bridge {
                id: number(&ip).unwrap_or_default(),
                user: user.into(),
                secret: v[0]["success"]["clientkey"].as_str().unwrap_or_default().into(),
                // (older ones go by the same name for both)
                app: app.unwrap_or_else(|| user.into()),
                area: String::new(),
                ip,
            });
        }
        anyhow::ensure!(v[0]["error"]["type"].as_i64() == Some(101), "{}", v[0]["error"]["description"].as_str().unwrap_or("the bridge said no"));
        std::thread::sleep(Duration::from_secs(1));
    }
    anyhow::bail!("nobody pressed the button")
}
/// Can people sign in with Hue already? (It needs lamp to be registered there, and midnite's server to know.)
pub fn signs_in() -> bool {
    let get = || -> anyhow::Result<bool> {
        let r = ureq::get(format!("{SIGN_IN}/ready")).config().timeout_global(Some(Duration::from_secs(5))).build().call()?.into_body().read_to_string()?;
        Ok(serde_json::from_str::<Value>(&r)?["ready"] == true)
    };
    get().unwrap_or(false)
}

// ---------- the lamps ----------

/// How the show gets to them.
enum Way {
    /// fifty times a second, all at once
    Line(Box<Line>),
    /// one after the other, ten a second between them: no area, or a key from before
    Slow { lights: Vec<String>, sent: Vec<Lit>, next: Instant },
}
struct Open {
    way: Way,
    place: Place,
    bridge: Bridge,
    areas: Vec<(String, String)>,
}

fn data(b: &Bridge, http: &ureq::Agent, what: &str) -> anyhow::Result<Vec<Value>> {
    let (code, v, _) = ask(&b.ip, http, "GET", &format!("/clip/v2/resource/{what}"), &b.user, None)?;
    anyhow::ensure!(code != 403 && code != 401, "connect the bridge again");
    anyhow::ensure!(code == 200, "the bridge said no ({code})");
    Ok(v["data"].as_array().cloned().unwrap_or_default())
}
/// Its lamps, and a way to them. Looks for the bridge again if it isn't where it was.
fn open(mut b: Bridge) -> anyhow::Result<Open> {
    let mut http = agent(&b.ip)?;
    let services = match data(&b, &http, "entertainment") {
        Ok(s) => s,
        Err(e) if e.to_string().contains("reach") && !b.id.is_empty() => {
            // the router gave it another address: it's the one with the same number
            let ip = look().into_iter().find(|ip| *ip != b.ip && number(ip).as_deref() == Some(&b.id)).ok_or(e)?;
            tracing::info!("the Hue bridge moved");
            b.ip = ip;
            http = agent(&b.ip)?;
            data(&b, &http, "entertainment")?
        }
        Err(e) => return Err(e),
    };
    if b.id.is_empty() {
        b.id = number(&b.ip).unwrap_or_default();
    }
    if !b.secret.is_empty() {
        match stream(&mut b, &http, &services) {
            Ok((way, place, areas)) => return Ok(Open { way, place, bridge: b, areas }),
            Err(e) => tracing::warn!("no stream to the Hue bridge, one lamp at a time then: {e:#}"),
        }
    }
    // only lamps that are on: lamp never switches one on that you turned off
    let lights: Vec<String> = data(&b, &http, "light")?.iter().filter(|l| l["on"]["on"] == true).filter_map(|l| Some(l["id"].as_str()?.to_string())).take(12).collect();
    anyhow::ensure!(!lights.is_empty(), "no lights are switched on right now");
    let n = lights.len();
    let spots: Vec<Spot> = (0..n).map(|i| { let (x, y) = around((i as f32 + 0.5) / n as f32); Spot { id: i as u8, x, y, strip: false } }).collect();
    Ok(Open { way: Way::Slow { sent: vec![Lit::default(); n], lights, next: Instant::now() }, place: Place::new(&spots), bridge: b, areas: vec![] })
}
type Streaming = (Way, Place, Vec<(String, String)>);
fn stream(b: &mut Bridge, http: &ureq::Agent, services: &[Value]) -> anyhow::Result<Streaming> {
    // (pieces of a strip count one by one)
    let pieces: HashMap<&str, usize> = services.iter().filter(|s| s["renderer"] != false).filter_map(|s| Some((s["id"].as_str()?, s["segments"]["segments"].as_array().map_or(1, |a| a.len().max(1))))).collect();
    anyhow::ensure!(!pieces.is_empty(), "none of the lights can follow that fast");
    let mut areas = data(b, http, "entertainment_configuration")?;
    if areas.is_empty() {
        // none yet: one of its own, with everything in it
        let n = pieces.len().min(10);
        let places: Vec<Value> = pieces.iter().take(10).enumerate().map(|(i, (id, k))| {
            let (x, y) = around((i as f32 + 0.5) / n as f32);
            let at = if *k > 1 { json!([{ "x": -1., "y": 1., "z": 1. }, { "x": 1., "y": 1., "z": 1. }]) } else { json!([{ "x": x * 0.6, "y": -y * 0.6, "z": 1. }]) };
            json!({ "service": { "rid": id, "rtype": "entertainment" }, "positions": at })
        }).collect();
        let body = json!({ "type": "entertainment_configuration", "metadata": { "name": "lamp" }, "configuration_type": "music", "locations": { "service_locations": places } });
        let (code, v, _) = ask(&b.ip, http, "POST", "/clip/v2/resource/entertainment_configuration", &b.user, Some(body))?;
        anyhow::ensure!((200..300).contains(&code), "{}", v["errors"][0]["description"].as_str().unwrap_or("the bridge wouldn't make an area"));
        areas = data(b, http, "entertainment_configuration")?;
    }
    let size = |a: &Value| a["channels"].as_array().map_or(0, Vec::len);
    // the one with the most lamps is the one people mean
    let area = areas.iter().find(|a| a["id"] == b.area.as_str()).or_else(|| areas.iter().max_by_key(|a| size(a))).cloned().ok_or_else(|| anyhow::anyhow!("no area"))?;
    b.area = area["id"].as_str().unwrap_or_default().into();
    let spots: Vec<Spot> = area["channels"].as_array().into_iter().flatten().filter_map(|c| {
        let light = c["members"][0]["service"]["rid"].as_str().unwrap_or_default();
        // Hue counts from the back of the room to the front; here far away is up
        Some(Spot { id: c["channel_id"].as_u64()? as u8, x: c["position"]["x"].as_f64()? as f32, y: -c["position"]["y"].as_f64()? as f32, strip: pieces.get(light).is_some_and(|k| *k > 1) })
    }).collect();
    anyhow::ensure!(!spots.is_empty(), "that area has no lights in it");
    listen(b, http, true)?;
    let (host, _, port) = split(&b.ip);
    let line = Line::open(host.parse()?, port, &b.app, &b.secret, &b.area).inspect_err(|_| { let _ = listen(b, http, false); })?;
    let named = areas.iter().filter_map(|a| Some((a["id"].as_str()?.to_string(), a["metadata"]["name"].as_str().or(a["name"].as_str()).unwrap_or("area").to_string()))).collect();
    Ok((Way::Line(Box::new(line)), Place::new(&spots), named))
}
/// Tells the bridge to listen to lamp, or to put the lights back the way they were.
fn listen(b: &Bridge, http: &ureq::Agent, on: bool) -> anyhow::Result<()> {
    let (code, v, _) = ask(&b.ip, http, "PUT", &format!("/clip/v2/resource/entertainment_configuration/{}", b.area), &b.user, Some(json!({ "action": if on { "start" } else { "stop" } })))?;
    anyhow::ensure!((200..300).contains(&code), "{}", v["errors"][0]["description"].as_str().unwrap_or("the bridge said no"));
    Ok(())
}
impl Way {
    fn show(&mut self, b: &Bridge, place: &Place, lit: &[Lit]) -> bool {
        match self {
            Way::Line(l) => l.show(place, lit).is_ok() && !l.over(),
            Way::Slow { lights, sent, next } => {
                if Instant::now() < *next {
                    return true;
                }
                *next = Instant::now() + Duration::from_millis(100);
                // the one that's furthest from what it should be
                let far = |i: usize| (lit[i].lev - sent[i].lev).abs() + lit[i].lev * (0..3).map(|k| (lit[i].col[k] - sent[i].col[k]).abs()).sum::<f32>() * 0.3;
                let Some(i) = (0..lights.len().min(lit.len())).max_by(|a, b| far(*a).total_cmp(&far(*b))).filter(|i| far(*i) > 0.04) else { return true };
                sent[i] = lit[i];
                let [x, y, _] = xyb(lit[i].col, 1.).map(|v| v as f32 / 65535.);
                let body = json!({ "dimming": { "brightness": (lit[i].lev * 100.).clamp(1., 100.) }, "color": { "xy": { "x": x, "y": y } }, "dynamics": { "duration": 120 } });
                let Ok(http) = agent(&b.ip) else { return false };
                ask(&b.ip, &http, "PUT", &format!("/clip/v2/resource/light/{}", lights[i]), &b.user, Some(body)).is_ok()
            }
        }
    }
    fn close(self, b: &Bridge) {
        if let (Way::Line(_), Ok(http)) = (self, agent(&b.ip)) {
            let _ = listen(b, &http, false);
        }
    }
}

/// `keys_to`: whoever lights the keyboard.
pub fn start(keys_to: mpsc::Sender<rgb::Cmd>, say: impl Fn(Note) + Send + 'static) -> mpsc::Sender<Cmd> {
    let (tx, rx) = mpsc::channel::<Cmd>();
    let _ = std::thread::Builder::new().name("lamp-hue".into()).spawn(move || run(rx, keys_to, say));
    tx
}
fn run(rx: mpsc::Receiver<Cmd>, keys_to: mpsc::Sender<rgb::Cmd>, say: impl Fn(Note)) {
    let mut show = Show::new(Place::five(0));
    show.look = Look::default();
    let mut bridge: Option<Bridge> = None;
    let mut way: Option<Way> = None;
    let mut opening: Option<mpsc::Receiver<anyhow::Result<Open>>> = None;
    // it was only just connected: say how it went. Otherwise nobody's told that they aren't home
    let (mut fresh, mut again) = (false, Instant::now());
    let mut ears: Option<Ears> = None;
    // where the song is: when that was, and how fast it goes
    let (mut t, mut set, mut rate, mut playing) = (0f32, Instant::now(), 1f32, false);
    let (mut still, mut last) = (Instant::now(), Instant::now());
    let mut late: VecDeque<Vec<Lit>> = VecDeque::new();
    let mut n = 0u32;
    loop {
        // nothing plays, and it's been like that for a while: the lights are yours again
        let live = bridge.is_some() && (playing || still.elapsed() < Duration::from_secs(20));
        if !live {
            if let (Some(w), Some(b)) = (way.take(), &bridge) {
                w.close(b);
            }
            late.clear();
        }
        let first = if live { rx.recv_timeout((last + TICK).saturating_duration_since(Instant::now())).map_err(|e| e == mpsc::RecvTimeoutError::Disconnected) } else { rx.recv().map_err(|_| true) };
        if matches!(first, Err(true)) {
            if let (Some(w), Some(b)) = (way.take(), &bridge) {
                w.close(b);
            }
            return; // lamp closed
        }
        for c in first.into_iter().chain(rx.try_iter()) {
            match c {
                Cmd::Link(b) => {
                    if b != bridge {
                        if let (Some(w), Some(b)) = (way.take(), &bridge) {
                            w.close(b);
                        }
                        (fresh, again, opening) = (b.is_some(), Instant::now(), None);
                        still = Instant::now();
                        bridge = b;
                    }
                }
                Cmd::Bright(b) => show.look.bright = b.clamp(0.1, 1.),
                Cmd::Song(k) => show.play(Arc::new(k.work_out())),
                Cmd::Clock(at, r, p, when) => {
                    if playing && !p {
                        still = Instant::now();
                    }
                    let now = t + if playing { set.elapsed().as_secs_f32() * rate } else { 0. };
                    let said = at + if p { (Instant::now().saturating_duration_since(when).as_secs_f32() - when.saturating_duration_since(Instant::now()).as_secs_f32()) * r } else { 0. };
                    // small differences are evened out, a jump is a jump
                    t = if (said - now).abs() > 0.3 || playing != p { said } else { now + (said - now) * 0.2 };
                    (set, rate, playing) = (Instant::now(), r, p);
                }
                Cmd::Heard(h, at) => ears.get_or_insert_with(Ears::default).hear(at, &h.spec),
            }
        }
        if !live || last.elapsed() < TICK {
            continue;
        }
        let dt = last.elapsed().as_secs_f32().min(0.2);
        last = Instant::now();
        let Some(b) = bridge.clone() else { continue };
        // the line, made somewhere else: a bridge that isn't there takes its time
        if way.is_none() && opening.is_none() && again <= Instant::now() && playing {
            let (tx, rx) = mpsc::channel();
            let b = b.clone();
            std::thread::spawn(move || drop(tx.send(open(b))));
            opening = Some(rx);
        }
        if let Some(r) = opening.as_ref().and_then(|o| o.try_recv().ok()) {
            opening = None;
            match r {
                Ok(o) => {
                    let n = o.place.lamps.len();
                    show.room(o.place);
                    if o.bridge != b {
                        say(Note::Is(o.bridge.clone()));
                    }
                    say(Note::Areas(o.areas));
                    (bridge, way) = (Some(o.bridge), Some(o.way));
                    if std::mem::take(&mut fresh) {
                        say(Note::Say(format!("Hue: {n} light{} on", if n == 1 { "" } else { "s" })));
                    }
                }
                Err(e) => {
                    tracing::info!("Hue: {e:#}");
                    if std::mem::take(&mut fresh) {
                        say(Note::Say(format!("Hue: {e}")));
                    }
                    again = Instant::now() + Duration::from_secs(40);
                }
            }
        }
        let now = t + if playing { set.elapsed().as_secs_f32() * rate } else { 0. };
        show.step(now + AIR, dt, playing, ears.as_ref());
        let lit = show.lit().to_vec();
        if let (Some(w), Some(b)) = (&mut way, &bridge) {
            if !w.show(b, &show.place, &lit) {
                // somebody else took the lights, or the bridge is gone
                tracing::info!("the Hue bridge hung up");
                (way, again) = (None, Instant::now() + Duration::from_secs(60));
            }
        }
        // the keys get there sooner, so they wait for the bulbs
        late.push_back(lit);
        let wait = if way.is_some() { (AIR / dt.max(0.01)).round() as usize } else { 0 };
        while late.len() > wait + 1 {
            late.pop_front();
        }
        n = n.wrapping_add(1);
        if n % 2 == 0 && way.is_some() {
            if let Some(l) = late.front().filter(|l| l.len() == show.place.lamps.len()) {
                let _ = keys_to.send(rgb::Cmd::Room(Box::new(keys(&show.place, l))));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lamp_light::song::About;
    #[test]
    fn only_talks_to_the_home_network() {
        assert!(agent("192.168.1.20").is_ok() && agent("10.0.0.4").is_ok() && agent("127.0.0.1:8443:2100").is_ok());
        assert!(agent("8.8.8.8").is_err() && agent("example.com").is_err() && agent("").is_err());
        assert_eq!(split("127.0.0.1:8443:2101"), ("127.0.0.1", 8443, 2101));
        assert_eq!(split(" 192.168.1.20 "), ("192.168.1.20", 443, 2100));
    }
    /// With something that pretends to be a bridge (phone/tools/pretend.py): PRETEND=127.0.0.1:8443:2100
    #[test]
    fn a_whole_evening() {
        let Ok(ip) = std::env::var("PRETEND") else { return };
        let b = pair(&ip, &AtomicBool::new(false), |p| println!("{p:?}")).unwrap();
        assert!(!b.secret.is_empty() && b.app != b.user);
        let (to, keys) = mpsc::channel();
        let (say, said) = mpsc::channel();
        let hue = start(to, move |n| drop(say.send(n)));
        hue.send(Cmd::Link(Some(b))).unwrap();
        hue.send(Cmd::Song(Box::new(Known::new(About { title: "x".into(), key: "x".into(), genre: "Dance".into(), seconds: 200., cover: vec![0xff2040, 0x2040ff], ..Default::default() })))).unwrap();
        hue.send(Cmd::Clock(60., 1., true, Instant::now())).unwrap();
        std::thread::sleep(Duration::from_secs(5));
        let frames: Vec<_> = keys.try_iter().collect();
        assert!(frames.len() > 60, "{}", frames.len());
        let lit = frames.iter().filter(|f| matches!(f, rgb::Cmd::Room(f) if f.keys.iter().any(|k| k.iter().any(|v| *v > 90)))).count();
        assert!(lit > 3, "{lit}");
        let said: Vec<Note> = said.try_iter().collect();
        assert!(said.iter().any(|n| matches!(n, Note::Say(s) if s == "Hue: 12 lights on")));
        assert!(said.iter().any(|n| matches!(n, Note::Areas(a) if a[0].1 == "Bedroom")) && said.iter().any(|n| matches!(n, Note::Is(b) if !b.area.is_empty())));
        hue.send(Cmd::Link(None)).unwrap();
        std::thread::sleep(Duration::from_millis(600));
    }
}
