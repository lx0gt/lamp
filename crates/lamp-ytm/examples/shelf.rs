//! `shelf out.json "artist" "artist" …`: a pretend library, to look at lamp with something in it (LAMP_LIBRARY=out.json).
use lamp_core::Source;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let y = lamp_ytm::YouTubeMusic::new(Some(&std::env::temp_dir().join("lamp-shelf-example"))).unwrap();
    let mut all = Vec::new();
    for q in &a[1..] {
        match rt.block_on(y.search_tracks(q)) {
            Ok(t) => all.extend(t.into_iter().filter(|t| t.album.is_some()).take(5)),
            Err(e) => eprintln!("{q}: {e}"),
        }
    }
    let lists: Vec<_> = ["late night drive", "gym", "sad girl hours", "Replay 2026", "road to al ain", "rave", "khaleeji", "2016", "sleep", "new stuff"].iter().enumerate().map(|(i, n)| serde_json::json!({ "p": { "id": format!("p{i}"), "name": n, "artwork": all.get(i * 5).and_then(|t| t.artwork.clone()), "track_count": 9 + i * 7 }, "from": { "On": if i % 3 == 0 { "AppleMusic" } else { "YouTubeMusic" } } })).collect();
    std::fs::write(&a[0], serde_json::to_vec(&serde_json::json!([[["YouTubeMusic", all]], lists])).unwrap()).unwrap();
    println!("{} songs", all.len());
}
