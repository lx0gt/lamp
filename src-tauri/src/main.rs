// midnite lamp, native build.
// Two windows: "main" is lamp itself (the files in ../ui), and "ytm" is YouTube Music's own website,
// kept hidden most of the time. bridge.js runs inside the YouTube Music window and tells lamp what is playing.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const BRIDGE: &str = include_str!("../bridge.js");
// The same flags as the main window in tauri.conf.json: both windows share one browser engine, so they must match.
#[cfg_attr(not(windows), allow(dead_code))]
const BROWSER_ARGS: &str = "--autoplay-policy=no-user-gesture-required --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";
// Google refuses sign-in from browsers it does not recognise, so the window introduces itself as plain Chrome.
#[cfg(not(windows))]
const SAFARI_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.6 Safari/605.1.15";
#[cfg_attr(not(windows), allow(dead_code))]
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// Show or hide the YouTube Music window (to sign in, browse or pick a playlist).
#[tauri::command]
fn ytm_show(app: tauri::AppHandle, show: bool) {
    if let Some(w) = app.get_webview_window("ytm") {
        if show {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        } else {
            let _ = w.hide();
        }
    }
}

/// Pass one of lamp's requests (play, pause, next, seek, volume, jump to a song, search, open a playlist) to the YouTube Music window.
#[tauri::command]
fn ytm_cmd(app: tauri::AppHandle, cmd: String, value: Option<f64>, text: Option<String>) {
    if let Some(w) = app.get_webview_window("ytm") {
        let payload = serde_json::json!({ "cmd": cmd, "value": value, "text": text });
        let js = format!("window.__lampCmd && window.__lampCmd({});", payload);
        let _ = w.eval(&js);
    }
}

/// Download the installer for one of lamp's own builds from its GitHub releases, run it, and close lamp so it can
/// be replaced. Only ever fetches from this app's own release page; the page tells us nothing but the build number.
#[tauri::command]
fn update_install(app: tauri::AppHandle, build: u32) {
    std::thread::spawn(move || {
        // Windows gets the installer and runs it; a Mac gets the disk image and opens it
        #[cfg(windows)]
        let (url, file, curl) = (
            format!("https://github.com/lx0gt/lamp/releases/download/build-{}/midnite-lamp-setup.exe", build),
            format!("midnite-lamp-setup-{}.exe", build),
            "curl.exe",
        );
        #[cfg(not(windows))]
        let (url, file, curl) = (
            format!("https://github.com/lx0gt/lamp/releases/download/mac-{}/midnite-lamp.dmg", build),
            format!("midnite-lamp-{}.dmg", build),
            "curl",
        );
        let path = std::env::temp_dir().join(file);
        let _ = app.emit("update-state", "downloading");
        // curl ships with Windows 10 and 11, and with every Mac
        let mut cmd = std::process::Command::new(curl);
        cmd.args(["-L", "--fail", "--silent", "--show-error", "-o"]).arg(&path).arg(&url);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // no console window
        }
        let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
        let big = std::fs::metadata(&path).map(|m| m.len() > 500_000).unwrap_or(false);
        if !ok || !big {
            let _ = app.emit("update-state", "failed");
            return;
        }
        let _ = app.emit("update-state", "installing");
        // Windows: /P installs without questions, /R opens lamp again when done.
        // Mac: the disk image opens in Finder, and lamp is dragged onto Applications by hand.
        #[cfg(windows)]
        let started = std::process::Command::new(&path).args(["/P", "/R"]).spawn();
        #[cfg(not(windows))]
        let started = std::process::Command::new("open").arg(&path).spawn();
        match started {
            Ok(_) => {
                std::thread::sleep(std::time::Duration::from_millis(700));
                app.exit(0);
            }
            Err(_) => {
                let _ = app.emit("update-state", "failed");
            }
        }
    });
}

