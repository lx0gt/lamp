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
            "just in",
            &[
                "Visuals keep time properly now. lamp works out the tempo, so nods, jumps and flashes land on the beat, and the wild parts wait for the big parts of a song.",
                "Bones visual: a skeleton who dances. He has eight moves and picks harder ones as the song gets bigger.",
                "Tunnel and record visuals, rebuilt. Peaks, strings, bokeh, beams and floor are gone.",
                "Immersive controls are clear glass over the visuals, with a list to pick the look from. The wheel changes the volume.",
                "Shuffle goes to a new visual every time you press it, and shows them all before repeating one.",
                "In the record store, one notch of the wheel flips one record.",
                "Visuals: 13 of them, moving with the real sound. Press V.",
                "Rave visual, rebuilt: you're in the crowd at a real-looking show. Slow lights when a song is quiet; when it goes hard, everyone jumps and light bursts through them. Visuals made from the song play on the wall, with midnite's logo in chrome.",
                "Walk visual: LX22 out in the city at night, earphones in, nodding to the beat. The whole street takes the colours of the cover. When it gets loud the rain comes down and his outline starts to trail.",
                "Drift visual: an old saloon sliding about on a desert road, filmed on a bad phone. Drive it with the arrow keys.",
                "Cat visual: it spins.",
                "Acid visual: the loops from the rave's wall, full screen. It takes sunset's place.",
                "Equalizer: drag the curve or pick from 20 sounds, and save your own. Press E.",
                "All settings on one page, with a search box.",
                "New library on the left: covers, albums, artists, pins, sorting, and a grid.",
                "From lx0's updates 69 to 76: six cover styles, six lyric styles, looks for music videos, ice, gold and vapor pocket players, and search that puts the original song first.",
                "The lights move to the beat of Spotify songs too.",
                "Immersive mode: press F. The cover fills your screen, its colours light the edges, and there are five scenes: covers, a dial, lyrics, the music video and visuals.",
                "Covers can be CDs in their cases.",
                "One search. Type in the box up top and it looks on YouTube Music, Spotify and Apple Music at once.",
                "Artist and album pages. Click a name anywhere to go there.",
                "Music videos for Spotify and Apple Music songs too, in time with the song.",
                "Records is now a record store, with long bins to flip through. Search it, or see all covers.",
                "The player says which service is playing. Adverts are marked.",
                "Apple Music goes straight into the next song, and no longer skips one.",
                "Songs Spotify won't hand over start faster.",
                "Moods open a page of songs and leave your music alone.",
                "Search inside playlists.",
                "Warm colours, and no edge light outside immersive mode.",
                "Settings show what each look does.",
            ],
        ),
        (
            "a whole new lamp",
            &[
                "Native app, rewritten in Rust.",
                "YouTube Music, Spotify and Apple Music, with your own library from each.",
                "Sign in to each service with one button.",
                "New look: handwriting, warm light from the cover, floating player bar.",
            ],
        ),
        (
            "records",
            &[
                "Your library as a record store. Rest on a sleeve to hear it, click to pick it up.",
                "Divider cards from A to Z, and your playlists at the end.",
                "VHS, digicam and clean camera looks.",
                "There may be an egg.",
            ],
        ),
        (
            "pocket player",
            &[
                "A 3D mp3 player that tucks into the edge of your screen.",
                "Working click wheel, and you can spin it around.",
                "Earphone cable with real physics.",
                "Turns sideways to show only the screen.",
                "Four bodies, eleven finishes, five screens.",
                "Hides during full-screen games.",
            ],
        ),
        (
            "new",
            &[
                "Now playing: five cover layouts and eight lyric styles.",
                "One library for all your services.",
                "Listen together with a room code.",
                "Philips Hue sync.",
                "Sleep timer, listening stats, moods and lamp playlists.",
                "Copy playlists between services.",
                "Ctrl K to search.",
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
