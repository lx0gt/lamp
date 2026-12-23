//! The second way to play Spotify: Spotify's own headless player (Soloist), for accounts that Spotify won't give song
//! keys to any other way. It runs hidden as a child of lamp and takes orders over a socket on this PC only.
//!
//! lamp downloads it straight from Spotify (it may not be passed on), and each listener needs their own key for it. The
//! key goes in over stdin and is kept by Soloist itself; lamp never stores or logs it.

use crate::Event;
use anyhow::{anyhow, bail, Context};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{mpsc, Notify};
use tokio_tungstenite::tungstenite::Message;

/// Where the listener makes their key.
pub const KEY_PAGE: &str = "https://developer.spotify.com/dashboard/soloist";
/// What it's called in Spotify's list of devices.
pub const DEVICE: &str = "lamp";
const EXPIRED: i32 = 10;

fn build() -> Option<&'static str> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", _) => "soloist_release_windows_x86_64.zip",
        ("macos", "aarch64") => "soloist_release_osx_arm64.tar.gz",
        ("linux", "x86_64") => "soloist_release_x86_64.tar.gz",
        _ => return None,
    })
}
fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64() * 1000.
}
fn id_of(uri: &str) -> &str {
    uri.strip_prefix("spotify:track:").unwrap_or_default()
}

/// What Soloist is doing, as far as it has said.
#[derive(Default, Debug)]
struct Play {
    in_: bool,
    /// the song lamp asked for
    want: String,
    /// what it was on when lamp asked: until that changes, its news is about the song before
    before: String,
    /// the id Spotify plays it under here (it swaps in the copy for your country)
    real: Option<String>,
    item: String,
    status: String,
    pos: (f64, f64, f64),
    dur: f64,
    /// what lamp plays after this, and whether it has been queued yet
    next: Option<String>,
    queued: bool,
    /// it's already on lamp's next song
    carried: Option<String>,
    /// the last thing told to lamp, so nothing is said twice
    told: Option<(bool, i64)>,
}

/// What to do about a piece of news.
#[derive(Default, Debug, PartialEq)]
struct Then {
    say: Vec<Say>,
    pause: bool,
}
#[derive(Debug, PartialEq, Clone)]
enum Say {
    Playing(String, u32),
    Paused(String, u32),
    Ended(String),
}

impl Play {
    fn at(&self) -> f64 {
        let (p, t, speed) = self.pos;
        (p + (now_ms() - t).clamp(0., 6e5) * speed).max(0.)
    }
    fn ask(&mut self, id: &str) {
        *self = Play { in_: self.in_, want: id.into(), before: self.item.clone(), item: self.item.clone(), status: std::mem::take(&mut self.status), ..Default::default() };
    }

    fn hear(&mut self, v: &Value) -> Then {
        let mut then = Then::default();
        if let Some(b) = v["logged_in"].as_bool() {
            self.in_ = b;
        }
        if let Some(u) = v["item"]["uri"].as_str().filter(|_| matches!(v["type"].as_str(), Some("playback_state" | "track_changed"))) {
            self.item = id_of(u).to_string();
            if let Some(d) = v["item"]["decorations"]["playback"]["duration_ms"].as_f64() {
                self.dur = d;
            }
        }
        if let Some(s) = v["status"].as_str() {
            self.status = s.into();
        }
        let p = &v["position"];
        if let (Some(a), Some(b)) = (p["position_ms"].as_f64(), p["timestamp_ms"].as_f64()) {
            self.pos = (a, b, p["speed"].as_f64().unwrap_or(0.));
        }
        if self.want.is_empty() {
            return then;
        }
        if self.real.is_none() {
            // the first song it turns to after being asked is lamp's
            if self.item == self.want || (!self.item.is_empty() && self.item != self.before) {
                self.real = Some(self.item.clone());
            } else {
                return then;
            }
        }
        if self.real.as_deref() != Some(&self.item) {
            if self.item.is_empty() && self.status != "idle" {
                return then;
            }
            // it moved on: that's the end of lamp's song
            then.say.push(Say::Ended(self.want.clone()));
            let next = self.next.take();
            if self.queued && next.is_some() && !self.item.is_empty() {
                self.carried = next;
            } else {
                then.pause = self.status != "idle";
            }
            self.want.clear();
            return then;
        }
        match self.status.as_str() {
            "idle" if self.told.is_some() => {
                then.say.push(Say::Ended(self.want.clone()));
                self.want.clear();
            }
            s @ ("playing" | "paused") => {
                let on = s == "playing";
                // a jump of more than a moment, or a change of state, is worth telling
                let start = (self.pos.0 - self.pos.1 * self.pos.2) as i64;
                if self.told.is_none_or(|(o, s)| o != on || (s - start).abs() > 400) {
                    self.told = Some((on, start));
                    let at = self.at() as u32;
                    then.say.push(if on { Say::Playing(self.want.clone(), at) } else { Say::Paused(self.want.clone(), at) });
                }
            }
            _ => {}
        }
        then
    }
}

