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
<div><svg viewBox="0 0 64 64" fill="#f6f3ea" fill-rule="evenodd"><path d="M44.70 57.25L44.12 55.37L43.83 54.78L43.54 54.49L43.03 54.49L41.87 54.86L39.69 55.07L35.85 56.38L32.65 56.96L30.33 56.89L28.88 56.16L28.08 56.16L24.96 56.82L20.97 56.96L17.49 57.61L16.76 57.98L16.18 58.70L15.82 59.86L15.82 61.02L16.33 61.97L17.41 62.91L18.50 63.49L19.74 63.78L21.62 63.78L24.60 63.42L26.34 63.42L30.04 63.71L32.80 63.56L34.61 63.64L35.70 63.56L38.10 63.06L42.09 62.98L43.54 62.69L44.05 62.19L44.12 60.59L44.63 58.56ZM55.22 53.70L54.06 53.26L52.03 53.19L48.47 53.48L47.89 53.77L47.82 54.20L48.33 55.51L48.47 56.24L48.47 58.12L48.04 60.95L48.25 61.32L48.91 61.39L51.23 60.88L52.32 60.52L54.49 59.57L55.29 59.07L55.80 58.56L56.45 57.32L56.53 55.87L56.09 54.71ZM38.82 41.58L37.95 41.51L36.57 41.87L35.77 42.30L34.18 43.54L32.00 44.84L30.77 45.42L29.82 45.64L29.39 46.00L29.39 48.40L29.61 49.56L30.19 50.79L31.20 52.10L32.36 52.10L33.89 51.59L36.43 50.50L37.66 50.21L39.33 50.07L39.69 49.85L39.91 49.27L39.98 48.11L39.91 46.00L39.33 42.52L39.11 41.87ZM36.57 2.18L36.06 2.10L34.68 2.61L31.42 3.12L28.30 3.92L25.32 4.21L23.51 4.57L21.55 5.37L21.12 5.66L20.46 6.39L19.59 7.84L18.43 9.36L17.85 10.45L17.12 13.42L15.38 18.72L14.08 21.19L13.50 22.71L12.70 24.31L10.96 26.85L10.16 28.37L9.14 31.06L8.56 34.25L7.76 35.92L6.89 38.89L5.59 41.22L5.59 41.51L5.95 41.94L6.75 42.16L7.91 42.09L10.16 40.56L11.32 40.05L12.12 39.98L13.28 40.34L14.80 41.22L16.91 43.17L18.58 43.25L20.32 43.03L20.90 42.81L21.19 42.52L21.84 41.14L23.29 38.97L23.95 38.39L24.74 38.10L25.69 38.24L26.56 38.75L27.65 39.84L28.44 40.85L29.17 41.07L30.84 40.42L33.52 39.62L33.89 39.26L34.18 38.68L34.54 37.01L34.90 36.14L35.63 35.34L36.64 34.90L37.73 34.90L39.04 35.41L39.91 36.06L41.58 37.66L42.30 38.02L43.54 37.88L44.70 37.51L45.71 36.86L46.08 35.99L46.51 33.60L47.38 31.78L47.31 30.84L46.80 29.17L45.50 25.98L44.99 23.44L44.26 21.55L41.29 12.63L40.05 10.01L39.62 8.27L38.75 5.66L38.02 4.21ZM40.49 13.42L40.85 14.29L40.56 15.31L38.60 17.49L36.72 20.10L33.96 25.47L33.38 27.07L32.80 28.23L32.07 29.32L31.27 30.11L30.40 30.62L29.82 30.77L28.95 30.69L28.37 30.40L27.79 29.82L27.14 28.66L26.70 26.70L26.41 26.20L26.20 26.27L25.61 27.14L24.60 28.01L23.80 28.15L22.86 27.79L21.91 26.78L20.90 24.96L20.61 24.67L20.24 24.82L19.88 25.83L19.16 30.69L17.71 34.98L17.20 35.63L16.47 36.06L15.75 36.06L15.02 35.48L14.73 34.90L14.59 33.96L14.88 30.84L16.83 23.00L17.41 19.66L17.85 18.65L18.43 18.07L18.87 17.85L19.52 17.78L20.10 17.92L20.61 18.21L21.48 19.16L22.86 21.70L23.37 22.20L23.66 21.91L23.87 20.46L24.82 17.92L25.18 16.18L25.54 15.24L26.27 14.44L26.85 14.15L27.86 14.15L28.44 14.44L28.88 14.88L29.24 15.75L29.32 19.59L29.53 23.00L29.90 24.82L30.26 25.03L30.62 24.67L31.56 22.71L32.29 21.55L33.81 18.29L35.19 16.47L38.53 13.06L39.33 12.84L39.91 12.99ZM40.42 0.15L39.98 0.51L40.05 1.31L41.58 4.21L43.03 8.42L44.77 12.41L45.13 13.64L45.50 15.67L46.80 19.45L48.11 22.13L48.91 25.47L50.07 28.73L51.08 32.07L51.59 32.73L53.19 33.89L53.55 34.03L54.13 34.03L54.57 33.89L56.02 33.02L57.83 30.84L58.27 29.82L58.27 29.10L58.05 28.44L57.03 26.92L55.58 25.40L53.04 22.35L51.88 20.24L50.36 17.85L49.56 15.89L48.40 13.71L47.53 11.54L46.51 9.65L46.15 8.49L45.57 5.44L45.21 4.35L43.83 1.38L43.54 0.94L42.74 0.29L41.80 0.07Z"/></svg>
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
