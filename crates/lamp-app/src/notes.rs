//! Patch notes, newest first. Shown on Home once per update, and any time in Settings → what's new.

pub struct Update {
    pub version: &'static str,
    pub name: &'static str,
    /// one line for Home
    pub short: &'static str,
    pub parts: &'static [(&'static str, &'static [&'static str])],
}

pub const NOTES: &[Update] = &[Update {
    version: "0.2.1",
    name: "lights on",
    short: "Your Hue lights and keyboard play the same show, one Liked songs, and a real lamp in the record store.",
    parts: &[
        (
            "lights",
            &[
                "Philips Hue follows the whole song now: its beats, its parts, its words, and dark before the drop.",
                "Your keyboard, mouse and headset show the same as the lights in your room, at the same moment.",
                "Connecting waits until you press the bridge's button. If the bridge gets a new address, lamp finds it.",
                "Connected before? Once more, please: lamp has a faster way to the lights.",
            ],
        ),
        (
            "library",
            &[
                "Apple Music's favourites and YouTube Music's liked songs are one list: Liked songs, the newest first.",
                "Playlists are in the order your apps have them. The button over the list changes that.",
                "Covers rise, turn and trade places, with a bit of dust.",
            ],
        ),
        (
            "everywhere",
            &[
                "Settings open over the page you're on.",
                "Scrolling is smooth, and the mouse's side buttons go back and forward.",
                "Lyrics don't jump back and forth any more.",
                "The CD case shines like one. The buttons for looks show the song that's on.",
                "The pocket player has the music video: press until it comes up.",
                "The record store has a lamp, a plant and walnut shelves, and scrolls the other way.",
            ],
        ),
    ],
}, Update {
    version: "0.2.0",
    name: "after dark",
    short: "The highway, the drift at night, a stage for every song, and a skeleton who dresses up.",
    parts: &[
        (
            "visuals",
            &[
                "Highway, a new one: you're in a car at night. A street lamp on every beat, a tunnel when the song builds up, and out of it on the drop. Slow songs get rain, and wipers that keep time. Some songs go along the sea, and Khaleeji goes out through the dunes, past palms with lights round them.",
                "Drift at night, by headlamps. The song picks day or night, or right-click it.",
                "The skeleton dresses for the song: a ghutra, a cap and a chain, a mohawk. When it drops, his shades come down.",
                "Auto, at the top of the list, picks one that fits the song.",
                "Void, sea, field and a lava lamp are new too. Rain, mirror, glass and embers are done again, and all of them build up and drop with the song.",
                "C copies the picture, T opens the sliders, and J says the beat drops here if lamp got it wrong.",
            ],
        ),
        (
            "the rave",
            &[
                "Fifteen nights, picked by the song: rave, rock, rap, gulf, hardbass, disco, pop, phonk, techno, orchestra, jazz, lo-fi, campfire, beach and wedding. Wrong one? Right-click the song.",
                "Every song has its own stage and its own people around you.",
                "The hook goes up on the big screen. When they sing about fire, there's fire.",
                "Khaleeji: ayyala, kanduras, and the yoola goes up on the drop.",
                "Rap: a basement, a muscle car, and the money comes down.",
                "Rock and metal: a band, and a pit that splits before the drop.",
                "Quiet parts get lighters. Light and colour come with the build-up.",
                "The goat only comes for the hardest hit there is.",
                "Some smoke, some drink, one is a devil. There's one more. Good luck.",
                "The song's music video plays on the big screen now and then.",
            ],
        ),
        (
            "on time",
            &[
                "lamp knows every beat, bar and drop of a song before it plays.",
                "The first time you play a song, drums coming in during the intro aren't taken for the drop.",
                "If the music holds its breath before the drop, the crowd hangs in the air until it hits.",
                "Your keyboard, mouse and headset can play along, SteelSeries or Razer. Settings, connections.",
            ],
        ),
        (
            "music",
            &[
                "A song that has to come from YouTube Music is the real one, by the same artist. Covers are out.",
                "Your own files: add a folder in settings, or drop songs on the window.",
                "Paste a link from Spotify, Apple Music or YouTube into search.",
                "The next song on YouTube Music starts a lot sooner.",
                "Skip a song and its last beat echoes away.",
                "Turn the singer down and sing it yourself: press E.",
                "Talking and intros in music videos are skipped.",
            ],
        ),
        (
            "lyrics, covers, videos",
            &[
                "What a line means or how it's said, in small letters: the A next to full screen.",
                "The line being sung, over whatever else is on your screen: press W.",
                "Right-click a line for a picture of it.",
                "Lyrics in chrome, gothic, neon, spray, glitch and pixel. A cassette and a small TV for a cover.",
                "Artist pages open on the artist's own film. Album covers move.",
                "The music video plays behind the covers and lyrics on now playing. The song never stops for it, and songs without one show their cover.",
                "Music videos are sharp from the start and have no black bars. They can look like an old digicam, or a dream.",
                "Save a look, and have it on whenever an artist plays. Or press surprise me.",
            ],
        ),
        (
            "the app",
            &[
                "lamp installs itself, updates itself, and can start with Windows.",
                "What's playing is in Windows' volume pop-up and on the taskbar.",
                "Your phone as a remote: settings, connections.",
                "A small equalizer over the visuals, with slowed and sped up: press E.",
                "A colour of your own for lamp, or leave it to the song.",
                "Your year as a picture: on your listening.",
            ],
        ),
        (
            "record store",
            &[
                "A new look: sun through the blinds, posters on the walls, midnite's logo in marble.",
                "Rest on a record and its song fades in.",
                "Your own albums are in there too.",
            ],
        ),
        (
            "before that",
            &[
                "Immersive mode: press F. Lyrics, music video, visuals and cover are switches in there.",
                "Lyrics light up word by word. Arabic has its own lettering.",
                "Music videos for songs from every service, in time with the song.",
                "Enhance, tuning for 6,000 headphones, four studios and speakers around you: press E.",
                "Slowed, slowed + reverb or sped up, for any song.",
                "An equalizer you can draw, or pick from 20 sounds.",
                "Home has all of YouTube Music's rows for you, and Apple Music's picks.",
                "One search for YouTube Music, Spotify and Apple Music.",
                "Artist and album pages. Click a name anywhere to go there.",
                "One list of favourites for all your services.",
                "Up next leans to artists you like, without repeats or songs you skipped.",
                "lamp opens where you left off, with your queue.",
                "Right-click a song to copy it as a picture.",
                "LX22 walks through the city and nods along. The cat spins.",
            ],
        ),
        (
            "a whole new lamp",
            &[
                "Native app, rewritten in Rust.",
                "YouTube Music, Spotify and Apple Music, with your own library from each.",
                "A record store for your library, on tape.",
                "A 3D mp3 player that tucks into the edge of your screen, with a working click wheel and a cable with real physics.",
                "Listen together with a room code.",
                "Philips Hue sync, a sleep timer, listening stats, moods and lamp playlists.",
                "Copy playlists between services.",
            ],
        ),
    ],
}];
