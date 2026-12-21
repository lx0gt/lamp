// lamp's entry for yt-dlp/ejs (public domain): prepare YouTube's player once, then solve each challenge.
import { getFromPrepared, preprocessPlayer } from "./src/yt/solver/solvers.ts";
let solvers: any = null;
(globalThis as any).lampSolver = {
  prepare(player: string): string { return preprocessPlayer(player); },
  load(prepared: string): boolean { solvers = getFromPrepared(prepared); return !!(solvers && solvers.n && solvers.sig); },
  n(x: string): string { return solvers.n(x); },
  sig(x: string): string { return solvers.sig(x); },
};