/// Where and how big lamp's window was before it became the island, so it can come back the same.
static BEFORE_ISLAND: std::sync::Mutex<Option<(tauri::PhysicalPosition<i32>, tauri::PhysicalSize<u32>, bool)>> =
    std::sync::Mutex::new(None);

/// Put the island bar at the top middle of the screen it is on.
fn island_place(win: &tauri::WebviewWindow, bar_w: f64) {
    if let Ok(Some(m)) = win.current_monitor() {
        let scale = m.scale_factor();
        let x = m.position().x as f64 + (m.size().width as f64 - bar_w * scale) / 2.0;
        let y = m.position().y as f64 + 6.0 * scale;
        let _ = win.set_position(tauri::PhysicalPosition::new(x as i32, y as i32));
    }
}

/// Move and resize the window in small steps, so it glides from one shape to the other instead of jumping.
/// (Kept for later: resizing a web window many times a second proved choppy, so the switch is drawn inside the window.)
#[allow(dead_code)]
fn glide(win: &tauri::WebviewWindow, to_pos: tauri::PhysicalPosition<i32>, to_size: tauri::PhysicalSize<u32>) {
    if let (Ok(p0), Ok(s0)) = (win.outer_position(), win.inner_size()) {
        let steps = 18;
        for i in 1..=steps {
            let t = i as f64 / steps as f64;
            let e = 1.0 - (1.0 - t).powi(3); // quick at first, settling gently
            let w = (s0.width as f64 + (to_size.width as f64 - s0.width as f64) * e).round().max(1.0) as u32;
            let h = (s0.height as f64 + (to_size.height as f64 - s0.height as f64) * e).round().max(1.0) as u32;
            let x = (p0.x as f64 + (to_pos.x as f64 - p0.x as f64) * e).round() as i32;
            let y = (p0.y as f64 + (to_pos.y as f64 - p0.y as f64) * e).round() as i32;
            let _ = win.set_size(tauri::PhysicalSize::new(w, h));
            let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
    let _ = win.set_size(to_size);
    let _ = win.set_position(to_pos);
}

/// Island mode: turn lamp's window into a small borderless bar at the top of the screen, or back into the normal window.
/// The window glides between the two shapes.
#[tauri::command]
async fn island(app: tauri::AppHandle, on: bool, top: bool, w: f64, h: f64) -> String {
    // what happened to the window, in words, for lamp's status line
    let mut note = String::from("no window");
    if let Some(win) = app.get_webview_window("main") {
        let (bar_w, bar_h) = (w.clamp(240.0, 1600.0), h.clamp(90.0, 600.0));
        if on {
            let was_max = win.is_maximized().unwrap_or(false);
            let mut whole: Option<(tauri::PhysicalPosition<i32>, tauri::PhysicalSize<u32>)> = None;
            if was_max {
                if let (Ok(p), Ok(s)) = (win.outer_position(), win.inner_size()) {
                    whole = Some((p, s));
                }
            }
            if let Ok(mut before) = BEFORE_ISLAND.lock() {
                if before.is_none() {
                    if was_max {
                        let _ = win.unmaximize();
                    }
                    if let (Ok(p), Ok(s)) = (win.outer_position(), win.inner_size()) {
                        *before = Some((p, s, was_max));
                        note = format!("left from {},{} {}x{} max:{}", p.x, p.y, s.width, s.height, was_max);
                    }
                }
            }
            let _ = win.unmaximize();
            let _ = win.set_fullscreen(false);
            let _ = win.set_decorations(false);
            let _ = win.set_shadow(false);
            let _ = win.set_resizable(false);
            let _ = win.set_min_size(None::<tauri::LogicalSize<f64>>);
            // a window that filled the screen starts its glide from the whole screen, not from its smaller restored size
            if let Some((p, s)) = whole {
                let _ = win.set_size(s);
                let _ = win.set_position(p);
            }
            let target = win.current_monitor().ok().flatten().map(|m| {
                let scale = m.scale_factor();
                let size = tauri::PhysicalSize::new((bar_w * scale).round() as u32, (bar_h * scale).round() as u32);
                let x = m.position().x as f64 + (m.size().width as f64 - bar_w * scale) / 2.0;
                let y = m.position().y as f64 + 6.0 * scale;
                (tauri::PhysicalPosition::new(x as i32, y as i32), size)
            });
            if let Some((p, s)) = target {
                let _ = win.set_size(s);
                let _ = win.set_position(p);
            }
            let _ = win.set_size(tauri::LogicalSize::new(bar_w, bar_h));
            island_place(&win, bar_w);
            let _ = win.set_always_on_top(top);
        } else {
            let _ = win.set_always_on_top(false);
            // lamp draws its own top bar and window buttons, so Windows' grey title bar stays off
            let _ = win.set_decorations(false);
            let before = BEFORE_ISLAND.lock().ok().and_then(|mut b| b.take());
            match before {
                Some((p, s, was_max)) => {
                    if was_max {
                        // glide out to the whole screen, then let Windows maximise it properly
                        let screen = win.current_monitor().ok().flatten().map(|m| (*m.position(), *m.size()));
                        if let Some((mp, ms)) = screen {
                            let _ = win.set_size(ms);
                            let _ = win.set_position(mp);
                        }
                        let _ = win.set_size(s);
                        let _ = win.set_position(p);
                        let _ = win.maximize();
                    } else {
                        // Give the window its normal frame back first. The frame changes the window's measurements,
                        // so putting the size and place back before it left lamp a little off from where it had been.
                        let _ = win.set_shadow(true);
                        let _ = win.set_resizable(true);
                        let _ = win.set_position(p);
                        let _ = win.set_size(s);
                        // Then check, and put it back again if Windows nudged it (a different screen scale, or the
                        // frame settling a moment later), until it sits exactly where it was.
                        for _ in 0..4 {
                            std::thread::sleep(std::time::Duration::from_millis(70));
                            let at = (win.outer_position().ok(), win.inner_size().ok());
                            if let (Some(p1), Some(s1)) = at {
                                if p1.x == p.x && p1.y == p.y && s1.width == s.width && s1.height == s.height {
                                    break;
                                }
                            }
                            let _ = win.set_position(p);
                            let _ = win.set_size(s);
                        }
                        // Another program that arranges windows (a tiling manager, say) can move lamp a moment after
                        // it comes back. Look again a few times over the next second and a half, and put it back.
                        let later = win.clone();
                        std::thread::spawn(move || {
                            for ms in [250u64, 450, 800] {
                                std::thread::sleep(std::time::Duration::from_millis(ms));
                                // back in the island already, or made full size by hand: leave it alone
                                if BEFORE_ISLAND.lock().map(|b| b.is_some()).unwrap_or(true) {
                                    return;
                                }
                                if later.is_maximized().unwrap_or(false) {
                                    return;
                                }
                                if let (Ok(p1), Ok(s1)) = (later.outer_position(), later.inner_size()) {
                                    if p1.x != p.x || p1.y != p.y || s1.width != s.width || s1.height != s.height {
                                        let _ = later.set_position(p);
                                        let _ = later.set_size(s);
                                    }
                                }
                            }
                        });
                    }
                    note = format!("wanted {},{} {}x{} max:{}", p.x, p.y, s.width, s.height, was_max);
                }
                None => {
                    let _ = win.set_size(tauri::LogicalSize::new(1360.0_f64, 820.0_f64));
                    let _ = win.center();
                    note = String::from("nothing remembered, centred");
                }
            }
            let _ = win.set_shadow(true);
            let _ = win.set_resizable(true);
            let _ = win.set_min_size(Some(tauri::LogicalSize::new(900.0_f64, 600.0_f64)));
            if let (Ok(p1), Ok(s1)) = (win.outer_position(), win.inner_size()) {
                note = format!("{} | got {},{} {}x{}", note, p1.x, p1.y, s1.width, s1.height);
            }
        }
        let _ = win.set_focus();
    }
    note
}

/// Change the island bar's size (its look or its options changed).
#[tauri::command]
fn island_size(app: tauri::AppHandle, w: f64, h: f64) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_size(tauri::LogicalSize::new(w.clamp(240.0, 1600.0), h.clamp(90.0, 600.0)));
    }
}

