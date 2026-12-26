//! `early dir`: how lamp does on a song it hears for the first time, with only the next half minute known: drops it goes for
//! that aren't any once the whole song is known, and drops it misses. (`dir`: shapes from lamp's cache.)
use lamp_core::shape::Shape;
fn main() {
    let dir = std::env::args().nth(1).expect("a folder");
    let talk = std::env::args().nth(2).is_some();
    let (mut all, mut hit, mut wrong, mut early, mut songs) = (0, 0, 0, 0, 0);
    let mut seen = std::collections::HashSet::new();
    let mut names: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("shape")).collect();
    names.sort();
    for f in names {
        let b = std::fs::read(&f).unwrap();
        if !seen.insert(b.clone()) || b.len() < 3 * 900 {
            continue;
        }
        let real = Shape::from_bytes(&b).plan();
        if !real.whole {
            continue;
        }
        songs += 1;
        let end = (b.len() / 3) as f32 * 0.1;
        let mut went: Vec<f32> = vec![];
        let mut t = 0.;
        while t < end {
            let known = t + (12. + t * 1.5).min(34.);
            let n = ((known * 10.) as usize * 3).min(b.len());
            let mut s = Shape::from_bytes(&b[..n]);
            s.lasts(end);
            let p = s.plan();
            // it jumps when a drop is where the song is now
            went.extend(p.drops.iter().map(|d| d.at).filter(|d| (t..t + 1.).contains(d) && !went.iter().any(|w| (w - d).abs() < 2.)).collect::<Vec<_>>());
            t += 1.;
        }
        let ok = |a: f32, l: &[f32]| l.iter().any(|b| (a - b).abs() < 1.);
        let truth: Vec<f32> = real.drops.iter().map(|d| d.at).collect();
        all += truth.len();
        hit += truth.iter().filter(|d| ok(**d, &went)).count();
        let bad: Vec<f32> = went.iter().copied().filter(|d| !ok(*d, &truth)).collect();
        wrong += bad.len();
        early += bad.iter().filter(|d| **d < 25.).count();
        if talk {
            println!("{} {:.0}s real {truth:.1?} wrong {bad:.1?} missed {:.1?}", &f.file_name().unwrap().to_string_lossy()[..13], end, truth.iter().copied().filter(|d| !ok(*d, &went)).collect::<Vec<_>>());
        }
    }
    println!("{songs} songs, {all} drops: {hit} hit, {} missed; {wrong} wrong ones, {early} of them in the first 25 seconds", all - hit);
}
