//! What's on an album: cargo run -p lamp-ytm --example album -- "name" "artist"
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let y = lamp_ytm::YouTubeMusic::new(Some(&std::env::temp_dir().join("lamp-find")))?;
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (card, songs) = match y.album(&a[0], &a[1]).await {
        Ok(a) => a,
        Err(e) => {
            println!("no page: {e}");
            y.album_from_songs(&a[0], &a[1]).await?
        }
    };
    println!("{} by {}, {:?}, {} songs", card.name, card.artist, card.year, songs.len());
    for t in songs {
        println!("  {:<14}{}  {:?}s", t.id, t.title, t.duration_ms.map(|d| d / 1000));
    }
    Ok(())
}
