//! `cargo run -p lamp-ytm --example pages -- radiohead "in rainbows" nude`: what artist, album and video lookups answer.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let y = lamp_ytm::YouTubeMusic::new(None)?;
    let r = y.artist(&a[0]).await?;
    println!("{}: {} songs, {} albums, picture {:?}", r.name, r.tracks.len(), r.albums.len(), r.artwork);
    for t in r.tracks.iter().take(4) { println!("   {} · {:?} · {:?}", t.title, t.album, t.duration_ms); }
    for t in r.albums.iter().take(4) { println!("   [{}] {:?} single {} by {:?}", t.name, t.year, t.single, t.artist); }
    let (c, t) = y.album(&a[1], &a[0]).await?;
    println!("{} ({:?}): {:?}", c.name, c.year, t.iter().map(|t| t.title.as_str()).collect::<Vec<_>>());
    for v in y.videos(&format!("{} {}", a[2], a[0])).await?.iter().take(6) { println!("   video {} · {} · {} · {:?}", v.id, v.title, v.artist_line(), v.duration_ms); }
    let f = y.faces(&a[0]).await?;
    println!("faces {:?} albums {}", f.0.iter().map(|x| &x.0).take(5).collect::<Vec<_>>(), f.1.len());
    Ok(())
}
