//! What a search gives: cargo run -p lamp-ytm --example find -- words
use lamp_core::Source;
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let y = lamp_ytm::YouTubeMusic::new(Some(&std::env::temp_dir().join("lamp-find")))?;
    let q = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    for t in y.search_tracks(&q).await? {
        println!("{:<14}{:?}  by {:?}  on {:?}  {:?}s", t.id, t.title, t.artists, t.album, t.duration_ms.map(|d| d / 1000));
    }
    Ok(())
}
