// midnite lamp, native build.
// Two windows: "main" is lamp itself (the files in ../ui), and "ytm" is YouTube Music's own website,
// kept hidden most of the time. bridge.js runs inside the YouTube Music window and tells lamp what is playing.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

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
        .invoke_handler(tauri::generate_handler![ytm_show, ytm_cmd])
        .run(tauri::generate_context!())
        .expect("error while running midnite lamp");
}
