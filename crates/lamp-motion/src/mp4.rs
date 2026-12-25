//! Just enough of MP4 to get at the pictures of a film sent in pieces: how to set the decoder up, and where each one is.

#[derive(Default, Clone, Debug)]
pub struct Head {
    /// what the decoder needs before a picture that stands by itself, ready to feed
    pub setup: Vec<u8>,
    /// how many bytes give the length of each part of a picture
    pub len: usize,
    /// ticks in a second
    pub scale: u32,
    /// a picture's length in ticks, unless it says otherwise
    usual: u32,
}
pub struct Sample {
    pub at: usize,
    pub size: usize,
    pub ticks: u32,
}

fn n32(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize)
}
/// The boxes in `b`: name, where its insides start, where it ends.
fn boxes(b: &[u8], mut i: usize, end: usize) -> Vec<([u8; 4], usize, usize)> {
    let mut out = vec![];
    while i + 8 <= end {
        let (Some(mut n), mut inside) = (n32(b, i), i + 8) else { break };
        let name: [u8; 4] = b[i + 4..i + 8].try_into().unwrap();
        if n == 1 {
            let Some(big) = n32(b, i + 12) else { break };
            (n, inside) = (big, i + 16);
        } else if n == 0 {
            n = end - i;
        }
        if n < 8 || i + n > end {
            break;
        }
        out.push((name, inside, i + n));
        i += n;
    }
    out
}
fn deep(b: &[u8], from: (usize, usize), path: &[&[u8; 4]]) -> Option<(usize, usize)> {
    path.iter().try_fold(from, |(i, end), p| boxes(b, i, end).into_iter().find(|x| x.0 == **p).map(|x| (x.1, x.2)))
}

/// From the first piece, which has no pictures in it.
pub fn head(b: &[u8]) -> Option<Head> {
    let all = (0, b.len());
    let trak = deep(b, all, &[b"moov", b"trak"])?;
    let mdhd = deep(b, trak, &[b"mdia", b"mdhd"])?.0;
    let scale = n32(b, mdhd + if b[mdhd] == 1 { 20 } else { 12 })? as u32;
    let stsd = deep(b, trak, &[b"mdia", b"minf", b"stbl", b"stsd"])?;
    let entry = boxes(b, stsd.0 + 8, stsd.1).into_iter().find(|x| matches!(&x.0, b"avc1" | b"avc3"))?;
    let c = deep(b, (entry.1 + 78, entry.2), &[b"avcC"])?.0;
    let len = (*b.get(c + 4)? & 3) as usize + 1;
    let (mut setup, mut i) = (vec![], c + 5);
    for mask in [0x1f, 0xff] {
        let n = *b.get(i)? & mask;
        i += 1;
        for _ in 0..n {
            let l = u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize;
            setup.extend_from_slice(&[0, 0, 0, 1]);
            setup.extend_from_slice(b.get(i + 2..i + 2 + l)?);
            i += 2 + l;
        }
    }
    let usual = deep(b, all, &[b"moov", b"mvex", b"trex"]).and_then(|t| n32(b, t.0 + 12)).unwrap_or(0) as u32;
    Some(Head { setup, len, scale: scale.max(1), usual })
}

/// The pictures in one piece.
pub fn samples(b: &[u8], h: &Head) -> Vec<Sample> {
    let mut out = vec![];
    let mut start = 0;
    for (name, inside, end) in boxes(b, 0, b.len()) {
        if &name == b"moof" {
            let _ = moof(b, start, (inside, end), h, &mut out);
        }
        start = end;
    }
    out
}
fn moof(b: &[u8], start: usize, me: (usize, usize), h: &Head, out: &mut Vec<Sample>) -> Option<()> {
    let traf = deep(b, me, &[b"traf"])?;
    let (mut usual, mut usual_size) = (h.usual, 0usize);
    if let Some((i, _)) = deep(b, traf, &[b"tfhd"]) {
        let flags = n32(b, i)? & 0xffffff;
        let mut p = i + 8 + if flags & 1 != 0 { 8 } else { 0 } + if flags & 2 != 0 { 4 } else { 0 };
        if flags & 8 != 0 {
            usual = n32(b, p)? as u32;
            p += 4;
        }
        if flags & 16 != 0 {
            usual_size = n32(b, p)?;
        }
    }
    for (name, i, _) in boxes(b, traf.0, traf.1) {
        if &name != b"trun" {
            continue;
        }
        let (flags, n) = (n32(b, i)? & 0xffffff, n32(b, i + 4)?);
        let mut p = i + 8;
        let mut at = start;
        if flags & 1 != 0 {
            at = start.checked_add_signed(n32(b, p)? as u32 as i32 as isize)?;
            p += 4;
        }
        if flags & 4 != 0 {
            p += 4;
        }
        for _ in 0..n {
            let mut one = |on: usize, other: usize| -> Option<usize> {
                if flags & on == 0 {
                    return Some(other);
                }
                p += 4;
                n32(b, p - 4)
            };
            let ticks = one(0x100, usual as usize)? as u32;
            let size = one(0x200, usual_size)?;
            one(0x400, 0)?;
            one(0x800, 0)?;
            if at + size > b.len() {
                return None;
            }
            out.push(Sample { at, size, ticks });
            at += size;
        }
    }
    Some(())
}

/// A picture the way the decoder wants it: every part with a mark before it, not its length. True if it stands by itself.
pub fn feed(b: &[u8], h: &Head, out: &mut Vec<u8>) -> bool {
    let whole = parts(b, h.len).any(|p| p.first().is_some_and(|x| x & 0x1f == 5));
    out.clear();
    if whole {
        out.extend_from_slice(&h.setup);
    }
    for p in parts(b, h.len) {
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(p);
    }
    whole
}
fn parts(b: &[u8], len: usize) -> impl Iterator<Item = &[u8]> {
    let mut i = 0;
    std::iter::from_fn(move || {
        let n = b.get(i..i + len)?.iter().fold(0usize, |n, x| n << 8 | *x as usize);
        let p = b.get(i + len..i + len + n)?;
        i += len + n;
        Some(p)
    })
}
