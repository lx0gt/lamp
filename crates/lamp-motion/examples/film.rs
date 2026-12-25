//! cargo run --release -p lamp-motion --example film -- artist "Slayyyter" [out_dir] · or: album "BRAT" "Charli xcx"
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let f = if a[0] == "artist" { lamp_motion::artist(&a[1])? } else { lamp_motion::album(&a[1], &a[2])? };
    println!("logo {:?}\nwide {:?}\nsquare {:?}\nphoto {:?}", f.logo.as_ref().map(|p| p.at(1200, "png")), f.wide.as_ref().map(|f| &f.at), f.square.as_ref().map(|f| &f.at), f.photo.as_ref().map(|p| p.at(1600, "jpg")));
    let Some(film) = f.wide.or(f.square) else { return Ok(()) };
    let t = std::time::Instant::now();
    let (tx, rx) = std::sync::mpsc::channel();
    let p = lamp_motion::Player::start(&film.at, 1280, (), move || { let _ = tx.send(()); });
    let secs = std::env::var("SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(6.);
    let (mut n, mut first) = (0, 0.);
    while t.elapsed().as_secs_f32() < secs {
        if rx.recv_timeout(std::time::Duration::from_secs(10)).is_err() { println!("nothing came"); break }
        let Some(f) = p.take() else { continue };
        if n == 0 { first = t.elapsed().as_secs_f32(); println!("{}x{}, first after {first:.2} s", f.w, f.h) }
        if n % 45 == 0 {
            let mut px = f.px.clone(); px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
            image::RgbaImage::from_raw(f.w, f.h, px).unwrap().save(format!("/tmp/film-{}.png", n / 45))?;
        }
        n += 1;
    }
    println!("{n} pictures, {:.1} a second", n as f32 / (t.elapsed().as_secs_f32() - first));
    Ok(())
}
