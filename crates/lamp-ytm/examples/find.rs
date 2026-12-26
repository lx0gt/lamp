//! What a search gives: cargo run -p lamp-ytm --example find -- words
use lamp_core::Source;
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let y = lamp_ytm::YouTubeMusic::new(Some(&std::env::temp_dir().join("lamp-find")))?;
    // COUNTRY=AE: as seen from there. VIDEOS=1: among the videos
    if let Ok(c) = std::env::var("COUNTRY") {
        y.set_country(&c);
    }
    let q = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    let found = if std::env::var("VIDEOS").is_ok() { y.videos(&q).await? } else { y.search_tracks(&q).await? };
    for t in found {
        println!("{:<14}{:?}  by {:?}  on {:?}  {:?}s", t.id, t.title, t.artists, t.album, t.duration_ms.map(|d| d / 1000));
    }
    Ok(())
}
