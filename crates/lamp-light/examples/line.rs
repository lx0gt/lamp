//! `line ip port who key(hex) seconds`: opens the line to a bridge (or something that pretends to be one) and plays a show.
use lamp_light::{line::Line, place::Place, show::Show, song::{About, Known}};
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = std::time::Instant::now();
    let mut l = Line::open(a[0].parse()?, a[1].parse()?, &a[2], &a[3], "1a8d99cc-967b-44f2-9202-43f976c0fa6b")?;
    println!("open after {:?}", t.elapsed());
    let mut s = Show::new(Place::five(7));
    s.play(Known::new(About { title: "x".into(), genre: "Dance".into(), seconds: 200., ..Default::default() }).work_out().into());
    for i in 0..(a[4].parse::<f32>()? * 50.) as i32 {
        s.step(60. + i as f32 / 50., 0.02, true, None);
        l.show(&s.place, s.lit())?;
        std::thread::sleep(std::time::Duration::from_millis(20));
        anyhow::ensure!(!l.over(), "hung up");
    }
    Ok(())
}