/// Put the island bar back in its place at the top of the screen.
#[tauri::command]
fn island_home(app: tauri::AppHandle, w: f64) {
    if let Some(win) = app.get_webview_window("main") {
        island_place(&win, w.clamp(240.0, 1600.0));
    }
}

/// Where the island was before it was tucked away at the edge of the screen.
static BEFORE_TUCK: std::sync::Mutex<Option<tauri::PhysicalPosition<i32>>> = std::sync::Mutex::new(None);

/// Tuck the island away: shrink the window to a small tab at the top or bottom middle of the screen.
#[tauri::command]
fn island_tuck(app: tauri::AppHandle, w: f64, h: f64, bottom: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let (tab_w, tab_h) = (w.clamp(80.0, 600.0), h.clamp(16.0, 120.0));
        if let (Ok(p), Ok(mut before)) = (win.outer_position(), BEFORE_TUCK.lock()) {
            *before = Some(p);
        }
        let _ = win.set_size(tauri::LogicalSize::new(tab_w, tab_h));
        if let Ok(Some(m)) = win.current_monitor() {
            let scale = m.scale_factor();
            let x = m.position().x as f64 + (m.size().width as f64 - tab_w * scale) / 2.0;
            let y = if bottom {
                m.position().y as f64 + m.size().height as f64 - tab_h * scale
            } else {
                m.position().y as f64
            };
            let _ = win.set_position(tauri::PhysicalPosition::new(x as i32, y as i32));
        }
        // the tab has to stay reachable, so it is always above other windows
        let _ = win.set_always_on_top(true);
    }
}

