// A show, seen from inside the crowd. Everything stands in a real space, in metres: x across, y up from UP under your
// eyes, z toward the stage. The people are pictures of modelled, dressed and animated
// humans, lit from three sides (see tools/crowd); here those lights get the show's colours and strengths.
// u.rave: how hard the song goes, where in the beat, the lights' clock, the flash
// u.show: blackout, beats counted, the drop, the crowd's clock
// u.cam: the camera's exposure, seconds since the drop, the lamps' slow warm afterglow
// u.road: how much the bass moves everyone, a drop on its way (0..1), how big the last one was, the lows
// u.more: the leap before a drop: how high, then how tender the song is, how far into the move, how much of it is on
// u.gait: how far the dust has been blown, the biggest moment of the song (0..1), a gust right now, whether it's going off
@group(0) @binding(6) var folk: texture_2d_array<f32>;
@group(0) @binding(8) var goat: texture_2d_array<f32>;
// NIGHT (what's in front of this file): 0 the rave, 1 a band, 2 rap, 3 the Gulf, 4 disco, 5 a pop group; see nights.wgsl.
// When a band plays (GIG): heads going, the pit, the band; a layer each. u.pit: how far the pit is open, how much both
// sides wait for the drop, how much it's a circle, whether two beats are one nod; what you're shoved, who's carried past,
// fire; then everyone in it, the nearest first: x, z, moment, which picture; which way, lean, speed, height.
@group(0) @binding(9) var mob: texture_2d_array<f32>;
@group(0) @binding(11) var clip: texture_2d<f32>;   // the music video, small
@group(0) @binding(10) var say: texture_2d<f32>;    // the hook, see sung.rs
// PIT, also in front of this file: how far away the middle of the opening is, how wide and how deep it gets.
const GIG: bool = NIGHT == 1;
const OWN: bool = NIGHT >= 2 && NIGHT <= 4;    // people of its own, on another stage
const GROUND: bool = NIGHT >= 1 && NIGHT <= 4; // nobody jumps
const OPENS: bool = NIGHT == 1 || NIGHT == 3;
const FIRE: vec3<f32> = vec3<f32>(1.0, 0.40, 0.09);
const F: f32 = 0.98;          // the lens
const EYE: f32 = 1.70;         // how high over the floor you see from: between their heads, not over them
const UP: f32 = 2.08 - EYE;   // the stage was laid out from 2.08 m
const ROWS: i32 = 13;
const STAGE: f32 = 17.0;

fn row_z(i: i32) -> f32 { let k = f32(i); return 0.98 + k * 0.50 + k * k * 0.075; }
/// Someone: rgb is how they catch light from the stage, from the left and from the right. Between two of their
/// pictures both are slid along the way the body went, so nobody turns see-through halfway.
fn figure(layer: i32, row: f32, frame: f32, uv: vec2<f32>, lod: f32) -> vec4<f32> {
    let f0 = floor(frame) % 8.0;
    let k = fract(frame);
    let n = (layer * 8 + i32(row)) * 8 + i32(f0);
    var both: vec4<f32>; if (layer < 2) { both = u.hops[n / 2]; } else { both = u.odds[n / 2 - 64]; } let hop = select(both.xy, both.zw, n % 2 == 1);
    let e = 0.006 + 0.0022 * exp2(lod);
    let qa = clamp(uv - hop * k, vec2<f32>(e), vec2<f32>(1.0 - e)); let qb = clamp(uv + hop * (1.0 - k), vec2<f32>(e), vec2<f32>(1.0 - e));
    let a = textureSampleLevel(folk, smp, vec2<f32>((f0 + qa.x) / 8.0, (row + qa.y) / 8.0), layer, lod);
    let b = textureSampleLevel(folk, smp, vec2<f32>(((f0 + 1.0) % 8.0 + qb.x) / 8.0, (row + qb.y) / 8.0), layer, lod);
    let c = mix(a, b, smoothstep(0.32, 0.68, k));
    return vec4<f32>(c.rgb * c.rgb, c.a);
}
/// The same from the rock show's sheet.
fn mobbed(layer: i32, row: f32, frame: f32, uv: vec2<f32>, lod: f32) -> vec4<f32> {
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) { return vec4<f32>(0.0); }
    let f0 = floor(frame) % 8.0; let k = fract(frame); let e = 0.006 + 0.0022 * exp2(lod); let q = clamp(uv, vec2<f32>(e), vec2<f32>(1.0 - e));
    let a = textureSampleLevel(mob, smp, vec2<f32>((f0 + q.x) / 8.0, (row + q.y) / 8.0), layer, lod);
    let b = textureSampleLevel(mob, smp, vec2<f32>(((f0 + 1.0) % 8.0 + q.x) / 8.0, (row + q.y) / 8.0), layer, lod);
    let c = mix(a, b, smoothstep(0.25, 0.75, k)) * smoothstep(0.0, 0.03, min(min(uv.x, 1.0 - uv.x), uv.y));
    return vec4<f32>(c.rgb * c.rgb, c.a);
}
fn mobbed_soft(row: f32, frame: f32, uv: vec2<f32>, r: f32, lod: f32) -> vec4<f32> {
    var c = vec4<f32>(0.0);
    for (var i = 0; i < 7; i++) { let w = f32(i) * 2.4 + 0.5; c += mobbed(0, row, frame, uv + vec2<f32>(cos(w), sin(w) * 0.73) * r * sqrt((f32(i) + 0.3) / 7.0), lod); }
    return c / 7.0;
}
/// Heads go down on the beat, or on every other one when it's fast.
fn nod_(add: f32) -> f32 { return fract(select(u.rave.y, (u.show.y + u.rave.y) * 0.5, u.pit[0].w > 0.5) + add); }
/// How far into the pit something is: below 1 it's in it.
fn pit_at(x: f32, z: f32) -> f32 { let r = max(u.pit[0].x, 0.02); return length(vec2<f32>(x / (PIT.y * r), (z - PIT.x) / (PIT.z * r))); }
/// Somebody of the band, `q` in metres from between his feet.
fn player(who: i32, loud: bool, q: vec2<f32>, lod: f32) -> vec4<f32> {
    let k = select(1.38, 1.95, who == 3); let uv = vec2<f32>(q.x / (1.13 * k) + 0.5, 1.0 - (q.y + 0.02) / (1.554 * k));
    let f = select(fract((u.show.y + u.rave.y) * 0.25 + f32(who) * 0.21), nod_(f32(who) * 0.03), loud);
    return mobbed(2, f32(who) + select(4.0, 0.0, loud), f * 8.0, uv, lod);
}
/// Fire out of the stage: `q` in metres from where it comes out, `age` since it was lit.
fn jet(q: vec2<f32>, age: f32, seed: f32) -> vec3<f32> {
    if (age < 0.0) { return vec3<f32>(0.0); }
    let high = 7.6 * (1.0 - exp(-age * 6.0)); let life = smoothstep(1.7, 0.45, age); let up = q.y / max(high, 0.1);
    if (life <= 0.0 || up < 0.0 || up > 1.25 || abs(q.x) > 2.2) { return vec3<f32>(0.0); }
    let t = u.res.w; let roll = fbm(vec2<f32>(q.x * 1.1 + seed * 9.0, q.y * 0.62 - t * 5.0)); let lick = fbm(vec2<f32>(q.x * 2.6 + seed * 3.0 + roll * 1.4, q.y * 1.35 - t * 8.5)); let fine = noise(vec2<f32>(q.x * 9.0 + lick * 3.0, q.y * 4.6 - t * 15.0));
    let wide = 0.16 + 0.95 * pow(clamp(up, 0.0, 1.0), 0.65); let d = abs(q.x + (roll - 0.47) * 2.3 * up) / wide;
    let heat = clamp((1.0 - d) * 1.35 - max(up - 0.30, 0.0) * 1.15 + (lick - 0.47) * 2.1 * (0.25 + up) + (fine - 0.5) * 0.5 * up, 0.0, 1.0) * life;
    return vec3<f32>(1.0, 0.22, 0.03) * smoothstep(0.02, 0.45, heat) * 1.8 + vec3<f32>(1.0, 0.56, 0.16) * smoothstep(0.25, 0.75, heat) * 3.0 + vec3<f32>(1.0, 0.86, 0.58) * smoothstep(0.62, 1.0, heat) * 4.5;
}
/// What the cameras at a rock show see, for the screens: somebody of the band from close by, in the song's colour, on
/// screens that are a little broken. `q` with 1 at the top.
fn camera_(q0: vec2<f32>, seat: f32) -> vec3<f32> {
    let n = floor(u.show.y + 0.5); let e = u.rave.x; let loud = e > 0.5 && u.more.y < 0.5; let kick = u.beat.x * u.beat.w; let t = u.res.w;
    let cut = floor(n / select(8.0, 4.0, loud)); let pick = hash2(vec2<f32>(cut, 11.0 + seat)); let who = i32(floor(fract(pick * 7.7 + seat * 0.31) * 3.999));
    let strip = floor(q0.y * 9.0 + 5.0 * hash2(vec2<f32>(n, 3.0))); let torn = step(0.80, hash2(vec2<f32>(strip, n + 4.0))) * kick * f32(loud);
    var q = q0; q.x += torn * (hash2(vec2<f32>(strip, n)) - 0.5) * 0.5;
    // the man with the camera isn't steady either
    let near = mix(0.52, 0.80, hash2(vec2<f32>(cut, 5.0))) * (1.0 - 0.05 * kick); let up = select(1.36, 1.18, who == 3) - 0.28 * smoothstep(0.55, 0.8, near) * f32(who != 3);
    let at = q * near + vec2<f32>(0.10 * sin(t * 0.7 + cut) + (hash2(vec2<f32>(cut, 6.0)) - 0.5) * 0.3, up + 0.03 * sin(t * 1.1 + cut * 2.0));
    let m = player(who, loud, vec2<f32>(select(at.x, -at.x, hash2(vec2<f32>(cut, 9.0)) > 0.5), at.y), 0.0);
    let sm = fbm(q * 1.4 + vec2<f32>(t * 0.12, -t * 0.07));
    var v = (0.10 + 0.55 * sm * sm) * (0.5 + 0.7 * kick) + 0.35 * glow(length(q - vec2<f32>(0.6 * sin(cut * 3.0), 0.75)), 0.25) * (0.4 + kick);
    v = v * (1.0 - m.a) + dot(m.rgb, vec3<f32>(1.15, 1.0, 0.85));
    v = smoothstep(0.02, 0.85, v); v *= 0.78 + 0.22 * sin((q.y * 95.0 + t * 7.0)); v += 0.05 * (hash2(floor(q * 130.0) + fract(t * 9.1) * 40.0) - 0.4);
    let own = pal(0.10 + 0.31 * floor(n / 16.0)); let hot = own / max(max(own.r, own.g), max(own.b, 0.05));
    return mix(hot * v * 1.1, vec3<f32>(1.35, 1.28, 1.18) * v, smoothstep(0.45, 0.95, v)) * (0.85 + 0.4 * kick);
}
/// Where in a jump somebody is. Whoever is out of breath lands, stays down for a beat and goes up with the next one.
fn jump(ph: f32, slow: bool) -> f32 {
    let two = fract((u.show.y + ph) * 0.5) * 2.0;
    return select(ph, select(0.20 * smoothstep(0.0, 1.0, two), 0.20 + 0.80 * (two - 1.0), two >= 1.0), slow);
}
/// The odd ones out there (the third sheet): 0, 1 smoke, 2, 3 have a drink (4: jumping with it), 5, 6 the devil, 7 him.
/// Where the end of the cigarette is in their picture, him and her: the middle, and how far it goes with the sway.
const SMOKE0: mat3x2<f32> = mat3x2<f32>(vec2<f32>(0.9462, 0.7209), vec2<f32>(-0.0087, 0.0302), vec2<f32>(0.0560, 0.0147));
const SMOKE1: mat3x2<f32> = mat3x2<f32>(vec2<f32>(0.1106, 0.7581), vec2<f32>(0.0026, -0.0044), vec2<f32>(0.0721, 0.0170));
/// There's one devil and one of him, always in the same place.
fn odd_one(i: i32, id: f32, gap: f32) -> i32 {
    if (NIGHT == 3) { return -1; }
    // (nobody smokes at a pop concert)
    if (NIGHT == 2 || NIGHT == 4 || NIGHT == 5) { let h = hash2(vec2<f32>(id, f32(i) + 131.0)); if (i < 1 || h > 0.16) { return -1; } return select(select(2, 3, h > 0.13), select(0, 1, h > 0.05), h < 0.10 && NIGHT == 2); }
    let at = 13.0 * f32(i) + 0.37 * f32(i % 3);
    if (i == 4) { let d = id - round(at - 1.25 / gap); if (d == 0.0) { return 5; } if (abs(d) == 1.0) { return -1; } }
    if (i == 8) { let d = id - round(at + 2.9 / gap); if (d == 0.0) { return 7; } if (abs(d) == 1.0) { return -1; } }
    let h = hash2(vec2<f32>(id, f32(i) + 131.0));
    if (i < 1 || h > 0.25) { return -1; }
    return select(select(2, 3, h > 0.19), select(0, 1, h > 0.06), h < 0.12);
}
/// The same, out of focus: whoever is close enough to touch.
fn blurred(layer: i32, row: f32, frame: f32, uv: vec2<f32>, r: f32, lod: f32) -> vec4<f32> {
    var c = vec4<f32>(0.0);
    for (var i = 0; i < 7; i++) { let w = f32(i) * 2.4 + 0.5; c += figure(layer, row, frame, uv + vec2<f32>(cos(w), sin(w) * 0.73) * r * sqrt((f32(i) + 0.3) / 7.0), lod); }
    return c / 7.0;
}
/// How much light in the air at `z` is seen past the first person there, at `first`: it fades past them, or the edge of a beam
/// would lie over the crowd like a cut.
fn nearer(z: f32, first: f32, through: f32, close: f32) -> f32 { return mix(through, close, smoothstep(first * 1.10 + 0.5, first * 0.72, z)); }
struct Beam { o: vec3<f32>, d: vec3<f32>, c: vec3<f32>, w: f32, i: f32 };
fn aim(yaw: f32, pitch: f32) -> vec3<f32> { return vec3<f32>(sin(yaw) * cos(pitch), sin(pitch), -cos(yaw) * cos(pitch)); }
/// The moving heads: 8 up on the front truss, 6 on the stage floor.
fn head(i: i32) -> Beam {
    let e = u.rave.x; let t = u.rave.z; let n = floor(u.show.y + 0.5);
    let hard = smoothstep(0.38, 0.72, e);
    let bar = floor(n / 4.0); let look = floor(n / 16.0);
    var b: Beam;
    let up = i < 8;
    let k = select((f32(i) - 8.0) / 5.0, f32(i) / 7.0, up); let s = k * 2.0 - 1.0;
    b.o = select(vec3<f32>(s * 6.4, -0.55 + UP, STAGE + 0.5), vec3<f32>(s * 7.6, 6.9 + UP - 0.25 * s * s, STAGE - 1.5), up);
    let fi = f32(i);
    let style = hash2(vec2<f32>(look, 2.0 + floor(u.c0.w * 53.0)));
    // slow: each drifts by itself. Hard: all of them together, in shapes that change with the bar
    let ya = 0.60 * sin(t * 0.42 + fi * 1.7) + 0.25 * sin(t * 0.23 + fi * 0.6) - s * 0.25;
    let pa = select(0.62 + 0.22 * sin(t * 0.33 + fi * 2.1), -0.50 + 0.26 * sin(t * 0.37 + fi * 1.3), up);
    var yb = s * (0.75 * sin(t * 0.95 + bar)) + 0.35 * sin(t * 0.6);
    var pb = select(0.55 + 0.35 * sin(t * 1.05 + abs(s) * 2.0), -0.38 + 0.34 * sin(t * 1.05 + abs(s) * (1.0 + 3.0 * style)), up);
    if (style > 0.62) { yb = 0.9 * sin(t * 0.9 + fi * 0.75); }
    b.d = aim(mix(ya, yb, hard), mix(pa, pb, hard));
    let duo = select(0.0, 0.42, (i + i32(bar)) % 2 == 0);
    b.c = pal(look * 0.31 + duo + 0.04 * s);
    b.c = b.c / max(max(b.c.r, b.c.g), max(b.c.b, 0.05));
    // hard: they take turns on the beat; the floor ones only join in when it's going off
    let turn = mix(1.0, 0.10 + 1.25 * step(0.5, fract((fi + n) * 0.5)), smoothstep(0.55, 0.8, e));
    b.i = (0.42 + 1.15 * e) * turn * (1.0 - 0.96 * u.show.x) * select(smoothstep(0.45, 0.65, e), 1.0, up) * (0.25 + 0.75 * u.beat.w) * (0.80 + 0.45 * u.beat.x);
    b.w = mix(0.115, 0.034, hard);
    // now and then one of them turns and looks right at you
    let bt = (n + u.rave.y) / 8.0; let j = floor(bt); let f = fract(bt) * 8.0;
    if (up && u.gait.y < 0.5 && i == i32(hash2(vec2<f32>(j, 77.0)) * 7.99) && hash2(vec2<f32>(j, 78.0)) > 0.30) {
        let you = smoothstep(1.8, 3.2, f) * smoothstep(5.9, 4.6, f) * hard;
        b.d = normalize(mix(b.d, normalize(vec3<f32>(0.05 * sin(t * 3.0), 0.04 * cos(t * 2.3), 0.0) - normalize(b.o)), you)); b.i = mix(b.i, (0.9 + 1.0 * e) * (1.0 - 0.9 * u.show.x), you);
    }
    b.c = mix(b.c, mix(vec3<f32>(0.62, 0.70, 1.0), vec3<f32>(1.0, 0.74, 0.50), step(0.5, fract(fi * 0.5))), 0.65 * u.more.y); b.i *= (1.0 - 0.45 * u.more.y) * u.tune.y;
    if (GIG) { b.c = mix(b.c, select(vec3<f32>(1.0, 0.66, 0.34), vec3<f32>(0.86, 0.92, 1.0), (i + i32(bar)) % 3 == 0), 0.45); b.w *= 1.25; }
    if (NIGHT == 2) {
        // no moving heads down here: a bulb in a cage throws its light straight down
        b.o = bulb_at(min(i, 5)); b.d = normalize(vec3<f32>(0.10 * sin(t * 0.7 + fi), -1.0, 0.06 * sin(t * 0.5 + fi * 2.0))); b.c = BULB; b.w = 0.30; b.i = select(0.0, 1.0, i < 6) * bulb_on(min(i, 5)) * 0.62 * u.tune.y;
    }
    if (NIGHT == 3) { b.i = 0.0; }
    if (NIGHT == 4) { b.w *= 1.6; b.i *= select(0.0, 0.7, up); }
    b.c = mix(b.c, select(vec3<f32>(1.0, 0.03, 0.02), vec3<f32>(1.0, 0.55, 0.38), i % 3 == 0), u.gait.y);
    return b;
}
/// Smoke in the air at a point: thick and thin, always on the move.
fn smoke(q: vec3<f32>) -> f32 {
    let t = u.show.w;
    let a = fbm(vec2<f32>(q.x * 0.42 + q.z * 0.31 - t * 0.085, q.y * 0.52 - q.z * 0.17 - t * 0.05));
    let b = noise(vec2<f32>(q.x * 1.9 - q.z * 0.8 - t * 0.21, q.y * 2.2 + q.z * 0.6 + t * 0.10));
    return clamp(0.22 + 1.45 * a * a * 1.7 + 0.35 * (b - 0.5) * a, 0.05, 1.8) * u.tune.x;
}
/// Light a straight beam sends to the eye along `rd`: x how much, y how far away.
fn see(rd: vec3<f32>, o: vec3<f32>, d: vec3<f32>, w0: f32, spread: f32) -> vec2<f32> {
    // where the line of sight and the beam pass closest
    let b = dot(rd, d); let den = max(1.0 - b * b, 1e-4);
    let r = -o;
    let s = max((dot(r, d) - b * dot(r, rd)) / den, 0.0);        // along the beam
    let z = max(dot(o + d * s, rd), 0.05);                         // along the sight
    let gap = length(o + d * s - rd * z);
    let w = w0 + s * spread;
    let core = exp(-gap * gap / (w * w)) + 0.10 * exp(-gap * gap / (w * w * 9.0));
    return vec2<f32>(core * min(w / sqrt(den), w * 14.0) / (w * w) * 0.030 * exp(-s * 0.045) * smoothstep(0.0, 0.25, s) * smoothstep(0.2, 1.6, z) * smoothstep(0.02, 0.30, den), z);
}
fn px(q: vec3<f32>) -> vec2<f32> { return q.xy / max(q.z, 0.1) * F; }
/// Bright lamps seen through a lens: a hot core, a halo, a thin sideways streak.
fn lamp_(p: vec2<f32>, at: vec2<f32>, size: f32) -> f32 {
    let q = p - at; let r = length(q);
    return smoothstep(size, size * 0.55, r) * 6.0 + 0.10 * glow(r, size * 2.2) + 0.55 * glow(r, size * 0.9) + 0.16 * exp(-abs(q.y) / (size * 0.22)) * exp(-abs(q.x) / (size * 16.0));
}
/// Noise on a circle that changes on the way out, without a seam.
fn hairs(w: vec2<f32>, many: f32, out_: f32) -> f32 {
    let l = floor(out_); let f = out_ - l; let k = f * f * (3.0 - 2.0 * f);
    return mix(noise(w * many + vec2<f32>(l * 17.3, l * 9.1)), noise(w * many + vec2<f32>(l * 17.3 + 17.3, l * 9.1 + 9.1)), k);
}
/// What a light that's far too bright does in your eye. Lashes, tears and the lens itself bend it, and red bends further
/// than blue: so it's the same star once for every colour, each a bit bigger than the one before. The fourth is the veil.
fn star(q: vec2<f32>, seed: f32) -> vec4<f32> {
    let r = length(q); let d = q / max(r, 1e-4); let t = u.res.w; let w = rot(0.035 * sin(t * 1.3 + seed)) * d;
    let some = noise(w * 4.0 + seed * 3.1); let reach = 2.6 + 7.5 * (1.0 - some); let beat_ = 1.0 + 0.012 * sin(t * 9.0 + seed) + 0.008 * sin(t * 14.3);
    var c = vec3<f32>(0.0); var sum = vec3<f32>(0.0);
    // the long ones, each side its own length
    var along = vec2<f32>(0.0); for (var i = 0; i < 5; i++) {
        let a = f32(i) * 0.67 + 0.30 + seed * 0.9; let e = vec2<f32>(cos(a), sin(a)); let x = abs(q.x * e.y - q.y * e.x); let long = 1.5 + 7.0 * hash2(vec2<f32>(f32(i) + seed, 3.0 + step(0.0, dot(q, e))));
        along += vec2<f32>(exp(-x * (190.0 + 380.0 * r)), exp(-x * (60.0 + 120.0 * r)) * 0.16) * exp(-r * long);
    }
    for (var i = 0; i < 9; i++) {
        let x = (f32(i) + 0.5) / 9.0; let s = r / (mix(0.70, 1.34, x) * beat_); let l = log(s + 0.004);
        let tint = vec3<f32>(smoothstep(0.42, 0.74, x) + 0.40 * exp(-pow((x - 0.03) / 0.10, 2.0)), exp(-pow((x - 0.47) / 0.19, 2.0)), smoothstep(0.52, 0.16, x)); sum += tint;
        // fine hairs all round, broken up on the way out
        let n = hairs(w, 34.0, l * 4.2 + 40.0 + seed); let m = hairs(w, 11.0, l * 2.6 + 20.0 + seed);
        var v = (pow(n, 5.0) * 2.4 + pow(m, 4.0) * 1.1) * exp(-s * reach) * 0.055 / (0.030 + s);
        // the ring a wet lens draws, and the bands along the long rays
        v += 0.17 * exp(-pow((s - 0.265) / 0.020, 2.0)) * (0.25 + 1.5 * n * n);
        v += (along.x + along.y) * (0.40 + 0.75 * pow(0.5 + 0.5 * cos(TAU * s * 8.5), 3.0));
        c += tint * v;
    }
    let core = 2.6 * glow(r, 0.020) + 0.8 * glow(r, 0.050);
    return vec4<f32>(c / sum * 1.25 + core, 0.006 + 0.075 * exp(-r * 1.7) + 0.36 * exp(-r * 4.2));
}
fn box_(p: vec2<f32>, c: vec2<f32>, h: vec2<f32>) -> f32 { return sd_rect(p - c, h, 0.0); }

