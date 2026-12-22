//! Patch notes, newest first. Shown on Home once per update, and any time in Settings → what's new.

pub struct Update {
    pub version: &'static str,
    pub name: &'static str,
    pub parts: &'static [(&'static str, &'static [&'static str])],
}

pub const NOTES: &[Update] = &[Update {
    version: "0.2.0",
    name: "ft. eggnite",
    parts: &[
        (
            "a whole new lamp",
            &[
                "Native app, rewritten in Rust.",
                "YouTube Music, Spotify and Apple Music, with your own library from each.",
                "Sign in to each service with one button.",
                "New look: handwriting, colours from the cover, edge light on the beat, floating player bar.",
            ],
        ),
        (
            "records",
            &[
                "Your library as vinyl on a 3D shelf. Hover to preview, click to open.",
                "A lamp and neon sign in the song's colour. Speakers move with the bass.",
                "VHS, digicam and clean camera looks.",
                "There may be an egg.",
            ],
        ),
        (
            "pocket player",
            &[
                "A 3D mp3 player that tucks into the edge of your screen.",
                "Working click wheel, and you can spin it around.",
                "Earphone cable with real physics. You can pull it.",
                "Turns sideways to show only the screen.",
                "Four bodies, eight finishes, five screens.",
                "Hides during full-screen games.",
            ],
        ),
        (
            "new",
            &[
                "Now playing: five cover layouts and eight lyric styles.",
                "One library for all your services.",
                "Finds a song on another service when its own can't play it.",
                "Listen together with a room code.",
                "Philips Hue sync.",
                "Sleep timer, listening stats, moods and lamp playlists.",
                "Copy playlists between services.",
                "Ctrl K to search or run a command.",
            ],
        ),
        (
            "better",
            &[
                "Queue: drag to reorder, play next, add, remove.",
                "Click a lyric to jump to it, or adjust its timing.",
                "Better Spotify mixes.",
                "Typing works in every language, with undo.",
                "Keyboard shortcuts (press ?).",
                "Remembers its window size and can play in the tray.",
            ],
        ),
        (
            "faster",
            &[
                "Opens faster.",
                "Covers are cached.",
                "Long playlists scroll smoothly.",
                "Uses less CPU and memory when idle.",
            ],
        ),
    ],
}];