/// Bring the island back from its tab, to where it was.
#[tauri::command]
fn island_untuck(app: tauri::AppHandle, w: f64, h: f64, top: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let bar_w = w.clamp(240.0, 1600.0);
        let _ = win.set_size(tauri::LogicalSize::new(bar_w, h.clamp(90.0, 600.0)));
        let before = BEFORE_TUCK.lock().ok().and_then(|mut b| b.take());
        match before {
            Some(p) => {
                let _ = win.set_position(p);
            }
            None => island_place(&win, bar_w),
        }
        let _ = win.set_always_on_top(top);
        let _ = win.set_focus();
    }
}

/// Keep the island bar above other windows, or let them cover it.
#[tauri::command]
fn island_top(app: tauri::AppHandle, top: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(top);
    }
}

/// lamp's own window buttons: minimise, maximise or restore, close.
#[tauri::command]
fn win_ctl(app: tauri::AppHandle, action: String) {
    if let Some(win) = app.get_webview_window("main") {
        match action.as_str() {
            "min" => {
                let _ = win.minimize();
            }
            "max" => {
                if win.is_maximized().unwrap_or(false) {
                    let _ = win.unmaximize();
                } else {
                    let _ = win.maximize();
                }
            }
            "close" => app.exit(0),
            _ => {}
        }
    }
}

/// Lets the island bar be dragged around by its empty parts.
#[tauri::command]
fn win_drag(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.start_dragging();
    }
}

/// The open line to the Discord app on this PC, and the application ID it was opened with.
static DISCORD: std::sync::Mutex<Option<(std::fs::File, String)>> = std::sync::Mutex::new(None);
static DISCORD_N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

