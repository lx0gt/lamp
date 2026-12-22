//! Apple Music's developer pass. Apple gives a paid developer a key file (AuthKey_XXXXXXXXXX.p8); apps show a pass
//! signed with it, good for up to six months. lamp signs the pass here, keeps only the pass, and forgets the key.

use anyhow::{anyhow, bail, Context};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use p256::pkcs8::DecodePrivateKey;

/// A little under the six months Apple allows.
const DAYS: u64 = 179;

pub struct KeyFile {
    pub id: String,
    key: SigningKey,
}

fn ten(s: &str) -> bool {
    s.len() == 10 && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

impl KeyFile {
    /// `name`: the file's name, which carries the key's ID. Browsers may add " (1)" to it.
    pub fn read(name: &str, text: &str) -> anyhow::Result<Self> {
        let id = name.split(|c: char| !c.is_ascii_alphanumeric()).find(|p| ten(p)).ok_or_else(|| anyhow!("keep the file's own name (AuthKey_XXXXXXXXXX.p8): the ID in it is needed"))?;
        let key = SigningKey::from_pkcs8_pem(text.trim()).map_err(|_| anyhow!("that isn't one of Apple's key files (.p8)"))?;
        Ok(Self { id: id.into(), key })
    }

    /// The pass: a token Apple can check against the key.
    pub fn pass(&self, team: &str, now: u64) -> anyhow::Result<String> {
        if !ten(team) {
            bail!("a Team ID is 10 letters and numbers");
        }
        let part = |v: serde_json::Value| B64.encode(v.to_string());
        let body = format!("{}.{}", part(serde_json::json!({"alg": "ES256", "kid": self.id})), part(serde_json::json!({"iss": team, "iat": now, "exp": now + DAYS * 86400})));
        let sig: Signature = self.key.sign(body.as_bytes());
        Ok(format!("{body}.{}", B64.encode(sig.to_bytes())))
    }
}

/// Whether a pass still has more than a day in it. One lamp can't read is left for Apple to judge.
pub fn fresh(pass: &str, now: u64) -> bool {
    let exp = pass.split('.').nth(1).and_then(|p| B64.decode(p).ok()).and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v| v["exp"].as_u64());
    exp.is_none_or(|e| e > now + 86400)
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Ask Apple whether it accepts the pass.
pub fn check(pass: &str) -> anyhow::Result<()> {
    let r = ureq::get("https://api.music.apple.com/v1/test").config().timeout_global(Some(std::time::Duration::from_secs(15))).http_status_as_error(false).build().header("Authorization", format!("Bearer {pass}")).call().context("couldn't reach Apple")?;
    match r.status().as_u16() {
        200..=299 => Ok(()),
        401 | 403 => Err(anyhow!("Apple didn't accept it. Check the Team ID, and that this key was made with MusicKit turned on (App Store keys look the same but don't work here)")),
        n => Err(anyhow!("Apple answered {n}. try again in a bit")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::{signature::Verifier, VerifyingKey};
    use p256::pkcs8::{EncodePrivateKey, LineEnding};

    #[test]
    fn signs_a_pass_apple_could_check() {
        let k = SigningKey::from_slice(&[7u8; 32]).unwrap();
        let pem = k.to_pkcs8_pem(LineEnding::LF).unwrap();
        let f = KeyFile::read("AuthKey_ABC123DEFG (1).p8", &pem).unwrap();
        assert_eq!(f.id, "ABC123DEFG");
        let p = f.pass("TEAM123456", 1_800_000_000).unwrap();
        let (body, sig) = p.rsplit_once('.').unwrap();
        VerifyingKey::from(&k).verify(body.as_bytes(), &Signature::from_slice(&B64.decode(sig).unwrap()).unwrap()).unwrap();
        let head: serde_json::Value = serde_json::from_slice(&B64.decode(body.split('.').next().unwrap()).unwrap()).unwrap();
        assert_eq!((head["alg"].as_str(), head["kid"].as_str()), (Some("ES256"), Some("ABC123DEFG")));
        assert!(fresh(&p, 1_800_000_000) && !fresh(&p, 1_800_000_000 + 180 * 86400));
        assert!(f.pass("team", 0).is_err());
        assert!(KeyFile::read("AuthKey_ABC123DEFG.p8", "hello").is_err() && KeyFile::read("key.p8", &pem).is_err());
    }
}
