//! "Listening to …" on your Discord profile, through the Discord app on this PC (nothing goes over the internet
//! from lamp). The application's name is what friends see.

use discord_rich_presence::activity::{Activity, ActivityType, Assets, StatusDisplayType, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use std::sync::mpsc;

/// The "midnite lamp" application on Discord. Public, not a secret.
pub const APP: &str = "1585045608354287650";

pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub art: Option<String>,
    pub pos: f64,
    pub dur: f64,
}

pub enum Cmd {
    Set(NowPlaying),
    Clear,
    /// Change app id (empty = off).
    App(String),
}

/// Talks to Discord on its own thread so a slow or closed Discord never stalls lamp.
pub fn start() -> mpsc::Sender<Cmd> {
    let (tx, rx) = mpsc::channel::<Cmd>();
    std::thread::Builder::new()
        .name("lamp-discord".into())
        .spawn(move || {
            let mut app = String::new();
            let mut client: Option<DiscordIpcClient> = None;
            for cmd in rx {
                match cmd {
                    Cmd::App(id) => {
                        if let Some(mut c) = client.take() {
                            let _ = c.close();
                        }
                        app = id;
                    }
                    Cmd::Clear => {
                        if let Some(c) = &mut client {
                            let _ = c.clear_activity();
                        }
                    }
                    Cmd::Set(np) => {
                        if app.is_empty() {
                            continue;
                        }
                        if client.is_none() {
                            let mut c = DiscordIpcClient::new(&app);
                            if c.connect().is_ok() {
                                client = Some(c);
                            } else {
                                continue; // Discord isn't open; try again on the next song
                            }
                        }
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
                        let start = now - (np.pos * 1000.0) as i64;
                        let mut ts = Timestamps::new().start(start);
                        if np.dur > 0.0 {
                            ts = ts.end(start + (np.dur * 1000.0) as i64);
                        }
                        let mut assets = Assets::new();
                        if let Some(a) = &np.art {
                            assets = assets.large_image(a.as_str());
                        }
                        if let Some(al) = &np.album {
                            assets = assets.large_text(al.as_str());
                        }
                        let act = Activity::new()
                            .activity_type(ActivityType::Listening)
                            .status_display_type(StatusDisplayType::Details)
                            .details(np.title.as_str())
                            .state(np.artist.as_str())
                            .timestamps(ts)
                            .assets(assets);
                        let ok = client.as_mut().map(|c| c.set_activity(act).is_ok()).unwrap_or(false);
                        if !ok {
                            client = None; // Discord closed or restarted: reconnect next time
                        }
                    }
                }
            }
        })
        .expect("discord thread");
    tx
}
