# lamp's copy of rustypipe

This is rustypipe 0.11.4 from crates.io (GPL-3.0, https://codeberg.org/ThetaDev/rustypipe) with two changes.

First, sign-in cookies stay in memory and are never written to the cache file (`src/client/mod.rs`, `CacheData`).

Second, `src/deobfuscate.rs` no longer finds YouTube's cipher functions with regexes. YouTube's 2026 players hide them
behind a string table, which broke that ("could not extract sig fn name").

Instead it runs `src/lamp-solver.js` in QuickJS: yt-dlp's solver (https://github.com/yt-dlp/ejs, public domain,
commit 5af8de3, 2026-12-05) bundled with esbuild from `solver/lamp-entry.ts`, with astring swapped for
`solver/astring-fast.ts` (astring's `output +=` is quadratic in QuickJS: 9.5 min → 5 s for a 3 MB player).

Rebuild (in a checkout of yt-dlp/ejs, after `npm ci`, with both .ts files copied into it):

```
npx esbuild lamp-entry.ts --bundle --format=iife --minify --target=es2020 --alias:astring=./astring-fast.ts --outfile=lamp-solver.js
```

Test against a saved player (rustypipe's error reports contain it):

```
LAMP_PLAYER_JS=base.js cargo test --release --lib lamp_solver -- --nocapture
```

Timings on a player from Dec 2026 (release): prepare 5 s once per player version (cached on disk),
load 0.8 s once per run, each answer instant. The entry, for reference:

```ts
import { getFromPrepared, preprocessPlayer } from "./src/yt/solver/solvers.ts";
let solvers: any = null;
(globalThis as any).lampSolver = {
  prepare(player: string): string { return preprocessPlayer(player); },
  load(prepared: string): boolean { solvers = getFromPrepared(prepared); return !!(solvers && solvers.n && solvers.sig); },
  n(x: string): string { return solvers.n(x); },
  sig(x: string): string { return solvers.sig(x); },
};
```

When YouTube breaks it again: update yt-dlp/ejs, rebuild `lamp-solver.js` the same way, done.
Drop this folder once rustypipe ships a release that plays current players.
- `src/util/visitor_data.rs`: no crash when YouTube Music's front page answers with a redirect (it does in some countries);
  the visitor data is asked for over the API instead.
- `src/client/music_playlist.rs`: an album whose songs are partly filed under earlier singles isn't an error, and an album
  isn't lost when its playlist can't be read (it's only asked for to swap videos for the songs).
