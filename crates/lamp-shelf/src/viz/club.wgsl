// Techno and house: a long low room, gates of light tubes one behind the other, and the crowd behind the DJ, facing you.
// You stand at the decks. One colour at a time, until it drops. The people are on one sheet (tools/crowd/more.py):
// the DJ, somebody with his hands in his pockets, long hair and arms up, a cup, shades, shades, curls, a phone.
const LENS: f32 = 0.95;
const EYE: f32 = 1.62;
const HIGH: f32 = 1.42;     // the ceiling, from your eyes
const WIDE_: f32 = 4.4;
const FAR: f32 = 15.0;
const GATES: i32 = 9;

fn gate_z(k: i32) -> f32 { return 3.5 + 1.38 * f32(k); }
/// How bright a gate is: running toward you, taking turns, all at once, or anyhow; faster while it builds.
fn gate(k: i32, w: Now) -> f32 {
    let f = f32(k); let look = i32(rest(floor(w.n / 16.0), 4.0)); let quick = select(select(1.0, 2.0, w.build > 0.35), 4.0, w.build > 0.75); let b = w.b * quick; var on = 0.0;
    let run_ = fract(b * 0.5) * 11.0; let chase = exp(-abs(f - (9.5 - run_)) * 1.1);
    if (look == 0) { on = chase; } else if (look == 1) { on = step(0.5, fract((f + floor(b)) * 0.5)) * exp(-fract(b) * 1.8); } else if (look == 2) { on = exp(-fract(b) * 3.0) * (0.35 + 0.65 * step(0.4, hash2(vec2<f32>(f, floor(b))))); } else { on = step(0.62, hash2(vec2<f32>(f, floor(b * 2.0)))) * exp(-fract(b * 2.0) * 1.4); }
    if (w.build > 0.02) { on = mix(on, exp(-fract(b * 2.0) * 2.0), 0.6 * w.build); }
    on = mix(0.10 + 0.25 * exp(-abs(f - 4.0 - 3.0 * sin(w.b * 0.20))), 0.05 + on, smoothstep(0.28, 0.55, w.e));
    let party = exp(-w.since * 0.9) * step(w.since, 4.0) * step(0.5, fract(u.res.w * 2.9)); // three a second, no more
    return (max(on * (0.55 + 1.2 * w.e), 1.7 * party * step(0.5, w.loud)) + 1.6 * w.flash) * (1.0 - 0.97 * w.dark) * w.on;
}
fn club_gel(w: Now) -> vec3<f32> {
    let c = gel(floor(w.n / 32.0) * 0.37 + 0.05); return mix(c, vec3<f32>(1.0, 0.98, 0.95), clamp(0.9 * w.flash + 0.9 * exp(-w.since * 1.6) * w.loud, 0.0, 1.0) * 0.85 + 0.10);
}
/// The decks, seen from where you stand behind them: x across, z away, both in metres.
fn decks(at: vec2<f32>, w: Now, tint: vec3<f32>) -> vec3<f32> {
    let t = u.res.w; let glow_ = tint * 0.05 + vec3<f32>(0.010); var c = vec3<f32>(0.012) * (0.7 + 0.6 * noise(at * 60.0)) + glow_ * 0.12;
    // cables, a sticker, somebody's drink
    let sd = select(-1.0, 1.0, at.x > 0.0); let q = vec2<f32>(abs(at.x) - 0.425, at.y - 1.72); let deck = sd_rect(q, vec2<f32>(0.200, 0.255), 0.012);
    if (deck < 0.0) {
        c = vec3<f32>(0.022, 0.022, 0.025) + glow_ * 0.35 * smoothstep(-0.012, 0.0, deck);
        // the wheel: it turns with the record, a ring of light round it
        let j = q - vec2<f32>(0.0, -0.005); let r = length(j); let a = atan2(j.y, j.x) + w.b * 1.05 * sd; let blue = mix(vec3<f32>(0.10, 0.45, 1.0), tint, 0.5);
        if (r < 0.138) { c = vec3<f32>(0.030) * (0.8 + 0.5 * smoothstep(0.9, 1.0, cos(a * 2.0 + 0.6))) + glow_ * 0.6 * smoothstep(0.10, 0.138, r); c += vec3<f32>(0.85) * smoothstep(0.004, 0.0, abs(sin(a) * r)) * step(0.0, cos(a)) * step(0.094, r) * step(r, 0.128) * 0.5; if (r < 0.042) { c = blue * (0.05 + 0.40 * smoothstep(0.004, 0.0, abs(r - 0.036)) + 0.25 * step(fract(a / TAU + 0.5), fract(w.b / 16.0))); } }
        c += blue * (0.9 + 1.2 * w.kick) * smoothstep(0.0045, 0.0, abs(r - 0.142)) * w.on;
        // its screen, the song running through
        let s = vec2<f32>(q.x / 0.150, (q.y - 0.196) / 0.040); if (max(abs(s.x), abs(s.y)) < 1.0) { let x = s.x * 0.5 + 0.5; let v = band(fract(x * 2.0 - w.b * 0.25 + 7.0) * 0.8) * (0.35 + 0.65 * abs(sin((x * 9.0 - w.b) * PI))); c = vec3<f32>(0.004, 0.006, 0.010) + mix(vec3<f32>(0.1, 0.5, 1.0), vec3<f32>(1.0, 0.45, 0.1), v) * 1.4 * step(abs(s.y), v) * w.on + vec3<f32>(1.0) * smoothstep(0.02, 0.0, abs(s.x)); }
        // play and cue
        c += vec3<f32>(0.10, 1.0, 0.25) * 1.3 * smoothstep(0.004, 0.0, abs(length(q - vec2<f32>(-0.165, -0.215)) - 0.017)) + vec3<f32>(1.0, 0.45, 0.05) * 1.1 * smoothstep(0.004, 0.0, abs(length(q - vec2<f32>(-0.165, -0.165)) - 0.017));
        for (var k = 0; k < 4; k++) { let g = q - vec2<f32>(-0.09 + 0.055 * f32(k), -0.215); let on = step(0.5, fract((f32(k) + w.n) * 0.25 + 0.01) - 0.24 + 0.5 * f32(sd > 0.0)); c += mix(tint, vec3<f32>(1.0, 0.2, 0.5), 0.4) * (0.08 + 0.6 * on) * smoothstep(0.003, -0.002, sd_rect(g, vec2<f32>(0.020, 0.012), 0.004)); }
        c += vec3<f32>(0.4) * smoothstep(0.006, 0.0, abs(q.x - 0.172)) * step(abs(q.y + 0.08), 0.10) * 0.25; let pf = q - vec2<f32>(0.172, -0.08 + 0.02 * sin(w.b * 0.05)); c = mix(c, vec3<f32>(0.12), step(max(abs(pf.x) - 0.014, abs(pf.y) - 0.008), 0.0));
    }
    let m = vec2<f32>(at.x, at.y - 1.72); let mx = sd_rect(m, vec2<f32>(0.175, 0.255), 0.010);
    if (mx < 0.0) {
        c = vec3<f32>(0.018, 0.018, 0.020) + glow_ * 0.35 * smoothstep(-0.012, 0.0, mx); let ch = floor(m.x / 0.075 + 2.0); let cx = m.x - (ch - 1.5) * 0.075;
        if (ch >= 0.0 && ch < 4.0) {
            for (var k = 0; k < 4; k++) { let g = vec2<f32>(cx, m.y - 0.195 + 0.055 * f32(k)); let r = length(g); let a = 0.8 * sin(ch * 2.0 + f32(k) * 1.7 + w.b * 0.03); if (r < 0.0155) { c = vec3<f32>(0.05) * (1.3 - r * 40.0) + vec3<f32>(0.7) * smoothstep(0.0022, 0.0, abs(dot(g, vec2<f32>(cos(a), -sin(a))))) * step(0.0, dot(g, vec2<f32>(sin(a), cos(a)))); } }
            // how loud each channel is
            let v = clamp(band(0.08 + ch * 0.24) * 1.15, 0.0, 1.0) * w.on; let y = (m.y + 0.205) / 0.185; if (abs(cx + 0.024) < 0.0055 && y > 0.0 && y < 1.0) { let seg = floor(y * 12.0) / 12.0; let hot = select(select(vec3<f32>(0.10, 1.0, 0.30), vec3<f32>(1.0, 0.75, 0.10), seg > 0.6), vec3<f32>(1.0, 0.12, 0.08), seg > 0.83); c = hot * (0.03 + 1.5 * step(seg, v)) * step(0.22, fract(y * 12.0)); }
            c += vec3<f32>(0.25) * smoothstep(0.0025, 0.0, abs(cx - 0.004)) * step(abs(m.y + 0.110), 0.085) * 0.5; let cap = vec2<f32>(cx - 0.004, m.y + 0.055 + 0.05 * sin(ch * 3.0 + floor(w.n / 16.0) * 2.0)); if (sd_rect(cap, vec2<f32>(0.0125, 0.0085), 0.002) < 0.0) { c = vec3<f32>(0.10) + vec3<f32>(0.5) * smoothstep(0.0015, 0.0, abs(cap.y)); }
        }
    }
    // a glass with ice, half full, and its light on the table
    let gl = at - vec2<f32>(0.78, 1.52); let gr = length(gl); if (gr < 0.045) { c = tint * 0.10 + vec3<f32>(0.35, 0.18, 0.05) * 0.25 + vec3<f32>(0.8) * smoothstep(0.004, 0.0, abs(gr - 0.041)) * 0.5 + vec3<f32>(0.5) * smoothstep(0.6, 0.9, noise(gl * 60.0)) * 0.4; }
    return c;
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let w = now(); let t = u.res.w; let tint = club_gel(w);
    // whoever holds the camera moves as well
    let hand = vec2<f32>(noise(vec2<f32>(t * 0.5, 1.0)), noise(vec2<f32>(t * 0.45, 7.0))) - 0.5; let hit = exp(-w.since * 2.4) * step(w.since, 3.0);
    var p = rot(0.030 * hand.x + 0.012 * sin(w.b * PI * 0.5) * w.loud) * p0 * (1.0 - 0.05 * w.build + 0.045 * hit - 0.012 * w.kick * w.loud) + hand * 0.022 + vec2<f32>(0.0, 0.004 * w.kick * w.stomp);
    p += (vec2<f32>(hash2(vec2<f32>(floor(t * 40.0), 3.0)), hash2(vec2<f32>(floor(t * 40.0), 9.0))) - 0.5) * 0.010 * hit;
    let blast = tint * (0.4 + 0.6 * w.loud);
    // ---- the room
    let zc = select(999.0, HIGH * LENS / max(p.y, 1e-4), p.y > 0.0); let zf = select(999.0, EYE * LENS / max(-p.y, 1e-4), p.y < 0.0); let zs = WIDE_ * LENS / max(abs(p.x), 1e-4); let z = min(FAR, min(zc, min(zf, zs))); let at = vec3<f32>(p * z / LENS, z);
    var nor = vec3<f32>(0.0, 0.0, -1.0); var wl = vec2<f32>(at.x, at.y); if (z == zs) { nor = vec3<f32>(-sign(p.x), 0.0, 0.0); wl = vec2<f32>(at.z, at.y); } else if (z == zc) { nor = vec3<f32>(0.0, -1.0, 0.0); wl = at.xz; } else if (z == zf) { nor = vec3<f32>(0.0, 1.0, 0.0); wl = at.xz; }
    var c = vec3<f32>(0.115, 0.110, 0.105) * (0.45 + 0.9 * fbm(wl * 0.9)) * (0.85 + 0.3 * noise(wl * 23.0)) * (1.0 - 0.35 * smoothstep(0.02, 0.0, abs(fract(wl.x / 2.4) - 0.5) * 2.4));
    var lit = vec3<f32>(0.0); var rays = vec3<f32>(0.0);
    for (var k = 0; k < GATES; k++) {
        let zk = gate_z(k); let on = gate(k, w); let s = LENS / zk; let top = 1.36; let side = 4.15;
        // on the walls
        let d = abs(at.z - zk); lit += tint * on * 0.55 / (0.25 + d * d * 1.8);
        // the tube itself: across the ceiling, down both sides
        let a = vec2<f32>(abs(p.x), p.y); let across = length(vec2<f32>(max(a.x - side * s, 0.0), a.y - top * s)); let down_ = length(vec2<f32>(a.x - side * s, max(a.y - top * s, max(-1.5 * s - a.y, 0.0)))); let far = min(across, down_);
        let thick = 0.022 * s; let fog = exp(-zk * 0.055);
        rays += (mix(tint, vec3<f32>(1.0), 0.55) * smoothstep(thick * 1.6, thick * 0.5, far) * 3.0 + tint * (0.30 * glow(far, thick * 1.8) + 0.040 * glow(far, 0.055))) * on * fog;
    }
    c *= lit * (0.30 + 0.7 * max(dot(nor, normalize(vec3<f32>(-at.x, 0.9 - at.y, 0.6))), 0.0)); let hz = haze(vec2<f32>(p.x * 2.2, p.y * 2.6) + 3.0);
    c = mix(c, tint * (0.030 + 0.09 * w.e) * (0.4 + 1.1 * hz), 1.0 - exp(-z * 0.075)); c += rays * (0.75 + 0.5 * hz);
    // midnite's logo at the far end, as a small neon
    let lg = (p * FAR / LENS - vec2<f32>(0.0, 0.42)) / 0.52; if (abs(lg.x) < 2.2 && abs(lg.y) < 1.7) { let d = logo(lg); c += gel(0.6) * (1.6 * smoothstep(0.05, 0.0, abs(d - 0.02)) + 0.25 * exp(-abs(d) * 6.0)) * w.on * (0.45 + 0.5 * w.kick) * (1.0 - 0.8 * w.dark); }
    // ---- the crowd, those at the back first
    for (var i = 7; i >= 0; i--) {
        let fi = f32(i); let zi = 2.98 + 0.60 * fi + 0.045 * fi * fi; let air = 1.0 - exp(-zi * 0.075); let gap = 0.54; let off = 0.37 * fi + 11.0; let x = p.x * zi / LENS; let y = p.y * zi / LENS + EYE; if (y > 2.6 || y < 0.3 || abs(x) > WIDE_ + 0.2) { continue; }
        // the light behind them, and a little from the front
        var back = vec3<f32>(0.0); for (var k = 0; k < GATES; k++) { let d = gate_z(k) - zi; if (d > 0.0) { back += tint * gate(k, w) * 1.5 / (1.0 + d * 0.9); } }
        let lod = max(log2(164.0 * zi / (LENS * u.res.y)) + smoothstep(4.0, 9.0, zi) * 0.7, 0.0); let id0 = floor(x / gap + off);
        for (var j = 0; j < 2; j++) {
            let id = id0 + select(f32(j), 1.0 - f32(j), fract(id0 * 0.5) > 0.25); let h = hash2(vec2<f32>(id, other_(fi + 2.0))); let h2 = hash2(vec2<f32>(id, other_(fi + 21.0))); let cx = (id - off + 0.0 + (h - 0.5) * 0.30) * gap; if (abs(cx) > WIDE_ - 0.35 || i == 0 && (abs(cx) < 0.42 || h2 < 0.25)) { continue; }
            let who = 1.0 + rest(id * 3.0 + fi * 5.0, 7.0); let long = select(2.0, 1.0, who == 1.0 || who == 3.0) * select(1.0, 2.0, w.e < 0.30); let flip = select(1.0, -1.0, h2 > 0.5 && who != 7.0); let tall = 0.96 + 0.10 * h;
            let a = fract(w.b + (h2 - 0.5) * 0.14); let hop = (0.045 * w.loud + 0.17 * w.stomp * hit + 0.10 * w.stomp * step(0.45, h2) * w.loud) * 4.0 * a * (1.0 - a);
            let m = whole(0, who, step_(long, h * 0.16 + select(0.0, 0.5, h2 > 0.7)), vec2<f32>((x - cx) * flip, y - hop) / tall, lod); if (m.a < 0.01) { continue; }
            let front = tint * (0.10 + 0.22 * w.e) * (0.35 + 0.65 * w.kick) + vec3<f32>(0.10, 0.11, 0.14) * 0.35; var l = pow(m.r, 1.15) * back * 2.6 + (select(m.g, m.b, flip < 0.0) * front * 1.1 + select(m.b, m.g, flip < 0.0) * front.zxy * 0.7) * w.on + (m.g + m.b) * (vec3<f32>(1.0, 0.97, 0.92) * 0.55 * hit * w.loud * exp(-(zi - 3.0) * 0.28) + tint * w.flash * 0.28);
            // the phone he films it with lights his face
            if (who == 7.0) { let s = vec2<f32>((x - cx) * flip / tall, (y - hop) / tall - 1.66); l += (m.g + m.b) * vec3<f32>(0.5, 0.6, 0.8) * 0.5 * exp(-dot(s, s) * 26.0) * w.on; }
            l *= smoothstep(0.7, 1.45, y); l = mix(l, tint * (0.020 + 0.07 * w.e) * (0.4 + hz) * m.a, air * 0.8); c = c * (1.0 - m.a) + l;
            if (who == 7.0) { let q = vec2<f32>((x - cx) * flip, y - hop) / tall - vec2<f32>(0.0, 1.655); let bl = 0.006 + 0.002 * exp2(lod); c = mix(c, vec3<f32>(0.012) + tint * 0.02, smoothstep(bl, -bl, sd_rect(q, vec2<f32>(0.080, 0.040), 0.010))); let e_ = q - vec2<f32>(0.058, 0.018); c += vec3<f32>(0.95, 0.97, 1.0) * w.on * (1.0 - 0.7 * w.dark) * (0.9 * smoothstep(0.013 + bl, 0.004, length(e_)) + 0.05 * glow(length(e_), 0.05)); }
        }
    }
    // smoke between them and the DJ
    let puff = haze(vec2<f32>(p.x * 1.3 - 5.0, p.y * 1.8 + 0.4 * u.gait.x)); c += tint * puff * puff * (0.02 + 0.10 * w.e + 0.35 * hit) * smoothstep(0.42, -0.1, p.y) * w.on * (1.0 - 0.9 * w.dark);
    // ---- the DJ, lit by what's on the table
    { let zi = 2.30; let x = p.x * zi / LENS + 0.03 * sin(w.b * PI * 0.25); let y = p.y * zi / LENS + EYE; let lod = max(log2(164.0 * zi / (LENS * u.res.y)), 0.0); let m = whole(0, 0.0, step_(2.0, 0.0), vec2<f32>(x, y + 0.02 * w.kick), lod);
      if (m.a > 0.01) { var back = vec3<f32>(0.0); for (var k = 0; k < GATES; k++) { back += tint * gate(k, w) * 1.2 / (1.0 + (gate_z(k) - zi) * 0.7); } let below = (mix(vec3<f32>(0.12, 0.40, 1.0), tint, 0.5) * (0.16 + 0.25 * w.kick) + vec3<f32>(0.10)) * smoothstep(1.75, 1.0, y) * w.on;
        c = c * (1.0 - m.a) + m.r * back * 2.4 + (m.g + m.b) * (tint * (0.10 + 0.25 * w.e) * w.on + below + vec3<f32>(1.0, 0.97, 0.92) * hit * w.loud * 0.5 + tint * w.flash * 0.28 + vec3<f32>(0.030)); } }
    // ---- the table
    if (p.y < 0.0) {
        let zt = (EYE - 0.98) * LENS / -p.y; if (zt < 2.04) { let q = vec2<f32>(p.x * zt / LENS, zt); c = decks(vec2<f32>(q.x, q.y - 1.62) / 1.22 + vec2<f32>(0.0, 1.70), w, tint);
            // the table is polished: the tubes over it lie in it
            let far = zt + (HIGH + EYE - 0.98) * LENS / -p.y; var shine = 0.0; for (var k = 0; k < GATES; k++) { let d = abs(far - gate_z(k)); shine += gate(k, w) * (smoothstep(0.16, 0.04, d) + 0.12 * exp(-d * 2.0)); } c += tint * shine * (0.05 + 0.10 * noise(q * vec2<f32>(3.0, 14.0))); let edge = smoothstep(2.04, 1.98, zt); c = mix(vec3<f32>(0.05) * lit * 0.2 + c * 0.3, c, edge); c += tint * hit * w.loud * 0.05; }
        else if (zt < 2.5) { let y = p.y * 2.04 / LENS + EYE; c *= smoothstep(0.98, 1.06, y) * 0.6 + 0.4; }
    }
    c *= 1.0 + 0.10 * w.kick * w.loud;
    let v = length(p0 * vec2<f32>(0.60, 0.92)); c *= 1.10 - 0.95 * v * v; c *= 1.0 - 0.6 * w.dark; return max(c, vec3<f32>(0.0)) * 1.15;
}