fn dc_write(f: &mut std::fs::File, op: u32, json: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut buf = Vec::with_capacity(8 + json.len());
    buf.extend_from_slice(&op.to_le_bytes());
    buf.extend_from_slice(&(json.len() as u32).to_le_bytes());
    buf.extend_from_slice(json.as_bytes());
    f.write_all(&buf)?;
    f.flush()
}

fn dc_read(f: &mut std::fs::File) -> std::io::Result<(u32, String)> {
    use std::io::Read;
    let mut head = [0u8; 8];
    f.read_exact(&mut head)?;
    let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    if len > 1_000_000 {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "reply too long"));
    }
    let mut body = vec![0u8; len];
    f.read_exact(&mut body)?;
    Ok((op, String::from_utf8_lossy(&body).into_owned()))
}

/// Discord's desktop app listens on a local pipe for apps that want to show a status. Nothing leaves this PC here:
/// Discord itself decides what to show on the profile.
#[cfg(not(windows))]
fn dc_connect(_client_id: &str) -> Result<std::fs::File, String> {
    Err("The Discord status isn't in the Mac version yet.".into())
}

#[cfg(windows)]
fn dc_connect(client_id: &str) -> Result<std::fs::File, String> {
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{}", i);
        if let Ok(mut f) = std::fs::OpenOptions::new().read(true).write(true).open(&path) {
            let hello = serde_json::json!({ "v": 1, "client_id": client_id }).to_string();
            if dc_write(&mut f, 0, &hello).is_err() {
                continue;
            }
            return match dc_read(&mut f) {
                Ok((1, _)) => Ok(f),
                Ok((_, body)) => Err(format!("Discord said no: {}", body.chars().take(140).collect::<String>())),
                Err(_) => Err("Discord closed the line. Check the application ID.".into()),
            };
        }
    }
    Err("Discord isn't open on this PC.".into())
}

/// Show (or, with no activity, clear) what is playing on the user's Discord profile.
#[tauri::command]
async fn discord_set(client_id: String, activity: Option<serde_json::Value>) -> Result<String, String> {
    if client_id.len() < 15 || client_id.len() > 22 || !client_id.chars().all(|c| c.is_ascii_digit()) {
        return Err("That doesn't look like a Discord application ID.".into());
    }
    let mut guard = DISCORD.lock().map_err(|_| "busy".to_string())?;
    for attempt in 0..2 {
        let stale = match guard.as_ref() {
            Some((_, id)) => id != &client_id,
            None => true,
        };
        if stale {
            *guard = None;
            let f = dc_connect(&client_id)?;
            *guard = Some((f, client_id.clone()));
        }
        let nonce = DISCORD_N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let msg = serde_json::json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": activity },
            "nonce": nonce.to_string()
        })
        .to_string();
        let sent = match guard.as_mut() {
            Some((f, _)) => dc_write(f, 1, &msg).and_then(|_| dc_read(f)),
            None => Err(std::io::Error::new(std::io::ErrorKind::NotConnected, "no line")),
        };
        match sent {
            Ok((_, body)) => {
                if body.contains("\"evt\":\"ERROR\"") {
                    return Err(format!("Discord refused it: {}", body.chars().take(160).collect::<String>()));
                }
                return Ok("ok".into());
            }
            Err(_) => {
                // Discord was closed or restarted: open a new line once and try again
                *guard = None;
                if attempt == 1 {
                    return Err("Lost the line to Discord.".into());
                }
            }
        }
    }
    Err("Couldn't reach Discord.".into())
}

/// Forget the line to Discord (the status disappears when the line closes).
#[tauri::command]
async fn discord_off() {
    if let Ok(mut guard) = DISCORD.lock() {
        *guard = None;
    }
}

