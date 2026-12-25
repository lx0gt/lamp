//! lamp keeps itself up to date, without asking. Every build that passes its tests on Windows is put in one GitHub
//! release, `rust-latest`, with a small `latest.json` that says which build it is. lamp looks there when it opens and
//! now and then after that, fetches a newer one quietly, and puts it in its own place on disk.
//!
//! It restarts into it only when that can't interrupt you: right after opening, or while it's put away and silent.
//! Otherwise the new one is simply what opens next time.
//!
//! Builds made anywhere but there (your own PC, other branches) have no number and leave themselves alone.

use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const FROM: &str = "https://github.com/lx0gt/lamp/releases/download/rust-latest/";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// The build already waiting on disk.
static READY: AtomicU32 = AtomicU32::new(0);

/// Which build this is; 0 if it wasn't made to be updated.
pub fn build() -> u32 {
    let made = option_env!("LAMP_BUILD").and_then(|b| b.parse().ok()).unwrap_or(0);
    // for the test that lamp really does update itself
    std::env::var("LAMP_PRETEND_BUILD").ok().and_then(|b| b.parse().ok()).filter(|_| made > 0).unwrap_or(made)
}

fn arg(name: &str) -> Option<String> {
    std::env::args().skip(1).find_map(|a| a.strip_prefix(name).map(String::from))
}
/// The build an update just started this as.
fn started_as() -> u32 {
    arg("--updated=").and_then(|b| b.parse().ok()).unwrap_or(0)
}
pub fn just_updated() -> bool {
    started_as() > 0
}
pub fn start_hidden() -> bool {
    arg("--hidden").is_some()
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Newer {
    pub build: u32,
    file: String,
    sha256: String,
}

/// A newer build than this one and any already fetched. Blocks.
pub fn check() -> Option<Newer> {
    let have = build();
    if have == 0 || !cfg!(windows) {
        return None;
    }
    let text = agent().get(format!("{FROM}latest.json")).header("Cache-Control", "no-cache").call().ok()?.into_body().with_config().limit(4096).read_to_string().ok()?;
    // never the one it was just started as, whatever that one says about itself: that would go round forever
    pick(&text, have.max(started_as()).max(READY.load(Ordering::SeqCst)))
}

fn pick(text: &str, have: u32) -> Option<Newer> {
    let n: Newer = serde_json::from_str(text).ok()?;
    let plain = n.file.strip_prefix("lamp-").and_then(|f| f.strip_suffix(".exe")).is_some_and(|b| b == n.build.to_string());
    (n.build > have && plain && n.sha256.len() == 64).then_some(n)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(8))).timeout_global(Some(Duration::from_secs(600))).user_agent("midnite-lamp").build().into()
}

/// Fetch it and put it where this lamp.exe is. Blocks. What's running keeps running.
pub fn fetch(n: &Newer) -> anyhow::Result<()> {
    let bytes = agent().get(format!("{FROM}{}", n.file)).call()?.into_body().with_config().limit(400 * 1024 * 1024).read_to_vec()?;
    let sum: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    anyhow::ensure!(sum.eq_ignore_ascii_case(&n.sha256), "the download arrived damaged");
    put(&place()?, &bytes, READY.load(Ordering::SeqCst) > 0)?;
    READY.store(n.build, Ordering::SeqCst);
    Ok(())
}

fn place() -> std::io::Result<PathBuf> {
    static ME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    match ME.get() {
        Some(p) => Ok(p.clone()),
        None => std::env::current_exe().map(|p| ME.get_or_init(|| p).clone()),
    }
}

/// Windows looks a new program over before anyone may touch it, which takes a moment: keep asking for a while.
fn patiently(mut f: impl FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    let mut left = 80;
    loop {
        match f() {
            Err(e) if left > 0 && e.kind() != std::io::ErrorKind::NotFound => {
                left -= 1;
                std::thread::sleep(Duration::from_millis(250));
            }
            r => return r,
        }
    }
}

/// `again`: the one in place is itself an update that never ran, so it can just be replaced.
fn put(me: &std::path::Path, bytes: &[u8], again: bool) -> std::io::Result<()> {
    let (new, old) = (me.with_file_name("lamp.new.exe"), me.with_file_name("lamp.old.exe"));
    let part = me.with_file_name("lamp.part.exe");
    std::fs::write(&part, bytes)?;
    // once this works nobody holds it any more, and only then is the one in place touched
    patiently(|| std::fs::rename(&part, &new))?;
    if again {
        patiently(|| std::fs::remove_file(me))?;
        return patiently(|| std::fs::rename(&new, me));
    }
    let _ = std::fs::remove_file(&old);
    patiently(|| std::fs::rename(me, &old))?; // Windows lets a running program be renamed, not overwritten
    patiently(|| std::fs::rename(&new, me)).inspect_err(|_| {
        let _ = std::fs::rename(&old, me);
    })
}

pub fn ready() -> bool {
    READY.load(Ordering::SeqCst) > 0
}

/// Start the new one. The caller quits right after.
pub fn restart(hidden: bool) -> anyhow::Result<()> {
    let mut c = std::process::Command::new(place()?);
    c.arg(format!("--updated={}", READY.load(Ordering::SeqCst)));
    if hidden {
        c.arg("--hidden");
    }
    c.spawn()?;
    Ok(())
}

/// First thing at start: let the old lamp finish closing, and clear away what it left.
pub fn settle_in() {
    let Ok(me) = place() else { return };
    for left in ["lamp.new.exe", "lamp.part.exe"] {
        let _ = std::fs::remove_file(me.with_file_name(left));
    }
    let old = me.with_file_name("lamp.old.exe");
    // it can only be deleted once nothing runs from it
    for _ in 0..if just_updated() { 80 } else { 1 } {
        if !old.exists() || std::fs::remove_file(&old).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Seconds since the mouse or keyboard was last touched, anywhere.
#[cfg(windows)]
pub fn untouched() -> u64 {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut i = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: fills in i, which outlives the call.
    unsafe { if GetLastInputInfo(&mut i) != 0 { GetTickCount().wrapping_sub(i.dwTime) as u64 / 1000 } else { 0 } }
}
#[cfg(not(windows))]
pub fn untouched() -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    fn news(build: u32, file: &str) -> String {
        format!(r#"{{"build":{build},"file":"{file}","sha256":"{}"}}"#, "a".repeat(64))
    }
    #[test]
    fn only_newer_and_only_its_own_files() {
        assert!(pick(&news(12, "lamp-12.exe"), 11).is_some());
        assert!(pick(&news(12, "lamp-12.exe"), 12).is_none());
        assert!(pick(&news(9, "lamp-9.exe"), 12).is_none());
        for f in ["../lamp-12.exe", "lamp-13.exe", "https://x/lamp-12.exe", ""] {
            assert!(pick(&news(12, f), 1).is_none(), "{f}");
        }
        assert!(pick("<html>", 1).is_none());
    }
    #[test]
    fn swaps_itself_even_twice() {
        let d = std::env::temp_dir().join(format!("lamp-swap-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let me = d.join("my lamp.exe");
        std::fs::write(&me, "one").unwrap();
        put(&me, b"two", false).unwrap();
        assert_eq!(std::fs::read(&me).unwrap(), b"two");
        assert_eq!(std::fs::read(d.join("lamp.old.exe")).unwrap(), b"one");
        put(&me, b"three", true).unwrap();
        assert_eq!(std::fs::read(&me).unwrap(), b"three");
        assert_eq!(std::fs::read(d.join("lamp.old.exe")).unwrap(), b"one", "the running one stays put");
        std::fs::remove_dir_all(d).unwrap();
    }
}