struct Run {
    tx: mpsc::UnboundedSender<Value>,
    // killed with lamp, however lamp ends
    _child: tokio::process::Child,
    #[cfg(windows)]
    _job: job::Job,
}

pub struct Soloist {
    dir: PathBuf,
    run: tokio::sync::Mutex<Option<Run>>,
    play: Arc<Mutex<Play>>,
    changed: Arc<Notify>,
    /// it said so in its log: nothing on the socket does
    bad_key: Arc<AtomicBool>,
    on_event: Arc<dyn Fn(Event) + Send + Sync>,
}

impl Soloist {
    pub fn new(dir: &Path, on_event: Arc<dyn Fn(Event) + Send + Sync>) -> Self {
        Self { dir: dir.join("player"), run: Default::default(), play: Default::default(), changed: Default::default(), bad_key: Default::default(), on_event }
    }
    fn exe(&self) -> PathBuf {
        self.dir.join(if cfg!(windows) { "soloist.exe" } else { "soloist" })
    }
    fn data(&self) -> PathBuf {
        self.dir.join("data")
    }
    /// Can this PC run it at all?
    pub fn fits() -> bool {
        build().is_some()
    }
    pub fn has_key(&self) -> bool {
        self.data().join("credentials").join("api_key").is_file()
    }
    pub fn key_refused(&self) -> bool {
        self.bad_key.load(Ordering::Relaxed)
    }
    pub fn signed_in(&self) -> bool {
        self.play.lock().unwrap().in_
    }
    fn command(&self) -> Command {
        let mut c = Command::new(self.exe());
        #[cfg(windows)]
        c.creation_flags(0x0800_0000); // no console window
        c.current_dir(&self.dir).kill_on_drop(true);
        c
    }

