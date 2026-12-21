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

/// Island mode: turn lamp's window into a small borderless bar at the top of the screen that stays above other
/// windows, or back into the normal window.
#[tauri::command]
fn island(app: tauri::AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window("main") {
        if on {
            let _ = w.unmaximize();
            let _ = w.set_fullscreen(false);
            let _ = w.set_decorations(false);
            let _ = w.set_shadow(false);
            let _ = w.set_resizable(false);
            let _ = w.set_min_size(None::<tauri::LogicalSize<f64>>);
            let (bar_w, bar_h) = (820.0_f64, 196.0_f64);
            let _ = w.set_size(tauri::LogicalSize::new(bar_w, bar_h));
            if let Ok(Some(m)) = w.current_monitor() {
                let scale = m.scale_factor();
                let x = m.position().x as f64 + (m.size().width as f64 - bar_w * scale) / 2.0;
                let y = m.position().y as f64 + 6.0 * scale;
                let _ = w.set_position(tauri::PhysicalPosition::new(x as i32, y as i32));
            }
            let _ = w.set_always_on_top(true);
        } else {
            let _ = w.set_always_on_top(false);
            let _ = w.set_decorations(true);
            let _ = w.set_shadow(true);
            let _ = w.set_resizable(true);
            let _ = w.set_min_size(Some(tauri::LogicalSize::new(900.0_f64, 600.0_f64)));
            let _ = w.set_size(tauri::LogicalSize::new(1360.0_f64, 820.0_f64));
            let _ = w.center();
        }
        let _ = w.set_focus();
    }
}

/// Lets the island bar be dragged around by its empty parts.
#[tauri::command]
fn win_drag(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.start_dragging();
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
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
        .invoke_handler(tauri::generate_handler![ytm_show, ytm_cmd, update_install, island, win_drag])
        .run(tauri::generate_context!())
        .expect("error while running midnite lamp");
}
