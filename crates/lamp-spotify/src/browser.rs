//! Signing in through the person's own browser: open Spotify's approval page, wait for it to come back to a
//! one-time address on this PC, and swap the code for a token (OAuth with PKCE, so there's no secret to keep).

use anyhow::{anyhow, bail, Context};
use base64::Engine;
use sha2::Digest;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const PAGE: &str = r##"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>lamp</title>
<style>body{margin:0;height:100vh;display:grid;place-items:center;background:radial-gradient(60vw 60vw at 50% 38%,#6b3f1c55,transparent),#0b0910;color:#f6f3ea;font:17px/1.5 "Segoe Print","Bradley Hand","Comic Sans MS",cursive;text-align:center}
svg{width:110px;filter:drop-shadow(0 0 26px #ffb45c88)}h1{font-size:40px;margin:14px 0 2px;font-weight:400}p{margin:0;color:#b9b2a6}</style>
<div><svg viewBox="0 0 64 64" fill="none" stroke="#f6f3ea" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"><path d="M22 9Q32 7 42 9L51 33Q32 37 13 33ZM32 35V53M21 55Q32 52 43 55M46 34V42"/><path d="M22 27L28 18L33 26L39 17L43 26" stroke="#ffb45c"/></svg>
<h1>{head}</h1><p>{text}</p></div></html>"##;

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}
pub(crate) fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// One sign-in attempt.
pub(crate) struct Attempt {
    client_id: &'static str,
    port: u16,
    verifier: String,
    state: String,
}

impl Attempt {
    pub fn new(client_id: &'static str, port: u16) -> Self {
        let (v, s): ([u8; 48], [u8; 16]) = (rand::random(), rand::random());
        Self { client_id, port, verifier: b64(&v), state: b64(&s) }
    }
    fn back(&self) -> String {
        format!("http://127.0.0.1:{}/login", self.port)
    }
    pub fn url(&self, scopes: &str) -> String {
        format!(
            "https://accounts.spotify.com/authorize?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&code_challenge_method=S256&code_challenge={}",
            self.client_id,
            enc(&self.back()),
            enc(scopes),
            self.state,
            b64(&sha2::Sha256::digest(self.verifier.as_bytes()))
        )
    }

    pub async fn listen(&self) -> anyhow::Result<TcpListener> {
        TcpListener::bind(("127.0.0.1", self.port)).await.context("another program is in the way. close other Spotify tools and try again")
    }

    /// Wait for the browser to come back. Dropping this (or running out of time) frees the address again.
    pub async fn wait(&self, on: TcpListener, limit: Duration) -> anyhow::Result<String> {
        tokio::time::timeout(limit, async {
            loop {
                // a connection that breaks on its way in isn't the end: the browser tries again
                let Ok((mut s, _)) = on.accept().await else {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                };
                // browsers open spare connections that never say anything: don't let one hold up the real one
                let Ok(Ok(path)) = tokio::time::timeout(Duration::from_secs(3), path_of(&mut s)).await else { continue };
                let Some(q) = path.strip_prefix("/login") else {
                    let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
                    continue;
                };
                let get = |k: &str| q.trim_start_matches('?').split('&').find_map(|kv| kv.split_once('=').filter(|(n, _)| *n == k).map(|(_, v)| v.to_string()));
                if get("state").as_deref() != Some(&self.state) {
                    say(&mut s, "that's an old page", "go back to lamp and press connect again.").await;
                    continue;
                }
                match get("code") {
                    Some(code) => {
                        say(&mut s, "you're in", "Spotify is connected. you can close this and go back to lamp.").await;
                        return Ok(code);
                    }
                    None => {
                        say(&mut s, "no worries", "nothing was connected. you can close this.").await;
                        bail!("Spotify wasn't connected: you pressed cancel");
                    }
                }
            }
        })
        .await
        .map_err(|_| anyhow!("nobody came back from the browser. try again when you're ready"))?
    }

    /// Swap the code for an access token.
    pub async fn token(&self, code: &str) -> anyhow::Result<String> {
        let form = [
            ("grant_type", "authorization_code".to_string()),
            ("client_id", self.client_id.to_string()),
            ("code", code.to_string()),
            ("redirect_uri", self.back()),
            ("code_verifier", self.verifier.clone()),
        ];
        tokio::task::spawn_blocking(move || {
            // the code arrives already percent-encoded only if it needed it; Spotify's never do
            let body: Vec<String> = form.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect();
            let mut r = ureq::post("https://accounts.spotify.com/api/token")
                .config()
                .timeout_global(Some(Duration::from_secs(20)))
                .build()
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(body.join("&"))
                .context("Spotify didn't accept the sign-in")?;
            let v: serde_json::Value = serde_json::from_str(&r.body_mut().read_to_string()?)?;
            v["access_token"].as_str().map(|s| s.to_string()).ok_or_else(|| anyhow!("Spotify's answer had no key in it"))
        })
        .await?
    }
}

async fn path_of(s: &mut TcpStream) -> anyhow::Result<String> {
    let (mut got, mut buf) = (Vec::new(), [0u8; 2048]);
    while !got.windows(2).any(|w| w == b"\r\n") && got.len() < 16384 {
        let n = s.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        got.extend_from_slice(&buf[..n]);
    }
    String::from_utf8_lossy(&got).split_whitespace().nth(1).map(|p| p.to_string()).context("empty request")
}

async fn say(s: &mut TcpStream, head: &str, text: &str) {
    let b = PAGE.replace("{head}", head).replace("{text}", text);
    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len()).as_bytes()).await;
    let _ = s.shutdown().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn visit(port: u16, path: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).await.unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    }

    #[tokio::test]
    async fn comes_back_with_the_code() {
        let a = Attempt::new("abc", 18898);
        let on = a.listen().await.unwrap();
        let state = a.state.clone();
        let browser = tokio::spawn(async move {
            let _silent = TcpStream::connect(("127.0.0.1", 18898)).await.unwrap(); // a spare connection
            assert!(visit(18898, "/favicon.ico").await.contains("404"));
            assert!(visit(18898, "/login?code=evil&state=wrong").await.contains("old page"));
            visit(18898, &format!("/login?code=good&state={state}")).await
        });
        assert_eq!(a.wait(on, Duration::from_secs(20)).await.unwrap(), "good");
        assert!(browser.await.unwrap().contains("you're in"));
    }

    #[tokio::test]
    async fn cancel_and_giving_up_free_the_port() {
        for _ in 0..2 {
            let a = Attempt::new("abc", 18899);
            let on = a.listen().await.unwrap();
            assert!(a.wait(on, Duration::from_millis(80)).await.unwrap_err().to_string().contains("nobody came back"));
        }
        let a = Attempt::new("abc", 18899);
        let on = a.listen().await.unwrap();
        let p = format!("/login?error=access_denied&state={}", a.state);
        let b = tokio::spawn(async move { visit(18899, &p).await });
        assert!(a.wait(on, Duration::from_secs(5)).await.unwrap_err().to_string().contains("cancel"));
        assert!(b.await.unwrap().contains("no worries"));
    }

    #[test]
    fn url_is_encoded() {
        let u = Attempt::new("abc", 8898).url("streaming user-read-private");
        assert!(u.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A8898%2Flogin") && u.contains("scope=streaming%20user-read-private"));
    }
}
