// midnite lamp, native build.
// Two windows: "main" is lamp itself (the files in ../ui), and "ytm" is YouTube Music's own website,
// kept hidden most of the time. bridge.js runs inside the YouTube Music window and tells lamp what is playing.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const BRIDGE: &str = include_str!("../bridge.js");
// The same flags as the main window in tauri.conf.json: both windows share one browser engine, so they must match.
const BROWSER_ARGS: &str = "--autoplay-policy=no-user-gesture-required --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";
// Google refuses sign-in from browsers it does not recognise, so the window introduces itself as plain Chrome.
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
        let url = format!(
            "https://github.com/lx0gt/lamp/releases/download/build-{}/midnite-lamp-setup.exe",
            build
        );
        let path = std::env::temp_dir().join(format!("midnite-lamp-setup-{}.exe", build));
        let _ = app.emit("update-state", "downloading");
        // curl ships with Windows 10 and 11
        let mut cmd = std::process::Command::new("curl.exe");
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
        // /P: install without questions, /R: open lamp again when done
        match std::process::Command::new(&path).args(["/P", "/R"]).spawn() {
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

/// Island mode: turn lamp's window into a small borderless bar at the top of the screen, or back into the normal window.
#[tauri::command]
fn island(app: tauri::AppHandle, on: bool, top: bool, w: f64, h: f64) {
    if let Some(win) = app.get_webview_window("main") {
        let (bar_w, bar_h) = (w.clamp(240.0, 1600.0), h.clamp(90.0, 600.0));
        if on {
            let was_max = win.is_maximized().unwrap_or(false);
            if let Ok(mut before) = BEFORE_ISLAND.lock() {
                if before.is_none() {
                    if was_max {
                        let _ = win.unmaximize();
                    }
                    if let (Ok(p), Ok(s)) = (win.outer_position(), win.inner_size()) {
                        *before = Some((p, s, was_max));
                    }
                }
            }
            let _ = win.unmaximize();
            let _ = win.set_fullscreen(false);
            let _ = win.set_decorations(false);
            let _ = win.set_shadow(false);
            let _ = win.set_resizable(false);
            let _ = win.set_min_size(None::<tauri::LogicalSize<f64>>);
            let _ = win.set_size(tauri::LogicalSize::new(bar_w, bar_h));
            island_place(&win, bar_w);
            let _ = win.set_always_on_top(top);
        } else {
            let _ = win.set_always_on_top(false);
            let _ = win.set_decorations(true);
            let _ = win.set_shadow(true);
            let _ = win.set_resizable(true);
            let _ = win.set_min_size(Some(tauri::LogicalSize::new(900.0_f64, 600.0_f64)));
            let before = BEFORE_ISLAND.lock().ok().and_then(|mut b| b.take());
            match before {
                Some((p, s, was_max)) => {
                    let _ = win.set_size(s);
                    let _ = win.set_position(p);
                    if was_max {
                        let _ = win.maximize();
                    }
                }
                None => {
                    let _ = win.set_size(tauri::LogicalSize::new(1360.0_f64, 820.0_f64));
                    let _ = win.center();
                }
            }
        }
        let _ = win.set_focus();
    }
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

/// Keep the island bar above other windows, or let them cover it.
#[tauri::command]
fn island_top(app: tauri::AppHandle, top: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(top);
    }
}

/// Lets the island bar be dragged around by its empty parts.
#[tauri::command]
fn win_drag(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.start_dragging();
    }
}

/// Open the hidden YouTube Music window.
fn make_ytm(app: &tauri::AppHandle) -> tauri::Result<()> {
    let url = "https://music.youtube.com/".parse().expect("valid url");
    WebviewWindowBuilder::new(app, "ytm", WebviewUrl::External(url))
        .title("YouTube Music (inside lamp)")
        .inner_size(1180.0, 780.0)
        .visible(false)
        .user_agent(USER_AGENT)
        .additional_browser_args(BROWSER_ARGS)
        .initialization_script(BRIDGE)
        .build()?;
    Ok(())
}

/// The hidden YouTube Music window stopped answering: throw it away and open a fresh one.
#[tauri::command]
async fn ytm_restart(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("ytm") {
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
        .invoke_handler(tauri::generate_handler![ytm_show, ytm_cmd, update_install, island, island_size, island_home, island_top, win_drag, ytm_restart])
        .run(tauri::generate_context!())
        .expect("error while running midnite lamp");
}
