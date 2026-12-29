//! The one kind of DTLS a Hue bridge speaks: version 1.2 with a key both sides already have
//! (TLS_PSK_WITH_AES_128_GCM_SHA256). RFC 6347, 4279, 5288, 5487. Nothing else is offered or accepted.

use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes128Gcm,
};
use anyhow::{bail, ensure, Context, Result};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::{
    net::{SocketAddr, UdpSocket},
    time::{Duration, Instant},
};

const V12: [u8; 2] = [0xfe, 0xfd];
const SUITE: [u8; 2] = [0x00, 0xa8];
const HANDSHAKE: u8 = 22;
const DATA: u8 = 23;
const CHANGE: u8 = 20;
const ALERT: u8 = 21;

fn mac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("any length will do");
    parts.iter().for_each(|p| m.update(p));
    m.finalize().into_bytes().into()
}
fn prf(secret: &[u8], label: &str, seed: &[&[u8]], n: usize) -> Vec<u8> {
    let seed = [label.as_bytes(), &seed.concat()].concat();
    let (mut a, mut out) = (mac(secret, &[&seed]), vec![]);
    while out.len() < n {
        out.extend(mac(secret, &[&a, &seed]));
        a = mac(secret, &[&a]);
    }
    out.truncate(n);
    out
}

struct Side {
    key: Aes128Gcm,
    salt: [u8; 4],
}
impl Side {
    fn aad(kind: u8, num: &[u8; 8], n: usize) -> [u8; 13] {
        let mut a = [0; 13];
        a[..8].copy_from_slice(num);
        a[8] = kind;
        a[9..11].copy_from_slice(&V12);
        a[11..].copy_from_slice(&(n as u16).to_be_bytes());
        a
    }
    fn nonce(&self, num: &[u8]) -> [u8; 12] {
        let mut n = [0; 12];
        n[..4].copy_from_slice(&self.salt);
        n[4..].copy_from_slice(num);
        n
    }
    fn seal(&self, kind: u8, num: &[u8; 8], msg: &[u8]) -> Result<Vec<u8>> {
        let c = self.key.encrypt((&self.nonce(num)).into(), Payload { msg, aad: &Self::aad(kind, num, msg.len()) }).map_err(|_| anyhow::anyhow!("couldn't encrypt"))?;
        Ok([&num[..], &c].concat())
    }
    fn open(&self, kind: u8, num: &[u8; 8], body: &[u8]) -> Option<Vec<u8>> {
        let (n, c) = body.split_at_checked(8)?;
        let long = c.len().checked_sub(16)?;
        self.key.decrypt((&self.nonce(n)).into(), Payload { msg: c, aad: &Self::aad(kind, num, long) }).ok()
    }
}

/// An open line.
pub struct Dtls {
    sock: UdpSocket,
    out: Side,
    into: Side,
    seq: u64,
}

/// One message of the handshake: what it is, which one, and what's in it.
struct Msg {
    kind: u8,
    num: u16,
    body: Vec<u8>,
}
impl Msg {
    fn bytes(&self) -> Vec<u8> {
        let n = (self.body.len() as u32).to_be_bytes();
        [&[self.kind][..], &n[1..], &self.num.to_be_bytes(), &[0; 3], &n[1..], &self.body].concat()
    }
}
fn record(kind: u8, epoch: u16, seq: u64, body: &[u8]) -> Vec<u8> {
    [&[kind][..], &V12, &num(epoch, seq), &(body.len() as u16).to_be_bytes(), body].concat()
}
fn num(epoch: u16, seq: u64) -> [u8; 8] {
    ((epoch as u64) << 48 | seq & 0xffff_ffff_ffff).to_be_bytes()
}
/// The records in a packet: kind, epoch and number, what's in it.
fn records(mut p: &[u8]) -> Vec<(u8, [u8; 8], &[u8])> {
    let mut out = vec![];
    while p.len() >= 13 {
        let n = u16::from_be_bytes([p[11], p[12]]) as usize;
        let Some(body) = p.get(13..13 + n) else { break };
        out.push((p[0], p[3..11].try_into().unwrap(), body));
        p = &p[13 + n..];
    }
    out
}

