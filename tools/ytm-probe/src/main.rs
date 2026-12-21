//! Phase 0 test: YouTube Music in pure Rust, no browser.
//!
//!     ytm-probe "song name"           search, then play the first result through your speakers
//!     ytm-probe --diag "song name"    search, then try every YouTube client and say which can play it
//!     ytm-probe --check "song name"   search, then download and decode it without playing (no sound card needed)

use lamp_core::{Source, Stream};
use std::io::Write;
use std::time::Duration;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter("warn").init();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let check = args.first().is_some_and(|a| a == "--check");
    if check {
        args.remove(0);
    }
    let diag = args.first().is_some_and(|a| a == "--diag");
    if diag {
        args.remove(0);
    }
    let query = if args.is_empty() { "midnight city m83".to_string() } else { args.join(" ") };

    let ytm = lamp_ytm::YouTubeMusic::new(Some(&lamp_ytm::YouTubeMusic::default_storage_dir()))?;

    // YouTube now wants a signed-in account before it gives out audio. Sign in once; it's remembered.
    if args.first().is_some_and(|a| a == "--sign-out") {
        ytm.sign_out().await?;
        println!("signed out");
        return Ok(());
    }
    if !ytm.is_signed_in().await {
        let code = ytm.begin_sign_in().await?;
        println!("\nSign in to YouTube Music once:");
        println!("  1. open   {}", code.url);
        println!("  2. enter  {}", code.code);
        println!("  3. pick your Google account (lamp never sees your password)\n");
        ytm.finish_sign_in(&code).await?;
        println!("signed in, remembered for next time\n");
    }
    let t0 = std::time::Instant::now();
    let results = ytm.search_tracks(&query).await?;
    println!("search \"{query}\": {} tracks in {:?}", results.len(), t0.elapsed());
    for (i, t) in results.iter().take(5).enumerate() {
        println!("  {}. {} - {} ({})", i + 1, t.title, t.artist_line(), t.id);
    }
    let track = results.first().ok_or_else(|| anyhow::anyhow!("nothing found"))?.clone();

    if diag {
        println!("\ntrying every YouTube client for {} ({}):", track.title, track.id);
        for line in ytm.diagnose(&track.id).await {
            println!("  {line}");
        }
        return Ok(());
    }

    let t0 = std::time::Instant::now();
    let Stream::Url { url, mime, loudness_db } = ytm.stream(&track).await? else { unreachable!() };
    println!("stream: {} (loudness {:?} dB) in {:?}", mime.unwrap_or_default(), loudness_db, t0.elapsed());

    let mix = ytm.mix(&track).await.map(|m| m.len()).unwrap_or(0);
    println!("endless mix from this song: {mix} tracks");

    if check {
        let t0 = std::time::Instant::now();
        let url2 = url.clone();
        let (rate, ch, secs) = tokio::task::spawn_blocking(move || lamp_audio::decode_check_url(&url2)).await??;
        println!("decoded OK: {rate} Hz, {ch} ch, {secs:.1}s of audio, in {:?}", t0.elapsed());
        println!("PASS");
        return Ok(());
    }

    println!("playing {} - {} ... (Ctrl+C to stop)", track.title, track.artist_line());
    // cpal streams stay on the thread that made them, so this blocks right here
    let pb = tokio::task::block_in_place(|| lamp_audio::play_url(&url))?;
    let total = track.duration_ms.map(|ms| ms / 1000).unwrap_or(0);
    while !pb.finished() {
        let p = pb.position().as_secs();
        print!("\r  {}:{:02} / {}:{:02}   ", p / 60, p % 60, total / 60, total % 60);
        std::io::stdout().flush().ok();
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    println!("\nPASS");
    Ok(())
}
