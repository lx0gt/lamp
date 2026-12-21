//! Phase 0 test: can the webview that comes with the computer (WebView2 on Windows, WKWebView on Mac) play
//! Apple Music's DRM-protected songs? This decides how lamp plays Apple Music on Windows.
//!
//!     apple-probe                         check which DRM systems the webview has
//!     APPLE_DEV_TOKEN=... apple-probe     also sign in and play a real song for 8 seconds
//!     apple-probe --args "<flags>"        try extra WebView2 browser flags (Windows)
//!
//! Results print here and are saved to apple-probe-result.txt next to where you ran it.

use std::borrow::Cow;
use std::sync::{Arc, Mutex};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::http::Response;
use wry::WebViewBuilder;

const PAGE: &str = include_str!("page.html");

enum UserEvent {
    Done,
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let extra_args = args.iter().position(|a| a == "--args").and_then(|i| args.get(i + 1)).cloned();
    let token = std::env::var("APPLE_DEV_TOKEN").unwrap_or_default();

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new()
        .with_title("lamp · Apple Music test")
        .with_inner_size(tao::dpi::LogicalSize::new(720.0, 520.0))
        .build(&event_loop)?;

    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = lines.clone();

    // The page is served from a secure origin (https://lamp.localhost on Windows) because MusicKit and DRM
    // both refuse plain file pages.
    let mut builder = WebViewBuilder::new()
        .with_custom_protocol("lamp".into(), |_id, _req| {
            Response::builder()
                .header("Content-Type", "text/html; charset=utf-8")
                .body(Cow::Borrowed(PAGE.as_bytes()))
                .unwrap()
        })
        .with_ipc_handler(move |req| {
            let msg = req.body().clone();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&msg) {
                let line = format!("{} = {}", v["key"].as_str().unwrap_or("?"), v["value"]);
                println!("{line}");
                sink.lock().unwrap().push(line);
                if v["key"] == "done" {
                    let _ = proxy.send_event(UserEvent::Done);
                }
            }
        })
        // MusicKit's sign-in opens a popup; let the webview open it itself.
        .with_new_window_req_handler(|_url, _features| wry::NewWindowResponse::Allow)
        .with_devtools(true);

    #[cfg(windows)]
    {
        use wry::WebViewBuilderExtWindows;
        builder = builder.with_https_scheme(true);
        if let Some(a) = &extra_args {
            builder = builder.with_additional_browser_args(a.clone());
        }
    }
    #[cfg(not(windows))]
    let _ = &extra_args;

    let q = if token.is_empty() { String::new() } else { format!("?token={token}") };
    #[cfg(windows)]
    let url = format!("https://lamp.localhost/index.html{q}");
    #[cfg(not(windows))]
    let url = format!("lamp://localhost/index.html{q}");
    builder = builder.with_url(url);

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    let _webview = builder.build(&window)?;
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let _webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().expect("tao window has a gtk box"))?
    };

    println!("apple-probe: testing… (the window shows the results; close it when you're done)");
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UserEvent::Done) => {
                let text = lines.lock().unwrap().join("\n");
                let _ = std::fs::write("apple-probe-result.txt", format!("{text}\n"));
                println!("saved apple-probe-result.txt");
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
}