    /// Get the newest build from Spotify. They stop working 90 days after they're made.
    async fn download(&self) -> anyhow::Result<()> {
        let name = build().ok_or_else(|| anyhow!("no player for this computer"))?;
        std::fs::create_dir_all(&self.dir)?;
        let (dir, fresh) = (self.dir.clone(), self.dir.join("new"));
        let (exe, file) = (self.exe(), dir.join(name));
        tokio::task::spawn_blocking(move || {
            let mut r = ureq::get(format!("https://soloist-builds.spotifycdn.com/{name}")).config().timeout_global(Some(Duration::from_secs(240))).build().call()?;
            std::io::copy(&mut r.body_mut().with_config().limit(300_000_000).reader(), &mut std::fs::File::create(&file)?)?;
            let _ = std::fs::remove_dir_all(&fresh);
            std::fs::create_dir_all(&fresh)?;
            // Windows has had tar, which opens zips too, since 2018
            let tar = if cfg!(windows) { PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join("tar.exe") } else { "tar".into() };
            let mut c = std::process::Command::new(tar);
            #[cfg(windows)]
            std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
            if !c.arg("-xf").arg(&file).arg("-C").arg(&fresh).status()?.success() {
                bail!("couldn't unpack the player");
            }
            let got = find(&fresh, exe.file_name().unwrap()).ok_or_else(|| anyhow!("the player wasn't in the download"))?;
            let _ = std::fs::remove_file(&exe);
            std::fs::rename(got, &exe)?;
            let _ = std::fs::remove_dir_all(&fresh);
            let _ = std::fs::remove_file(&file);
            anyhow::Ok(())
        })
        .await??;
        tracing::info!("Spotify's player is here");
        Ok(())
    }
    fn stale(&self) -> bool {
        // a downloaded build may already be some weeks old, so don't wait for the last day
        std::fs::metadata(self.exe()).and_then(|m| m.modified()).map(|t| t.elapsed().unwrap_or_default() > Duration::from_secs(45 * 86400)).unwrap_or(true)
    }

    /// Hand over the listener's key, once.
    pub async fn set_key(&self, key: &str) -> anyhow::Result<()> {
        let key = key.trim();
        if key.len() < 8 || key.contains(char::is_whitespace) {
            bail!("that doesn't look like a key");
        }
        if self.stale() {
            self.download().await?;
        }
        self.stop().await;
        let mut c = self.command().arg("setup-api-key").arg("--data-dir").arg(self.data()).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().context("starting Spotify's player")?;
        let mut i = c.stdin.take().unwrap();
        i.write_all(format!("{key}\n").as_bytes()).await?;
        drop(i);
        if !tokio::time::timeout(Duration::from_secs(20), c.wait()).await??.success() {
            bail!("the key wasn't accepted");
        }
        Ok(())
    }

    /// Have it running. It remembers its sign-in, so after the first time this is all it takes.
    pub async fn start(&self) -> anyhow::Result<()> {
        let mut run = self.run.lock().await;
        if let Some(r) = run.as_mut() {
            if !r.tx.is_closed() && r._child.try_wait()?.is_none() {
                return Ok(());
            }
            *run = None;
        }
        if !self.has_key() {
            bail!("Spotify's player has no key");
        }
        if self.stale() {
            // the old one still does if this doesn't work right now
            if let Err(e) = self.download().await {
                if !self.exe().is_file() {
                    return Err(e);
                }
                tracing::warn!("no newer Spotify player: {e:#}");
            }
        }
        match self.spawn().await {
            Err(e) if e.to_string() == "expired" => {
                self.download().await?;
                *run = Some(self.spawn().await?);
            }
            r => *run = Some(r?),
        }
        Ok(())
    }

