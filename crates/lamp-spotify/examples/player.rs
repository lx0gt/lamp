//! `cargo run -p lamp-spotify --example player`: fetch Spotify's own player, start it hidden, talk to it, put it away.
//! No account needed, so it runs on every build and says so if Spotify changes something.
use lamp_spotify::soloist::Soloist;
use std::time::Duration;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let dir = std::env::temp_dir().join(format!("lamp-player-{}", std::process::id()));
    let s = Soloist::new(&dir, std::sync::Arc::new(|e| println!("{e:?}")));
    assert!(s.set_key("two words").await.is_err() && !s.has_key());
    let t = std::time::Instant::now();
    s.set_key("not-a-real-key-0000").await?;
    println!("fetched and given a key in {:?}", t.elapsed());
    assert!(s.has_key());
    let t = std::time::Instant::now();
    s.start().await?;
    println!("up in {:?}", t.elapsed());
    s.start().await?; // already there
    assert!(!s.wait_in(Duration::from_secs(3)).await, "nobody signed in");
    assert!(s.load("4uLU6hMCjMI75M1A2tKUQC", 0.5).await.is_err());
    let pid: u32 = std::fs::read_to_string(dir.join("player/data/soloist.pid"))?.trim().parse()?;
    s.stop().await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let list = if cfg!(windows) { std::process::Command::new("tasklist").args(["/FI", &format!("PID eq {pid}")]).output()? } else { std::process::Command::new("ps").args(["-p", &pid.to_string(), "-o", "stat="]).output()? };
    let list = String::from_utf8_lossy(&list.stdout).to_string();
    assert!(!list.contains("soloist") && !list.trim().starts_with('S'), "still running: {list}");
    s.start().await?; // and again after that
    s.forget().await;
    assert!(!s.has_key());
    let _ = std::fs::remove_dir_all(&dir);
    println!("all good");
    Ok(())
}
