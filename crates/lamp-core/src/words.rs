//! What a song's words say about it: how sad they are, and whether they're rapped. A sad song with rap drums sounds like
//! one to jump to, so there the words count as well (see mood.rs).

use std::{collections::HashMap, sync::OnceLock};

/// How much each word says, learned from 516 songs (tools/mood/words.py): a word, how sad, how much like rap.
fn known() -> &'static HashMap<&'static str, (f32, f32)> {
    static K: OnceLock<HashMap<&'static str, (f32, f32)>> = OnceLock::new();
    K.get_or_init(|| {
        let line = |l: &'static str| {
            let mut w = l.split(' ');
            Some((w.next()?, (w.next()?.parse().ok()?, w.next()?.parse().ok()?)))
        };
        include_str!("words.txt").lines().filter_map(line).collect()
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Words {
    pub sad: f32,
    pub rap: f32,
}
impl Words {
    /// None when there are too few of them, or they aren't English.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.to_lowercase().replace('’', "'");
        let (mut latin, mut all, mut n) = (0, 0, 0f32);
        for c in text.chars().filter(|c| c.is_alphanumeric()) {
            all += 1;
            latin += c.is_ascii_lowercase() as usize;
        }
        let mut count = HashMap::<&str, f32>::new();
        for w in text.split(|c: char| !c.is_ascii_lowercase() && c != '\'').map(|w| w.trim_matches('\'')).filter(|w| !w.is_empty()) {
            *count.entry(w).or_default() += 1.;
            n += 1.;
        }
        let small: f32 = ["the", "you", "i", "me", "and", "my"].iter().filter_map(|w| count.get(w)).sum();
        if n <= 40. || latin * 10 <= all * 9 || small <= 0.08 * n {
            return None;
        }
        let mut out = Self { sad: 0., rap: 0. };
        for (w, c) in count {
            if let Some((sad, rap)) = known().get(w) {
                let much = (c / n * 100.).sqrt().min(1.6);
                out.sad += sad * much;
                out.rap += rap * much;
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_a_song_is_about() {
        let sad = "I remember all the love we lost and why you never stay\nI hope you know my heart would break to hear you go away\nand when you left I tried to find the same old used to be\nbut all the pain is on my mind and still you're hurting me\n";
        let loud = "Pull up with the gang, new whip, I got a bag, huh\nyou might need a stack to get a look at what I had, uh\ntwo, three chains on, big ice, hit the gas, get it\nI go get it, my new gang gon' stop the show, bet it\n";
        let (a, b) = (Words::read(sad).unwrap(), Words::read(loud).unwrap());
        assert!(a.sad > b.sad + 1.5, "{a:?} {b:?}");
        assert!(b.rap > a.rap + 1., "{a:?} {b:?}");
        assert_eq!(Words::read("la la la"), None);
        assert_eq!(Words::read(&"يا حبيبي وين رحت عني ".repeat(20)), None);
        assert_eq!(Words::read(&"te quiero mucho corazón y nunca te voy a olvidar ".repeat(9)), None);
    }
    #[test]
    fn every_word_is_there() {
        assert_eq!(known().len(), include_str!("words.txt").lines().count());
    }
}
