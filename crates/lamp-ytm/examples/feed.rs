//! What Home shows a visitor: `cargo run -p lamp-ytm --example feed [chip]`
use lamp_core::Card;
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let y = lamp_ytm::YouTubeMusic::new(Some(&std::env::temp_dir()))?;
    let mut f = y.feed(None).await?;
    println!("chips: {:?}", f.chips.iter().map(|c| &c.name).collect::<Vec<_>>());
    if let Some(c) = std::env::args().nth(1).and_then(|n| f.chips.iter().find(|c| c.name == n).cloned()) {
        f = y.feed(Some(&c.params)).await?;
    }
    for page in 0..8 {
        for s in &f.shelves {
            println!("[{page}] {} | {} | {}{}", s.over, s.title, s.cards.len(), if s.songs { " songs" } else { "" });
            for c in s.cards.iter().take(2) {
                match c {
                    Card::Song { track, wide, sub } => println!("      song {} by {:?} on {:?} wide {wide} ({sub}) {:?}", track.title, track.artists, track.album, track.duration_ms),
                    c => println!("      {c:?}").to_owned(),
                }
            }
        }
        let Some(m) = &f.more else { break };
        f = y.feed_more(m).await?;
    }
    Ok(())
}