/// Puts messages back together that came in pieces, in order.
#[derive(Default)]
struct Inbox {
    parts: Vec<(u16, u8, usize, Vec<Option<u8>>)>,
    next: u16,
}
impl Inbox {
    fn put(&mut self, mut b: &[u8]) {
        while b.len() >= 12 {
            let n24 = |i: usize| (b[i] as usize) << 16 | (b[i + 1] as usize) << 8 | b[i + 2] as usize;
            let (kind, long, num, from, some) = (b[0], n24(1), u16::from_be_bytes([b[4], b[5]]), n24(6), n24(9));
            let Some(piece) = b.get(12..12 + some) else { return };
            if long > 1 << 14 || from + some > long {
                return;
            }
            if num >= self.next {
                let i = self.parts.iter().position(|p| p.0 == num).unwrap_or_else(|| { self.parts.push((num, kind, long, vec![None; long])); self.parts.len() - 1 });
                if self.parts[i].2 == long {
                    piece.iter().enumerate().for_each(|(k, v)| self.parts[i].3[from + k] = Some(*v));
                }
            }
            b = &b[12 + some..];
        }
    }
    fn take(&mut self) -> Option<Msg> {
        let i = self.parts.iter().position(|p| p.0 == self.next && p.3.iter().all(|b| b.is_some()))?;
        let (num, kind, _, body) = self.parts.swap_remove(i);
        self.next += 1;
        Some(Msg { kind, num, body: body.into_iter().flatten().collect() })
    }
}

fn hello(random: &[u8; 32], cookie: &[u8], num: u16) -> Msg {
    let body = [&V12[..], random, &[0], &[cookie.len() as u8], cookie, &[0, 4], &SUITE, &[0x00, 0xff], &[1, 0]].concat();
    Msg { kind: 1, num, body }
}