/// How much of the logo is up right now: on every drop, on the last two beats of a phrase, and now and then by itself.
/// Quiet songs get it slowly and rarely.
fn branded() -> f32 {
    let n = floor(u.show.y + 0.5); let b = u.show.y + u.rave.y;
    let hard = smoothstep(0.45, 0.6, u.rave.x);
    let hit = max(step(14.0, n % 16.0), step(0.91, hash2(vec2<f32>(floor(n / 2.0), 5.0))));
    let slow = smoothstep(24.0, 25.5, b % 32.0) * smoothstep(30.0, 28.5, b % 32.0);
    // and it stays up while the music is stopped
    return max(max(mix(slow, hit, step(0.5, hard)), step(u.cam.y, 1.9)), 1.0 - u.beat.w);
}
/// The goat, turned round his neck by `a` further up: is he here, and how deep inside his outline.
fn goat_(q: vec2<f32>, a: f32) -> vec2<f32> {
    let hinge = vec2<f32>(0.0, -0.40); let up = smoothstep(-0.62, -0.05, q.y); let p = rot(-a * up) * (q - hinge) + hinge;
    let uv = vec2<f32>(p.x / 3.556 + 0.5, 0.5 - p.y * 0.5); if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0) { return vec2<f32>(0.0); }
    return textureSampleLevel(goat, smp, vec2<f32>(uv.x, min(uv.y, 0.997)), 0, 0.0).rg;
}
/// The biggest moment of the song. He stands in front of the light and slowly lifts his head.
fn beast(q0: vec2<f32>) -> vec3<f32> {
    let t = u.res.w; let since = u.cam.y; let kick = u.beat.x * u.beat.w; let first = exp(-since * 2.2) * step(since, 8.0);
    let q = q0 * (0.94 - 0.030 * kick - 0.14 * first) + vec2<f32>(0.02 * sin(t * 0.23) - 0.08, 0.012 * sin(t * 0.8) + 0.05);
    let a = 0.13 * smoothstep(0.2, 5.0, since) - 0.05 + 0.010 * sin(t * 0.9) + 0.014 * kick;
    let him = goat_(q, a);
    // the light behind him: a red sun, a black ring round it, smoke going through
    let sun = q - vec2<f32>(0.02, 0.24); let r = length(sun); let ang = atan2(sun.y, sun.x) / TAU;
    let sm = fbm(q * 1.7 + vec2<f32>(-t * 0.16, t * 0.05)); let sm2 = fbm(q * 3.6 + vec2<f32>(t * 0.22 + sm * 1.8, -t * 0.12));
    let red = vec3<f32>(1.0, 0.030, 0.018); let hot = vec3<f32>(1.0, 0.50, 0.34);
    let disc = smoothstep(0.86, 0.835, r); let heat = 0.30 + 0.85 * kick + 1.6 * first;
    var c = mix(red * 0.75, mix(red, hot, 0.65), clamp(heat + 0.25 - 0.95 * r, 0.0, 1.0)) * disc * (0.65 + 0.75 * heat) * (1.35 - 0.7 * r) * (0.45 + 1.0 * sm);
    // rays, cut out of the dark by him
    let beam_ = pow(noise(vec2<f32>(cos(ang * TAU), sin(ang * TAU)) * 9.0 + vec2<f32>(t * 0.10, 3.0)), 3.0);
    c += red * (0.10 + 1.7 * beam_ * (0.35 + kick)) * exp(-max(r - 0.78, 0.0) * 1.5) * (1.0 - disc) * (0.35 + 1.1 * sm2);
    // two thin rings with notches turn against each other
    let n1 = smoothstep(0.012, 0.004, abs(r - 0.98)) + smoothstep(0.045, 0.035, abs(r - 1.035)) * step(0.80, fract((ang + t * 0.012) * 72.0));
    let n2 = smoothstep(0.010, 0.003, abs(r - 1.24)) * step(0.12, fract((ang - t * 0.020) * 3.0));
    c += mix(red, hot, 0.35) * (n1 + n2 * 0.8) * (0.40 + 0.9 * kick);
    c += mix(red, hot, 0.25 * kick) * exp(-max(r - 0.80, 0.0) * 0.75) * (1.0 - disc) * (0.13 + 0.30 * kick) * (0.45 + 1.1 * sm);
    c *= 1.0 - him.r;
    // his edge: where the light behind gets round him
    let edge = him.r * smoothstep(0.78, 0.45, him.g); c += mix(red, hot, 0.45) * edge * (0.22 + 0.55 * kick) * smoothstep(1.35, 0.55, r);
    // smoke in front of his chest
    c += red * smoothstep(-0.45, -1.0, q.y) * sm2 * sm * (0.30 + 0.5 * kick);
    return c * 1.25;
}
/// A block of the pyramid between two heights, straight on its own axis: how far along the ray, and which side.
fn block(o: vec3<f32>, d: vec3<f32>, tip: f32, lo: f32, hi: f32) -> vec2<f32> {
    let b = vec2<f32>(lo - o.y, hi - o.y) / d.y; var a = min(b.x, b.y); var z = max(b.x, b.y); var side = -1.0;
    for (var i = 0; i < 4; i++) {
        let g = f32(i) * PI * 0.5; let n = vec3<f32>(cos(g) * 0.866, 0.5, sin(g) * 0.866); let nd = dot(n, d); let h = -dot(n, o - vec3<f32>(0.0, tip, 0.0)) / nd;
        if (nd < 0.0) { if (h > a) { a = h; side = f32(i); } } else { z = min(z, h); }
    }
    return select(vec2<f32>(99.0, -1.0), vec2<f32>(a, side), a < z && a > 0.0);
}
/// A pyramid with midnite's logo where the eye would be, going round. `q` in metres on the side screens.
fn pyramid(q: vec2<f32>, dir: f32) -> vec3<f32> {
    let t = u.res.w; let kick = u.beat.x * u.beat.w; let red = vec3<f32>(1.0, 0.030, 0.018);
    let y = rot(dir * (t * 0.75 + 0.12 * kick)); var o = vec3<f32>(0.0, 0.55, 8.4); var d = normalize(vec3<f32>(q * 0.95, -8.0) - vec3<f32>(0.0, 0.42, 0.0));
    // light from behind it
    let eye = q - vec2<f32>(0.0, 0.05); let r = length(eye); let ray = pow(noise(eye / max(r, 0.01) * 8.0 + vec2<f32>(0.0, t * 0.2)), 2.5);
    var c = red * (0.10 + 2.2 * ray * (0.4 + 0.8 * kick)) * exp(-r * 0.62);
    let ox = y * o.xz; let dx = y * d.xz; o = vec3<f32>(ox.x, o.y, ox.y); d = vec3<f32>(dx.x, d.y, dx.y);
    let lift = 0.13 + 0.05 * sin(t * 1.1) + 0.10 * kick; let base = -1.85;
    // the foot, and the top floating over it
    let foot = block(o, d, 1.72, base, -0.92); let top = block(o - vec3<f32>(0.0, lift, 0.0), d, 1.72, -0.92, 1.80);
    let up = top.x < foot.x; let h = select(foot, top, up); if (h.x > 90.0) { return c; }
    var p = o + d * h.x; if (up) { p.y -= lift; }
    if (h.y < 0.0) { return vec3<f32>(0.02) + red * 0.30 * (0.5 + kick); }
    let g = h.y * PI * 0.5; let u_ = dot(p, vec3<f32>(-sin(g), 0.0, cos(g))); let wide = (1.72 - p.y) * 0.577; // half the face at this height
    let edge = smoothstep(0.075, 0.02, wide - abs(u_)) + smoothstep(0.05, 0.02, select(abs(p.y + 0.92), min(abs(p.y + 0.92), abs(p.y - base)), !up));
    let n = vec3<f32>(cos(g), 0.5, sin(g)); let face = 0.5 + 0.5 * dot(normalize(vec3<f32>(n.x, 0.5, n.z)), -d);
    // courses of stone
    let row = p.y / 0.31; let seam = max(smoothstep(0.44, 0.49, abs(fract(row) - 0.5)), smoothstep(0.45, 0.49, abs(fract(u_ / 0.62 + 0.5 * floor(row)) - 0.5)) * 0.8);
    var s = vec3<f32>(0.030, 0.022, 0.024) * face * (1.0 - 0.7 * seam) + red * seam * 0.05;
    if (up) {
        let l = logo(vec2<f32>(u_, p.y + 0.02) / 0.98); let glow_ = exp(min(l, 0.0) * 9.0);
        s += red * glow_ * (0.30 + 0.75 * kick) * face; s = mix(s, mix(vec3<f32>(1.0, 0.80, 0.74), vec3<f32>(1.0), kick) * (1.15 + 0.7 * kick), smoothstep(-0.012, 0.012, l) * smoothstep(0.02, 0.10, wide - abs(u_)));
    }
    return s + mix(red, vec3<f32>(1.0, 0.5, 0.35), 0.4) * clamp(edge, 0.0, 1.0) * (0.35 + 0.8 * kick);
}
/// For slow songs: the cover far out of focus, warm, and lights like the ones they hold up, floating by.
fn dusk_(q: vec2<f32>) -> vec3<f32> {
    let t = u.res.w; let warm = vec3<f32>(1.0, 0.56, 0.24);
    let k = textureSampleLevel(cov, rep, q * vec2<f32>(0.16, -0.20) + 0.5 + vec2<f32>(0.03 * sin(t * 0.11), 0.03 * cos(t * 0.09)), 6.0).rgb; let own = k * k;
    let sway_ = fbm(q * 0.9 + vec2<f32>(t * 0.05, -t * 0.07));
    var c = mix(own, warm * dot(own, vec3<f32>(0.4)), 0.55) * (0.22 + 0.55 * sway_) + warm * 0.10 * smoothstep(0.9, -1.0, q.y) * (0.6 + 0.8 * sway_);
    for (var l = 0; l < 4; l++) {
        let f = f32(l); let sc = 1.0 + f * 0.75; let g = vec2<f32>(q.x + 0.10 * sin(t * 0.21 + f * 2.0 + q.y), q.y - t * (0.030 + 0.014 * f)) * sc + f * 7.3; let id = floor(g); let h = hash2(id + f * 19.0); if (h > 0.62) { continue; }
        let h2 = hash2(id + f * 19.0 + 5.0); let o = fract(g) - 0.5 - 0.44 * (vec2<f32>(h2, hash2(id + 9.0)) - 0.5); let r = 0.10 + 0.17 * h2; let d = length(o) / r;
        let disc = smoothstep(1.0, 0.86, d) * (0.62 + 0.38 * smoothstep(0.55, 0.98, d)); let life = 0.55 + 0.45 * sin(t * (0.35 + 0.5 * h) + h2 * 40.0);
        c += mix(warm, mix(vec3<f32>(1.0, 0.80, 0.55), own / max(max(own.r, own.g), max(own.b, 0.05)), 0.35), h2) * disc * life * (0.16 + 0.22 * h);
    }
    return c * (0.80 + 0.12 * u.beat.x * u.beat.w);
}
/// The letters that are up now: how far inside of them `q` is, in the screen's own measure.
fn said(q: vec2<f32>) -> f32 { let v = vec2<f32>(q.x / 4.267 + 0.5, 0.5 - q.y * 0.5); if (v.x < 0.0 || v.x > 1.0 || v.y < 0.0 || v.y > 1.0) { return -0.134; } return (textureSampleLevel(say, smp, v, 0.0).r - 0.502) * 0.2677; }
/// The hook over whatever is on the screen (`c`), word by word: a new way of showing it for every card.
fn words_(c: vec3<f32>, q: vec2<f32>, torn: f32, kick: f32) -> vec3<f32> {
    let age = u.say.y; let n = u.say.z; let look = rest(n * 3.0 + floor(n / 5.0), 5.0); let in_ = exp(-age * 13.0); let own = neon(0.17 * n + 0.1); let e = 0.012;
    // it comes in too large, and jumps a little with every kick
    var p = q / (1.0 + 0.22 * in_ + 0.035 * kick); p.x += torn * (0.30 * in_ + 0.06 * kick); let off = 0.045 * in_ + 0.012 * kick;
    let d = said(p); let f = smoothstep(-e, e, d);
    // red and blue a little apart while it lands
    let rb = vec3<f32>(smoothstep(-e, e, said(p + vec2<f32>(off, 0.0))), f, smoothstep(-e, e, said(p - vec2<f32>(off, 0.0)))); var o = c;
    if (look == 0.0) { o = mix(c * 0.16, vec3<f32>(1.45), rb); }
    else if (look == 1.0) { let lit = own * (0.95 + 0.4 * kick) + in_ * 0.5; o = mix(lit, vec3<f32>(0.0), rb) + vec3<f32>(1.2) * smoothstep(0.022, 0.008, abs(d + 0.012)); }
    else if (look == 2.0) { // its outline goes out in rings
        let ring = smoothstep(0.28, 0.42, abs(fract(d * 16.0 + age * 1.6) - 0.5)) * smoothstep(-0.13, -0.02, d) * (1.0 - f); o = c * 0.10 + own * ring * 1.3 * (0.6 + kick); o = mix(o, vec3<f32>(1.45), rb); }
    else if (look == 3.0) { // the loop is only in the letters
        let line = smoothstep(0.020, 0.008, abs(d)); o = mix(c * 0.02, min(c * 2.2 + own * 0.35, vec3<f32>(2.2)), rb) + vec3<f32>(1.1) * line; }
    else { // a wall of it, row by row the other way; the one in the middle is lit
        let r = (p.y + 1.0) * 1.5; let row = floor(r); let x = p.x / 1.4223 + (row - 1.0) * (0.30 + age * 0.14) + 0.5; let d3 = said(vec2<f32>((fract(x) - 0.5) * 4.267, (fract(r) - 0.5) * 2.0)); let mid = select(0.0, 1.0, row == 1.0 && floor(x) == 0.0);
        o = c * 0.10 + mix(own * 1.2 * smoothstep(0.040, 0.012, abs(d3)), vec3<f32>(1.5) * smoothstep(-0.03, 0.03, d3), mid); }
    return mix(c, o, u.say.x);
}
// Every song has its own stage and its own people around you: u.c0.w is a number from 0 to 1 that only this song has.
fn folk_(k: f32) -> f32 { return floor(fract(u.c0.w * 7.13) * 9.999) * 211.0 + k; }
/// What stands around the big screen, `s` on the wall behind it: nothing, an arch, columns, wings, a sun, or lights on wires
/// over everybody's heads.
fn around_(p: vec2<f32>, s: vec2<f32>, e: f32, since: f32, devil: f32) -> vec3<f32> {
    let n = floor(u.show.y + 0.5); let ph = u.rave.y; let hard = smoothstep(0.45, 0.75, e); let kick = u.beat.x * hard; let look = floor(n / 16.0) * 0.31; var c = vec3<f32>(0.0);
    if (RIG == 1) {
        // four ribs over all of it; the light runs outwards with the beat, or up both sides while it's calm
        let q = vec2<f32>(s.x / 1.30, s.y - 0.1); let r = length(q); let a = abs(atan2(q.x, q.y)) / 1.75;
        for (var k = 0; k < 4; k++) { let d = abs(r - 11.1 - 1.35 * f32(k)); let run = mix(0.12 + 0.55 * smoothstep(0.24, 0.0, abs(fract(a * 0.5 - (u.show.y + ph) * 0.125 + 0.2 * f32(k)) - 0.5)), exp(-3.2 * fract(ph - 0.16 * f32(k) + 1.0)) * 1.5 + 0.10, hard); let dots = 0.75 + 0.25 * step(0.25, fract(a * 70.0));
            c += neon(look + 0.13 * f32(k)) * run * (smoothstep(0.17, 0.12, d) * dots + 0.050 / (d * d + 0.12) * 0.35); }
        c *= smoothstep(-1.2, 0.2, s.y);
    } else if (RIG == 2) {
        // columns, as high as what they stand for is loud
        let x = abs(s.x) - 9.9; let k = floor(x / 1.55); if (k >= 0.0 && k < 7.0) { let f = abs(fract(x / 1.55) - 0.5) * 1.55; let tall = 10.8 - 0.75 * k; let up = (s.y + 0.5) / tall; let high = clamp(0.10 + band(0.04 + 0.125 * k) * (0.55 + 0.75 * hard), 0.06, 1.0); let seg = smoothstep(0.10, 0.16, fract(up * tall / 0.34)); let own = mix(neon(look + 0.1 + 0.05 * k), neon(look + 0.55), clamp(up, 0.0, 1.0));
            let in_ = step(0.0, up) * step(up, 1.0); c += own * in_ * (smoothstep(0.52, 0.47, f) * seg * (0.035 + 1.15 * smoothstep(0.02, -0.02, up - high)) + 0.10 * smoothstep(0.78, 0.5, f) * smoothstep(0.08, -0.08, up - high)); }
    } else if (RIG == 3) {
        // wings: slanted blades, lit one after the other from the screen outwards
        let y = s.y - 4.75; let x = abs(s.x) - 9.2 - (3.0 - abs(y - 0.4)) * -0.62; let k = floor(x / 2.4); if (k >= 0.0 && k < 5.0) { let f = abs(fract(x / 2.4) - 0.5) * 2.4; let half = 6.0 - 0.85 * k; let d = max(f - 0.84, (abs(y - 0.4) - half) * 0.85); let go = mix(0.16 + 0.35 * (0.5 + 0.5 * sin((u.show.y + ph) * 0.8 - k * 0.9)), exp(-3.4 * fract(ph - 0.13 * k + 1.0)) * 1.35 + 0.08, hard); let own = neon(look + 0.09 * k); let lines = 0.40 + 0.60 * step(0.45, fract(x * 1.67 - (u.show.y + ph)));
            c += own * go * (smoothstep(0.02, -0.04, d) * 0.75 * lines + smoothstep(0.12, 0.04, abs(d + 0.06)) * 1.4 + 0.10 * exp(-max(d, 0.0) * 3.0)); }
    } else if (RIG == 4) {
        // a sun behind it: rays that take turns, and one ring that goes out on the drop
        let q = s - vec2<f32>(0.0, 4.6); let r = length(q * vec2<f32>(0.86, 1.0)); let a = atan2(q.x, q.y) / TAU * 28.0 + 0.5 + u.run.x * 0.10; let id = rest(floor(a), 28.0); let f = abs(fract(a) - 0.5) / 28.0 * TAU * r; let long = 15.5 + 2.5 * step(0.5, fract(id * 0.5));
        let turn = mix(0.22 + 0.22 * sin(id * 0.9 + (u.show.y + ph) * 0.8), 0.22 + 1.45 * step(0.47, fract((id + n) * 0.25 + 0.01)) * exp(-1.6 * ph) + 0.35 * exp(-3.0 * abs(fract((u.show.y + ph) * 0.25 - r * 0.05) - 0.5) * 2.0), hard); let in_ = smoothstep(long, long - 0.6, r) * smoothstep(9.0, 9.5, r);
        c += neon(look + 0.02 * r + 0.15 * step(0.5, fract(id * 0.5))) * turn * in_ * (smoothstep(0.20, 0.13, f) * (0.7 + 0.3 * step(0.3, fract(r * 2.6))) + 0.030 / (f * f + 0.10) * 0.5);
        let front = abs(r - 9.0 - since * 16.0); c += neon(look + 0.5) * 1.2 * smoothstep(0.7, 0.1, front) * step(since, 0.8);
    }
    else if (RIG == 5) {
        // eighty lights on wires: they rise and fall in waves, over two bars, and all of them jump up on the drop
        for (var j = 0; j < 8; j++) { let z = 8.0 + 1.9 * f32(j); let q = p * z / F - vec2<f32>(0.0, UP); let i = clamp(round(q.x / 1.7), -5.0, 5.0); let w = (u.show.y + ph) * TAU / 8.0; let wave = mix(sin(i * 0.45 + w * 0.5), sin(length(vec2<f32>(i, f32(j) - 3.5)) * 0.95 - w * 2.0), hard);
            let at = vec2<f32>(i * 1.7, 6.9 + (0.45 + 0.75 * hard) * wave + 1.6 * exp(-since * 2.2) * step(since, 4.0)); let d = length(q - at); let far = exp(-z * 0.035); let lit = mix(0.30 + 0.25 * wave, 0.35 + 1.2 * smoothstep(-0.2, 1.0, wave) + 0.5 * kick, hard);
            c += far * (mix(neon(look + 0.05 * i + 0.06 * f32(j)), vec3<f32>(1.0), 0.35 * smoothstep(0.12, 0.0, d)) * lit * (smoothstep(0.17, 0.11, d) * 1.8 + 0.022 / (d * d + 0.03) * 0.42) + vec3<f32>(0.020) * smoothstep(0.03, 0.012, abs(q.x - at.x)) * step(at.y, q.y)); }
    }
    c = mix(c, vec3<f32>(1.0, 0.030, 0.018) * dot(c, vec3<f32>(0.4)), devil);
    return c * (0.30 + 0.75 * e + 0.35 * kick);
}
/// The song's music video, cut by whoever does the screens: thrown closer by the beat, its colours knocked apart, and one time
/// in three only in the colours of the song.
fn film_(q0: vec2<f32>, k: f32, two_: f32) -> vec3<f32> {
    let q = q0 * (0.97 - 0.07 * k); let at = vec2<f32>(q.x * 0.2344 + 0.5, 0.5 - q.y * 0.4167); let sp = vec2<f32>(0.002 + 0.016 * k, 0.0);
    let c = pow(vec3<f32>(textureSampleLevel(clip, smp, at + sp, 0.0).r, textureSampleLevel(clip, smp, at, 0.0).g, textureSampleLevel(clip, smp, at - sp, 0.0).b), vec3<f32>(2.0)) * 1.9;
    let l = dot(c, vec3<f32>(0.30, 0.55, 0.15)); let two = mix(neon(0.12) * 0.10, neon(0.52) * 1.5 + 0.15, smoothstep(0.02, 0.95, l));
    return mix(c, two, two_);
}
/// What's on the big screen, `q` with 1 at its top: loops cut to the bars, torn by the beat, and the logo.
fn screen(q: vec2<f32>) -> vec3<f32> {
    if (u.gait.y > 0.5) { return min(beast(q), vec3<f32>(3.0)) * 1.6; }
    let n = floor(u.show.y + 0.5); let ph = u.rave.y; let e = u.rave.x; let hard = smoothstep(0.45, 0.75, e);
    let t = u.run.x * (0.5 + 0.4 * hard); let kick = u.beat.x * hard; let k = push(hard);
    let on = branded() * (1.0 - u.more.y); var c = vec3<f32>(0.0);
    // where on the picture: torn and split while it's loud
    let strip = floor(q.y * 7.0 + 11.0 * hash2(vec2<f32>(n, 1.0))); let torn = step(0.72, hash2(vec2<f32>(strip, n)));
    let len = select(16.0, 4.0, hard > 0.5); let cut = floor(n / len) + floor(u.c0.w * 97.0); let look = floor(hash2(vec2<f32>(cut, 4.0)) * 5.0);
    var g = q;
    if (!GIG) {
        g.x += torn * (hash2(vec2<f32>(strip, n + 9.0)) - 0.5) * 0.7 * kick;
        // sometimes side by side with itself, sometimes four of it
        if (on < 0.99 && hard > 0.5 && look > 3.5) { g.x = abs(g.x) - 1.0667; }
        if (on < 0.99 && hard > 0.5 && look == 1.0) { g = (fract(g * vec2<f32>(0.46875, 1.0) * 0.5 + 0.5 + 0.5) - 0.5) * vec2<f32>(4.267, 2.0); g = vec2<f32>(abs(g.x) - 1.0667, abs(g.y) - 0.5) * 2.0 * vec2<f32>(sign(g.x + 0.0001), sign(g.y + 0.0001)); }
    }
    // (both are worked out in one place only: every call is another copy for Windows to compile)
    let film = u.say.w > 0.5; var pic = vec3<f32>(0.0); if (film) { pic = film_(g, select(k, kick, GIG) * (1.0 - u.more.y), step(0.67, hash2(vec2<f32>(floor(n / 8.0), 12.0))) * step(u.more.y, 0.5)); }
    // everybody holds up a light: the screens burn low with them
    var low = pic * 0.62; if (!film && u.more.y > 0.0) { low = dusk_(q); }
    if (u.more.y > 0.97) { return low; }
    if (GIG) {
        var g_ = pic; if (!film) { g_ = camera_(q, 0.0); } let own = pal(0.1 * n + 0.3); let d = logo((q - vec2<f32>(0.0, 0.05)) / 1.34);
        // midnite's logo burned over it
        let edge_ = exp(min(d, 0.0) * 14.0); g_ = mix(g_, mix(own * 0.4 * edge_, vec3<f32>(1.5, 1.42, 1.30), smoothstep(-0.008, 0.008, d + 0.05 * (fbm(q * 7.0) - 0.5))), on * mix(0.55, 1.0, smoothstep(-0.6, 0.0, d)));
        if (u.say.x > 0.004) { g_ = words_(g_, q, 0.0, kick); }
        return mix(min(g_, vec3<f32>(3.0)) * (1.15 + 0.6 * e), low, smoothstep(0.0, 0.97, u.more.y));
    }
    if (on < 0.99) {
        if (film) { c = pic; } else { c = loop_(g, select(i32(rest(cut * 3.0 + 8.0, 10.0)), 3 + 4 * (i32(cut) % 2), u.more.y > 0.5), t, k, step(0.5, hash2(vec2<f32>(cut, 8.0)))); }
    }
    if (on > 0.0) {
        let own = pal(0.1 * n + 0.3); let at = vec2<f32>(g.x, q.y) - vec2<f32>(0.0, 0.05); let flat_ = floor(n / 2.0) % 2.0 > 0.5 && hard > 0.5;
        let d = logo(at / 1.34);
        // it sends its own outline outward
        let ring = smoothstep(0.32, 0.5, abs(fract(d * 3.2 + u.rave.z * 0.6) - 0.5)) * exp(d * 1.6) * step(d, 0.0);
        var l = own * ring * 0.8;
        if (flat_) { l = mix(l, vec3<f32>(1.25), smoothstep(-0.008, 0.008, d)); } else { let m = chrome(vec2<f32>(mix(q.x, g.x, 0.25), at.y) * 0.92, u.rave.z * 0.8 + u.res.w * 0.25, kick); l = mix(l * 0.8, m.rgb, m.a); }
        c = mix(c, l, on);
    }
    if (u.say.x > 0.004) { c = words_(c, q, torn * (hash2(vec2<f32>(strip, n + 9.0)) - 0.5) * 2.0, kick); }
    c = min(c, vec3<f32>(3.0));
    return mix(c * (1.25 + 0.75 * e + 0.4 * kick) * mix(1.35, 1.0, on), low, smoothstep(0.0, 0.97, u.more.y));
}

fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let e = u.rave.x; let n = floor(u.show.y + 0.5); let flash = u.rave.w; let warm = u.cam.z; let clock = u.show.w;
    let ph = u.rave.y;
    // whoever films this zooms in on the goat
    let p1 = mix(p0, (p0 - vec2<f32>(0.0, 0.10)) / 1.42 + vec2<f32>(0.0, 0.10), smoothstep(0.0, 1.0, u.gait.y));
    // a hand holding a phone up: never still, and it takes the jumps too
    let stomp = u.road.x; let build = u.road.y; let since = u.cam.y;
    // the drop hits like something heavy landed: hard at first, gone in two seconds. After that every kick is felt a little
    let hit = exp(-since * 1.9) * step(since, 4.0) * (0.5 + 0.5 * u.road.z) * u.beat.w;
    let thump = exp(-ph * 6.0) * stomp * u.beat.w;
    let quake = vec2<f32>(noise(vec2<f32>(u.res.w * 21.0, 1.0)) - 0.5, noise(vec2<f32>(u.res.w * 24.0, 5.0)) - 0.5) * (0.085 * hit + 0.010 * thump) + vec2<f32>(0.0, sin(ph * 34.0) * 0.0085 * thump);
    let mine = jump(ph, u.tune.z > 0.6); let mine_a = clamp((mine - 0.22) / 0.68, 0.0, 1.0); let bump = select(4.0 * ph * (1.0 - ph), 4.0 * mine_a * (1.0 - mine_a), u.tune.z > 0.6) - 0.6; let down_ = select(0.0, exp(-pow((fract(nod_(0.0) + 0.45) - 0.5) / 0.13, 2.0)) * stomp, GROUND); let fly = u.more.x; let tender = u.more.y; let leap = u.more.w;
    let hand = vec2<f32>(noise(vec2<f32>(clock * 0.45, 3.0)) - 0.5, noise(vec2<f32>(clock * 0.40, 9.0)) - 0.5) * (0.035 + 0.030 * e) + vec2<f32>(noise(vec2<f32>(clock * 2.3, 13.0)) - 0.5, select(bump * 0.55, 0.0, GROUND)) * 0.032 * stomp + quake + vec2<f32>(-u.pit[1].x * 0.16, 0.030 * down_ - 0.05 * u.pit[1].y);
    let p = rot((noise(vec2<f32>(clock * 0.3, 21.0)) - 0.5) * 0.05 + (noise(vec2<f32>(u.res.w * 13.0, 9.0)) - 0.5) * 0.07 * hit + u.pit[1].x * 0.10) * p1 * (1.0 - 0.10 * hit - 0.016 * thump + 0.045 * build - 0.085 * fly) + hand + vec2<f32>(0.0, 0.110 + 0.030 * fly + select(0.0, 0.30 * u.pit[4].x, NIGHT == 3));
    let eye = EYE - 0.045 * down_ + select((bump - 0.07) * 0.095, 0.0, GROUND) * stomp * (1.0 - leap) + 0.30 * fly - 0.10 * leap * exp(-pow((u.more.z - 0.11) / 0.06, 2.0));      // you jump too, once it's worth it
    let rd = normalize(vec3<f32>(p, F));
    let zoom = F * u.res.y;

    // how strongly the big lights at the back of the stage are on: white for the strobes, warm for the blinders
    let boom = 1.0 + 1.5 * hit; let hot = flash * flash * boom;
    let devil = u.gait.y; let blood = vec3<f32>(1.0, 0.030, 0.018);
    let tint = mix(pal(floor(n / 16.0) * 0.31 + 0.30), blood, devil);
    let strobe = mix(vec3<f32>(0.66, 0.84, 1.05), tint / max(max(tint.r, tint.g), max(tint.b, 0.05)), 0.62) * hot;
    let tung = vec3<f32>(1.0, 0.62, 0.30) * warm + vec3<f32>(1.0, 0.74, 0.46) * hot * 0.25;
    // in the air they're cut out against one cold light from the stage
    let cold = vec3<f32>(0.60, 0.80, 1.05) * (0.10 * leap + 0.50 * fly);
    // the fire lights all of them
    let lit_ = select(u.cue.x, min(since, u.cue.x), GIG);   // (the drop, or they sang of it)
    let burn = select(1.0, 0.0, OWN) * smoothstep(0.0, 0.06, lit_) * exp(-lit_ * 2.1) * (0.8 + 0.4 * noise(vec2<f32>(u.res.w * 17.0, 2.0))) * (1.0 - tender);
    var key = (strobe * 2.2 + tung * 1.5 + cold + FIRE * 1.6 * burn) * select(1.0, 0.22, NIGHT == 3);
    // nobody has a wall of strobes in a basement: there it's somebody with a work lamp
    if (NIGHT == 2) { key = BULB * dot(key, vec3<f32>(0.30, 0.45, 0.25)) * 0.42; }
    // what the light does in the haze: the show's colours, not the lamps' white
    let veil = mix(key, tint / max(max(tint.r, tint.g), max(tint.b, 0.05)) * dot(key, vec3<f32>(0.33)), 0.75);
    // slow songs: one colour of the song and candlelight, not a party
    let party1 = mix(pal(floor(n / 16.0) * 0.31 + 0.10), blood, devil); let party2 = mix(pal(floor(n / 16.0) * 0.31 + 0.52), blood * 0.7, devil);
    let dusk = u.c0.rgb / max(max(u.c0.r, u.c0.g), max(u.c0.b, 0.05)); var wash = mix(party1, mix(dusk, vec3<f32>(0.9, 0.52, 0.28), 0.45) * 0.8, 0.8 * u.more.y); var wash2 = mix(party2, mix(dusk, vec3<f32>(0.24, 0.32, 0.62), 0.55) * 0.8, 0.8 * u.more.y);
    // down in the basement the colours are only cheap gels on two lamps
    if (NIGHT == 2) { wash = mix(vec3<f32>(dot(wash, vec3<f32>(0.30, 0.50, 0.20))), wash, 0.62) * 0.62; wash2 = mix(vec3<f32>(dot(wash2, vec3<f32>(0.30, 0.50, 0.20))), wash2, 0.62) * 0.62; }
    // and out on the square it's lanterns: the song's colours only touch them
    if (NIGHT == 3) { wash = mix(BULB * dot(wash, vec3<f32>(0.33)) * 1.4, wash, 0.38) * 0.42; wash2 = mix(vec3<f32>(0.34, 0.46, 1.0) * dot(wash2, vec3<f32>(0.33)), wash2, 0.38) * 0.42; }
    // while it builds the room gets darker, and brighter than ever when it lands
    let room = (1.0 - 0.45 * u.gait.y) * (1.0 - 0.52 * u.more.y) * (0.05 + 0.30 * e) * (1.0 - 0.94 * u.show.x) * (0.3 + 0.7 * u.beat.w) * (1.0 - 0.45 * build + 0.9 * hit + 0.35 * thump);
    { let own = textureSampleLevel(cov, smp, vec2<f32>(0.5), 5.0).rgb * 0.6 + pal(0.1 + 0.05 * floor(u.show.y + 0.5)) * 0.5; let shown = textureSampleLevel(clip, smp, vec2<f32>(0.5), 4.0).rgb * 1.5 + 0.03; thrown = mix(mix(own, shown, u.say.w), vec3<f32>(0.75, 0.05, 0.03) * (0.5 + 0.9 * u.beat.x), u.gait.y); }
    let wall_on = (1.0 - 0.50 * u.more.y) * (0.25 + 0.65 * e) * (1.0 - 0.40 * u.show.x * (1.0 - branded())) * (0.5 + 0.5 * u.beat.w);

    // ------------------------------------------------ the crowd, nearest first
    var col = vec3<f32>(0.0); var through = 1.0; var first = 30.0; var close = 1.0; // close: past whoever is right in front, out of focus
    var phones = array<vec3<f32>, 3>(vec3<f32>(0.531, 0.722, 0.0), vec3<f32>(0.559, 0.742, 0.085), vec3<f32>(0.500, 0.702, 0.085));
    let lampy_ = (vec3<f32>(1.0, 0.60, 0.30) * 0.040 + tint * 0.05) * smoothstep(0.35, 0.7, e) * u.beat.w * (0.5 + 0.8 * u.beat.x);
    var next_ = 0; var over = select(0.0, 1.0, GIG && u.pit[1].z >= 0.0); let pit_ = select(0.0, u.pit[0].x, OPENS); var him_ = select(0.0, 1.0, NIGHT == 3 && pit_ > 0.05); var ball_ = select(0.0, 1.0, NIGHT == 2 && u.pit[2].w > 0.5); var bill_ = 0;
    let bulbs = BULB * (0.20 + 0.55 * e + 0.25 * u.beat.x * u.beat.w) * (1.0 - 0.9 * u.show.x) * (1.0 - 0.5 * build) * (0.3 + 0.7 * u.beat.w);
    for (var i = 0; i < ROWS; i++) {
        if (through < 0.02) { break; }
        let z = row_z(i); if (NIGHT == 2 && z > 8.3 || NIGHT >= 3 && z > 10.6) { break; }
        if (GIG && pit_ > 0.03) {
            // whoever in the pit is closer than this row
            loop {
                if (next_ >= 16) { break; }
                let a_ = u.pit[2 + next_ * 2]; if (a_.y > z) { break; }
                let b_ = u.pit[3 + next_ * 2]; next_ += 1;
                let w_ = vec2<f32>(p.x * a_.y / F - a_.x, p.y * a_.y / F + eye); if (abs(w_.x) > 1.0 || w_.y > 2.35 || w_.y < -0.05) { continue; }
                let l_ = rot(b_.y) * w_ / b_.w; let q_ = vec2<f32>(l_.x * b_.x / 1.559 + 0.5, 1.0 - (l_.y + 0.02) / 2.145); if (q_.x < -0.05 || q_.x > 1.05 || q_.y < 0.0 || q_.y > 1.0) { continue; }
                let lod_ = clamp(log2(max(164.0 * a_.y / zoom, 1.0)) + smoothstep(2.6, 1.7, a_.y) * 1.6, 0.5, 5.0);
                // he's fast, the shutter isn't
                let run_ = vec2<f32>(clamp(b_.z, -3.2, 3.2) * b_.x * 0.0036, 0.0); let grain_ = hash2(uv * u.res.xy + fract(u.res.w) * 37.0) - 0.5; var m_ = vec4<f32>(0.0); for (var s = -2; s < 3; s++) { m_ += mobbed(1, a_.w, a_.z, q_ + run_ * (f32(s) + grain_), lod_); } m_ *= smoothstep(0.03, 0.55, pit_) / 5.0;
                if (m_.a < 0.004) { continue; }
                let near_ = 1.0 / (1.0 + 0.006 * (STAGE - a_.y) * (STAGE - a_.y)); let feet = mix(0.30, 1.0, smoothstep(0.1, 1.35, w_.y));
                var lit = pow(m_.r, 1.1) * (key * 6.5 * near_ + screen_glow(wall_on) * 2.6 + wash * room * 1.3) + (m_.g * wash + m_.b * wash2) * room * 2.3 + (m_.g + m_.b) * key * 0.9 * near_;
                lit = lit * feet * exp(-a_.y * 0.052) + (veil * 0.13 + (wash + wash2) * room * 0.075) * (1.0 - exp(-a_.y * 0.052)) * m_.a * 0.9;
                col += through * lit; first = select(first, a_.y, first > 29.0 && m_.a > 0.4); through *= 1.0 - m_.a;
            }
        }
        if (GIG && pit_ > 0.03 && row_z(i) > PIT.x + PIT.z * 0.55 && row_z(max(i - 1, 0)) <= PIT.x + PIT.z * 0.55) {
            // smoke lies in the pit with the stage behind it: they're cut out against that
            let zz = PIT.x + PIT.z * 0.55; let c_ = vec2<f32>(p.x * zz / F, p.y * zz / F + eye); let sm_ = fbm(vec2<f32>(c_.x * 0.9 - clock * 0.22, c_.y * 1.3 - clock * 0.10)); let s2_ = fbm(vec2<f32>(c_.x * 2.4 + clock * 0.3 + sm_, c_.y * 3.0));
            let there = smoothstep(PIT.y * 1.15, PIT.y * 0.35, abs(c_.x)) * smoothstep(1.75, 0.75, c_.y + 0.5 * (sm_ - 0.45)) * smoothstep(0.05, 0.6, pit_) * (0.35 + 1.3 * sm_ * sm_ + 0.8 * sm_ * s2_);
            col += through * there * ((wash + wash2) * (room * 0.42 + 0.02) + key * 0.62 + screen_glow(wall_on) * 0.30 + lampy_); through *= 1.0 - clamp(there * 0.75, 0.0, 0.8);
        }
        if (him_ > 0.5 && z > u.pit[2].y) {
            // he dances where the crowd opened; the rifle goes round in his hand, up into the sky, and comes down again
            him_ = 0.0; let zh = u.pit[2].y; let at_ = (p * zh / F + vec2<f32>(-u.pit[2].x, eye)) / u.pit[2].w; let pic = u.pit[2].z;
            var hand_ = vec2<f32>(0.023, 1.324); if (pic > 0.5) { hand_ = vec2<f32>(0.089, 1.38); } if (pic > 1.5) { hand_ = vec2<f32>(-0.019, 0.603); } if (pic > 2.5) { hand_ = vec2<f32>(-0.084, 2.095); } if (pic > 3.5) { hand_ = vec2<f32>(-0.232, 2.016); } if (pic > 4.5) { hand_ = vec2<f32>(-0.438, 1.361); } if (pic > 5.5) { hand_ = vec2<f32>(-0.078, 1.982); } if (pic > 6.5) { hand_ = vec2<f32>(0.043, 1.248); }
            let show_ = smoothstep(0.25, 0.7, pit_); let warm_ = (BULB + vec3<f32>(0.10, 0.12, 0.16)) * (0.55 + 0.75 * e) * (1.0 - 0.8 * u.show.x) * (0.3 + 0.7 * u.beat.w); let fires = exp(-since * 1.6) + exp(-u.pit[4].y * 2.0);
            let up_ = u.pit[3].z > 0.5; let g_ = select(hand_ + vec2<f32>(0.0, 0.03), vec2<f32>(-0.08, 2.15 + u.pit[3].y), up_); let r_ = yoola(rot(-TAU * u.pit[3].x) * (at_ - g_), clamp(u.pit[3].w * TAU * 0.012, 0.01, 0.35)) * show_;
            let m_ = mobbed(0, 7.0, pic + 0.001, vec2<f32>(at_.x / 1.559 + 0.5, 1.0 - (at_.y + 0.02) / 2.145), clamp(log2(max(164.0 * zh / zoom, 1.0)), 0.0, 5.0)) * show_;
            // (the rifle is in front of him)
            let wood = vec3<f32>(0.20, 0.085, 0.035) * warm_ + vec3<f32>(0.75, 0.78, 0.82) * r_.y / max(r_.x, 0.01) * (warm_ * 0.9 + fires * 0.6 + key * 0.5);
            col += through * wood * r_.x; through *= 1.0 - r_.x;
            let feet = mix(0.45, 1.0, smoothstep(0.0, 1.2, at_.y)); let lit = (m_.r * (warm_ * 0.9 + key * 2.0 + vec3<f32>(1.0, 0.85, 0.7) * fires * 0.9) + m_.g * warm_ * 1.15 + m_.b * (warm_ * 0.75 + wash2 * room * 0.7)) * feet;
            col += through * lit; first = select(first, zh, first > 29.0 && m_.a > 0.4); through *= 1.0 - m_.a;
        }
        if (NIGHT == 2) {
            // money and the ball are among them, not in front of them: whoever is closer hides it
            loop {
                if (bill_ >= BILLS || bill_z(bill_) > z) { break; }
                if (u.pit[3].y < 9.0) { let o_ = bills(p, bill_, u.pit[3].y, bulbs * 0.5 + (wash + wash2) * room * 0.8 + key * 0.5); let ar = exp(-bill_z(bill_) * 0.052); col += through * (o_.rgb * ar + lampy_ * (1.0 - ar) * o_.a); through *= 1.0 - o_.a; }
                bill_ += 1;
            }
            if (ball_ > 0.5 && z > u.pit[2].z) {
                ball_ = 0.0; let b_ = u.pit[2].xyz; let R_ = 0.142; let d_ = (p * b_.z / F + vec2<f32>(0.0, eye) - b_.xy) / R_; let ar = exp(-b_.z * 0.052);
                let o_ = basketball(d_, u.pit[3].zw * 0.013 / R_, u.pit[3].x, vec3<f32>(b_.x, b_.y - eye, b_.z), bulbs * 0.9 + (wash + wash2) * room * 0.8 + key * 0.4, key * 1.6 + bulbs * 0.8 + (wash + wash2) * room * 0.6, 0.02 + 0.34 * smoothstep(4.6, 2.2, b_.z) + 0.0016 * b_.z / R_);
                col += through * (o_.rgb * ar + lampy_ * (1.0 - ar) * o_.a); through *= 1.0 - o_.a;
            }
        }
        if (over > 0.5 && z > 5.2) {
            // somebody comes by on their hands
            over = 0.0; let k_ = u.pit[1].z; let sz = 5.15; let c_ = vec2<f32>(mix(4.6, -4.6, k_), 1.98 + 0.05 * sin(clock * 5.0) + 0.06 * sin(k_ * 40.0)); let d_ = rot(-0.10 + 0.13 * sin(k_ * 23.0)) * (vec2<f32>(p.x * sz / F, p.y * sz / F + eye) - c_);
            let q_ = vec2<f32>(0.5 + d_.y / 1.559, 0.5 + d_.x / 2.145);
            if (q_.x > 0.0 && q_.x < 1.0 && q_.y > 0.0 && q_.y < 1.0) {
                var m_ = mobbed(0, 7.0, clock * 5.0, q_, clamp(log2(max(164.0 * sz / zoom, 1.0)), 0.0, 5.0)) * smoothstep(0.0, 0.06, k_) * smoothstep(1.0, 0.94, k_);
                let lit = pow(m_.r, 1.2) * (key * 3.0 + screen_glow(wall_on) * 1.6 + wash * room * 0.6) + (m_.g * wash + m_.b * wash2) * room * 1.5 + (m_.g + m_.b) * key * 0.4;
                col += through * lit * 0.8; through *= 1.0 - m_.a;
            }
        }
        let w = p * z / F;                        // where this row is cut by the line of sight
        let y = w.y + eye;                        // height over the floor
        if (y > 2.75 + 1.45 * fly || y < 0.0) { continue; }    // over their hands, or under the floor
        let gap = 0.49 + 0.04 * f32(i % 2);
        let x = w.x / gap + 13.0 * f32(i) + 0.37 * f32(i % 3);
        let texel = 226.0 * z / zoom;             // picture pixels to a screen pixel
        // the lens is focused on the stage: whoever is right in front of you is soft
        let soft = smoothstep(3.4, 1.4, z);
        let lod = clamp(log2(max(texel, 1.0)) + soft * 2.6, 0.0, 5.0);
        let air = exp(-z * 0.052);
        let id0 = round(x);
        for (var j = 0; j < 3; j++) {
            // always the same ones in front, or two neighbours would be cut where they meet
            var by = vec3<f32>(-1.0, 1.0, 0.0); if (fract(id0 * 0.5) < 0.25) { by = vec3<f32>(0.0, -1.0, 1.0); } let id = id0 + by[j];
            let h = hash2(vec2<f32>(id, folk_(f32(i) + 1.0))); let h2 = hash2(vec2<f32>(id, folk_(f32(i) + 31.0))); let h3 = hash2(vec2<f32>(id, folk_(f32(i) + 57.0)));
            // leave yourself some view: whoever is right next to you stands to a side
            if (i == 0 && (abs(id - 0.2) < 1.2 || h < 0.12)) { continue; }
            if (i == 1 && h < 0.22) { continue; }
            // and there's a gap where the devil stands: you see him between two heads
            if (i < 4 && !OWN) { let there = (round(13.0 * 4.0 + 0.37 - 1.25 / 0.49) - 13.0 * 4.0 - 0.37) * 0.49 / row_z(4); if (abs((id - 13.0 * f32(i) - 0.37 * f32(i % 3)) * gap / z - there) < 0.34 / row_z(4)) { continue; } }
            var room_ = 1.0;
            if (OPENS && pit_ > 0.03) {
                // they step back for the pit, and those right in front of you let you see it
                let at_x = (id - 13.0 * f32(i) - 0.37 * f32(i % 3)) * gap; room_ = smoothstep(0.90, 1.08, pit_at(at_x, z));
                if (NIGHT == 3 && z < PIT.x) { room_ *= mix(1.0, smoothstep(0.72, 1.0, abs(at_x) / (1.30 * z / PIT.x + 0.10)), smoothstep(0.1, 0.6, pit_)); }
                if (NIGHT != 3 && i < 2) { room_ *= mix(1.0, smoothstep(0.55, 0.95, abs(at_x) / (0.62 + 0.52 * f32(i))), smoothstep(0.1, 0.6, pit_)); }
                if (room_ < 0.02) { continue; }
            }
            let who_ = odd_one(i, id, gap); let tall = select(select(0.94 + 0.12 * h3 - 0.05 * f32(i == 0), 1.10, who_ == 5), 1.2, who_ == 7); // (his picture is a bigger one)
            var lx = (x - id) * gap - (h2 - 0.5) * 0.24;
            // who has given in to it yet
            // the bass does it: a few at first, everyone on the drop. Without it they sway and wait
            let odd = who_; let stays = odd >= 0 && odd < 2 || odd == 7; // somebody has to finish his cigarette
            var go = select(max(smoothstep(0.0, 0.20, stomp - 0.14 - 0.62 * h), leap), 0.0, stays);
            // before a drop everybody winds up, goes up together, hangs there, and comes down on it
            let m_ = u.more.z + (h2 - 0.5) * 0.045 * fly; let held = mix(mix(0.05, 0.22, smoothstep(0.0, 0.17, m_)), 0.50, smoothstep(0.17, 0.44, m_)) + 0.14 * smoothstep(0.44, 0.84, m_) + 0.30 * smoothstep(0.84, 1.0, m_);
            let b0 = select(fract(jump(ph, fract(h3 * 7.31) < u.tune.z) + (h2 - 0.5) * 0.13 + 1.0), nod_((h2 - 0.5) * 0.11 + 1.0), GROUND); let b = fract(b0 + (fract(held - b0 + 1.5) - 0.5) * leap + 1.0);
            let a = clamp((b - 0.22) / 0.68, 0.0, 1.0);
            let hop = mix((0.20 * 4.0 * a * (1.0 - a)) * (0.35 + 0.80 * stomp + 0.35 * hit) * (0.7 + 0.5 * h3) * go, 0.0, leap) * select(1.0, 0.0, GROUND) + fly * (0.80 + 0.45 * h3) * f32(!stays) * select(1.0, 0.0, GROUND);
            // nobody stands between you and the goat
            let duck = 0.62 * devil * step(f32(i), 5.5) * smoothstep(0.46, 0.30, abs(((id - x) * gap + w.x) / z * F + 0.02));
            let dip = 0.115 * exp(-pow((fract(b + 0.4) - 0.5) / 0.115, 2.0)) * go * (1.0 + 0.9 * leap) * select(1.0, 0.0, GROUND);
            let flip = select(1.0, -1.0, h3 > 0.5);
            let q = vec2<f32>(lx * flip / (1.13 * tall) + 0.5, 1.0 - ((y - hop + duck) / tall - 0.80 + dip * 0.6) / 1.554);
            if (q.x < 0.0 || q.x > 1.0 || q.y < 0.0) { continue; }
            let below = q.y > 0.985;
            var who = rest(floor(h * 97.0), 8.0); if (i < 2 && who == 1.0) { who = 4.0; } let whoc = rest(floor(h2 * 89.0), 6.0);
            var m = vec4<f32>(0.0); let sx0 = id * gap;
            // slow songs: all of them sway together, over two bars when it's counted fast, and most hold up a light
            let sway_ = fract((u.show.y + ph) * 0.125 + h3 * 0.10 + sx0 * 0.012);
            let calm = mix(fract((u.show.y + ph) * 0.25 + h3), sway_, step(0.5, tender)) * 8.0; var light_ = smoothstep(0.0, 0.12, tender * 0.80 - 0.10 - 0.62 * hash2(vec2<f32>(id, f32(i) + 83.0))) * (1.0 - go) * f32(odd < 0);
            let stick = NIGHT == 5 && odd < 0 && hash2(vec2<f32>(id, f32(i) + 83.0)) < 0.62; if (stick) { go = 0.0; light_ = 1.0; }
            let whol = 6.0 + step(0.5, h2); let quiet_ = select(whoc, select(0.0, 5.0, h3 > 0.6), tender > 0.5 && (whoc == 1.0 || whoc == 2.0));
            // heads: down, round, horns up, a fist, both hands; or only a nod from whoever has seen it all
            let m_who = rest(floor(h * 97.0), 16.0); var bang_ = select(select(select(select(select(select(6.0, 4.0, m_who < 14.0), 3.0, m_who < 12.0), 2.0, m_who < 9.5), 5.0, m_who < 6.5), 1.0, m_who < 5.0), 0.0, m_who < 3.5);
            if (i == 0 && bang_ < 2.0 || i == 0 && bang_ == 5.0) { bang_ = 2.0; } // right beside you nobody swings his hair
            if (NIGHT == 2) { bang_ = floor(fract(h * 7.31 + f32(i) * 0.37) * 5.999); if (i < 2 && bang_ == 3.0) { bang_ = 0.0; } }
            if (NIGHT == 3) { bang_ = floor(fract(h * 7.31 + f32(i) * 0.37) * 3.999); if (h3 > 0.72) { bang_ = 0.0; } }
            if (NIGHT == 4) { bang_ = floor(fract(h * 7.31 + f32(i) * 0.37) * 3.999); }
            let round_ = bang_ == 1.0 || bang_ == 5.0; var b_f = select(b, fract((u.show.y + ph) * 0.5 + h2), round_ && u.pit[0].w < 0.5 && !OWN) * 8.0;
            if (NIGHT == 4 || NIGHT == 2 && bang_ == 3.0) { b_f = fract((u.show.y + ph) * 0.5 + (h2 - 0.5) * 0.06) * 8.0; }
            // (on a Gulf night they aren't dressed for a rave when it's calm either)
            let c_row = select(6.0, 5.0, h3 > 0.68); let l_row = select(4.0, 5.0, h2 > 0.62);
            if (odd >= 0) {
                var a_row = f32(odd); var f_ = calm;
                if (go > 0.5 && (odd == 2 || odd == 3)) { a_row = 4.0; f_ = b * 8.0; } else if (odd == 5) { if (go > 0.5) { f_ = b * 8.0; } else { a_row = 6.0; } }
                if (i < 2) { m = blurred(2, a_row, f_, q, 0.012, lod); } else { m = figure(2, a_row, f_, q, lod); }
            } else if (i < 2) {
                let r = select(0.012, 0.021, i == 0);
                if (go > 0.01) { if (GROUND) { m += mobbed_soft(bang_, b_f, q, r, lod) * go; } else { m += blurred(0, who, b * 8.0, q, r, lod) * go; } }
                if (go + light_ < 0.99) { if (NIGHT == 3) { m += mobbed_soft(c_row, calm, q, r, lod) * (1.0 - go - light_); } else { m += blurred(1, quiet_, calm, q, r, lod) * (1.0 - go - light_); } }
                if (light_ > 0.01) { if (NIGHT == 3) { m += mobbed_soft(l_row, calm, q, r, lod) * light_; } else { m += blurred(1, whol, calm, q, r, lod) * light_; } }
            } else {
                if (go > 0.01) { if (GROUND) { m += mobbed(0, bang_, b_f, q, lod) * go; } else { m += figure(0, who, b * 8.0, q, lod) * go; } }
                if (go + light_ < 0.99) { if (NIGHT == 3) { m += mobbed(0, c_row, calm, q, lod) * (1.0 - go - light_); } else { m += figure(1, quiet_, calm, q, lod) * (1.0 - go - light_); } }
                if (light_ > 0.01) { if (NIGHT == 3) { m += mobbed(0, l_row, calm, q, lod) * light_; } else { m += figure(1, whol, calm, q, lod) * light_; } }
            }
            // the flame in their hand: small, never still, and it warms whoever is near it
            var warmth = 0.0; var continue_ = vec3<f32>(0.0);
            if (light_ > 0.01) {
                let left_ = whol > 6.5 && NIGHT != 3; let at = vec2<f32>(select(0.630, 0.346, left_) + 0.186 * sin(TAU * calm * 0.125), select(0.843, 0.838, left_)); let fl = u.res.w * 1.6 + h * 90.0;
                var d = (q - vec2<f32>(at.x, 1.0 - at.y)) * vec2<f32>(1.13, 1.554); d.y = -d.y; let blow = (noise(vec2<f32>(fl * 2.2, h * 50.0)) - 0.5) * 0.9 - 0.35 * cos(TAU * calm * 0.125); let puff = 0.85 + 0.35 * noise(vec2<f32>(fl * 3.1, 7.0));
                let high = 0.062 * puff; let k = clamp(d.y / high, 0.0, 1.0); let bend = d.x - blow * 0.022 * k * k; let mush = 0.0016 + 0.0005 * exp2(lod) + 0.030 * soft * soft;
                let half_ = 0.0105 * sqrt(k + 0.03) * (1.0 - k) * 2.3; let out_ = max(max(abs(bend) - half_, -d.y), d.y - high); let blob = 0.010 + 1.35 * mush; let fire = mix(smoothstep(mush, -mush * 0.6, out_) * min(1.0, 0.0085 / mush), exp(-dot(d - vec2<f32>(0.0, high * 0.45), d - vec2<f32>(0.0, high * 0.45)) / (blob * blob)) * 0.26, smoothstep(0.15, 0.5, soft));
                let far_ = length(d - vec2<f32>(0.0, high * 0.45)); let halo = 0.16 * glow(far_, 0.022 + 0.02 * soft) + 0.030 * exp(-far_ * 7.0);
                let rim_ = smoothstep(0.0, 0.06, min(q.x, 1.0 - q.x)) * light_ * u.beat.w * air;
                if (stick) {
                    // (a round head on a short handle)
                    let c_ = d - vec2<f32>(0.0, 0.045); let glow_ = pal(floor(n / 8.0) * 0.31 + 0.22 * sin(sx0 * 0.35 + f32(i) * 0.4 - (u.show.y + ph) * PI * 0.5)); let hue_ = glow_ / max(max(glow_.r, glow_.g), max(glow_.b, 0.05)); let mush2 = 0.006 + 0.034 * soft * soft + 0.0006 * exp2(lod); let far2 = length(c_);
                    let orb = smoothstep(0.036 + mush2, 0.036 - mush2, far2) * min(1.0, 0.9 * 0.036 / (0.036 + mush2)); let pulse_ = (0.55 + 0.45 * e + 0.5 * u.beat.x) * (1.0 - 0.7 * u.show.x);
                    col += through * rim_ * pulse_ * (mix(hue_, vec3<f32>(1.0), 0.45) * orb * 1.9 + hue_ * (0.20 * glow(far2, 0.030 + 0.03 * soft) + 0.05 * exp(-far2 * 8.0)));
                    warmth = 0.0; continue_ = hue_ * pulse_ * exp(-far2 * far2 / 0.06) * 0.35;
                } else {
                col += through * rim_ * (mix(vec3<f32>(0.25, 0.40, 1.4), vec3<f32>(3.6, 2.0, 0.72), max(smoothstep(0.02, 0.30, k), smoothstep(0.15, 0.4, soft))) * fire * 1.25 + vec3<f32>(1.0, 0.46, 0.15) * halo * puff);
                warmth = light_ * puff * exp(-far_ * far_ / 0.075);
                }
            }
            if (NIGHT != 3 && NIGHT != 4 && NIGHT != 5 && (odd == 0 || odd == 1)) {
                // the end of it glows when they draw on it; smoke climbs from it, breaks up, and now and then they breathe some out
                let t = u.res.w + h * 70.0; let sw = TAU * calm * 0.125; let go_ = vec3<f32>(1.0, cos(sw), sin(sw)); let at = select(SMOKE0 * go_, SMOKE1 * go_, odd == 1);
                var d = (q - vec2<f32>(at.x, 1.0 - at.y)) * vec2<f32>(1.13, 1.554); d.y = -d.y; let draw_ = smoothstep(0.80, 0.86, fract(t * 0.13)) * smoothstep(0.98, 0.93, fract(t * 0.13));
                let mush = 0.0035 + 0.0006 * exp2(lod) + 0.02 * soft; let fade = smoothstep(0.0, 0.08, min(q.x, 1.0 - q.x)) * smoothstep(0.0, 0.10, q.y) * air;
                col += through * fade * vec3<f32>(1.0, 0.30, 0.06) * (glow(length(d), mush) * (0.7 + 3.0 * draw_) * min(1.0, 0.006 / mush) + 0.05 * draw_ * glow(length(d), 0.05));
                let up_ = clamp(d.y / 0.62, 0.0, 1.0); let curl = (noise(vec2<f32>(d.y * 7.0 - t * 1.1, h * 40.0)) - 0.5) * 0.24 * up_ + (noise(vec2<f32>(d.y * 19.0 - t * 1.7, h * 90.0)) - 0.5) * 0.05 * up_;
                let wide = 0.006 + 0.055 * up_ + 0.5 * mush; let plume = exp(-pow((d.x - curl) / wide, 2.0)) * smoothstep(-0.004, 0.02, d.y) * (1.0 - up_) * (0.35 + 1.1 * noise(vec2<f32>(d.x * 26.0, d.y * 11.0 - t * 1.4)));
                // out of the mouth: up over the head and away
                let out_ = fract(t * 0.13 + 0.02) * 7.7; let c_ = vec2<f32>(0.5, 1.0 - 0.60) ; var e_ = (q - vec2<f32>(c_.x, c_.y)) * vec2<f32>(1.13, 1.554); e_.y = -e_.y; let far = 0.10 + 0.34 * (1.0 - exp(-out_ * 0.7)); let puff_ = length((e_ - vec2<f32>(0.10 * sin(h * 50.0) * out_ * 0.4, far)) * vec2<f32>(1.0, 1.25)) / (0.07 + 0.10 * out_);
                let cloud = smoothstep(1.1, 0.1, puff_) * exp(-out_ * 0.55) * smoothstep(0.0, 0.3, out_) * (0.25 + 1.5 * pow(fbm(e_ * 9.0 + vec2<f32>(h * 9.0, -t * 0.5)), 1.5));
                col += through * fade * (plume * 0.55 + cloud * 0.60) * ((wash + wash2) * room * 0.55 + key * 0.55 + screen_glow(wall_on) * 0.10 + vec3<f32>(0.006));
            }
            if (below) { m = vec4<f32>(0.0, 0.0, 0.0, m.a * smoothstep(0.24, 0.17, abs(lx))); }
            m *= smoothstep(0.0, select(0.05, 0.10, i < 2), min(q.x, 1.0 - q.x)) * room_;
            if (m.a < 0.004) { continue; }
            // where the light comes from for this one: the stage is a wide source, so the sides get some of it
            let sx = (id - x) * gap + w.x;
            let near = 1.0 / (1.0 + 0.006 * (STAGE - z) * (STAGE - z));
            let side = clamp(sx * 0.16, -1.0, 1.0);
            // whoever stands to one side of the stage catches it on that shoulder
            let edge = clamp(1.05 - clamp(sx * 0.32, -1.0, 1.0) * lx * 5.5 + (h - 0.5) * 0.5, 0.22, 1.6);
            var l = pow(m.r, 1.35) * edge * (key * 4.2 * near + screen_glow(wall_on) * 1.5 + wash * room * 0.5);
            l += m.g * (wash * room * (1.2 - side * 0.5) + key * 0.35 * near) * 1.25 + m.b * (wash2 * room * (1.2 + side * 0.5) + key * 0.35 * near) * 1.25;
            l += vec3<f32>(1.0, 0.47, 0.17) * (warmth * (0.35 * m.r + 1.4 * m.g + 1.4 * m.b + 0.035) + tender * 0.030 * (m.g + m.b + m.r));
            l += continue_ * (m.r * 0.35 + m.g + m.b);
            if (NIGHT == 2) { l += (m.g + m.b) * bulbs * 0.85 + pow(m.r, 1.2) * bulbs * 1.3 * edge; }
            if (NIGHT == 3) { l += (m.g + m.b) * (bulbs * 0.62 + vec3<f32>(0.010, 0.014, 0.026)) + m.r * edge * (bulbs * 1.25 + vec3<f32>(1.0, 0.85, 0.7) * 0.5 * (exp(-since * 1.6) + exp(-u.pit[4].y * 2.0)));
                // white cloth stays white, whatever the light: skin is darker than that
                l = mix(l, dot(l, vec3<f32>(0.36, 0.46, 0.18)) * vec3<f32>(1.22, 1.17, 1.05), smoothstep(0.16, 0.52, m.g + m.b) * (0.80 - 0.35 * light_)); }
            if (NIGHT == 4) { l += (m.g + m.b + m.r) * vec3<f32>(1.0, 0.94, 0.86) * spots(vec3<f32>(sx, 0.0, z) - BALL) * (0.25 + 0.5 * e) * (1.0 - 0.9 * u.show.x); }
            // the devil is a hole in the light, with a red edge
            if (odd == 5) { l = l * 0.06 + vec3<f32>(1.0, 0.06, 0.03) * pow(m.r, 1.2) * (0.10 + 1.6 * dot(key, vec3<f32>(0.3)) * near + 0.5 * room); }
            // down between the bodies there's hardly any light
            let deep = smoothstep(0.92, 1.42, y - hop) * select(1.0, 0.24, GIG && i == 0); l *= deep;
            // a beam sweeping across them
            for (var k = 0; k < 8; k += 2) {
                if (NIGHT == 3) { break; }
                let bm = head(k);
                if (bm.d.y < -0.12) { let hit = bm.o + bm.d * ((-0.45 + UP - bm.o.y) / bm.d.y); let r = 0.55 + bm.w * 9.0; let dd = vec2<f32>(sx - hit.x, z - hit.z); l += bm.c * bm.i * deep * (m.g + m.b + m.r * 0.5) * 2.6 * exp(-dot(dd, dd) / (r * r)); }
            }
            // the phone they're filming with shows what it sees
            var ph_i = -1; var frame_ok = false;
            if (odd >= 0) { } else if (NIGHT == 3 || light_ > 0.5) { } else if (!GROUND && go > 0.5 && who == 7.0) { ph_i = 0; } else if (go <= 0.5 && quiet_ == 1.0 && light_ < 0.5) { ph_i = 1; } else if (go <= 0.5 && quiet_ == 2.0 && light_ < 0.5) { ph_i = 2; }
            if (ph_i >= 0) {
                let f0 = phones[ph_i]; let c0 = vec2<f32>(f0.x + f0.z * sin(TAU * fract((u.show.y + ph) * 0.25 + h3)), f0.y); let d = (q - vec2<f32>(c0.x, 1.0 - c0.y)) * vec2<f32>(1.13, 1.554);
                let mush = 0.004 + 0.040 * soft; let inside = smoothstep(mush, -mush, sd_rect(d, vec2<f32>(0.069, 0.032) - 0.35 * mush * soft, 0.006 + 0.02 * soft)) * (1.0 - 0.25 * soft);
                let at = vec2<f32>(0.5, 0.40) + vec2<f32>(d.x * flip, d.y) / vec2<f32>(0.14, 0.066) * vec2<f32>(0.62, 0.55); var view = vec3<f32>(0.0);
                if (inside > 0.0) { for (var s4 = 0; s4 < 9; s4++) { view += before(at + (vec2<f32>(f32(s4 % 3), f32(s4 / 3)) - 1.0) * vec2<f32>(0.010, 0.016)); } }
                view = min(view / 9.0, vec3<f32>(2.0));
                if (soft > 0.05) { var all_ = vec3<f32>(0.0); for (var s5 = 0; s5 < 12; s5++) { all_ += before(vec2<f32>(0.32 + 0.12 * f32(s5 % 4), 0.26 + 0.10 * f32(s5 / 4))); } view = mix(view, min(all_ / 12.0, vec3<f32>(1.6)), smoothstep(0.0, 0.5, soft)); }
                l = mix(l, view * 1.3 + vec3<f32>(0.035, 0.040, 0.05), inside);
            }
            // the haze between you and them glows a little
            l = l * air + (veil * 0.13 + (wash + wash2) * room * 0.075) * (1.0 - air) * (0.45 + 0.9 * smoke(vec3<f32>(w.x, w.y, z))) * m.a * (0.10 + 0.90 * smoothstep(0.75, 1.65, y));
            col += through * l; if (i < 2) { close *= 1.0 - m.a; } else { first = select(first, z, first > 29.0 && m.a > 0.4); }
            through *= 1.0 - m.a;
        }
    }

    if (OPENS && pit_ > 0.03 && p.y < -0.05 && through > 0.01) {
        // the floor in the pit: wet, trodden, and everybody's shadow on it
        let zf = eye * F / -p.y; let xf = p.x * zf / F; let in_ = smoothstep(1.12, 0.92, pit_at(xf, zf)) * smoothstep(0.03, 0.5, pit_);
        if (in_ > 0.0) {
            var sh_ = 1.0; if (NIGHT == 3) { let d_ = (vec2<f32>(xf, zf) - u.pit[2].xy) / vec2<f32>(0.62, 0.36); sh_ = 1.0 - 0.8 * exp(-dot(d_, d_)); } for (var k = 0; k < select(16, 0, NIGHT == 3); k++) { let a_ = u.pit[2 + k * 2]; let d_ = (vec2<f32>(xf, zf) - a_.xy) / vec2<f32>(0.34, 0.22); sh_ *= 1.0 - 0.75 * exp(-dot(d_, d_)); }
            let wet = fbm(vec2<f32>(xf * 1.6, zf * 2.3)); let grit = noise(vec2<f32>(xf * 46.0, zf * 46.0)); let shine = pow(clamp(wet * 1.5 - 0.15, 0.0, 1.0), 3.0) * (0.5 + 0.5 * noise(vec2<f32>(xf * 9.0, zf * 1.5)));
            let mid_ = exp(-abs(xf) * 0.32);
            var g_ = (wash + wash2) * room * (0.055 + 0.42 * shine) + key * (0.035 + 0.40 * shine * mid_) + screen_glow(wall_on) * (0.03 + 0.42 * shine) * mid_;
            if (NIGHT == 3) { g_ = vec3<f32>(0.42, 0.29, 0.18) * (bulbs * 0.55 + vec3<f32>(0.010, 0.013, 0.024)) * (0.7 + 0.6 * wet) * (0.85 + 0.3 * noise(vec2<f32>(xf * 7.0, zf * 3.0))); }
            g_ *= (0.75 + 0.5 * grit) * mix(sh_, 1.0, 0.12); col += through * in_ * g_; first = select(first, zf, first > 29.0 && in_ > 0.5); through *= 1.0 - in_;
        }
    }
    if (NIGHT == 2 && u.pit[3].y < 9.0) {
        for (; bill_ < BILLS; bill_++) { let o_ = bills(p, bill_, u.pit[3].y, bulbs * 0.5 + (wash + wash2) * room * 0.8 + key * 0.5); let ar = exp(-bill_z(bill_) * 0.052); col += through * (o_.rgb * ar + lampy_ * (1.0 - ar) * o_.a); through *= 1.0 - o_.a; }
    }
    // past the last row they are one dark mass
    let mass = smoothstep(-0.018, -0.045, p.y + 0.010 * (noise(vec2<f32>(p.x * 60.0, 1.0)) - 0.5));
    col += through * mass * (key * 0.012 + (wash + wash2) * room * 0.008); first = select(first, 5.0, first > 29.0 && mass > 0.5); through *= 1.0 - mass;

    // ------------------------------------------------ the stage behind them
    var bg = vec3<f32>(0.0);
    let zs = 24.0; let s = p * zs / F - vec2<f32>(0.0, UP);                 // on the back wall
    // big screen, and two at the sides
    let main_ = box_(s, vec2<f32>(0.0, 4.75), vec2<f32>(8.4, 3.94));
    let blast = mix(vec3<f32>(1.0), key * 1.6, clamp(hot * 0.8, 0.0, 1.0));
    let sm = smoke(rd * 15.0); var wall = vec3<f32>(0.0);
    if (OWN) {
    let L = Lit(key, wash, wash2, room, wall_on, tender, e, since, zoom, eye, sm);
    if (NIGHT == 2) { bg = basement(p, L); } else if (NIGHT == 3) { bg = fort(p, L); } else { bg = disco_(p, L); }
    } else {
    if (main_ < 0.0) { bg = (screen((s - vec2<f32>(0.0, 4.75)) / 3.94) * wall_on + strobe * 0.10 * (1.0 - devil)) ; bg *= 1.0 - 0.35 * step(0.97, max(fract(s.x / 0.5), fract(s.y / 0.5))) * 0.5; }
    let sidem = s.x - sign(s.x) * 11.2; let sidesc = select(sd_rect(vec2<f32>(sidem, s.y - 5.6), vec2<f32>(2.0, 2.3), 0.0), 1.0, RIG == 2 || RIG == 3);
    if (sidesc < 0.0) {
        // the song's own cover on both sides, unless the logo is up
        bg = cover(vec2<f32>(sidem / 4.7 + 0.5, 0.5 - (s.y - 5.6) / 4.7), 0.4) * (0.8 + 1.0 * e);
        if (GIG) { bg = camera_(vec2<f32>(sidem, s.y - 5.6) / 2.3, 1.0 + step(0.0, s.x)) * (0.9 + 0.8 * e); }
        let on = branded() * step(0.45, e) * select(1.0, 0.0, GIG);
        if (on > 0.0) { bg = mix(bg, vec3<f32>(1.6) * smoothstep(-0.02, 0.02, logo(vec2<f32>(sidem, s.y - 5.6) / 1.7)), on); }
        if (devil > 0.5) { bg = pyramid(vec2<f32>(sidem, s.y - 5.6), sign(s.x)) * 1.7; }
        bg *= wall_on;
    }
    wall = bg;
    // its light in the smoke
    bg += screen_glow(wall_on) * (0.16 * exp(-max(main_, 0.0) * 0.30) * smoothstep(-0.2, 0.3, main_) + 0.03 * exp(-max(main_, 0.0) * 0.08)) * (0.4 + sm);

    if (RIG == 5 || RIG > 0 && main_ > 0.12 && sidesc > 0.12) { bg += around_(p, s, e, since, devil) * wall_on * (1.0 - u.more.y * 0.7) * (0.75 + 0.5 * sm); }

    // trusses: black steel against the light, its edges catching it
    for (var tr = 0; tr < 2; tr++) {
        let z = select(STAGE - 1.5, 21.5, tr == 1); let q = p * z / F - vec2<f32>(0.0, UP + select(7.35, 9.15, tr == 1));
        let r = 0.26;
        if (abs(q.y) < r + 0.06) {
            let rail = smoothstep(0.045, 0.028, abs(abs(q.y) - r));
            let f = fract(q.x / 0.62) - 0.5; let zig = abs(abs(f) * 2.0 - 0.5 - q.y / (r * 2.0));
            let web = smoothstep(0.10, 0.06, zig) * step(abs(q.y), r);
            bg = mix(bg, (wash * 0.05 + key * 0.06) * room + vec3<f32>(0.0015), max(rail, web) * 0.95);
        }
    }
    let leg = p * (STAGE - 1.5) / F - vec2<f32>(0.0, UP); let lg = abs(abs(leg.x) - 9.0);
    if (lg < 0.30 && leg.y < 7.4) { let zig = abs(abs(fract(leg.y / 0.62) - 0.5) * 2.0 - 0.5 - (abs(leg.x) - 9.0) / 0.5); bg = mix(bg, vec3<f32>(0.0015) + wash2 * room * 0.02, max(smoothstep(0.05, 0.03, abs(lg - 0.25)), smoothstep(0.10, 0.06, zig) * step(lg, 0.25)) * 0.95); }

    // speaker stacks, the DJ and the desk
    let st = p * 19.0 / F - vec2<f32>(0.0, UP);
    let stack = sd_rect(vec2<f32>(abs(st.x) - 7.7, st.y - 0.45), vec2<f32>(0.95, 1.65), 0.05);
    if (stack < 0.0) { let c = fract(vec2<f32>((abs(st.x) - 7.7) / 0.95 + 0.5, st.y / 0.62)) - 0.5; bg = vec3<f32>(0.002) + (wash * room * 0.05 + key * 0.02) * smoothstep(0.42, 0.36, length(c)) * (0.4 + 0.6 * smoothstep(0.2, 0.35, length(c))); }
    if (GIG) {
        let loud = e > 0.5 && tender < 0.5; let lod_ = max(log2(118.0 * 19.0 / zoom), 0.0); let t_ = u.res.w;
        // a wall of amps, their little red lamps on
        let ax = (abs(st.x) - 5.55) / 1.30; let ay = (st.y + 0.42) / 1.30;
        if (abs(ax) < 2.25 && ay > 0.0 && ay < 2.72) {
            let c_ = vec2<f32>(fract((ax + 2.25) / 1.125) * 1.125 - 0.5625, fract(ay / 1.36) * 1.36 - 0.68); let box__ = sd_rect(c_, vec2<f32>(0.545, 0.665), 0.03); let grille = sd_rect(c_ + vec2<f32>(0.0, 0.10), vec2<f32>(0.47, 0.50), 0.02); let head_ = sd_rect(c_ - vec2<f32>(0.0, 0.53), vec2<f32>(0.47, 0.085), 0.01);
            let hide = (wash * 0.05 + wash2 * 0.05) * room + key * 0.035 + screen_glow(wall_on) * 0.02;
            var a_ = vec3<f32>(0.0012) + hide * 0.35 * smoothstep(0.0, -0.03, box__) * smoothstep(-0.06, 0.0, box__);
            if (grille < 0.0) { let cone = length(vec2<f32>(abs(c_.x) - 0.235, abs(c_.y + 0.10) - 0.245)); a_ += hide * (0.55 + 0.35 * smoothstep(0.20, 0.17, cone) - 0.30 * smoothstep(0.10, 0.05, cone)) * (0.8 + 0.2 * u.now.x * smoothstep(0.2, 0.1, cone)); }
            if (head_ < 0.0) { a_ += hide * 0.6; let k_ = vec2<f32>(c_.x - 0.38, c_.y - 0.53); a_ += vec3<f32>(1.0, 0.05, 0.02) * (smoothstep(0.022, 0.012, length(k_)) * 1.6 + 0.35 * glow(length(k_), 0.03)) * u.beat.w; }
            bg = mix(bg, a_, smoothstep(0.01, -0.01, box__));
        }
        // the riser the drums stand on
        let riser = box_(st, vec2<f32>(0.0, 0.03), vec2<f32>(2.15, 0.46)); if (riser < 0.0) { bg = vec3<f32>(0.002) + (pal(0.2) * 0.5 + key * 0.12) * smoothstep(0.045, 0.0, abs(st.y - 0.45)) * (0.25 + e) + wash * room * 0.02; }
        for (var k = 0; k < 4; k++) {
            let who = select(k, 3 - 3 * (k / 3), k == 0 || k == 3); let f_ = f32(who); let roam = (noise(vec2<f32>(t_ * 0.13, f_ * 7.0)) - 0.5) * select(0.5, 2.0, loud);
            var at = vec2<f32>(0.0, 0.49); if (who == 1) { at = vec2<f32>(-3.7 + roam, -0.40); } else if (who == 2) { at = vec2<f32>(3.7 + roam, -0.40); } else if (who == 0) { at = vec2<f32>(1.35 * sin(t_ * 0.17) + roam * 0.8, -0.44); }
            // on the drop they all leave the ground
            let air_ = since * 1.75; if (who != 3 && loud && air_ < 1.0) { at.y += 0.75 * 4.0 * air_ * (1.0 - air_); }
            let size = select(1.86, 1.62, who == 3); let m = player(who, loud, (st - at) / size, lod_); if (m.a < 0.004) { continue; }
            let spot = select(vec3<f32>(0.30, 0.25, 0.20), vec3<f32>(0.85, 0.72, 0.56), who == 0) * (0.35 + 0.75 * u.tune.y + 0.5 * tender) * (1.0 - 0.65 * u.show.x) * u.beat.w;
            bg = bg * (1.0 - m.a) + m.r * (screen_glow(wall_on) * 3.0 + key * 1.8 + wash * room * 2.0 + vec3<f32>(0.10)) + m.g * (wash * room * 2.6 + spot * 1.5 + key * 0.4) + m.b * (wash2 * room * 2.6 + spot * 1.2 + key * 0.4);
        }
    }
    let dj = vec2<f32>((st.x - 0.05) / 1.35 + 0.5, 1.0 - (st.y + 0.32) / 1.86);
    if (NIGHT == 0 && dj.x > 0.0 && dj.x < 1.0 && dj.y > 0.0 && dj.y < 1.0) {
        let m = figure(select(1, 0, e > 0.5), select(0.0, 2.0, e > 0.5), select(fract((u.show.y + ph) * 0.25), ph, e > 0.5) * 8.0, dj, max(log2(226.0 * 19.0 / zoom), 0.0));
        bg = bg * (1.0 - m.a) + m.r * (screen_glow(wall_on) * 1.6 + key) + m.g * wash * room + m.b * wash2 * room;
    }
    let desk = box_(st, vec2<f32>(0.0, 0.10), vec2<f32>(1.75, 0.52));
    if (NIGHT == 0 && desk < 0.0) { let k = abs(st.x) / 1.75; bg = pal(0.3 + 0.2 * k + floor(n / 8.0) * 0.3) * smoothstep(0.10, 0.0, abs(abs(st.y - 0.10) - band(k) * 0.40) - 0.03) * (0.08 + 0.8 * e) * wall_on + vec3<f32>(0.002); }
    if (st.y < -0.42) { bg = vec3<f32>(0.0015) + (wash * 0.012 + key * 0.012) * room * exp((st.y + 0.42) * 3.0); }

    if (NIGHT == 5) { bg = group(p, bg, Lit(key, wash, wash2, room, wall_on, tender, e, since, zoom, eye, sm)); }
    }
    // CO2: up from the front of the stage when it drops, white and boiling
    let age = u.cam.y;
    if (!OWN && lit_ < 1.75 && tender < 0.5) {
        let q = p * (STAGE + 0.4) / F + vec2<f32>(0.0, 0.42 - UP);
        for (var k = 0; k < 6; k++) { let ox = (f32(k) - 2.5) * 2.9; bg += jet(q - vec2<f32>(ox, 0.0), lit_ - 0.03 * abs(f32(k) - 2.5), f32(k)); }
        bg += FIRE * burn * 0.16 * exp(-abs(q.y - 2.0) * 0.32) * (0.4 + sm);
    }
    if ((NIGHT == 0 || NIGHT == 5) && age < 3.4) {
        let q = p * (STAGE - 0.6) / F + vec2<f32>(0.0, 0.7 - UP);
        let top = 7.5 * (1.0 - exp(-age * 3.2)); let out_ = smoothstep(3.4, 1.5, age);
        for (var k = 0; k < 4; k++) {
            let ox = (f32(k) - 1.5) * 4.7; let wide = 0.16 + max(q.y, 0.0) * (0.10 + 0.05 * age);
            let turb = fbm(vec2<f32>((q.x - ox) * 1.7 + f32(k) * 7.0, q.y * 0.9 - age * 5.0));
            let d = abs(q.x - ox + (turb - 0.47) * wide * 1.4) / wide;
            let puff = smoothstep(1.05, 0.25, d) * smoothstep(top, top * 0.55, q.y + turb * 1.2) * step(0.0, q.y) * out_ * (0.35 + 0.9 * turb);
            bg = mix(bg, (vec3<f32>(0.06) + key * 0.9 + mix(wash, wash2, f32(k % 2)) * (room * 1.6 + 0.25)) * (0.45 + 0.9 * turb), clamp(puff, 0.0, 0.92));
        }
    }

    // ------------------------------------------------ light in the air
    var air = vec3<f32>(0.0); var lamps = vec3<f32>(0.0); var stars = vec3<f32>(0.0); var blind = 0.0; var veiled = vec3<f32>(0.0);
    for (var i = 0; i < 14; i++) {
        let b = head(i);
        if (b.i < 0.004) { continue; }
        let v = see(rd, b.o, b.d, 0.06, b.w);
        if (v.x > 0.0006) {
            let q = rd * v.y;
            // a beam that comes out over the crowd passes in front of the people behind it
            let front = nearer(v.y, first, through, close);
            air += b.c * b.i * v.x * (0.25 + 1.15 * smoke(q)) * front * 2.1;
        }
        if (NIGHT == 2) { continue; }
        // the lamp itself, blinding when it looks straight at you
        let at = px(b.o); let face = max(dot(b.d, -normalize(b.o)), 0.0);
        let stare = pow(face, 60.0) * 5.0 + pow(face, 6.0) * 0.5 + 0.10;
        bg += mix(b.c, vec3<f32>(1.0), 0.45) * lamp_(p, at, 0.0062) * b.i * stare * 0.9;
        air += mix(b.c, vec3<f32>(1.0), 0.3) * pow(face, 90.0) * b.i * 0.35 * glow(length(p - at), 0.10) * mix(1.0, through, 0.6);
        lamps += b.c * b.i * (0.25 + stare) * exp(-length(p - at) * 4.5);
        let full = smoothstep(0.55, 1.0, pow(face, 160.0)) * min(b.i, 1.6) * (1.0 - 0.75 * devil) * (1.0 - leap) * (1.0 - 0.85 * tender) * smoothstep(1.4, 2.6, since);
        if (full > 0.01) { let v2 = star(p - at, f32(i)); blind += full * 0.62; stars += mix(b.c, vec3<f32>(1.0), 0.72) * v2.rgb * full; veiled += mix(b.c, vec3<f32>(1.0), 0.35) * full * v2.a; }
    }

    if (tender > 0.01 && NIGHT != 3 && NIGHT != 2) {
        let o = vec3<f32>(-3.2, 7.2 + UP, STAGE - 1.0); let to = normalize(vec3<f32>(0.05, 0.3 + UP, 19.0) - o); let v = see(rd, o, to, 0.05, 0.075);
        air += vec3<f32>(1.0, 0.80, 0.58) * v.x * tender * (0.35 + 1.0 * smoke(rd * v.y)) * nearer(v.y, first, through, close) * 2.6 * u.beat.w;
        let o2 = vec3<f32>(3.2, 7.2 + UP, STAGE - 1.0); let v2 = see(rd, o2, normalize(vec3<f32>(0.05, 0.3 + UP, 19.0) - o2), 0.05, 0.075); air += vec3<f32>(0.62, 0.72, 1.0) * v2.x * tender * (0.35 + 1.0 * smoke(rd * v2.y)) * nearer(v2.y, first, through, close) * 1.7 * u.beat.w;
    }
    // lasers: fans, and now and then a whole sheet of light just over your head, with the smoke rolling through it
    let las = select(1.0, 0.0, GROUND) * smoothstep(0.56, 0.82, e) * (1.0 - 0.9 * u.show.x) * (1.0 - tender) * min(u.tune.y, 1.5);
    if (las > 0.01) {
        let lc = mix(pal(floor(n / 8.0) * 0.27 + 0.66), blood, devil); let lcol = lc / max(max(lc.r, lc.g), max(lc.b, 0.05));
        let part = floor(n / 8.0) % 2.0;
        let lt = u.rave.z;
        if (part < 0.5) {
            for (var sd = -1.0; sd <= 1.0; sd += 2.0) {
                let o = vec3<f32>(sd * 5.4, 1.1 + UP, STAGE + 1.0);
                let sp = 0.055 + 0.050 * (0.5 + 0.5 * sin(lt * 0.8)); let y0 = -sd * 0.28 + 0.35 * sin(lt * 0.55 + sd); let pt = 0.16 + 0.17 * sin(lt * 0.9 + sd * 1.3);
                for (var k = 0; k < 9; k++) {
                    let f = f32(k) - 4.0;
                    let v = see(rd, o, aim(y0 + f * sp, pt + 0.02 * f * sin(lt * 0.7)), 0.016, 0.0010);
                    air += lcol * min(v.x * 0.055, 2.2) * (0.35 + 1.2 * smoke(rd * v.y)) * las * nearer(v.y, first, through, close);
                }
                bg += lcol * lamp_(p, px(o), 0.0035) * las * 0.5;
            }
        } else {
            let o = vec3<f32>(0.0, 2.1 + UP, STAGE + 1.0);
            let tilt = -0.045 + 0.050 * sin(lt * 0.7); let nor = normalize(vec3<f32>(0.10 * sin(lt * 0.4), 1.0, tilt));
            let d = dot(o, nor) / dot(rd, nor);
            if (d > 0.4 && d < 40.0) {
                let q = rd * d; let r = q - o; let ang = atan2(r.x, -r.z);
                let sheet = smoothstep(0.95, 0.80, abs(ang)) * step(r.z, 0.0) / (0.6 + 0.10 * length(r));
                let roll = fbm(vec2<f32>(q.x * 0.8 - clock * 0.35, q.z * 0.8 + clock * 0.22)) ; let fine = fbm(vec2<f32>(q.x * 2.6 + clock * 0.3, q.z * 2.6));
                let graze = min(0.10 / max(abs(dot(rd, nor)), 0.02), 2.6);
                air += lcol * sheet * graze * (0.10 + 2.6 * roll * roll * fine * 1.6) * las * 1.5 * nearer(d, first, through, close);
            }
            bg += lcol * lamp_(p, px(o), 0.0045) * las * 0.9;
        }
    }

    // ------------------------------------------------ the blast: banks of blinders and strobes behind the DJ
    let src = px(vec3<f32>(0.0, 3.2 + UP, 22.0));
    var big = 0.0;
    for (var k = 0; k < 5; k++) {
        for (var r = 0; r < 2; r++) {
            let at = px(vec3<f32>((f32(k) - 2.0) * 3.5, 0.55 + UP + f32(r) * 8.0, 21.0));
            let q = p - at;
            // each bank is eight round lamps
            let g = q / 0.0165; let cell = abs(g.x) < 2.0 && abs(g.y) < 1.0;
            if (cell && !OWN) { bg += (tung * 5.0 + strobe * 7.0) * smoothstep(0.46, 0.30, length(fract(g) - 0.5)); }
            big += glow(length(q * vec2<f32>(0.75, 1.0)), 0.030) + 0.30 * exp(-abs(q.y) * 190.0) * exp(-abs(q.x) * 7.0);
        }
    }
    bg += (strobe * 1.4 + tung * 0.30) * big * select(1.0, 0.25, OWN);
    // shafts, cut by whoever stands in the way (the crowd as it was a moment ago)
    if (hot + warm > 0.004) {
        let to = src - p; var open_ = 0.0;
        let jit = hash2(uv * u.res.xy + fract(u.res.w) * 61.0);
        for (var i = 0; i < 20; i++) {
            let k = (f32(i) + jit) / 20.0; let q = p + to * k - (p - p0);
            open_ += textureSampleLevel(last, smp, vec2<f32>(q.x / u.res.z + 0.5, 0.5 - q.y), 0.0).a * (1.2 - 0.4 * k);
        }
        open_ /= 20.0;
        let r = length(to * vec2<f32>(0.72, 1.0));
        let fog = (0.34 * exp(-r * 3.4) + 0.075 * exp(-r * 1.2)) * (0.45 + 0.75 * sm);
        air += (strobe * 2.2 + tung * 0.30) * fog * open_ * open_ * 1.7 * mix(0.55, 1.0, through);
    }
    bg += (wash * exp(-abs(p.x + 0.4) * 2.0) + wash2 * exp(-abs(p.x - 0.4) * 2.0)) * room * 0.055 * (0.3 + sm) * exp(-max(p.y - 0.1, 0.0) * 2.2) * smoothstep(-0.16, 0.02, p.y);

    // confetti after the drop, tumbling through the light
    if (age < 11.0 && u.cam.y > 0.25 && !OWN) {
        let some = smoothstep(11.0, 6.0, age);
        for (var l = 0; l < 3; l++) {
            let z = 4.0 + f32(l) * 3.4; let w = p * z / F; let sc = 2.1;
            let g = vec2<f32>(w.x + 0.25 * sin(clock * 1.3 + w.y * 1.5 + f32(l)), w.y + age * 0.95 - 3.0 * exp(-age * 1.4)) * sc; let id = floor(g);
            let h = hash2(id + f32(l) * 17.0);
            if (h > 0.50 * some + 0.0) { continue; }
            let c = fract(g) - 0.5 - 0.6 * (vec2<f32>(hash2(id + 3.0), hash2(id + 8.0)) - 0.5);
            let spin = u.res.w * (3.0 + 5.0 * h) + h * 50.0; let q = rot(spin * 0.4) * c / sc;
            if (GIG) {
                // sparks from the fire, going up
                let g2 = vec2<f32>(w.x + 0.30 * sin(clock * 1.7 + w.y * 1.9 + f32(l)), w.y - age * 0.85) * sc; let i2 = floor(g2); let h_ = hash2(i2 + f32(l) * 17.0); if (h_ > 0.55 * some) { continue; }
                let c2 = fract(g2) - 0.5 - 0.6 * (vec2<f32>(hash2(i2 + 3.0), hash2(i2 + 8.0)) - 0.5); let r_ = length(c2 * vec2<f32>(1.0, 0.7)) / sc;
                col += nearer(z, first, through, close) * FIRE * vec3<f32>(1.0, 1.15, 1.2) * (smoothstep(0.013, 0.004, r_) * 2.4 + 0.10 * glow(r_, 0.02)) * (0.35 + 0.65 * noise(vec2<f32>(u.res.w * 9.0, h_ * 60.0))) * smoothstep(5.2, 2.0, w.y);
                continue;
            }
            let bit = smoothstep(0.004, 0.0, sd_rect(q, vec2<f32>(0.022, 0.012 * abs(cos(spin)) + 0.0015), 0.0));
            let up_ = smoothstep(4.6, 3.2, w.y);
            col += nearer(z, first, through, close) * bit * up_ * (mix(pal(h * 9.0), vec3<f32>(1.0, 0.16, 0.04) * 1.6, devil) * (room * 1.5 + 0.12) + key * 1.6) * (0.25 + 1.3 * pow(abs(sin(spin)), 6.0));
        }
    }

    // haze that hangs over everyone's heads and rolls slowly through the light; the bass pushes it
    let drift1 = fbm(vec2<f32>(p.x * 1.5 - clock * 0.16, p.y * 2.4 + clock * 0.05)); let drift2 = fbm(vec2<f32>(p.x * 3.4 + clock * 0.24 + drift1 * 1.6, p.y * 4.6 - clock * 0.09));
    let bank = smoothstep(0.42, 0.02, abs(p.y - 0.03)) * (0.25 + 1.5 * drift1 * drift1 + 0.7 * drift1 * drift2) + 0.30 * drift1 * drift2;
    let side_ = 0.5 + 0.5 * p.x / max(u.res.z * 0.5, 0.1);
    air += (mix(wash, wash2, side_) * (room * 0.62 + 0.012) + veil * 0.07) * select(1.0, 0.45, NIGHT == 3) * bank * (0.40 + 0.60 * through) * (1.0 + 0.5 * thump);
    // they all land at once, and the floor's dust goes up between them
    if (hit > 0.01) {
        let top = -0.42 + 0.62 * (1.0 - exp(-since * 2.4)); let cl = fbm(vec2<f32>(p.x * 2.4 + 3.0, p.y * 2.6 - since * 0.9)); let c2 = fbm(vec2<f32>(p.x * 5.5 - cl * 2.0, p.y * 6.0 - since * 1.6));
        air += (mix(wash, wash2, side_) * 0.30 + vec3<f32>(0.10, 0.085, 0.07) + veil * 0.22) * hit * select(1.0, 0.45, GIG) * smoothstep(top + 0.22, top - 0.30, p.y - 0.25 * (cl - 0.4)) * (0.25 + 1.6 * cl * c2 * 2.0) * 0.62;
    }
    // dust. The sharp part of the picture is the stage, so the closer a speck is, the bigger and softer it gets, until one
    // drifts right past your face. The bass blows it at you
    let gust = u.gait.z;
    for (var l = 0; l < 7; l++) {
        let way = f32(l) / 7.0 + u.gait.x; let d = fract(way); let seed = floor(way) * 13.0 + f32(l) * 5.0;
        let z = 5.0 * exp(-3.5 * d); let sway = vec2<f32>(noise(vec2<f32>(clock * 0.35 + p.y * 1.5, seed)) - 0.5, noise(vec2<f32>(p.x * 1.5 - clock * 0.30, seed + 4.0)) - 0.5) * (0.10 + 0.16 * gust);
        let g = (p * z + vec2<f32>(clock * 0.012, -clock * 0.008) + sway * z * 0.5) / 0.21 + vec2<f32>(seed * 3.7, seed * 1.9); let id = floor(g); let h = hash2(id + seed); if (h > 0.20) { continue; }
        let h2 = hash2(id + seed + 41.0); let h3 = hash2(id + seed + 83.0);
        let o = (fract(g) - 0.5 - 0.42 * (vec2<f32>(h2, h3) - 0.5));
        // a gust smears it along the way it flies
        let away = p / max(length(p), 0.05); let long = 1.0 + min(gust, 1.6) * 0.75 * d; let e2 = vec2<f32>(dot(o, away) / long, dot(o, vec2<f32>(-away.y, away.x)));
        let size = (0.045 + 0.13 * h2 * h2 * h2) * (1.0 + 2.0 * d * d); let r = length(e2) / size; if (r > 1.0) { continue; }
        let fall = 1.0 - r * r; let blob = mix(smoothstep(0.0, 0.55, fall), fall * fall, smoothstep(0.0, 0.25, d));
        let faint = mix(1.0, 0.36, smoothstep(0.0, 0.60, d)) * smoothstep(0.0, 0.12, d) * smoothstep(1.0, 0.80, d) * (0.10 + 1.6 * h3 * h3 * h3 * h3);
        let lit_ = mix(wash, wash2, step(0.5, h2)) * (room * 0.80 + 0.012) + veil * 0.45 + lamps * 0.55 + vec3<f32>(0.004);
        let shine = mix(vec3<f32>(dot(lit_, vec3<f32>(0.30, 0.55, 0.15))) * vec3<f32>(1.0, 0.95, 0.90), lit_, 0.45) * blob * faint * (0.52 + 0.48 * sin(clock * (0.8 + 1.6 * h2) + h3 * 40.0)) * (0.55 + 0.9 * drift1) * select(1.0, close, z > 1.6);
        air += shine * 1.7 / (1.0 + 5.0 * max(shine.r, max(shine.g, shine.b)));
    }
    // the blinders of a drop hit you too
    let slam = clamp(hit * 1.25, 0.0, 1.0) * (0.35 + 0.65 * u.gait.w) * step(since, 2.6);
    if (slam > 0.01 && NIGHT != 2 && NIGHT != 3) { let v2 = star(p - select(px(vec3<f32>(0.0, 8.55 + UP, 21.0)), px(BALL), NIGHT == 4), 40.0); blind += slam * 0.55; stars += mix(tint, vec3<f32>(1.0), 0.75) * v2.rgb * slam * 1.5; veiled += mix(tint, vec3<f32>(1.0, 0.86, 0.70), 0.55) * v2.a * slam * 1.3; }
    // the wall with the goat on it stays clear
    bg = mix(bg, wall, 0.90 * devil * smoothstep(0.10, -0.25, main_));
    air *= 1.0 - 0.94 * devil * through * smoothstep(0.25, -0.35, main_);
    var c = col + through * bg + air;
    // on the drop itself the light fills everything for a moment
    c += (tint * 0.30 + strobe * 0.22) * hit * flash * (0.55 + 0.45 * drift1);
    // and all of it more colourful than a camera would dare
    c = max(mix(vec3<f32>(dot(c, vec3<f32>(0.30, 0.55, 0.15))), c, select(1.34, select(1.12, 1.02, NIGHT == 2), NIGHT == 2 || NIGHT == 3) + 0.16 * hit), vec3<f32>(0.0));
    // a light straight in your eyes: a star, and next to nothing else
    c = c / (1.0 + 4.2 * min(blind, 1.6)) + stars + veiled;
    c *= u.cam.x;
    // a small sensor in the dark: noise that lives in the shadows
    let g = hash2(uv * u.res.xy + vec2<f32>(fract(u.res.w * 7.13) * 91.0, fract(u.res.w * 3.7) * 57.0)) + hash2(uv * u.res.xy * 0.5 + fract(u.res.w * 5.3) * 77.0) - 1.0;
    c += (g * 0.0026 + 0.0004) * (vec3<f32>(1.0, 0.95, 1.15)) * (0.6 + 1.0 / (1.0 + dot(c, vec3<f32>(8.0))));
    alpha = through;
    return max(c, vec3<f32>(0.0));
}
/// What the big screen throws on everything in front of it. Worked out once, see `draw`.
var<private> thrown: vec3<f32>;
fn screen_glow(on: f32) -> vec3<f32> { return thrown * on; }
