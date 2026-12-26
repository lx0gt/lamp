How lamp learned to tell a slow, tender song from one people jump to (`crates/lamp-core/src/mood.rs`).

- Raw stereo floats at 44.1 kHz, one song to a file, named `1_…` for the ones to hold a lighter up to and `0_…` for the rest
- `cargo run --release -p lamp-core --example kind *.f32 > m.csv` measures them
- `python3 learn.py m.csv other.txt` learns from that, says how often it's wrong about songs it hasn't seen, and prints the numbers for `mood.rs`. `other.txt` corrects or leaves out songs whose name gives them the wrong side

`heavy.py` learned the numbers for rock the same way, from songs filed under metal and hard rock against everything else.

`words.py` learned rap, where a sad song has the drums of a loud one and only its words give it away. It needs the words of each song next to its numbers (`<name>.txt`, not kept here); `rap.txt` says who raps. It writes `crates/lamp-core/src/words.txt`.
