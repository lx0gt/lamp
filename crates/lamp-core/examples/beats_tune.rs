//! `beats_tune refs/ fines/`: looks for better numbers for `grid.rs`. refs: what another tracker says (seconds, beat of
//! the bar), fines: the same songs from `beats.rs`.
use lamp_core::{fine::Fine, grid::{Grid, TUNED}};
fn f(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || b.is_empty() { return 0.; }
    let near = |a: &[f32], b: &[f32]| a.iter().filter(|x| { let i = b.partition_point(|y| y < x); [i.wrapping_sub(1), i].iter().any(|i| b.get(*i).is_some_and(|y| (y - **x).abs() < 0.05)) }).count() as f32 / a.len() as f32;
    let (p, q) = (near(a, b), near(b, a));
    2. * p * q / (p + q + 1e-6)
}
/// As good as it gets when half or double the tempo is right as well (`Show` counts slow ones twice).
fn grade(e: &[f32], r: &[f32]) -> f32 {
    let mut double: Vec<f32> = r.windows(2).flat_map(|w| [w[0], (w[0] + w[1]) / 2.]).collect();
    double.push(*r.last().unwrap());
    let h = |k: usize| r.iter().copied().skip(k).step_by(2).collect::<Vec<_>>();
    f(e, r).max(0.97 * f(e, &double)).max(0.97 * f(e, &h(0))).max(0.97 * f(e, &h(1)))
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let songs: Vec<(Fine, Vec<f32>)> = std::fs::read_dir(&a[0]).unwrap().filter_map(|e| {
        let p = e.ok()?.path();
        let r: Vec<f32> = std::fs::read_to_string(&p).ok()?.lines().filter_map(|l| l.split(' ').next()?.parse().ok()).collect();
        let b = std::fs::read(format!("{}/{}.fine", a[1], p.file_stem()?.to_str()?)).ok()?;
        (r.len() > 8).then(|| (Fine::from_bytes(&b), r))
    }).collect();
    let score = |k: &[f32; 13]| -> f32 {
        std::thread::scope(|s| {
            let t: Vec<_> = songs.chunks(songs.len().div_ceil(2)).map(|c| s.spawn(move || c.iter().map(|(fine, r)| { let g = Grid::with(fine, &[], k); let t: Vec<f32> = g.ticks.iter().map(|t| t.at).collect(); let v = grade(&t, r); v + 0.3 * (v > 0.85) as u8 as f32 }).sum::<f32>())).collect();
            t.into_iter().map(|t| t.join().unwrap()).sum::<f32>() / songs.len() as f32
        })
    };
    let mut k = TUNED;
    let t = std::time::Instant::now();
    let mut best = score(&k);
    println!("{} songs, {best:.4} in {:?}", songs.len(), t.elapsed());
    let mut step = [0.2, 0.2, 0.3, 0.3, 0.3, 0.3, 0.3, 0.3, 0.3, 12., 0.2, 120., 0.7];
    for round in 0..4 {
        for i in 0..13 {
            for s in [1., -1.] {
                loop {
                    let mut n = k;
                    n[i] = (n[i] + s * step[i]).max(0.);
                    let v = score(&n);
                    if v <= best + 1e-4 { break; }
                    (best, k) = (v, n);
                    println!("{round} {i}: {best:.4} {k:?}");
                }
            }
        }
        step = step.map(|s| s * 0.55);
    }
}
