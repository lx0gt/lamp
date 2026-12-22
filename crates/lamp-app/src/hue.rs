//! Philips Hue lights that follow the music: they take the cover's colours and lift a little on the beat.
//! Talks straight to the Hue bridge on your own network (its v2 API); nothing goes through the internet except the
//! optional "find my bridge" lookup on Philips' own discovery page.

use serde_json::{json, Value};
use std::net::IpAddr;
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub enum Cmd {
    /// bridge address and key; empty = off
    Link(String, String),
    Colours([u32; 3]),
    Beat(f32),
    /// music stopped or started
    Playing(bool),
    Off,
}

/// The bridge signs its own certificate, so it can't be checked the usual way. That's only accepted for addresses
/// inside your home network, never for anything on the internet.
fn agent(ip: &str) -> anyhow::Result<ureq::Agent> {
    let addr: IpAddr = ip.trim().parse().map_err(|_| anyhow::anyhow!("that isn't an address like 192.168.1.20"))?;
    let home = match addr {
        IpAddr::V4(a) => a.is_private() || a.is_link_local(),
        IpAddr::V6(_) => false,
    };
    anyhow::ensure!(home, "the bridge has to be on your own network (192.168…, 10… or 172.16…)");
    Ok(ureq::Agent::config_builder()
        .tls_config(ureq::tls::TlsConfig::builder().disable_verification(true).build())
        .timeout_global(Some(Duration::from_secs(4)))
        .build()
        .into())
}

/// Ask Philips which bridges are on this network.
pub fn find() -> anyhow::Result<String> {
    let v: Value = serde_json::from_str(&ureq::get("https://discovery.meethue.com/").call()?.into_body().read_to_string()?)?;
    let ip = v[0]["internalipaddress"].as_str().ok_or_else(|| anyhow::anyhow!("no Hue bridge found on this network"))?;
    agent(ip)?;
    Ok(ip.to_string())
}

/// Press the button on the bridge first. Returns the key lamp uses from then on.
pub fn pair(ip: &str) -> anyhow::Result<String> {
    let body = agent(ip)?
        .post(format!("https://{}/api", ip.trim()))
        .send(json!({ "devicetype": "midnite lamp#pc", "generateclientkey": true }).to_string())?
        .into_body()
        .read_to_string()?;
    let v: Value = serde_json::from_str(&body)?;
    if let Some(k) = v[0]["success"]["username"].as_str() {
        return Ok(k.to_string());
    }
    anyhow::bail!(match v[0]["error"]["type"].as_i64() {
        Some(101) => "press the round button on the bridge, then try again within 30 seconds".to_string(),
        _ => v[0]["error"]["description"].as_str().unwrap_or("the bridge said no").to_string(),
    })
}

/// sRGB to the CIE xy Hue lights speak.
fn xy(c: u32) -> (f64, f64) {
    let f = |s: u32| {
        let v = ((c >> s) & 0xff) as f64 / 255.;
        if v > 0.04045 { ((v + 0.055) / 1.055).powf(2.4) } else { v / 12.92 }
    };
    let (r, g, b) = (f(16), f(8), f(0));
    let x = r * 0.4124 + g * 0.3576 + b * 0.1805;
    let y = r * 0.2126 + g * 0.7152 + b * 0.0722;
    let z = r * 0.0193 + g * 0.1192 + b * 0.9505;
    let s = x + y + z;
    if s < 1e-6 { (0.3127, 0.3290) } else { (x / s, y / s) }
}

struct Link {
    http: ureq::Agent,
    ip: String,
    key: String,
    lights: Vec<(String, bool)>, // id, has colour
}

