//! Phase 0 test: YouTube Music in lamp's hybrid setup.
//! Search, sign-in and the song list come from Rust (rustypipe); the sound comes from a hidden YouTube Music page.
//!
//!     ytm-probe "song name"           search, then play the first result through the hidden page
//!     ytm-probe --show "song name"    same, with the page visible (to sign in to YouTube Music once)
//!     ytm-probe --native "song name"  try pure-Rust playback (currently blocked by YouTube's bot check)
//!     ytm-probe --diag "song name"    try every YouTube client for the pure-Rust path and report

use lamp_core::{Source, Stream};
use std::io::Write;
use std::time::Duration;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;

fn main() -> anyhow::Result<()> {
    // Plain text: Windows PowerShell 5 shows colour codes as junk.
    tracing_subscriber::fmt().with_env_filter("warn").with_ansi(false).init();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut flag = |name: &str| {
        let on = args.first().is_some_and(|a| a == name);
        if on {
            args.remove(0);
        }
        on
    };
    let (show, native, diag, check) = (flag("--show"), flag("--native"), flag("--diag"), flag("--check"));
    let query = if args.is_empty() { "midnight city m83".to_string() } else { args.join(" ") };

    let rt = tokio::runtime::Runtime::new()?;
    let ytm = lamp_ytm::YouTubeMusic::new(Some(&lamp_ytm::YouTubeMusic::default_storage_dir()))?;
    let t0 = std::time::Instant::now();
    let results = rt.block_on(ytm.search_tracks(&query))?;
    println!("search \"{query}\": {} tracks in {:?}", results.len(), t0.elapsed());
    for (i, t) in results.iter().take(5).enumerate() {
        println!("  {}. {} - {} ({})", i + 1, t.title, t.artist_line(), t.id);
    }
    let track = results.first().ok_or_else(|| anyhow::anyhow!("nothing found"))?.clone();
    let mix = rt.block_on(ytm.mix(&track)).map(|m| m.len()).unwrap_or(0);
    println!("endless mix from this song: {mix} tracks");

    if diag {
        for line in rt.block_on(ytm.diagnose(&track.id)) {
            println!("  {line}");
        }
        return Ok(());
    }
    if native || check {
        return rt.block_on(native_play(&ytm, &track, check));
    }

    // ---- hybrid: the hidden page plays it ----
    let event_loop = EventLoopBuilder::<lamp_webplay::Event>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new()
        .with_title("lamp · YouTube Music audio")
        .with_inner_size(tao::dpi::LogicalSize::new(1000.0, 700.0))
        .with_visible(show)
        .build(&event_loop)?;
    let data_dir = lamp_ytm::YouTubeMusic::default_storage_dir().with_file_name("webview");
    let (player, _ctx) = lamp_webplay::YtmWebPlayer::new(&window, lamp_webplay::Options { data_dir }, move |ev| {
        let _ = proxy.send_event(ev);
    })?;
    player.load(&track.id)?;
    println!("playing {} - {} (Ctrl+C to stop){}", track.title, track.artist_line(), if show { "" } else { "  · page hidden" });

    let started = std::time::Instant::now();
    let mut said_ready = false;
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(lamp_webplay::Event::Time { pos, dur, playing, ready, ad, signed_in, .. }) => {
                if ready && !said_ready {
                    said_ready = true;
                    println!("  sound started after {:?} · signed in to the page: {signed_in:?}", started.elapsed());
                }
                let (p, d) = (pos as u64, dur as u64);
                print!("\r  {}:{:02} / {}:{:02}  {}{}      ", p / 60, p % 60, d / 60, d % 60,
                    if playing { "▶" } else { "⏸" }, if ad { "  (ad, muted)" } else { "" });
                std::io::stdout().flush().ok();
                if !ready && started.elapsed() > Duration::from_secs(25) && !said_ready {
                    println!("\n  no sound after 25s. Run again with --show to see the page (it may want you to sign in).");
                    said_ready = true;
                }
            }
            Event::UserEvent(lamp_webplay::Event::Ended { .. }) => {
                println!("\nPASS · song played to the end");
                *flow = ControlFlow::Exit;
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => *flow = ControlFlow::Exit,
            _ => {}
        }
        let _ = &player;
    });
}

async fn native_play(ytm: &lamp_ytm::YouTubeMusic, track: &lamp_core::Track, check: bool) -> anyhow::Result<()> {
    if !ytm.has_code_sign_in().await {
        let code = ytm.begin_sign_in().await?;
        println!("\nSign in once: open {} and enter {}\n", code.url, code.code);
        ytm.finish_sign_in(&code).await?;
    }
    let Stream::Url { url, .. } = ytm.stream(track).await? else { unreachable!() };
    if check {
        let (rate, ch, secs) = tokio::task::spawn_blocking(move || lamp_audio::decode_check_url(&url)).await??;
        println!("decoded OK: {rate} Hz, {ch} ch, {secs:.1}s\nPASS");
        return Ok(());
    }
    let pb = tokio::task::block_in_place(|| lamp_audio::play_url(&url))?;
    while !pb.finished() {
        let p = pb.position().as_secs();
        print!("\r  {}:{:02}   ", p / 60, p % 60);
        std::io::stdout().flush().ok();
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    println!("\nPASS");
    Ok(())
}
