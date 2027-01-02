//! Turns a song into light. `song.rs` knows the song (its beats, its parts, when it drops, what it's about), `place.rs`
//! where the lamps hang, `moves.rs` what they can do together, and `show.rs` decides what they do now. `line.rs` and
//! `dtls.rs` bring it to a Hue bridge fifty times a second. `c.rs` is what the phone sees of all this.

pub mod c;
pub mod colour;
#[cfg(not(target_arch = "wasm32"))]
pub mod dtls;
pub mod ears;
#[cfg(not(target_arch = "wasm32"))]
pub mod keys;
#[cfg(not(target_arch = "wasm32"))]
pub mod line;
pub mod moves;
pub mod place;
pub mod say;
pub mod show;
pub mod song;
