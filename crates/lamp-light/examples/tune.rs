//! `tune song.f32 ...` (44.1 kHz stereo floats): what it makes of songs, and how much light that is.
use lamp_light::{place::Place, show::Show, song::{About, Known, Taker}};
fn main() {
    let show = std::env::var("SHOW").is_ok();
    let mut sums = vec![];
    for f in std::env::args().skip(1) {
        let b = std::fs::read(&f).unwrap();
        let s: Vec<f32> = b.chunks_exact(8).map(|c| (f32::from_le_bytes(c[..4].try_into().unwrap()) + f32::from_le_bytes(c[4..].try_into().unwrap())) / 2.).collect();
        let secs = s.len() as f32 / 44100.;
        let name = f.rsplit('/').next().unwrap().trim_end_matches(".f32").to_string();
        let mut k = Known::new(About { key: name.clone(), title: name.clone(), who: name.replace('_', " ").to_lowercase(), seconds: secs, genre: std::env::var("GENRE").unwrap_or_default(), ..Default::default() });
        Taker::new(44100., 0., true).take(&mut k, &s, |_, _| {});
        let song = std::sync::Arc::new(k.work_out());
        let mut w = Show::new(Place::five(7));
        w.play(song.clone());
        let mut m = vec![];
        let mut does = std::collections::BTreeMap::<&str, u32>::new();
        for i in 0..(secs * 50.) as usize {
            let l = w.step(i as f32 / 50., 0.02, true, None);
            let v = l.iter().take(5).map(|l| l.lev).sum::<f32>() / 5.;
            m.push(v);
            *does.entry(w.doing).or_default() += 1;
        }
        let n = m.len() as f32;
        let mean = m.iter().sum::<f32>() / n;
        let dark = m.iter().filter(|v| **v < 0.06).count() as f32 / n;
        let top = m.iter().copied().fold(0., f32::max);
        println!("{:<44} {:>5.1} bpm {:<14} tender {:.2} heavy {:.2} drops {:?} light {:.3} dark {:.0}% top {:.2} {:?}", &name[..name.len().min(44)], song.beats.bpm, song.name(), song.tender, song.heavy, song.drops.iter().map(|d| (d.at * 10.).round() / 10.).collect::<Vec<_>>(), mean, dark * 100., top, does.keys().collect::<Vec<_>>());
        if show {
            for p in &song.parts { println!("    {:>6.1} {:?} {:.2}", p.from, p.kind, p.size); }
        }
        sums.push((mean, dark, top));
    }
    let n = sums.len().max(1) as f32;
    println!("all: light {:.3}, dark {:.0}% of the time, top {:.2}", sums.iter().map(|s| s.0).sum::<f32>() / n, sums.iter().map(|s| s.1).sum::<f32>() / n * 100., sums.iter().map(|s| s.2).sum::<f32>() / n);
}
