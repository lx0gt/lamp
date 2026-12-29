//! The line to the bridge: what every lamp should look like, fifty times a second. The bridge has to be told to listen
//! first (that's an ordinary web request, the app does it), and stops by itself when nothing comes for ten seconds.

use crate::{colour::xyb, dtls::Dtls, place::Place, show::Lit};
use anyhow::Result;
use std::net::{IpAddr, SocketAddr};

pub const PORT: u16 = 2100;

/// One picture, the way Hue wants it (HueStream 2, colours as x, y and brightness).
pub fn picture(area: &str, seq: u8, place: &Place, lit: &[Lit]) -> Vec<u8> {
    let mut b = b"HueStream".to_vec();
    b.extend([2, 0, seq, 0, 0, 1, 0]);
    let mut id = area.as_bytes().to_vec();
    id.resize(36, b' ');
    b.extend(id);
    // twenty is as many as fit
    for (l, v) in place.lamps.iter().zip(lit).take(20) {
        b.push(l.spot.id);
        b.extend(xyb(v.col, v.lev).iter().flat_map(|v| v.to_be_bytes()));
    }
    b
}

pub struct Line {
    dtls: Dtls,
    area: String,
    seq: u8,
}
impl Line {
    /// `who`: the bridge's name for this app, `key`: the client key it gave out, in hex.
    pub fn open(ip: IpAddr, port: u16, who: &str, key: &str, area: &str) -> Result<Self> {
        let key: Option<Vec<u8>> = (0..key.len() / 2).map(|i| u8::from_str_radix(key.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
        let key = key.filter(|k| !k.is_empty()).ok_or_else(|| anyhow::anyhow!("the bridge has to be connected again"))?;
        Ok(Self { dtls: Dtls::open(SocketAddr::new(ip, port), who.as_bytes(), &key)?, area: area.into(), seq: 0 })
    }
    pub fn show(&mut self, place: &Place, lit: &[Lit]) -> Result<()> {
        self.seq = self.seq.wrapping_add(1);
        self.dtls.send(&picture(&self.area, self.seq, place, lit))
    }
    pub fn over(&mut self) -> bool {
        self.dtls.over()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn looks_like_the_manual_says() {
        let p = Place::five(0);
        let b = picture("1a8d99cc-967b-44f2-9202-43f976c0fa6b", 7, &p, &vec![Lit { col: [1., 0., 0.], lev: 1. }; 5]);
        assert_eq!(b.len(), 16 + 36 + 5 * 7);
        assert_eq!(&b[..16], b"HueStream\x02\x00\x07\x00\x00\x01\x00");
        assert_eq!(&b[16..52], b"1a8d99cc-967b-44f2-9202-43f976c0fa6b");
        assert_eq!((b[52], b[59], &b[57..59]), (0, 1, &[0xff, 0xff][..]));
    }
}
