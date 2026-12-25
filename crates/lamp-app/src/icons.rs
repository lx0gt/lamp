//! lamp's icons: the original app's own strokes, plus a few in the same hand. 24-unit square unless noted.

use gpui::{AssetSource, SharedString};
use std::borrow::Cow;

fn body(name: &str) -> Option<(&'static str, f32, &'static str)> {
    // (extra attributes, view size, shapes)
    const O: &str = r#"fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round""#;
    const F: &str = r#"fill="black""#;
    Some(match name {
        "lamp" => (r#"fill="none" stroke="black" stroke-width="4.2" stroke-linecap="round" stroke-linejoin="round""#, 64., r#"<path d="M22 9Q32 7 42 9L53 33Q32 37 11 33Z"/><path d="M21 27L26 17L30 25L35 16L38 25Q42 23 45 19" stroke-width="3.4"/><path d="M32 36V52"/><path d="M20 56Q32 50 44 56Q32 59 20 56Z"/><path d="M42 36V43" stroke-width="3"/>"#),
        "squiggle" => (r#"fill="none" stroke="black" stroke-width="5" stroke-linecap="round""#, 200., r#"<path d="M3 102Q20 92 38 101T76 100T114 102T152 99T197 101"/>"#),
        "play" => (F, 24., r#"<path d="M8.2 5.6c0-.9 1-1.4 1.7-.9l9 6.4c.6.4.6 1.4 0 1.8l-9 6.4c-.7.5-1.700 0-1.700-.9z"/>"#),
        "pause" => (F, 24., r#"<rect x="6.500" y="5" width="4" height="14" rx="1.300"/><rect x="13.500" y="5" width="4" height="14" rx="1.300"/>"#),
        "prev" => (F, 24., r#"<path d="M6 5h2v14H6zM20 5v14L9.500 12z"/>"#),
        "next" => (F, 24., r#"<path d="M16 5h2v14h-2zM4 5v14l10.500-7z"/>"#),
        "shuffle" => (O, 24., r#"<path d="M16 3h5v5M4 20 21 3M21 16v5h-5M15 15l6 6M4 4l5 5"/>"#),
        "repeat" => (O, 24., r#"<path d="M17 2l4 4-4 4"/><path d="M3 11v-1a4 4 0 0 1 4-4h14M7 22l-4-4 4-4"/><path d="M21 13v1a4 4 0 0 1-4 4H3"/>"#),
        "repeat1" => (O, 24., r#"<path d="M17 2l4 4-4 4"/><path d="M3 11v-1a4 4 0 0 1 4-4h14M7 22l-4-4 4-4"/><path d="M21 13v1a4 4 0 0 1-4 4H3"/><path d="M11 10.500l1.500-1v5"/>"#),
        "queue" => (O, 24., r#"<path d="M4 6h12M4 12h12M4 18h8M19 14v6M16 17h6"/>"#),
        "flame" => (O, 24., r#"<path d="M12 3.500c1 3.500 5 5.200 5 9.700a5 5 0 0 1-10 0c0-2 1-3.200 2-4.200 0 1.500.7 2.300 1.500 2.500C10.500 8.500 10.500 6 12 3.500z"/>"#),
        "bolt" => (O, 24., r#"<path d="M13 3 6 13.500h5L10.500 21 18 10.500h-5.200z"/>"#),
        "under" => (O, 24., r#"<path d="M5 14 9.500 4h1L15 14M6.500 10.800h7"/><path d="M4 19.500q2-1.800 4 0t4 0 4 0 4 0" stroke-width="1.800"/>"#),
        "words" => (O, 24., r#"<path d="M4 6h16M4 12h10M4 18h13"/>"#),
        "volume" => (O, 24., r#"<path d="M11 5 6 9H3v6h3l5 4z" fill="black"/><path d="M15.500 8.500a5 5 0 0 1 0 7M18.500 5.500a9 9 0 0 1 0 13"/>"#),
        "volume1" => (O, 24., r#"<path d="M11 5 6 9H3v6h3l5 4z" fill="black"/><path d="M15.500 8.500a5 5 0 0 1 0 7"/>"#),
        "mute" => (O, 24., r#"<path d="M11 5 6 9H3v6h3l5 4z" fill="black"/><path d="M16 9.500l5 5M21 9.500l-5 5"/>"#),
        "home" => (O, 24., r#"<path d="M4 11l8-7 8 7v8a1.500 1.500 0 0 1-1.500 1.500h-13A1.500 1.500 0 0 1 4 19z"/><path d="M9.500 20.500v-6h5v6"/>"#),
        "search" => (O, 24., r#"<circle cx="11" cy="11" r="6.500"/><path d="M16 16l4.500 4.500"/>"#),
        "records" => (O, 24., r#"<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3"/><path d="M12 6.200a5.800 5.800 0 0 1 5.800 5.800" stroke-width="1.500"/>"#),
        "library" => (O, 24., r#"<path d="M5 4v16M10 4v16M14.500 4.800l4.800 15"/>"#),
        "heart-full" => (F, 24., r#"<path d="M12 21s-8-4.900-8-10.700A4.800 4.800 0 0 1 12 7a4.800 4.800 0 0 1 8 3.300C20 16.100 12 21 12 21z"/>"#),
        "list-add" => (O, 24., r#"<path d="M4 6.500h16M4 12h9M4 17.500h9M17.500 11.500v8M13.500 15.500h8"/>"#),
        "heart" => (O, 24., r#"<path d="M12 20.500s-7.500-4.600-7.500-10.200A4.300 4.300 0 0 1 12 7.600a4.300 4.300 0 0 1 7.500 2.700c0 5.600-7.500 10.200-7.500 10.200z"/>"#),
        "settings" => (O, 24., r#"<circle cx="12" cy="12" r="6.200"/><circle cx="12" cy="12" r="2.200"/><path d="M12 5.800V2.800M12 21.200v-3M5.800 12h-3M21.200 12h-3M7.600 7.600L5.500 5.500M18.500 18.500l-2.100-2.100M7.600 16.400l-2.100 2.100M18.500 5.500l-2.100 2.100" stroke-width="2.600"/>"#),
        "pocket" => (O, 24., r#"<rect x="6" y="2.500" width="12" height="19" rx="3"/><path d="M10.600 15.600V8.300l4.200-1v6.900"/><circle cx="9.300" cy="15.600" r="1.300"/><circle cx="13.500" cy="14.300" r="1.300"/>"#),
        "sleeve" => (O, 24., r#"<rect x="3.500" y="3.500" width="17" height="17" rx="3"/><circle cx="12" cy="12" r="4.600"/><circle cx="12" cy="12" r="0.900"/>"#),
        "people" => (O, 24., r#"<circle cx="9" cy="8" r="3"/><path d="M3 19c0-3 2.700-5 6-5s6 2 6 5"/><path d="M16 5.500a3 3 0 0 1 0 5.500M17.500 14.500c2.200.6 3.500 2.300 3.500 4.500"/>"#),
        "moon" => (O, 24., r#"<path d="M19.500 14.200A8 8 0 0 1 9.800 4.500a8 8 0 1 0 9.700 9.700z"/>"#),
        "bulb" => (O, 24., r#"<path d="M9 18h6M10 21h4M8.500 15c-1.700-1.200-2.700-3-2.700-5a6.200 6.200 0 0 1 12.400 0c0 2-1 3.800-2.700 5z"/>"#),
        "chart" => (O, 24., r#"<path d="M5 20v-7M12 20V5M19 20v-10"/>"#),
        "video" => (O, 24., r#"<rect x="3" y="5.500" width="18" height="13" rx="3"/><path d="M10.500 9.500v5l4-2.500z" fill="black"/>"#),
        "beside" => (O, 24., r#"<rect x="3" y="6" width="8" height="8" rx="1.500"/><path d="M14 7h7M14 11h5M14 15h7"/>"#),
        "cover" => (O, 24., r#"<rect x="5" y="5" width="14" height="14" rx="2.500"/>"#),
        "turn" => (O, 24., r#"<path d="M19 12a7.200 7.200 0 1 1-2.300-5.300"/><path d="M19.500 3.500v5h-5"/>"#),
        "note" => (O, 24., r#"<path d="M9.500 17.500V6.500l9-2v10.500" stroke-width="2.400"/><circle cx="7.200" cy="17.500" r="2.600" fill="black"/><circle cx="16.200" cy="15" r="2.600" fill="black"/>"#),
        "waves" => (O, 24., r#"<path d="M5 8.500c5-1.600 10-1.100 14 1.200M6 12.700c4-1.200 8-.8 11.500 1.100M7 16.700c3.200-.9 6-.6 8.800.9" stroke-width="2.500"/>"#),
        "mic" => (O, 24., r#"<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.500 11.500a6.500 6.500 0 0 0 13 0M12 18v3"/>"#),
        "list" => (O, 24., r#"<path d="M9 6h11M9 12h11M9 18h11M4.500 6h.01M4.500 12h.01M4.500 18h.01"/>"#),
        "plus" => (O, 24., r#"<path d="M12 5v14M5 12h14"/>"#),
        "x" => (O, 24., r#"<path d="M6 6l12 12M18 6L6 18"/>"#),
        "min" => (O, 24., r#"<path d="M6 12h12"/>"#),
        "max" => (O, 24., r#"<rect x="6" y="6" width="12" height="12" rx="2"/>"#),
        "left" => (O, 24., r#"<path d="M14.500 6l-6 6 6 6"/>"#),
        "right" => (O, 24., r#"<path d="M9.500 6l6 6-6 6"/>"#),
        "grow" => (O, 24., r#"<path d="M14 4.500h5.500V10M19 5l-6 6M10 19.500H4.500V14M5 19l6-6"/>"#),
        "shrink" => (O, 24., r#"<path d="M19.500 10H14V4.500M14.500 9.500l5-5M4.500 14H10v5.500M9.500 14.500l-5 5"/>"#),
        "up" => (O, 24., r#"<path d="M6 14.500l6-6 6 6"/>"#),
        "down" => (O, 24., r#"<path d="M6 9.500l6 6 6-6"/>"#),
        "more" => (F, 24., r#"<circle cx="5.500" cy="12" r="1.800"/><circle cx="12" cy="12" r="1.800"/><circle cx="18.500" cy="12" r="1.800"/>"#),
        "radio" => (O, 24., r#"<circle cx="12" cy="12" r="2"/><path d="M7.800 16.200a6 6 0 0 1 0-8.400M16.200 7.800a6 6 0 0 1 0 8.400M5 19a10 10 0 0 1 0-14M19 5a10 10 0 0 1 0 14"/>"#),
        "picture" => (O, 24., r#"<rect x="4" y="5" width="16" height="14" rx="2.500"/><circle cx="9" cy="10" r="1.300"/><path d="M5 17l4.500-4 3 2.500 3-3.500 4 4.500"/>"#),
        "undo" => (O, 24., r#"<path d="M8.500 13.500l-5-5 5-5"/><path d="M3.500 8.500H14a5.500 5.500 0 0 1 0 11h-3"/>"#),
        "sliders" => (O, 24., r#"<path d="M5 4v7M5 15v5M12 4v3M12 11v9M19 4v9M19 17v3"/><circle cx="5" cy="13" r="2"/><circle cx="12" cy="9" r="2"/><circle cx="19" cy="15" r="2"/>"#),
        "copy" => (O, 24., r#"<rect x="8.500" y="8.500" width="11" height="11" rx="2.500"/><path d="M15.500 5.500a1 1 0 0 0-1-1h-8a2 2 0 0 0-2 2v8a1 1 0 0 0 1 1"/>"#),
        "next-up" => (O, 24., r#"<path d="M4 6h16M4 12h8M4 18h8M16 11v6l5-3z"/>"#),
        "drag" => (F, 24., r#"<circle cx="9" cy="6" r="1.500"/><circle cx="15" cy="6" r="1.500"/><circle cx="9" cy="12" r="1.500"/><circle cx="15" cy="12" r="1.500"/><circle cx="9" cy="18" r="1.500"/><circle cx="15" cy="18" r="1.500"/>"#),
        "check" => (O, 24., r#"<path d="M5 12.500l4.500 4.500L19 7.500"/>"#),
        "side" => (O, 24., r#"<rect x="3.500" y="5" width="17" height="14" rx="3"/><path d="M9.500 5v14"/>"#),
        "full" => (O, 24., r#"<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>"#),
        "style" => (O, 24., r#"<path d="M4 19l5-14 5 14M6 14h6M17 10v9M14.500 12.500c3-3 6-1 5 2.500s-5 4-5 0"/>"#),
        "eq" => (O, 24., r#"<path d="M6 4v9M6 17v3M12 4v3M12 11v9M18 4v8M18 16v4"/><circle cx="6" cy="15" r="2"/><circle cx="12" cy="9" r="2"/><circle cx="18" cy="14" r="2"/>"#),
        "bars" => (O, 24., r#"<path d="M3.500 10.500v3M7.800 7v10M12 3.500v17M16.200 7.500v9M20.500 10.500v3"/>"#),
        "grid" => (O, 24., r#"<rect x="4" y="4" width="6.500" height="6.500" rx="1.500"/><rect x="13.500" y="4" width="6.500" height="6.500" rx="1.500"/><rect x="4" y="13.500" width="6.500" height="6.500" rx="1.500"/><rect x="13.500" y="13.500" width="6.500" height="6.500" rx="1.500"/>"#),
        "pin" => (O, 24., r#"<path d="M9 4h6l-1 6 3.500 3.500h-11L10 10zM12 13.500V20"/>"#),
        "sort" => (O, 24., r#"<path d="M7 5v14M4 16l3 3 3-3M13 6h8M13 12h6M13 18h3.500"/>"#),
        "dial" => (O, 24., r#"<circle cx="10" cy="12" r="6.500"/><path d="M19 6.500l1.500-.9M20 12h1.800M19 17.500l1.500.9M10 8.500V12"/>"#),
        "clock" => (O, 24., r#"<circle cx="12" cy="12" r="8"/><path d="M12 7.500V12l3 2"/>"#),
        "glow" => (O, 24., r#"<rect x="7.500" y="8.500" width="9" height="7" rx="1.500"/><path d="M12 5V3M12 21v-2M4.500 12h-2M21.500 12h-2M6 6L4.700 4.700M18 6l1.300-1.300M6 18l-1.300 1.300M18 18l1.300 1.300"/>"#),
        "keys" => (O, 24., r#"<path d="M9 6v12M15 6v12M6 9h12M6 15h12"/>"#),
        _ => return None,
    })
}

/// The shapes of an icon for lamp-shelf's canvas ("currentColor" where the ink goes), and its view size.
pub fn shapes(name: &str) -> Option<(String, f32)> {
    body(name).map(|(attr, v, b)| (format!("<g {}>{}</g>", attr.replace("black", "currentColor"), b.replace("black", "currentColor")), v))
}

/// The immersive clock's own numbers: tall, narrow, drawn with one round pen.
fn digit(c: char) -> Option<&'static str> {
    Some(match c {
        '0' => r#"<rect x="8" y="8" width="28" height="104" rx="14"/>"#,
        '1' => r#"<path d="M14 24L25 9V112"/>"#,
        '2' => r#"<path d="M8 30V22a14 14 0 0 1 28 0v14c0 9-3 15-7 23L8 112H36"/>"#,
        '3' => r#"<path d="M8 27v-5a14 14 0 0 1 28 0v20a14 14 0 0 1-14 14h-2M22 56a14 14 0 0 1 14 14v28a14 14 0 0 1-28 0v-5"/>"#,
        '4' => r#"<path d="M26 9L8 82H37M29 58V112"/>"#,
        '5' => r#"<path d="M34 8H10V54c3-4 7-6 12-6a14 14 0 0 1 14 14V98a14 14 0 0 1-28 0v-5"/>"#,
        '6' => r#"<path d="M36 26v-4a14 14 0 0 0-28 0V98a14 14 0 0 0 28 0V66a14 14 0 0 0-28 0"/>"#,
        '7' => r#"<path d="M8 8H36L18 112"/>"#,
        '8' => r#"<rect x="9.500" y="8" width="25" height="46" rx="12.500"/><rect x="8" y="54" width="28" height="58" rx="14"/>"#,
        '9' => r#"<path d="M8 94v4a14 14 0 0 0 28 0V22a14 14 0 0 0-28 0V54a14 14 0 0 0 28 0"/>"#,
        _ => return None,
    })
}

/// Hands icons to GPUI as "i/<name>.svg".
pub struct Assets;
impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let Some(name) = path.strip_prefix("i/").and_then(|p| p.strip_suffix(".svg")) else { return Ok(None) };
        // the services' own marks
        let mark = match name {
            "spotify" => include_str!("../assets/services/spotify.svg"),
            "applemusic" => include_str!("../assets/services/applemusic.svg"),
            "thispc" => include_str!("../assets/services/thispc.svg"),
            "youtubemusic" => include_str!("../assets/services/youtubemusic.svg"),
            _ => "",
        };
        if !mark.is_empty() {
            return Ok(Some(Cow::Borrowed(mark.as_bytes())));
        }
        if let Some(d) = name.strip_prefix("digit-").and_then(|n| n.chars().next()).and_then(digit) {
            let s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 44 120" width="44" height="120"><g fill="none" stroke="black" stroke-width="9" stroke-linecap="round" stroke-linejoin="round">{d}</g></svg>"#);
            return Ok(Some(Cow::Owned(s.into_bytes())));
        }
        Ok(body(name).map(|(attr, v, b)| {
            let (y, h) = if name == "squiggle" { (88., 26.) } else { (0., v) };
            Cow::Owned(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 {y} {v} {h}" width="{v}" height="{h}"><g {attr}>{b}</g></svg>"#).into_bytes())
        }))
    }
    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(vec![])
    }
}
