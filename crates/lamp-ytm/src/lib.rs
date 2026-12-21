//! YouTube Music for lamp, in pure Rust.
//!
//! The old lamp ran music.youtube.com in a hidden browser window and read the page. This talks to the same
//! YouTube Music API directly through rustypipe, so there is no browser, no page and no JavaScript.

use anyhow::{anyhow, Context};
use async_trait::async_trait;
use lamp_core::{Service, Source, Stream, Track};
use rustypipe::client::RustyPipe;
use rustypipe::model::{AudioCodec, AudioFormat, TrackItem};
use rustypipe::param::StreamFilter;

pub struct YouTubeMusic {
    rp: RustyPipe,
}

impl YouTubeMusic {
    /// `storage_dir` keeps rustypipe's cache (and, later, the sign-in) between runs.
    pub fn new(storage_dir: Option<&std::path::Path>) -> anyhow::Result<Self> {
        let mut b = RustyPipe::builder();
        if let Some(dir) = storage_dir {
            b = b.storage_dir(dir);
        }
        Ok(Self { rp: b.build().context("starting the YouTube Music client")? })
    }
}

fn to_track(t: TrackItem) -> Track {
    Track {
        artwork: t.cover.iter().max_by_key(|c| c.width).map(|c| c.url.clone()),
        id: t.id,
        service: Service::YouTubeMusic,
        title: t.name,
        artists: t.artists.into_iter().map(|a| a.name).collect(),
        album: t.album.map(|a| a.name),
        duration_ms: t.duration.map(|s| s as u64 * 1000),
    }
}

#[async_trait]
impl Source for YouTubeMusic {
    fn service(&self) -> Service {
        Service::YouTubeMusic
    }

    async fn search_tracks(&self, query: &str) -> anyhow::Result<Vec<Track>> {
        let res = self.rp.query().music_search_tracks(query).await?;
        Ok(res.items.items.into_iter().map(to_track).collect())
    }

    async fn stream(&self, track: &Track) -> anyhow::Result<Stream> {
        let player = self.rp.query().player(&track.id).await?;
        // m4a/AAC: symphonia decodes it natively. (Opus/webm can come later with an opus decoder.)
        let filter = StreamFilter::new()
            .no_video()
            .audio_formats([AudioFormat::M4a])
            .audio_codecs([AudioCodec::Mp4a]);
        let a = player
            .select_audio_stream(&filter)
            .ok_or_else(|| anyhow!("no m4a audio stream for {}", track.id))?;
        Ok(Stream::Url { url: a.url.clone(), mime: Some(a.mime.clone()), loudness_db: a.loudness_db })
    }

    async fn mix(&self, track: &Track) -> anyhow::Result<Vec<Track>> {
        let radio = self.rp.query().music_radio_track(&track.id).await?;
        Ok(radio.items.into_iter().map(to_track).collect())
    }
}