    async fn spawn(&self) -> anyhow::Result<Run> {
        let data = self.data();
        for f in ["ws.addr", "ws.port"] {
            let _ = std::fs::remove_file(data.join(f));
        }
        best_quality(&data);
        let mut child = self
            .command()
            .args(["-n", DEVICE, "--integrator-name", "midnite-lamp", "-i", "100", "--volume-normalization", "off", "-z", "1000", "-w", "127.0.0.1:0", "-D"])
            .arg(&data)
            .arg("-C")
            .arg(self.dir.join("cache"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("starting Spotify's player")?;
        self.bad_key.store(false, Ordering::Relaxed);
        listen(child.stdout.take(), self.bad_key.clone());
        listen(child.stderr.take(), self.bad_key.clone());
        #[cfg(windows)]
        let job = job::Job::holding(&child)?;
        let mut port = None;
        for _ in 0..100 {
            if let Some(s) = child.try_wait()? {
                bail!(if s.code() == Some(EXPIRED) { "expired".to_string() } else { format!("Spotify's player stopped ({s})") });
            }
            port = std::fs::read_to_string(data.join("ws.port")).ok().and_then(|p| p.trim().parse::<u16>().ok());
            if port.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let port = port.ok_or_else(|| anyhow!("Spotify's player didn't open its door"))?;
        let (ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}")).await?;
        let (mut out, mut inn) = ws.split();
        let (tx, mut rx) = mpsc::unbounded_channel::<Value>();
        let (play, changed, on_event, back) = (self.play.clone(), self.changed.clone(), self.on_event.clone(), tx.downgrade());
        play.lock().unwrap().in_ = false;
        tokio::spawn(async move {
            let mut beat = tokio::time::interval(Duration::from_millis(500));
            loop {
                tokio::select! {
                    m = inn.next() => {
                        let Some(Ok(m)) = m else { break };
                        let Some(v) = m.to_text().ok().and_then(|t| serde_json::from_str::<Value>(t).ok()) else { continue };
                        if v["type"] == "error" {
                            tracing::warn!("Spotify's player: {}", v["message"].as_str().unwrap_or("?"));
                        }
                        let (then, new) = {
                            let mut p = play.lock().unwrap();
                            let was = p.in_;
                            (p.hear(&v), p.in_ && !was)
                        };
                        if v["audio_quality"]["tier"].is_string() && v["status"] == "playing" {
                            tracing::debug!("Spotify quality: {}", v["audio_quality"]);
                        }
                        changed.notify_waiters();
                        if let (true, Some(tx)) = (new, back.upgrade()) {
                            // lamp owns the queue
                            for (c, k) in [("set_shuffle", "enabled"), ("set_repeat_track", "enabled"), ("set_repeat_context", "enabled")] {
                                let _ = tx.send(json!({"type": "command", "command": c, k: false}));
                            }
                        }
                        if then.pause {
                            let _ = out.send(Message::text(json!({"type": "command", "command": "pause"}).to_string())).await;
                        }
                        for s in then.say {
                            on_event(match s {
                                Say::Playing(id, pos_ms) => Event::Playing { id, pos_ms },
                                Say::Paused(id, pos_ms) => Event::Paused { id, pos_ms },
                                Say::Ended(id) => Event::Ended { id },
                            });
                        }
                    }
                    c = rx.recv() => {
                        let Some(c) = c else { break };
                        if out.send(Message::text(c.to_string())).await.is_err() { break }
                    }
                    _ = beat.tick() => {
                        // the next song goes in at the last moment, so a change of mind before that leaves nothing behind
                        let q = {
                            let mut p = play.lock().unwrap();
                            let near = p.status == "playing" && p.real.is_some() && p.dur > 0. && p.dur - p.at() < 7000.;
                            p.next.clone().filter(|_| near && !p.queued).inspect(|_| p.queued = true)
                        };
                        if let Some(id) = q {
                            let c = json!({"type": "command", "command": "add_to_queue", "uri": format!("spotify:track:{id}")});
                            if out.send(Message::text(c.to_string())).await.is_err() { break }
                        }
                    }
                }
            }
            play.lock().unwrap().in_ = false;
            changed.notify_waiters();
        });
        Ok(Run {
            tx,
            _child: child,
            #[cfg(windows)]
            _job: job,
        })
    }

    pub async fn stop(&self) {
        *self.run.lock().await = None;
        *self.play.lock().unwrap() = Play::default();
    }
    /// Forget the key and the sign-in.
    pub async fn forget(&self) {
        self.stop().await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let _ = std::fs::remove_dir_all(self.data());
    }

    /// Wait until it's signed in.
    pub async fn wait_in(&self, limit: Duration) -> bool {
        let end = tokio::time::Instant::now() + limit;
        while !self.signed_in() {
            let news = self.changed.notified();
            if self.signed_in() {
                break;
            }
            // and look again now and then, in case the news came in between
            let step = (tokio::time::Instant::now() + Duration::from_millis(500)).min(end);
            let _ = tokio::time::timeout_at(step, news).await;
            let gone = self.run.lock().await.as_ref().is_none_or(|r| r.tx.is_closed());
            if gone || self.key_refused() || tokio::time::Instant::now() >= end {
                break;
            }
        }
        self.signed_in()
    }

    /// The first sign-in writes the account's own settings: put the best quality in them and start over once.
    pub async fn settle(&self) -> anyhow::Result<bool> {
        if best_quality(&self.data()) {
            self.stop().await;
            tokio::time::sleep(Duration::from_millis(500)).await;
            self.start().await?;
            return Ok(self.wait_in(Duration::from_secs(20)).await);
        }
        Ok(self.signed_in())
    }

    async fn tell(&self, v: Value) {
        if let Some(r) = self.run.lock().await.as_ref() {
            let _ = r.tx.send(v);
        }
    }
    async fn say(&self, command: &str) {
        self.tell(json!({"type": "command", "command": command})).await
    }

    pub async fn load(&self, id: &str, volume: f64) -> anyhow::Result<()> {
        self.start().await?;
        if !self.wait_in(Duration::from_secs(8)).await {
            bail!("Spotify's player isn't signed in");
        }
        let there = {
            let mut p = self.play.lock().unwrap();
            if p.carried.take().as_deref() == Some(id) {
                // it went there by itself, without a gap
                *p = Play { want: id.into(), real: Some(p.item.clone()), in_: true, ..std::mem::take(&mut *p) };
                (p.next, p.queued, p.told) = (None, false, None);
                p.status == "playing" || p.status == "buffering"
            } else {
                p.ask(id);
                false
            }
        };
        if there {
            self.say("get_state").await;
        } else {
            self.volume(volume).await;
            self.tell(json!({"type": "command", "command": "play", "uri": format!("spotify:track:{id}")})).await;
        }
        Ok(())
    }
    pub fn ahead(&self, id: &str) {
        let mut p = self.play.lock().unwrap();
        if !p.queued {
            p.next = Some(id.into());
        }
    }
    pub async fn play(&self) {
        self.say("play").await
    }
    pub async fn pause(&self) {
        self.say("pause").await
    }
    pub async fn seek(&self, ms: u32) {
        self.tell(json!({"type": "command", "command": "seek", "position_ms": ms})).await
    }
    pub async fn volume(&self, v: f64) {
        self.tell(json!({"type": "command", "command": "set_volume", "volume": (v.clamp(0., 1.) * 100.).round() as u32})).await
    }
}

/// Its log is only read for one thing, and never kept: it has the account's name in it.
fn listen(from: Option<impl AsyncRead + Unpin + Send + 'static>, bad: Arc<AtomicBool>) {
    let Some(from) = from else { return };
    tokio::spawn(async move {
        let mut l = BufReader::new(from).split(b'\n');
        while let Ok(Some(l)) = l.next_segment().await {
            if String::from_utf8_lossy(&l).contains("make sure --api-key is valid") {
                bad.store(true, Ordering::Relaxed);
            }
        }
    });
}

fn find(dir: &Path, name: &std::ffi::OsStr) -> Option<PathBuf> {
    std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        let p = e.path();
        if p.is_dir() { find(&p, name) } else { (e.file_name() == name).then_some(p) }
    })
}

/// Ask for lossless, and for the volume the record was made at. True if that changed anything.
fn best_quality(data: &Path) -> bool {
    let mut any = false;
    for u in std::fs::read_dir(data.join("settings").join("Users")).into_iter().flatten().flatten() {
        let f = u.path().join("prefs");
        let Ok(old) = std::fs::read_to_string(&f) else { continue };
        let new = with_quality(&old);
        any |= new != old && std::fs::write(&f, new).is_ok();
    }
    any
}
fn with_quality(old: &str) -> String {
    const SET: [(&str, &str); 4] =
        [("audio.play_bitrate_enumeration", "5"), ("audio.play_bitrate_non_metered_enumeration", "5"), ("audio.play_bitrate_non_metered_migrated", "true"), ("audio.normalize_v2", "false")];
    let mut l: Vec<String> = old.lines().map(str::trim_end).filter(|l| !l.is_empty() && !SET.iter().any(|(k, _)| l.split('=').next() == Some(k))).map(String::from).collect();
    l.extend(SET.iter().map(|(k, v)| format!("{k}={v}")));
    l.join("\n") + "\n"
}

/// On Windows a child outlives its parent unless a job holds it.
#[cfg(windows)]
mod job {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::*;