impl Dtls {
    /// Shakes hands. `who` is the name that goes with the key.
    pub fn open(to: SocketAddr, who: &[u8], key: &[u8]) -> Result<Self> {
        let sock = UdpSocket::bind(if to.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" })?;
        sock.connect(to)?;
        sock.set_read_timeout(Some(Duration::from_millis(100)))?;
        let mut random = [0u8; 32];
        getrandom::fill(&mut random).map_err(|e| anyhow::anyhow!("{e}"))?;
        let mut seq = 0u64;
        let mut inbox = Inbox::default();
        // everything both sides said, from the second hello on
        let mut said: Vec<u8> = vec![];
        let end = Instant::now() + Duration::from_secs(8);

        let mut last = hello(&random, &[], 0);
        let mut flight = |m: &[(u8, Vec<u8>)]| -> Result<()> {
            for (kind, body) in m {
                sock.send(&record(*kind, 0, seq, body))?;
                seq += 1;
            }
            Ok(())
        };
        let (mut server, mut cookie_done) = (None::<[u8; 32]>, false);
        flight(&[(HANDSHAKE, last.bytes())])?;
        let (mut sent, mut wait) = (Instant::now(), Duration::from_millis(300));
        let mut buf = [0u8; 4096];
        'hello: loop {
            ensure!(Instant::now() < end, "the bridge doesn't answer");
            if sent.elapsed() > wait {
                flight(&[(HANDSHAKE, last.bytes())])?;
                (sent, wait) = (Instant::now(), (wait * 5 / 4).min(Duration::from_millis(700)));
            }
            let Some(n) = got(&sock, &mut buf)? else { continue };
            for (kind, num, body) in records(&buf[..n]) {
                if num[..2] != [0, 0] {
                    continue;
                }
                match kind {
                    HANDSHAKE => inbox.put(body),
                    ALERT => bail!("the bridge said no ({})", body.get(1).copied().unwrap_or(0)),
                    _ => {}
                }
            }
            while let Some(m) = inbox.take() {
                match m.kind {
                    // prove that it's really us at this address
                    3 if !cookie_done => {
                        let c = m.body.get(2).and_then(|n| m.body.get(3..3 + *n as usize)).context("a strange answer")?;
                        last = hello(&random, c, 1);
                        said = last.bytes();
                        cookie_done = true;
                        flight(&[(HANDSHAKE, last.bytes())])?;
                        (sent, wait) = (Instant::now(), Duration::from_millis(300));
                    }
                    2 => {
                        if !cookie_done {
                            // it didn't ask: what was said first counts
                            said = last.bytes();
                            cookie_done = true;
                        }
                        let b = &m.body;
                        ensure!(b.len() >= 38 && b[..2] == V12, "a strange answer");
                        let id = b[34] as usize;
                        ensure!(b.get(35 + id..37 + id) == Some(&SUITE[..]), "it wants to talk another way");
                        server = Some(b[2..34].try_into().unwrap());
                        said.extend(m.bytes());
                    }
                    // a hint which key it means: there's only one
                    12 => said.extend(m.bytes()),
                    14 => {
                        said.extend(m.bytes());
                        break 'hello;
                    }
                    _ => bail!("a strange answer"),
                }
            }
        }
        let server = server.context("a strange answer")?;
        let n = (key.len() as u16).to_be_bytes();
        let pre = [&n[..], &vec![0; key.len()], &n, key].concat();
        let master = prf(&pre, "master secret", &[&random, &server], 48);
        let k = prf(&master, "key expansion", &[&server, &random], 40);
        let side = |key: &[u8], salt: &[u8]| Side { key: Aes128Gcm::new(key.into()), salt: salt.try_into().unwrap() };
        let (out, into) = (side(&k[..16], &k[32..36]), side(&k[16..32], &k[36..40]));

        let me = last.num + 1;
        let mine = Msg { kind: 16, num: me, body: [&(who.len() as u16).to_be_bytes()[..], who].concat() };
        said.extend(mine.bytes());
        let done = Msg { kind: 20, num: me + 1, body: prf(&master, "client finished", &[&Sha256::digest(&said)], 12) };
        said.extend(done.bytes());
        let want = prf(&master, "server finished", &[&Sha256::digest(&said)], 12);

        let mut line = Self { sock: sock.try_clone()?, out, into, seq: 0 };
        let mut flight = |line: &mut Self| -> Result<()> {
            let (a, b) = (record(HANDSHAKE, 0, seq, &mine.bytes()), record(CHANGE, 0, seq + 1, &[1]));
            seq += 2;
            let sealed = line.sealed(HANDSHAKE, &done.bytes())?;
            line.sock.send(&[a, b, sealed].concat())?;
            Ok(())
        };
        flight(&mut line)?;
        let (mut sent, mut wait) = (Instant::now(), Duration::from_millis(300));
        loop {
            ensure!(Instant::now() < end, "the bridge didn't accept the key");
            if sent.elapsed() > wait {
                flight(&mut line)?;
                (sent, wait) = (Instant::now(), (wait * 5 / 4).min(Duration::from_millis(700)));
            }
            let Some(n) = got(&line.sock, &mut buf)? else { continue };
            for (kind, num, body) in records(&buf[..n]) {
                match (kind, num[1]) {
                    (ALERT, 0) => bail!("the bridge said no ({})", body.get(1).copied().unwrap_or(0)),
                    (HANDSHAKE, 1) => {
                        if let Some(m) = line.into.open(kind, &num, body) {
                            ensure!(m.first() == Some(&20) && m.get(12..) == Some(&want[..]), "that isn't the bridge");
                            line.sock.set_nonblocking(true)?;
                            return Ok(line);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    fn sealed(&mut self, kind: u8, msg: &[u8]) -> Result<Vec<u8>> {
        let n = num(1, self.seq);
        let body = self.out.seal(kind, &n, msg)?;
        let r = record(kind, 1, self.seq, &body);
        self.seq += 1;
        Ok(r)
    }
    pub fn send(&mut self, msg: &[u8]) -> Result<()> {
        let r = self.sealed(DATA, msg)?;
        match self.sock.send(&r) {
            // no room right now: the next one comes in a moment anyway
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
            r => Ok(r.map(|_| ())?),
        }
    }
    /// Has the other side hung up?
    pub fn over(&mut self) -> bool {
        let mut buf = [0u8; 2048];
        while let Ok(n) = self.sock.recv(&mut buf) {
            for (kind, num, body) in records(&buf[..n]) {
                if kind == ALERT && num[1] == 1 && self.into.open(kind, &num, body).is_some() {
                    return true;
                }
            }
        }
        false
    }
}
impl std::ops::Drop for Dtls {
    fn drop(&mut self) {
        if let Ok(r) = self.sealed(ALERT, &[1, 0]) {
            let _ = self.sock.send(&r);
        }
    }
}
fn got(s: &UdpSocket, buf: &mut [u8]) -> Result<Option<usize>> {
    match s.recv(buf) {
        Ok(n) => Ok(Some(n)),
        // nobody's listening there yet: a bridge needs a moment after it was told to
        Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::ConnectionRefused) => {
            if e.kind() == std::io::ErrorKind::ConnectionRefused {
                std::thread::sleep(Duration::from_millis(60));
            }
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn makes_the_same_keys_as_everybody_else() {
        // the test vector people use for TLS 1.2's PRF with SHA-256
        let hex = |s: &str| (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<u8>>();
        let out = prf(&hex("9bbe436ba940f017b17652849a71db35"), "test label", &[&hex("a0ba9f936cda311827a6f796ffd5198c")], 100);
        assert_eq!(out[..16], hex("e3f229ba727be17b8d122620557cd453")[..]);
        assert_eq!(out.len(), 100);
    }
    #[test]
    fn puts_pieces_back_together() {
        let m = Msg { kind: 2, num: 0, body: (0..200u8).collect() }.bytes();
        let piece = |a: usize, z: usize| { let n = |v: usize| (v as u32).to_be_bytes(); [&m[..6], &n(a)[1..], &n(z - a)[1..], &m[12 + a..12 + z]].concat() };
        let mut i = Inbox::default();
        i.put(&piece(120, 200));
        assert!(i.take().is_none());
        i.put(&piece(0, 130));
        assert_eq!(i.take().unwrap().body, (0..200u8).collect::<Vec<u8>>());
        // the same again, and rubbish
        i.put(&piece(0, 130));
        i.put(&[1; 40]);
        assert!(i.take().is_none());
        assert!(records(&[22, 1, 2]).is_empty());
    }
}
