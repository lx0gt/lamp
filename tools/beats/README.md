How `lamp-core/src/grid.rs` was tuned: `reference.py` lets madmom (https://github.com/CPJKU/madmom, in a Python of its own) say where the beats of a
few hundred songs are, `cargo run --release -p lamp-core --example beats -- out/ songs...` writes down what lamp makes of them, `compare.py` holds
one against the other, `--example beats_tune` looks for better numbers, and `ones.py` learns which beat starts a bar (from what `marks` returns, printed a row a beat). No songs and no models are in here.
