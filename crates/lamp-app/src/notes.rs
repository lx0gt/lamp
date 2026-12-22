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
                "lamp is now a native app, written in Rust. A hidden YouTube Music page still makes that service's sound.",
                "YouTube Music, Spotify and Apple Music, each with your own library.",
                "Signing in takes one button per service. You only ever see Google's, Spotify's or Apple's own sign-in: no keys, no codes to copy, and lamp remembers you.",
                "The look is lamp's own again: handwriting, a room lit by the cover, light around the edge that follows the beat, and a floating player.",
            ],
        ),
        (
            "records",
            &[
                "Your library as vinyl on a 3D shelf. Hover to slide one out and hear a bit, click to hold it, then play it.",
                "The room is lit by a real lamp and a neon sign, both in the song's colour. The speakers thump with the bass.",
                "Covers on display, soft shadows, depth of field, and VHS, digicam or clean cameras.",
                "The sleeve that's playing stands beside the turntable. There may be an egg.",
            ],
        ),
        (
            "pocket player",
            &[
                "The mini player is a little 3D music player that tucks into the edge of your screen.",
                "Turn the wheel, press the lamp, spin it around with your mouse, look at the back.",
                "It swings round to face you as it slides in, and its earphone cable hangs off the bottom of the screen. Yes, you can pull it.",
                "The button in the corner of its screen lays it on its side with only the screen showing, so you always see what's playing.",
                "Four bodies, eight finishes, five screens. Drag it up or down the edge and it stays there.",
                "It gets out of the way while a game is full screen.",
            ],
        ),
        (
            "new",
            &[
                "Now playing: covers beside the words, in five arrangements, with eight lyric styles.",
                "Everything together: one library made of all your services.",
                "A song its own service can't play is found on another one.",
                "Listen together: open a room, send a friend the code, hear the same thing.",
                "Hue lights follow the song's colours and its beat.",
                "Sleep timer, your listening stats, moods on Home, and playlists you make in lamp.",
                "Bring a playlist over from one service to another.",
                "Ctrl K: search, play, or jump anywhere from one box.",
            ],
        ),
        (
            "better",
            &[
                "Queue: drag to reorder, play next, add, remove. Back goes further than the current queue.",
                "Click a lyric to jump to it, and nudge the timing if it's off.",
                "Spotify mixes are much better: they borrow YouTube Music's taste.",
                "Real text boxes with undo and every keyboard language. Arabic and Japanese titles print properly on record spines.",
                "Shortcuts for everything (press ? to see them). Scroll on the volume. Hover the seek bar to see the time.",
                "lamp remembers its window, and can keep playing in the tray.",
            ],
        ),
        (
            "faster",
            &[
                "Opens with what it knew last time instead of an empty page.",
                "Covers are kept on disk and loaded at the size they're shown.",
                "Long playlists only draw the rows you can see.",
                "Apple Music and the 3D scenes only start when you use them. When nothing moves, nothing is drawn.",
            ],
        ),
    ],
}];
