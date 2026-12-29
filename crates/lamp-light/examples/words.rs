//! `words song.json ...` (`song::About` as JSON): the parts it finds from the words alone, and what they set off. Prints no lyrics.
use lamp_light::song::{About, Known};
fn main() {
    for f in std::env::args().skip(1) {
        let a: About = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let s = Known::new(a).work_out();
        println!("{} {:.0}s {:.0} bpm, {} tender {:.2}: {}", s.about.title, s.about.seconds, s.beats.bpm, s.name(), s.tender, s.parts.iter().map(|p| format!("{:.0} {:?}", p.from, p.kind)).collect::<Vec<_>>().join(", "));
        println!("   {} words timed; does: {}", s.sung.len(), s.said.iter().map(|x| format!("{:.0} {:?}", x.at, x.act)).collect::<Vec<_>>().join(", "));
    }
}
