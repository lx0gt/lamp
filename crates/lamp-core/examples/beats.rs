//! `beats out/ song.f32 ...`: every beat of each song, the way `grid.rs` has them and the way `tempo.rs` hears them live,
//! one file each, to be held against another beat tracker (44.1 kHz stereo floats, raw).
use lamp_core::{fine::{Fine, Sieve}, grid::Grid, shape::{thirds, Shape}, sound::Ear, tempo::Tempo};
fn main() {
    let mut a = std::env::args().skip(1);
    let out = a.next().unwrap();
    std::fs::create_dir_all(&out).unwrap();
    let live = std::env::var("LIVE").is_ok();
    for f in a {
        let name = f.rsplit('/').next().unwrap().trim_end_matches(".f32").to_string();
        let kept = format!("{out}/{name}.fine");
        let fine = match std::fs::read(&kept) {
            Ok(b) if !live => Fine::from_bytes(&b),
            _ => {
                let s: Vec<f64> = std::fs::read(&f).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64).collect();
                let mut v = Sieve::new(44_100.);
                let g: Vec<u8> = s.chunks_exact(2).filter_map(|c| v.push((c[0] + c[1]) / 2.)).flatten().collect();
                let mut fine = Fine::default();
                fine.put(0., &g);
                std::fs::write(&kept, fine.bytes()).unwrap();
                if live {
                    let (mut t, mut n, mut last, mut b) = (Tempo::default(), 0, 0f32, vec![]);
                    Ear::new(44_100.).listen(&s, 1., |_, h| {
                        n += 1;
                        let x = t.hear(&h.spec, 1. / 60.);
                        if x.phase < last - 0.5 && x.sure > 0.2 {
                            b.push(format!("{:.3} 0 {:.2}", n as f32 / 60. - x.phase * 60. / x.bpm, x.sure));
                        }
                        last = x.phase;
                    });
                    std::fs::write(format!("{out}/{name}.live"), b.join("\n")).unwrap();
                }
                fine
            }
        };
        let kept = format!("{out}/{name}.shape");
        let mut sh = match std::fs::read(&kept) {
            Ok(b) => Shape::from_bytes(&b),
            _ => {
                let s: Vec<f64> = std::fs::read(&f).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64).collect();
                let (mut sh, mut n) = (Shape::default(), 0);
                Ear::new(44_100.).listen(&s, 1., |_, h| { sh.put(n as f32 / 60., thirds(&h.spec)); n += 1; });
                std::fs::write(&kept, sh.bytes()).unwrap();
                sh
            }
        };
        let hints: Vec<(f32, f32)> = sh.plan().sharpen(&fine).drops.iter().filter(|d| d.exact).map(|d| (d.at, 4. * d.power)).collect();
        std::fs::write(format!("{out}/{name}.drops"), hints.iter().map(|d| format!("{:.3}", d.0)).collect::<Vec<_>>().join("\n")).unwrap();
        let g = Grid::of(&fine, if std::env::var("NODROPS").is_ok() { &[] } else { &hints });
        std::fs::write(format!("{out}/{name}.txt"), g.ticks.iter().zip(&g.sure).map(|(t, s)| format!("{:.3} {} {:.2}", t.at, t.of_bar + 1, s)).collect::<Vec<_>>().join("\n")).unwrap();
    }
}
