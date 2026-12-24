//! lamp's own sound: what every song goes through on its way to the speakers (`chain`), playing songs that are files on
//! this computer (`player`), and finding them (`shelf`).

pub mod chain;
pub mod echo;
pub mod player;
mod probe;
mod resample;
pub mod shelf;

pub use chain::{Chain, Sound};
pub use probe::{decode_check_url, play_url};
