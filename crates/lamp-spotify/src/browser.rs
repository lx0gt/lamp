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
<div><svg viewBox="0 0 64 64" fill="#f6f3ea" fill-rule="evenodd"><path d="M44.80 57.24L44.22 55.35L43.93 54.76L43.64 54.47L43.13 54.47L41.96 54.84L39.78 55.05L35.93 56.36L32.73 56.95L30.40 56.87L28.95 56.15L28.15 56.15L25.02 56.80L21.02 56.95L17.53 57.60L16.80 57.96L16.22 58.69L15.85 59.85L15.85 61.02L16.36 61.96L17.45 62.91L18.55 63.49L19.78 63.78L21.67 63.78L24.65 63.42L26.40 63.42L30.11 63.71L32.87 63.56L34.69 63.64L35.78 63.56L38.18 63.05L42.18 62.98L43.64 62.69L44.15 62.18L44.22 60.58L44.73 58.55ZM55.35 53.67L54.18 53.24L52.15 53.16L48.58 53.45L48.00 53.75L47.93 54.18L48.44 55.49L48.58 56.22L48.58 58.11L48.15 60.95L48.36 61.31L49.02 61.38L51.35 60.87L52.44 60.51L54.62 59.56L55.42 59.05L55.93 58.55L56.58 57.31L56.65 55.85L56.22 54.69ZM38.91 41.53L37.67 41.53L33.53 42.91L29.53 45.02L29.38 45.31L29.53 48.95L30.04 50.40L30.84 51.64L31.27 52.07L32.44 52.07L33.96 51.56L36.51 50.47L37.75 50.18L39.42 50.04L39.78 49.82L40.00 49.24L40.07 48.07L40.00 45.96L39.42 42.47L39.20 41.82ZM36.80 2.18L36.51 2.04L36.07 2.04L34.91 2.47L31.85 2.91L28.22 3.93L24.15 4.44L21.82 5.16L21.31 5.45L20.80 5.96L18.11 10.18L17.75 11.20L17.38 12.87L15.42 18.62L14.47 20.44L13.53 22.84L12.73 24.44L11.05 26.98L10.40 28.29L9.45 30.98L8.80 34.11L7.85 36.00L7.05 38.47L6.62 39.35L5.53 40.95L5.38 41.45L5.67 41.89L6.18 42.04L10.76 42.11L16.65 41.82L20.00 41.89L24.95 41.24L28.87 40.51L31.42 39.78L34.91 39.05L40.51 37.02L43.78 36.29L47.27 35.05L48.22 34.47L48.29 33.89L47.85 32.65L47.05 29.53L45.60 25.89L45.09 23.35L41.60 13.09L40.15 9.89L39.49 7.42L38.62 5.02L38.11 4.07ZM40.58 13.31L40.95 14.18L40.65 15.20L38.69 17.38L36.80 20.00L34.04 25.38L33.45 26.98L32.87 28.15L32.15 29.24L31.35 30.04L30.47 30.55L29.89 30.69L29.02 30.62L28.44 30.33L27.85 29.75L27.20 28.58L26.76 26.62L26.47 26.11L26.25 26.18L25.67 27.05L24.65 27.93L23.85 28.07L22.91 27.71L21.96 26.69L20.95 24.87L20.65 24.58L20.29 24.73L19.93 25.75L19.20 30.62L17.75 34.91L17.24 35.56L16.51 36.00L15.78 36.00L15.05 35.42L14.76 34.84L14.62 33.89L14.91 30.76L16.87 22.91L17.45 19.56L17.89 18.55L18.47 17.96L18.91 17.75L19.56 17.67L20.15 17.82L20.65 18.11L21.53 19.05L22.91 21.60L23.42 22.11L23.71 21.82L23.93 20.36L24.87 17.82L25.24 16.07L25.60 15.13L26.33 14.33L26.91 14.04L27.93 14.04L28.51 14.33L28.95 14.76L29.31 15.64L29.38 19.49L29.60 22.91L29.96 24.73L30.33 24.95L30.69 24.58L31.64 22.62L32.36 21.45L33.89 18.18L35.27 16.36L38.62 12.95L39.42 12.73L40.00 12.87ZM40.36 0.29L40.15 0.51L40.22 1.31L41.67 4.07L43.13 8.29L44.87 12.29L45.24 13.53L45.60 15.56L46.91 19.35L48.22 22.04L49.02 25.38L51.35 32.44L51.71 32.80L52.29 32.80L55.35 31.42L56.95 30.98L58.18 30.47L58.40 30.25L58.55 29.75L57.89 28.00L57.24 27.05L53.38 22.55L50.33 17.38L49.67 15.71L46.69 9.67L46.33 8.65L45.82 6.18L45.38 4.73L43.78 1.24L43.49 0.80L42.76 0.22L41.16 0.07Z"/></svg>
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