    pub struct Job(isize);
    impl Job {
        pub fn holding(child: &tokio::process::Child) -> anyhow::Result<Self> {
            let h = child.raw_handle().ok_or_else(|| anyhow::anyhow!("the player is gone already"))?;
            // SAFETY: plain calls with handles that are alive here; the job's own handle is closed in Drop.
            unsafe {
                let j = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if j.is_null() {
                    anyhow::bail!("no job object");
                }
                let me = Self(j as isize);
                let mut i: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                SetInformationJobObject(j, JobObjectExtendedLimitInformation, &i as *const _ as *const _, std::mem::size_of_val(&i) as u32);
                AssignProcessToJobObject(j, h as HANDLE);
                Ok(me)
            }
        }
    }
    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: made in `holding`, closed once.
            unsafe { CloseHandle(self.0 as HANDLE) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(id: &str, status: &str, at: f64) -> Value {
        json!({"type": "playback_state", "status": status, "item": {"uri": format!("spotify:track:{id}"), "decorations": {"playback": {"duration_ms": 200000}}}, "position": {"position_ms": at, "timestamp_ms": now_ms(), "speed": if status == "playing" { 1. } else { 0. }}})
    }
    #[test]
    fn follows_one_song_and_its_end() {
        let mut p = Play::default();
        p.hear(&state("old", "playing", 5000.));
        p.ask("new");
        assert_eq!(p.hear(&state("old", "playing", 6000.)), Then::default()); // still about the one before
        // Spotify plays another copy of it here: events keep lamp's own id
        assert!(matches!(&p.hear(&state("copy", "playing", 0.)).say[..], [Say::Playing(i, a)] if i == "new" && *a < 100));
        assert!(p.hear(&state("copy", "playing", 0.)).say.is_empty()); // nothing new
        assert!(matches!(&p.hear(&state("copy", "paused", 900.)).say[..], [Say::Paused(i, 900)] if i == "new"));
        // it starts something of its own: not in lamp
        assert_eq!(p.hear(&state("radio", "playing", 0.)), Then { say: vec![Say::Ended("new".into())], pause: true });
        assert_eq!(p.hear(&state("radio", "paused", 0.)), Then::default());
    }
    #[test]
    fn rolls_into_the_next() {
        let mut p = Play::default();
        p.ask("a");
        p.hear(&state("a", "playing", 0.));
        (p.next, p.queued) = (Some("b".into()), true);
        assert_eq!(p.hear(&state("b", "playing", 0.)), Then { say: vec![Say::Ended("a".into())], pause: false });
        assert_eq!(p.carried.as_deref(), Some("b"));
    }
    #[test]
    fn stops_at_the_end() {
        let mut p = Play::default();
        p.ask("a");
        p.hear(&state("a", "playing", 0.));
        assert_eq!(p.hear(&json!({"type": "playback_changed", "status": "idle"})).say, [Say::Ended("a".into())]);
    }
    #[test]
    fn asks_for_lossless() {
        let n = with_quality("audio.play_bitrate_enumeration=3\r\nother=1\n");
        assert!(n.contains("audio.play_bitrate_enumeration=5\n") && n.starts_with("other=1\n") && !n.contains("=3"));
        assert_eq!(with_quality(&n), n);
    }
}