/// Open the hidden YouTube Music window.
fn make_ytm(app: &tauri::AppHandle) -> tauri::Result<()> {
    let url = "https://music.youtube.com/".parse().expect("valid url");
    let builder = WebviewWindowBuilder::new(app, "ytm", WebviewUrl::External(url))
        .title("YouTube Music (inside lamp)")
        .inner_size(1180.0, 780.0)
        .visible(false)
        .initialization_script(BRIDGE);
    // Windows: say "Chrome" so Google lets you sign in, and allow songs to start by themselves.
    // Mac: the window is Safari underneath, so it introduces itself as Safari.
    #[cfg(windows)]
    let builder = builder.user_agent(USER_AGENT).additional_browser_args(BROWSER_ARGS);
    #[cfg(not(windows))]
    let builder = builder.user_agent(SAFARI_AGENT);
    builder.build()?;
    Ok(())
}

/// Read the project's two public news feeds on GitHub (the changes to whatsnew.json, and the finished builds), so lamp
/// can tell whether a newer version is ready. These pages have no hourly limit, unlike GitHub's programme interface.
/// Nothing about the person or their computer is sent: these are plain page reads.
#[tauri::command]
async fn update_feed() -> Result<String, String> {
    fn get(url: &str) -> String {
        let mut cmd = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
        cmd.args(["-L", "--fail", "--silent", "--max-time", "10", url]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // no console window
        }
        match cmd.output() {
            Ok(out) => String::from_utf8_lossy(&out.stdout).chars().take(200_000).collect(),
            Err(_) => String::new(),
        }
    }
    let commits = get("https://github.com/lx0gt/lamp/commits/main/whatsnew.json.atom");
    let releases = get("https://github.com/lx0gt/lamp/releases.atom");
    if commits.is_empty() || releases.is_empty() {
        return Err("feeds unavailable".into());
    }
    Ok(format!("{}\n<!--lamp-split-->\n{}", commits, releases))
}

/// Ask YouTube for one video's width and height (its public "oEmbed" card), so lamp can size the video to fit.
/// The page inside lamp isn't allowed to ask YouTube directly, so the app asks for it. Only the video id is sent.
#[tauri::command]
async fn video_shape(id: String) -> Result<String, String> {
    if id.len() < 6 || id.len() > 20 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("bad id".into());
    }
    let url = format!("https://www.youtube.com/oembed?format=json&url=https%3A%2F%2Fwww.youtube.com%2Fwatch%3Fv%3D{}", id);
    let mut cmd = std::process::Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    cmd.args(["-L", "--fail", "--silent", "--max-time", "8"]).arg(&url);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    let text: String = String::from_utf8_lossy(&out.stdout).chars().take(4000).collect();
    Ok(text)
}

/// The hidden YouTube Music window stopped answering: throw it away and open a fresh one.
#[tauri::command]
async fn ytm_restart(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("ytm") {
        // make sure the old page is silent before it goes, so it can never keep playing behind the new one
        let _ = w.eval("try{document.querySelectorAll('video,audio').forEach(function(m){m.pause()})}catch(e){};location.replace('about:blank')");
        std::thread::sleep(std::time::Duration::from_millis(350));
        let _ = w.destroy();
    }
    for _ in 0..8 {
        std::thread::sleep(std::time::Duration::from_millis(400));
        if app.get_webview_window("ytm").is_none() && make_ytm(&app).is_ok() {
            break;
        }
    }
}

fn main() {
    // lamp's program file used to be called lamp.exe; clear away the old one left by an update
    #[cfg(target_os = "windows")]
    if let Ok(me) = std::env::current_exe() {
        let old = me.with_file_name("lamp.exe");
        if me != old && old.exists() {
            let _ = std::fs::remove_file(&old);
        }
    }
    tauri::Builder::default()
        .setup(|app| {
            make_ytm(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "ytm" {
                    // closing the YouTube Music window only hides it, so the music keeps playing
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![ytm_show, ytm_cmd, update_install, island, island_size, island_home, island_top, island_tuck, island_untuck, win_drag, win_ctl, ytm_restart, discord_set, discord_off, video_shape, update_feed])
        .run(tauri::generate_context!())
        .expect("error while running midnite lamp");
}
