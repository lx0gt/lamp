//! lamp's updater for the Rust builds. Reads only this app's own GitHub releases tagged `rust-v<version>`
//! (pre-releases, so the old Tauri lamp's updater, which looks for `build-N`, never sees them).

const RELEASES: &str = "https://api.github.com/repos/lx0gt/lamp/releases?per_page=30";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone)]
pub struct Update {
    pub version: String,
    pub exe_url: Option<String>,
    pub page: String,
}

fn parse(v: &str) -> Option<(u32, u32, u32)> {
    let mut it = v.split('.').map(|p| p.parse::<u32>().ok());
    Some((it.next()??, it.next()??, it.next().flatten().unwrap_or(0)))
}

/// Runs on a blocking thread. The newest Rust build if it's newer than this one.
pub fn check() -> Option<Update> {
    let body = ureq::get(RELEASES)
        .header("User-Agent", "midnite-lamp")
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?
        .into_body()
        .read_to_string()
        .ok()?;
    let list: serde_json::Value = serde_json::from_str(&body).ok()?;
    let cur = parse(CURRENT)?;
    let mut best: Option<((u32, u32, u32), Update)> = None;
    for r in list.as_array()? {
        let Some(v) = r["tag_name"].as_str().and_then(|t| t.strip_prefix("rust-v")) else { continue };
        let Some(ver) = parse(v) else { continue };
        if ver <= cur || best.as_ref().is_some_and(|(b, _)| ver <= *b) {
            continue;
        }
        let exe_url = r["assets"].as_array().and_then(|a| {
            a.iter().find(|x| x["name"] == "lamp.exe").and_then(|x| x["browser_download_url"].as_str()).map(String::from)
        });
        best = Some((ver, Update { version: v.to_string(), exe_url, page: r["html_url"].as_str().unwrap_or("").to_string() }));
    }
    best.map(|(_, u)| u)
}

/// Windows: download the new lamp.exe next to this one, swap them, start the new one. The caller then quits.
/// Only ever downloads from this repo's release assets (github.com/lx0gt/lamp).
#[cfg(windows)]
pub fn install(u: &Update) -> anyhow::Result<()> {
    let url = u.exe_url.as_deref().ok_or_else(|| anyhow::anyhow!("this release has no lamp.exe"))?;
    anyhow::ensure!(url.starts_with("https://github.com/lx0gt/lamp/releases/download/"), "unexpected download address");
    let bytes = ureq::get(url).header("User-Agent", "midnite-lamp").call()?.into_body().with_config().limit(400 * 1024 * 1024).read_to_vec()?;
    anyhow::ensure!(bytes.len() > 1024 * 1024 && bytes.starts_with(b"MZ"), "the download doesn't look like lamp.exe");
    let me = std::env::current_exe()?;
    let new = me.with_file_name("lamp.new.exe");
    let old = me.with_file_name("lamp.old.exe");
    std::fs::write(&new, bytes)?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&me, &old)?; // Windows lets a running exe be renamed, not overwritten
    std::fs::rename(&new, &me)?;
    std::process::Command::new(&me).spawn()?;
    Ok(())
}

#[cfg(not(windows))]
pub fn install(u: &Update) -> anyhow::Result<()> {
    lamp_spotify::open_in_browser(&u.page);
    Ok(())
}

/// Tidy up after an update.
pub fn cleanup() {
    if let Ok(me) = std::env::current_exe() {
        let _ = std::fs::remove_file(me.with_file_name("lamp.old.exe"));
    }
}

/// Shown once per version on Home.
pub const WHATS_NEW: &[&str] = &[
    "Records: your library as vinyl on a 3D shelf. Hover for a snippet, click to pull one out. VHS and digicam looks.",
    "lamp is now a native app (Rust + GPUI). A hidden YouTube Music page still makes the sound.",
    "YouTube Music: search, Home, liked songs, playlists, endless mix, synced lyrics, music video view.",
    "Spotify (Premium): bring your own Client ID in Accounts & settings.",
    "Apple Music: bring an Apple Developer token in Accounts & settings.",
    "Pocket player that hides at the edge of your screen, Discord status, media keys.",
];