impl Link {
    fn open(ip: &str, key: &str) -> anyhow::Result<Self> {
        let http = agent(ip)?;
        let body = http.get(format!("https://{ip}/clip/v2/resource/light")).header("hue-application-key", key).call()?.into_body().read_to_string()?;
        let v: Value = serde_json::from_str(&body)?;
        // only lights that are on: lamp never switches on a light you turned off
        let lights = v["data"].as_array().map(|a| a.iter().filter(|l| l["on"]["on"] == true).filter_map(|l| Some((l["id"].as_str()?.to_string(), l.get("color").is_some()))).collect()).unwrap_or_default();
        Ok(Self { http, ip: ip.into(), key: key.into(), lights })
    }
    fn set(&self, i: usize, colour: Option<u32>, bright: f32, ms: u64) {
        let Some((id, can)) = self.lights.get(i) else { return };
        let mut b = json!({ "dimming": { "brightness": bright.clamp(1., 100.) }, "dynamics": { "duration": ms } });
        if let (Some(c), true) = (colour, can) {
            let (x, y) = xy(c);
            b["color"] = json!({ "xy": { "x": x, "y": y } });
        }
        let _ = self.http.put(format!("https://{}/clip/v2/resource/light/{id}", self.ip)).header("hue-application-key", &self.key).send(b.to_string());
    }
}

/// `say` reports problems and good news in a line.
pub fn start(say: impl Fn(String) + Send + 'static) -> mpsc::Sender<Cmd> {
    let (tx, rx) = mpsc::channel::<Cmd>();
    let _ = std::thread::Builder::new().name("lamp-hue".into()).spawn(move || {
        let mut link: Option<Link> = None;
        let mut pal = [0xffb86bu32; 3];
        let mut last_beat = Instant::now();
        let mut n = 0usize;
        while let Ok(first) = rx.recv() {
            // the bridge takes about ten changes a second: skip anything that has gone stale while waiting
            let mut batch = vec![first];
            batch.extend(rx.try_iter());
            let mut beat = None;
            let mut colours = false;
            for c in batch {
                match c {
                    Cmd::Link(ip, key) => {
                        link = None;
                        if !ip.is_empty() && !key.is_empty() {
                            match Link::open(&ip, &key) {
                                Ok(l) if l.lights.is_empty() => say("Hue: no lights are switched on right now.".into()),
                                Ok(l) => {
                                    say(format!("Hue: {} light{} following the music.", l.lights.len(), if l.lights.len() == 1 { " is" } else { "s are" }));
                                    link = Some(l);
                                    colours = true;
                                }
                                Err(e) => say(format!("Hue: {e}")),
                            }
                        }
                    }
                    Cmd::Colours(p) => {
                        colours |= p != pal;
                        pal = p;
                    }
                    Cmd::Beat(e) => beat = Some(e),
                    Cmd::Playing(p) => {
                        if let (false, Some(l)) = (p, &link) {
                            for i in 0..l.lights.len() {
                                l.set(i, None, 35., 1800);
                            }
                        }
                    }
                    Cmd::Off => link = None,
                }
            }
            let Some(l) = &link else { continue };
            if colours {
                for i in 0..l.lights.len().min(12) {
                    l.set(i, Some(pal[i % 3]), 62., 1100);
                    std::thread::sleep(Duration::from_millis(40));
                }
            } else if let Some(e) = beat {
                if last_beat.elapsed() > Duration::from_millis(260) {
                    last_beat = Instant::now();
                    // one light per beat, in turn: gentle on the bridge and nicer to look at than all of them flashing
                    n = (n + 1) % l.lights.len();
                    l.set(n, None, 70. + 30. * e, 60);
                    std::thread::sleep(Duration::from_millis(110));
                    l.set(n, None, 52., 420);
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_talks_to_the_home_network() {
        assert!(agent("192.168.1.20").is_ok());
        assert!(agent("10.0.0.4").is_ok());
        assert!(agent("8.8.8.8").is_err());
        assert!(agent("example.com").is_err());
    }
    #[test]
    fn colours() {
        let (x, y) = xy(0xffffff);
        assert!((x - 0.3127).abs() < 0.002 && (y - 0.3290).abs() < 0.002);
        assert!(xy(0xff0000).0 > 0.6);
    }
}
