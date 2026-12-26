// The other nights: what stands behind the crowd when it isn't a DJ or a band. Everything is in metres from your eyes, x
// across, y up, z toward the stage; `p` is the place on the screen, so something at z is at p * z / F.
struct Lit { key: vec3<f32>, wash: vec3<f32>, wash2: vec3<f32>, room: f32, wall: f32, tender: f32, e: f32, since: f32, zoom: f32, eye: f32, sm: f32 };
const BULB: vec3<f32> = vec3<f32>(1.0, 0.70, 0.42);
/// The stage's floor, from your eyes.
const DECK: f32 = -0.04;
/// The same in the basement: only a low one.
const FLOOR_: f32 = -0.12;
/// The loading dock the car stands on.
const DOCK: f32 = 0.86;
/// And on the square.
const BOARDS: f32 = 0.10;

/// Somebody on the stage: `feet` where he stands, `size` how much bigger than life, `turned`: the other way round.
fn someone(p: vec2<f32>, layer: i32, row: f32, frame: f32, feet: vec3<f32>, size: f32, turned: bool, zoom: f32) -> vec4<f32> {
    var q = (p * feet.z / F - feet.xy) / size; if (turned) { q.x = -q.x; }
    let uv = vec2<f32>(q.x / 1.559 + 0.5, 1.0 - (q.y + 0.02) / 2.145);
    return mobbed(layer, row, frame, uv, max(log2(164.0 * feet.z / size / zoom), 0.0));
}
/// Beats as a turn through somebody's eight pictures: `long` beats to one round.
fn step_(long: f32, late: f32) -> f32 { return fract((u.show.y + u.rave.y) / long + late) * 8.0; }

// ---------------------------------------------------------------- rap: a basement
fn bulb_at(k: i32) -> vec3<f32> {
    let f = f32(k); let kick = u.beat.x * u.beat.w; let sway = 0.10 * sin(u.res.w * 1.3 + f * 1.9) + 0.10 * kick * sin(f * 5.0);
    return vec3<f32>(select(-2.5, 2.5, k % 2 == 1) + sway, 2.42 + 0.02 * f, 5.4 + 2.9 * f32(k / 2));
}
fn bulb_on(k: i32) -> f32 {
    let f = f32(k); let bad = step(0.9, noise(vec2<f32>(u.res.w * 6.0, f * 9.0))) * step(3.5, f) * step(f, 4.5);
    return (0.45 + 0.35 * u.rave.x + 0.55 * u.beat.x * u.beat.w * u.rave.x) * (1.0 - 0.94 * u.show.x) * (1.0 - 0.55 * u.road.y) * (1.0 - 0.8 * bad) * (0.35 + 0.65 * u.beat.w);
}
fn brick(q: vec2<f32>) -> vec4<f32> {
    var b = q / vec2<f32>(0.54, 0.19); let row = floor(b.y); b.x += 0.5 * fract(row * 0.5) * 2.0; let id = vec2<f32>(floor(b.x), row); let f = fract(b);
    let edge = min(min(f.x, 1.0 - f.x) * 0.54, min(f.y, 1.0 - f.y) * 0.19); let h = hash2(id);
    return vec4<f32>(mix(vec3<f32>(0.20, 0.17, 0.15), vec3<f32>(0.215, 0.130, 0.098) * (0.45 + 0.85 * h), smoothstep(0.006, 0.022, edge)), h);
}
/// Paint out of a can: midnite's logo with two outlines, runs where there was too much, and names all round it.
fn sprayed(q: vec2<f32>, wall: vec3<f32>) -> vec3<f32> {
    var c = wall; let n1 = fbm(q * 3.0); let a = pal(0.08); let b = pal(0.45);
    // names
    for (var k = 0; k < 7; k++) {
        let f = f32(k); let at = vec2<f32>(-5.1 + 1.7 * f + 0.4 * sin(f * 9.0), 0.5 + 2.2 * hash2(vec2<f32>(f, 3.0))); var t = rot(0.35 * (hash2(vec2<f32>(f, 5.0)) - 0.5)) * (q - at); if (abs(t.x) > 0.95 || abs(t.y) > 0.55) { continue; }
        let hook = 0.17 * sin(t.x * (9.0 + 5.0 * hash2(vec2<f32>(f, 7.0))) + f) + 0.13 * sin(t.x * 19.0 + f * 3.0) * (1.0 - abs(t.x)); let line = min(abs(t.y - hook), abs(t.y + 0.33 + 0.05 * sin(t.x * 6.0)) + 0.02);
        c = mix(c, mix(pal(f * 0.27), vec3<f32>(0.75), 0.25) * 0.55, smoothstep(0.050, 0.022, line + 0.02 * n1) * smoothstep(0.95, 0.80, abs(t.x)) * 0.8);
    }
    let g = (q - vec2<f32>(0.0, 1.72)) / 1.32; let d = logo(g) + 0.012 * (n1 - 0.5);
    // where it ran
    let col_ = floor(g.x * 26.0); let run = hash2(vec2<f32>(col_, 9.0)); let thin = smoothstep(0.32, 0.18, abs(fract(g.x * 26.0) - 0.5)); let above = logo(g + vec2<f32>(0.0, 0.34 * run * run));
    let drip = thin * step(0.72, run) * step(d, -0.02) * step(0.0, above);
    c = mix(c, c * 0.35 + b * 0.16, 0.8 * exp(min(d + 0.10, 0.0) * 13.0) * (0.5 + n1));
    c = mix(c, vec3<f32>(0.78, 0.76, 0.72), smoothstep(-0.128, -0.112, d));
    c = mix(c, vec3<f32>(0.012), smoothstep(-0.072, -0.058, d));
    let fill = mix(a, b, smoothstep(-0.8, 0.9, g.y + 0.35 * sin(g.x * 2.5))); let shine = smoothstep(0.05, 0.0, abs(d - 0.075 - 0.02 * sin(g.x * 9.0))) * step(0.0, g.y);
    c = mix(c, fill * (0.75 + 0.5 * n1) + shine * 0.45, max(smoothstep(-0.004, 0.012, d), drip));
    return c;
}
/// What the six bulbs do to something small at `at` that faces `n` (toward you: z below zero). `thin`: how much of it
/// comes through from the other side; `gloss`: how much shines.
fn by_bulbs(at: vec3<f32>, n: vec3<f32>, thin: f32, gloss: f32) -> vec3<f32> {
    var l = vec3<f32>(0.0); let v = -normalize(at);
    for (var k = 0; k < 6; k++) {
        let d = bulb_at(k) - at; let r2 = dot(d, d); let s = d / sqrt(r2); let c = dot(n, s);
        l += BULB * bulb_on(k) * 2.6 * (max(c, 0.0) + thin * max(-c, 0.0) + 0.05 + gloss * pow(max(dot(n, normalize(s + v)), 0.0), 26.0)) / (0.7 + r2);
    }
    return l;
}
/// The car they came in (tools/crowd/muscle.py), `q` in metres from its middle on the floor. It sits on its springs: the
/// kick rocks it, and on the drop its nose comes up. `front` falls on it from the bulbs, the others from the sides.
fn ride(q0: vec2<f32>, front: vec3<f32>, left_: vec3<f32>, right_: vec3<f32>, lod: f32) -> vec4<f32> {
    let kick = u.beat.x * u.beat.w; let up = smoothstep(0.30, 0.62, q0.y); let rev = exp(-u.pit[3].y * 1.1);
    let roll = 0.016 * kick * select(-1.0, 1.0, fract(floor(u.show.y + 0.5) * 0.5) > 0.25) + 0.0016 * sin(u.res.w * 71.0) * (0.4 + 2.0 * rev);
    let q = q0 - up * vec2<f32>(roll * (q0.y - 0.3), 0.020 * kick * -0.6 + 0.022 * rev * (q0.x + 0.6));
    let uv = vec2<f32>(q.x / 5.0 + 0.5, 1.0 - (q.y + 0.30) / 2.2917); if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) { return vec4<f32>(0.0); }
    let at = clamp(uv, vec2<f32>(0.004), vec2<f32>(0.996)) * vec2<f32>(0.75, 0.25); let a = textureSampleLevel(mob, smp, at, 2, lod); if (a.a < 0.004) { return vec4<f32>(0.0); }
    let b = textureSampleLevel(mob, smp, at + vec2<f32>(0.0, 0.25), 2, lod); let g = a.rgb * a.rgb; let c = b.rgb * b.rgb;
    let paint = mix(pal(0.62), vec3<f32>(dot(pal(0.62), vec3<f32>(0.33))), 0.05) * 0.30;
    return vec4<f32>((g.r * front + g.g * left_ + g.b * right_) * 1.05 + paint * (c.r * front + c.g * left_ + c.b * right_), a.a);
}
fn basement(p: vec2<f32>, L: Lit) -> vec3<f32> {
    let t = u.res.w; let kick = u.beat.x * u.beat.w; let H = 3.35; let W = 6.1; let Z = 12.0;
    let tc = select(999.0, H * F / max(p.y, 1e-4), p.y > 0.0); let ts = W * F / max(abs(p.x), 1e-4); let z = min(Z, min(tc, ts)); let at = vec3<f32>(p * z / F, z);
    var c = vec3<f32>(0.0); var nor = vec3<f32>(0.0, 0.0, -1.0);
    if (z >= Z) { c = sprayed(at.xy, brick(at.xy).rgb * (0.55 + 0.7 * fbm(at.xy * 0.8))); }
    else if (z >= ts) {
        // the side walls: the song's cover pasted up again and again, half of it torn off
        nor = vec3<f32>(-sign(p.x), 0.0, 0.0); let w = vec2<f32>(at.z, at.y); c = brick(w).rgb * (0.5 + 0.7 * fbm(w * 0.8));
        let g = vec2<f32>(w.x / 1.25, (w.y - 0.30) / 1.25); let id = floor(g); let h = hash2(id + sign(p.x) * 7.0);
        if (id.y >= -1.0 && id.y < 2.0 && h > 0.22) {
            let o = rot(0.10 * (h - 0.6)) * (fract(g) - 0.5) * 1.09; let torn = fbm(o * 5.0 + id * 9.0); let in_ = smoothstep(0.5, 0.485, max(abs(o.x), abs(o.y))) * smoothstep(0.30, 0.34, torn + 0.35 * (h - 0.3));
            c = mix(c, mix(vec3<f32>(0.55, 0.52, 0.46), cover(vec2<f32>(o.x * sign(p.x) + 0.5, 0.5 - o.y), 1.0) * 0.85, smoothstep(0.34, 0.37, torn + 0.35 * (h - 0.3))) * (0.75 + 0.4 * noise(w * 7.0)), in_);
        }
    } else {
        // joists, and pipes along them
        nor = vec3<f32>(0.0, -1.0, 0.0); let j = abs(fract(at.z / 0.95) - 0.5); c = vec3<f32>(0.10, 0.085, 0.07) * (0.35 + 0.9 * smoothstep(0.30, 0.34, j)) * (0.6 + 0.6 * noise(at.xz * vec2<f32>(0.8, 6.0)));
        for (var k = 0; k < 3; k++) { let r = (at.x - (-3.9 + 3.6 * f32(k) + 0.6 * f32(k % 2))) / 0.12; if (abs(r) < 1.0) { c = vec3<f32>(0.16, 0.10, 0.075) * (0.35 + 0.9 * sqrt(1.0 - r * r)) * (0.7 + 0.5 * noise(vec2<f32>(at.z * 0.7, r))); } }
    }
    var l = L.key * 0.26 * exp(-(Z - z) * 0.12) + (L.wash * smoothstep(2.0, -6.5, at.x) + L.wash2 * smoothstep(-2.0, 6.5, at.x)) * (L.room * 0.75 + 0.02);
    for (var k = 0; k < 6; k++) { let d = bulb_at(k) - at; let r2 = dot(d, d); l += BULB * bulb_on(k) * 2.3 * max(dot(nor, d) / sqrt(r2), 0.10) / (1.0 + r2); }
    c *= l;
    // the haze of a room with no window
    c += (BULB * 0.020 + (L.wash + L.wash2) * L.room * 0.030) * (z / Z) * (0.5 + 0.8 * L.sm) + L.key * 0.02 * L.sm;
    let front = vec3<f32>(1.0, 0.82, 0.62) * (0.42 + 0.75 * L.e + 0.35 * kick) * (1.0 - 0.9 * u.show.x) * (1.0 - 0.5 * u.road.y) * (0.3 + 0.7 * u.beat.w);
    // (what's on the left of the screen is behind the song's cover: the car's on the right, all of it the other way round)
    let pm = vec2<f32>(-p.x, p.y);
    // the car they came in, its lamps on
    // (up on the loading dock, its edge worn and striped)
    let dk = pm * 11.0 / F; let qc = (pm * 11.3 / F - vec2<f32>(-3.72, DOCK)) / 1.12;
    if (dk.x < -0.98 && dk.y < DOCK + 0.02) {
        let up = DOCK + 0.02 - dk.y; let worn = fbm(dk * 2.6); let grit = noise(dk * 40.0); let stripe = step(0.5, fract((dk.x + dk.y) * 2.4)); var k = vec3<f32>(0.115, 0.105, 0.095) * (0.55 + 0.7 * worn) * (0.85 + 0.3 * grit);
        if (up < 0.17) { k = mix(k, mix(vec3<f32>(0.42, 0.27, 0.030), vec3<f32>(0.020), stripe) * (0.6 + 0.5 * worn), 0.85 * smoothstep(0.30, 0.44, worn + 0.12 * grit)); }
        k *= front * (0.50 + 0.9 * exp(-up * 5.0)) + L.wash2 * L.room * 0.7 + L.key * 0.10 + BULB * 0.05; k += front * 0.10 * smoothstep(0.022, 0.004, abs(up - 0.012));
        c = mix(c, k * (1.0 - 0.55 * exp(-abs(dk.x + 0.98) * 14.0)), smoothstep(-0.98, -0.995, dk.x));
    }
    if (abs(qc.x) < 3.6 && qc.y < 2.6 && qc.y > -0.4) {
        c *= 1.0 - 0.80 * smoothstep(0.30, 0.0, qc.y) * smoothstep(-0.32, -0.02, qc.y) * smoothstep(2.4, 1.6, abs(qc.x - 0.1));
        let k = ride(qc, front * 1.15, L.wash2 * L.room * 1.5 + front * 0.10, L.wash * L.room * 1.5 + front * 0.16, max(log2(307.0 * 11.3 / 1.12 / L.zoom), 0.0)); c = c * (1.0 - k.a) + k.rgb;
        let on = (0.55 + 0.9 * kick) * (0.25 + 0.75 * u.beat.w) * (1.0 - 0.85 * u.show.x) * (1.0 - 0.5 * u.road.y);
        for (var i = 0; i < 4; i++) { let d = qc - vec2<f32>(select(select(1.0, 1.208, i == 1), select(2.05, 2.183, i == 3), i > 1), 0.605); let r = length(d); c += vec3<f32>(1.0, 0.84, 0.58) * on * (1.7 * smoothstep(0.085, 0.045, r) + 0.26 * glow(r, 0.09) + 0.016 * glow(r, 0.9) + 0.07 * exp(-abs(d.y) * 26.0) * exp(-abs(d.x) * 1.6)); }
        // it spins its tyres on the drop
        let burn = exp(-u.pit[3].y * 0.42) * smoothstep(0.0, 0.25, u.pit[3].y); if (burn > 0.02) {
            let s = qc - vec2<f32>(-1.35, 0.15); let n1 = fbm(vec2<f32>(s.x * 1.5 + t * 0.5, s.y * 1.7 - t * 0.9)); let n2 = fbm(vec2<f32>(s.x * 3.6 - t * 0.4 + n1 * 1.5, s.y * 3.4 - t * 1.5));
            let grown = 0.7 + 1.0 * (1.0 - exp(-u.pit[3].y * 0.8)); let there = burn * smoothstep(1.0, 0.1, length(s * vec2<f32>(0.62, 0.95) / grown - vec2<f32>(-0.12, 0.28))) * smoothstep(0.25, 0.75, n1 * 0.75 + n2 * 0.55);
            c = mix(c, front * (0.16 + 0.20 * n2) + (L.wash2 + L.wash) * L.room * 0.30 * n1 + vec3<f32>(0.10, 0.08, 0.055) * on * exp(-length(qc - vec2<f32>(1.2, 0.6))), clamp(there * 1.15, 0.0, 0.92));
        }
    }
    // speakers, piled up, their cones moving
    let sp = (pm * 11.4 / F - vec2<f32>(4.35, FLOOR_)) / 0.66; if (abs(sp.x) < 1.55 && sp.y > 0.0 && sp.y < 4.1) {
        let g = vec2<f32>(sp.x / 1.55, sp.y / 2.05); let id = floor(g); let o = (fract(g) - 0.5) * vec2<f32>(1.55, 2.05); let bx = sd_rect(o, vec2<f32>(0.74, 0.99), 0.03); let big = length(o + vec2<f32>(0.0, 0.32)) / (0.56 + 0.035 * kick); let small_ = length(o - vec2<f32>(0.0, 0.62)) / 0.22;
        var k = vec3<f32>(0.004) + front * 0.018; k += front * 0.05 * smoothstep(-0.05, 0.0, bx); if (big < 1.0) { k = vec3<f32>(0.002) + front * (0.05 * smoothstep(0.80, 0.98, big) + 0.035 * smoothstep(0.34, 0.26, big) + 0.02 * big); } if (small_ < 1.0) { k = front * 0.05 * smoothstep(0.5, 1.0, small_); }
        c = mix(c, k, smoothstep(0.0, -0.02, bx));
    }
    // the crew. The two in front trade lines
    let turn = step(0.5, fract(floor((u.show.y + 0.5) / 8.0) * 0.5)); let away = smoothstep(0.40, 0.55, L.e);
    let lit1 = L.wash2 * L.room * 1.6 + front * 1.3; let lit2 = L.wash * L.room * 1.6 + front * 1.1; let back = BULB * 0.35 + L.key * 1.6 + (L.wash2 + L.wash) * L.room * 0.9;
    for (var k = 0; k < 6; k++) {
        var layer = 1; var row = 0.0; var f = 0.0; var at_ = vec3<f32>(0.0); var flip = false;
        if (k == 0) { layer = 0; row = 7.0; f = step_(8.0, 0.1); at_ = vec3<f32>(2.62, FLOOR_, 10.5); } else if (k == 1) { layer = 0; row = 6.0; f = step_(4.0, 0.4); at_ = vec3<f32>(3.30, FLOOR_, 10.7); }
        else if (k == 2) { row = 3.0; f = step_(2.0, 0.3); at_ = vec3<f32>(1.62, FLOOR_, 10.1); } else if (k == 3) { row = 2.0; f = step_(select(2.0, 1.0, away > 0.5), 0.0); at_ = vec3<f32>(-1.16 + 0.05 * sin(t * 0.4), FLOOR_, 10.4); }
        else if (k == 4) { row = 1.0; f = step_(2.0, 0.5); at_ = vec3<f32>(mix(0.98, 0.62, turn) + 0.12 * sin(t * 0.31), FLOOR_, mix(9.6, 9.1, turn)); } else { row = 0.0; f = step_(2.0, 0.0); at_ = vec3<f32>(mix(-0.40, -0.88, turn) + 0.12 * sin(t * 0.27 + 2.0), FLOOR_, mix(9.1, 9.6, turn)); }
        let m = someone(pm, layer, row, f, at_, 1.42, flip, L.zoom); if (m.a < 0.004) { continue; }
        // whoever has the word is in the light
        let word = select(1.0, select(0.55, 1.35, (k == 4) == (turn > 0.5)), k > 3);
        c = c * (1.0 - m.a) + m.r * back + (m.g * lit1 + m.b * lit2) * word;
    }
    // what he smokes
    let f8 = step_(8.0, 0.1) / 8.0; let em = vec2<f32>(2.62, FLOOR_) + 1.42 * vec2<f32>(-0.007 - 0.042 * cos(TAU * (f8 - 0.06)) + 0.05, 1.47 - 0.122 * cos(TAU * f8)); let eq = pm * 10.5 / F - em; let pull = smoothstep(0.40, 0.48, f8) * smoothstep(0.64, 0.56, f8);
    c += vec3<f32>(1.0, 0.30, 0.06) * glow(length(eq), 0.013) * (0.7 + 3.5 * pull);
    let up_ = clamp(eq.y / 2.2, 0.0, 1.0); let curl = (noise(vec2<f32>(eq.y * 2.4 - t * 0.8, 3.0)) - 0.5) * 0.9 * up_; c += front * 0.16 * exp(-pow((eq.x - curl) / (0.03 + 0.24 * up_), 2.0)) * smoothstep(0.0, 0.06, eq.y) * (1.0 - up_) * (0.3 + noise(vec2<f32>(eq.x * 8.0, eq.y * 4.0 - t)));
    // the bulbs in their cages, and the wire they hang on
    for (var k = 0; k < 6; k++) {
        let b = bulb_at(k); let s = px(b); let d = p - s; let r = 0.13 * F / b.z; let on = bulb_on(k); if (abs(d.x) < 0.0012 && d.y > 0.0 && p.y < H * F / b.z) { c *= 0.25; }
        let cage = smoothstep(0.25, 0.10, abs(length(d) / r - 1.0)) + smoothstep(0.14, 0.05, abs(abs(d.x) / r - 0.45)) * step(length(d), r); c = c * (1.0 - 0.6 * clamp(cage, 0.0, 1.0));
        c += BULB * on * (smoothstep(r * 0.62, r * 0.35, length(d)) * 5.0 + 0.55 * glow(length(d), r * 1.1) + 0.05 * glow(length(d), r * 6.0));
    }
    return c;
}
/// The ball at `at`: `d` from its middle in its own size. It turns, it's leather, and it's faster than the shutter: `run`
/// is how far it goes while that's open. `blur`: how far out of focus it is.
fn basketball(d: vec2<f32>, run: vec2<f32>, roll: f32, at: vec3<f32>, amb: vec3<f32>, back: vec3<f32>, blur: f32) -> vec4<f32> {
    let long = length(run); let dir = run / max(long, 1e-4); let al = dot(d, dir); let c0 = d - dir * clamp(al, -0.5 * long, 0.5 * long); let r = length(c0); if (r > 1.0 + blur) { return vec4<f32>(0.0); }
    let off = dot(d, vec2<f32>(-dir.y, dir.x)); let half_ = sqrt(max(1.0 - off * off, 0.0)); let here = clamp((min(al + half_, 0.5 * long) - max(al - half_, -0.5 * long)) / max(long, 1e-3), 0.0, 1.0);
    let cover_ = smoothstep(1.0 + blur, 1.0 - blur, r) * mix(1.0, here, smoothstep(0.02, 0.15, long));
    let f = c0 * min(1.0, 0.995 / max(r, 1e-4)); let n = vec3<f32>(f, sqrt(max(1.0 - dot(f, f), 0.0))); let a = rot(roll) * n.yz; let b = rot(roll * 0.31) * vec2<f32>(n.x, a.x); let q = vec3<f32>(b.x, b.y, a.y);
    let mush = 0.5 * blur + 0.35 * long; let seam = min(min(abs(q.x), abs(q.y)), abs(abs(q.x * 0.82) - 0.42 - 0.26 * (q.y * q.y)));
    let grain = (hash2(floor(q.xy * 46.0) + floor(q.z * 46.0) * 7.0) - 0.5) * (1.0 - smoothstep(0.0, 0.10, mush)); let worn = 0.75 + 0.35 * noise(q.xy * 3.0 + q.z * 2.0);
    let skin = vec3<f32>(0.200, 0.108, 0.062) * worn * (1.0 + 0.30 * grain); let line = smoothstep(0.010, 0.026 + mush, seam); let al_ = mix(vec3<f32>(0.010), skin, mix(line, 0.86, smoothstep(0.05, 0.4, mush)));
    // toward you is -z out there. The crowd under it keeps the light off its lower half
    let nn = normalize(vec3<f32>(n.xy + grain * 0.10, -n.z)); let open_ = mix(0.22, 1.0, smoothstep(-0.75, 0.35, n.y));
    let l = by_bulbs(at, nn, 0.0, 0.35 * line) * 3.0 * open_ + amb * open_ * (0.35 + 0.35 * n.y);
    return vec4<f32>((al_ * l + (al_ * 0.7 + 0.03) * back * pow(1.0 - n.z, 2.6) * open_) * cover_, cover_);
}
/// Money in the air since `age` ago, at the depth of layer `k`: real paper, thrown up from the stage, that swings and
/// tumbles down through the light. midnite's own notes. Colour, already times how much of it is there, and that.
const BILLS: i32 = 5;
fn bill_z(k: i32) -> f32 { let f = f32(k); return 1.75 + 1.15 * f + 0.21 * f * f; }
fn bills(p: vec2<f32>, k: i32, age: f32, amb: vec3<f32>) -> vec4<f32> {
    let z = bill_z(k); let w = p * z / F; let f = f32(k); let t = u.res.w; let wide = 0.60; let tall = 0.72;
    let column = floor(w.x / wide + f * 0.37); let hc = hash2(vec2<f32>(column, f + 3.0)); let v = 0.34 + 0.34 * hc;
    let rise = 5.0 * (1.0 - exp(-1.3 * age)) - 2.2 - v * age; let gy = (w.y - rise) / tall + hc * 7.0; let row = floor(gy);
    let from_ = (row + 0.5 - hc * 7.0) * tall; if (from_ > 1.6 || from_ < -2.2) { return vec4<f32>(0.0); }
    let id = vec2<f32>(column + f * 31.0, row); let h = hash2(id); let h2 = hash2(id + 57.0); let h3 = hash2(id + 91.0);
    // most of it comes down where they threw it
    if (h > mix(0.80, 0.40, smoothstep(0.5, 4.5, abs(w.x))) * select(1.0, 0.5, k == 0)) { return vec4<f32>(0.0); }
    let ph = t * (2.0 + 1.7 * h2) + h3 * TAU; let sway = sin(ph);
    var c = (vec2<f32>(fract(w.x / wide + f * 0.37), fract(gy)) - 0.5) * vec2<f32>(wide, tall) - vec2<f32>((h2 - 0.5) * 0.16 + 0.085 * sway, (h3 - 0.5) * 0.26 + 0.035 * cos(2.0 * ph));
    if (dot(c, c) > 0.030) { return vec4<f32>(0.0); }
    // how it lies in the air: along, across, and what it faces
    let yaw = h3 * 9.0 + t * (h2 - 0.5) * 2.4; let tip = 0.85 * cos(ph); let roll = select(0.95 * sin(ph + 0.8) + 0.35, t * (4.5 + 4.0 * h2), h3 > 0.68);
    let A = vec3<f32>(cos(yaw) * cos(tip), sin(tip), sin(yaw) * cos(tip)); let U = vec3<f32>(-cos(yaw) * sin(tip), cos(tip), -sin(yaw) * sin(tip)); let B = cos(roll) * cross(A, U) + sin(roll) * U; let N = cross(A, B);
    let hx = 0.098; let hy = 0.042; let a = A.xy * hx; let b = B.xy * hy; var det = a.x * b.y - a.y * b.x; det = select(det, select(-1e-5, 1e-5, det >= 0.0), abs(det) < 1e-5);
    let bent = 0.55 * (h2 - 0.35); var s = vec2<f32>(c.x * b.y - c.y * b.x, a.x * c.y - a.y * c.x) / det; let sx = clamp(s.x, -1.3, 1.3);
    c -= N.xy * hx * bent * (sx * sx - 0.33); s = vec2<f32>(c.x * b.y - c.y * b.x, a.x * c.y - a.y * c.x) / det;
    // close to you it's out of focus, and all of it is a little smeared
    let blur = 0.0008 * z + 0.034 * smoothstep(4.4, 1.5, z) + 0.004 * v; let la = max(length(a), 0.012); let ex = blur / la; let ey = blur / max(abs(det) / la, 0.0022);
    let there = smoothstep(1.0 + ex, 1.0 - ex, abs(s.x)) * smoothstep(1.0 + ey, 1.0 - ey, abs(s.y)) / ((1.0 + 0.9 * ex) * (1.0 + 0.55 * ey)); if (there < 0.004) { return vec4<f32>(0.0); }
    let fine = 1.0 - smoothstep(0.004, 0.016, blur); let e = max(abs(s.x) + 0.05, abs(s.y)); var ink = 0.75 * smoothstep(0.80, 0.84, e) * smoothstep(0.95, 0.91, e);
    ink = max(ink, 0.8 * smoothstep(0.05, 0.0, abs(length(s * vec2<f32>(2.2, 1.05)) - 0.66) - 0.03)); ink = max(ink, 0.85 * smoothstep(-0.02, 0.04, logo(s * vec2<f32>(2.33, 1.0) / 0.62)));
    ink = max(ink, 0.35 * step(0.4, abs(s.x)) * step(e, 0.80) * (0.5 + 0.5 * sin(s.x * 95.0 + 5.0 * sin(s.y * 14.0)))); ink = max(ink, 0.7 * smoothstep(0.10, 0.07, max(abs(abs(s.x) - 0.70), 1.6 * abs(abs(s.y) - 0.55))));
    ink = mix(0.30, ink, fine); let back_ = N.z > 0.0; let paper = select(vec3<f32>(0.50, 0.50, 0.40), vec3<f32>(0.40, 0.47, 0.35), back_);
    let n = select(N, -N, back_); let curl = normalize(n - A * select(1.0, -1.0, back_) * 2.0 * bent * clamp(s.x, -1.0, 1.0) * 0.8);
    let l = by_bulbs(vec3<f32>(w, z), curl, 0.45, 0.22) * 4.6 + amb * (0.40 + 0.35 * curl.y);
    return vec4<f32>(mix(paper, vec3<f32>(0.055, 0.115, 0.070), ink) * l * there, there);
}

// ---------------------------------------------------------------- the Gulf: a fort at night
/// A rocket that opened `age` ago, `q` from its middle.
fn rocket(q: vec2<f32>, age: f32, seed: f32, c: vec3<f32>) -> vec3<f32> {
    if (age < 0.0 || age > 2.6) { return vec3<f32>(0.0); }
    let wide = 0.21 * (1.0 - exp(-age * 2.4)); let fall = vec2<f32>(0.0, 0.030 * age * age); let w = q + fall; let a = atan2(w.y, w.x) / TAU; var o = vec3<f32>(0.0); let r = length(w);
    if (r > wide * 1.25 + 0.03) { return c * 0.03 * exp(-age * 2.0) * glow(r, 0.10); }
    for (var ring = 0; ring < 2; ring++) {
        let n = select(26.0, 15.0, ring == 1); let id = floor(a * n + 0.5); let h = hash2(vec2<f32>(id + seed, f32(ring) + 2.0)); let th = (id + 0.5 * (h - 0.5)) / n * TAU; let dir = vec2<f32>(cos(th), sin(th)); let far = wide * select(0.82 + 0.25 * h, 0.45 + 0.2 * h, ring == 1);
        let along = dot(w, dir); let off = abs(w.x * dir.y - w.y * dir.x); let tail = smoothstep(far * 0.35, far, along) * step(along, far);
        o += mix(c, vec3<f32>(1.0, 0.92, 0.75), 0.35) * (exp(-off * 900.0) * tail * 0.9 + 1.7 * glow(length(w - dir * far), 0.0022)) * (0.55 + 0.45 * noise(vec2<f32>(u.res.w * 20.0, id)));
    }
    return o * exp(-age * 1.25) * 1.5 + c * 0.25 * exp(-age * 5.0) * glow(r, 0.05);
}
/// The flag, `q` from its top corner at the pole, 2 long and 1 high. In the wind.
fn flag(q: vec2<f32>, l: f32) -> vec4<f32> {
    let t = u.res.w; let x = q.x / 2.0; let w = 0.075 * x * sin(q.x * 3.2 - t * 4.2) + 0.035 * x * sin(q.x * 6.7 - t * 6.1); let y = -(q.y - w); if (x < 0.0 || x > 1.0 || y < 0.0 || y > 1.0) { return vec4<f32>(0.0); }
    var c = select(select(vec3<f32>(0.004), vec3<f32>(0.80), y < 0.667), vec3<f32>(0.0, 0.25, 0.055), y < 0.333); if (x < 0.25) { c = vec3<f32>(0.62, 0.0, 0.012); }
    let fold = 0.72 + 0.55 * cos(q.x * 3.2 - t * 4.2 + 0.9) * x; return vec4<f32>((c + 0.010) * fold * l, smoothstep(0.0, 0.02, min(min(x, 1.0 - x) * 2.0, min(y, 1.0 - y))));
}
/// Teeth along the top of a wall.
fn teeth(x: f32, wide: f32) -> f32 { let f = abs(fract(x / wide) - 0.5) * 2.0; return 0.55 * step(f, 0.55) + 0.28 * step(f, 0.80) * step(0.55, f); }
fn fort(p: vec2<f32>, L: Lit) -> vec3<f32> {
    let t = u.res.w; let kick = u.beat.x * u.beat.w; let on = 0.3 + 0.7 * u.beat.w; let dim = (1.0 - 0.85 * u.show.x) * on;
    // the sky, the moon, a lot of stars
    var c = mix(vec3<f32>(0.030, 0.026, 0.050), vec3<f32>(0.003, 0.006, 0.022), smoothstep(0.0, 0.42, p.y)) + (L.wash * 0.6 + BULB * 0.4) * 0.055 * exp(-max(p.y, 0.0) * 9.0) * (0.4 + L.e);
    let sg = p * 70.0; let si = floor(sg); let sh = hash2(si); if (sh > 0.90) { let o = fract(sg) - 0.5 - 0.6 * (vec2<f32>(hash2(si + 3.0), hash2(si + 7.0)) - 0.5); c += vec3<f32>(0.80, 0.86, 1.0) * smoothstep(0.10, 0.0, length(o)) * (sh - 0.9) * 5.0 * (0.6 + 0.4 * sin(t * (1.0 + 3.0 * hash2(si + 1.0)) + sh * 90.0)) * smoothstep(0.02, 0.25, p.y); }
    let mo = p - vec2<f32>(0.47, 0.355); let mr = length(mo); c += vec3<f32>(1.0, 0.93, 0.78) * (1.1 * smoothstep(0.036, 0.034, mr) * smoothstep(0.033, 0.036, length(mo + vec2<f32>(0.017, -0.010))) + 0.05 * glow(mr, 0.05));
    // rockets: on the drop, and once more when he catches it
    if (L.tender < 0.5) {
        for (var k = 0; k < 7; k++) {
            let f = f32(k); let late = select(L.since - 0.12 - 0.36 * f, u.pit[4].y - 0.05 - 0.20 * (f - 4.0), k > 3); let h = hash2(vec2<f32>(f, floor(u.show.y / 64.0))); let at = vec2<f32>((f % 4.0 - 1.5) * 0.34 + 0.14 * (h - 0.5), 0.30 + 0.12 * hash2(vec2<f32>(f, 4.0)));
            var kc = vec3<f32>(1.0, 0.78, 0.40); if (k % 4 == 0) { kc = vec3<f32>(1.0, 0.05, 0.05); } else if (k % 4 == 1) { kc = vec3<f32>(0.08, 1.0, 0.28); } else if (k % 4 == 2) { kc = vec3<f32>(0.95, 0.97, 1.0); }
            c += rocket(p - at, late, f * 13.0, kc) * u.beat.w;
        }
    }
    let fire_ = exp(-L.since * 1.6) + exp(-u.pit[4].y * 2.0);
    // palms
    for (var k = 0; k < 4; k++) {
        let f = f32(k); let z = 25.0 + 2.5 * f32(k / 2); let s = select(-1.0, 1.0, k % 2 == 1); let foot = vec2<f32>(s * (13.6 + 4.2 * f32(k / 2)), -1.7); var q = p * z / F - foot; let tall = 8.4 - 0.9 * f32(k % 3); let bend = 0.030 * q.y * q.y * s * -0.35 + 0.04 * sin(t * 0.7 + f) * q.y * 0.3;
        let trunk = abs(q.x - bend) - (0.20 - 0.010 * q.y); var a = smoothstep(0.04, -0.02, trunk) * step(q.y, tall); let top = q - vec2<f32>(0.030 * tall * tall * s * -0.35 + 0.04 * sin(t * 0.7 + f) * tall * 0.3, tall); var leaf = 0.0;
        if (length(top) < 3.9) { for (var j = 0; j < 9; j++) { let an = -0.35 + f32(j) * 0.48 + 0.05 * sin(t * 1.1 + f32(j) + f); let d = vec2<f32>(cos(an), sin(an)); let u_ = dot(top, d); let v_ = top.y * d.x - top.x * d.y; let sag = -0.115 * u_ * u_ * abs(d.x) * sign(d.x); let o = v_ - sag; let w = 0.42 * sin(clamp(u_ / 3.4, 0.0, 1.0) * PI) + 0.02; leaf = max(leaf, step(0.0, u_) * step(u_, 3.4) * smoothstep(w, w * 0.6, abs(o)) * (0.35 + 0.65 * step(0.45, fract(u_ * 5.0 + abs(o) * 3.5)))); } }
        a = max(a, leaf); c = mix(c, vec3<f32>(0.0035, 0.0040, 0.0035) + BULB * 0.030 * dim * smoothstep(6.0, 0.0, q.y) + (vec3<f32>(0.5, 0.35, 0.2) * 0.03) * fire_, a);
    }
    // the fort, lit from below
    let q = p * 27.0 / F + vec2<f32>(0.0, 1.7); let x = abs(q.x);
    let wall_ = step(x, 12.5) * step(q.y, 5.1 + teeth(q.x, 0.86)); let tx = x - 9.2; let tower = step(abs(tx), 2.25 - 0.045 * q.y) * step(q.y, 8.9 + teeth(q.x + 0.2, 0.80)); let keep_ = step(abs(q.x), 2.9 - 0.05 * q.y) * step(q.y, 7.6 + teeth(q.x, 0.82));
    if (max(max(wall_, tower), keep_) > 0.5) {
        let round_ = select(select(1.0, sqrt(max(1.0 - pow(q.x / 3.0, 2.0), 0.0)), keep_ > 0.5), sqrt(max(1.0 - pow(tx / 2.3, 2.0), 0.0)), tower > 0.5); let mud = 0.75 + 0.45 * fbm(q * 1.7) - 0.18 * noise(q * vec2<f32>(9.0, 14.0)); let front_ = max(tower, keep_);
        var up = 2.5 * exp(-max(q.y - 1.5, 0.0) * 0.25) * (0.55 + 0.45 * pow(abs(cos(q.x * 0.72)), 2.0)); let own = mix(BULB, mix(L.wash, L.wash2, step(0.0, q.x)), 0.30);
        var k = vec3<f32>(0.62, 0.42, 0.25) * mud * (own * up * (0.42 + 0.30 * L.e + 0.18 * kick) * dim * mix(0.75, 1.0, front_) + vec3<f32>(0.018, 0.022, 0.045) + vec3<f32>(1.0, 0.8, 0.6) * 0.10 * fire_) * (0.45 + 0.55 * round_);
        // small windows with a light in them, beams that stick out of the wall
        let g = vec2<f32>(q.x / 1.45, (q.y - 3.0) / 1.9); let gi = floor(g); let go = (fract(g) - 0.5) * vec2<f32>(1.45, 1.9); let win = max(abs(go.x) - 0.17, max(-go.y - 0.36, length(vec2<f32>(go.x, max(go.y - 0.10, 0.0))) - 0.17)); if (win < 0.0 && gi.y >= 0.0 && gi.y < 3.0 && hash2(gi + 2.0) > 0.35) { k = BULB * vec3<f32>(1.0, 0.85, 0.7) * (0.55 + 0.5 * hash2(gi)) * dim * (0.75 + 0.25 * sin(t * 3.0 + gi.x)); }
        if (front_ > 0.5 && abs(q.y - 7.1) < 0.09 && fract(q.x * 1.6) < 0.35) { k *= 0.25; }
        c = k;
    }
    // light up into the sky
    for (var k = 0; k < 6; k++) { let f = f32(k); let s = (f - 2.5) / 2.5; let o = vec2<f32>(s * 11.0, 0.0) * F / 26.0; let a = s * 0.34 + 0.16 * sin(t * 0.35 + f * 1.3); let d = p - o; let along = dot(d, vec2<f32>(sin(a), cos(a))); let off = d.x * cos(a) - d.y * sin(a); if (along > 0.0) { var kc = vec3<f32>(0.85, 0.93, 1.0); if (k % 3 == 0) { kc = vec3<f32>(0.16, 1.0, 0.38); } else if (k % 3 == 1) { kc = vec3<f32>(1.0, 0.16, 0.14); } c += kc * 0.050 * L.e * dim * exp(-pow(off / (0.006 + 0.050 * along), 2.0)) * exp(-along * 2.6) * (0.5 + 0.9 * L.sm) * (0.7 + 0.6 * kick); } }
    // flags on both sides of the stage
    for (var k = 0; k < 2; k++) { let s = select(-1.0, 1.0, k == 1); let fq = p * 15.5 / F - vec2<f32>(s * 5.9, 4.75); if (abs(fq.x) < 0.045 && fq.y < 0.25) { c = vec3<f32>(0.10) * dim * (0.4 + L.e); } let k_ = flag(fq / 1.12, (0.32 + 0.30 * L.e) * dim + 0.35 * fire_); c = mix(c, k_.rgb, k_.a); }
    // the stage: a carpet, and a woven band along its edge
    let dq = p * 11.8 / F - vec2<f32>(0.0, BOARDS); if (abs(dq.x) < 5.6 && dq.y < 0.0 && dq.y > -0.62) { let g = dq * vec2<f32>(3.2, 3.2); let tri = abs(fract(g.x) - 0.5) * 2.0; let r = fract(g.y); var k = select(vec3<f32>(0.42, 0.012, 0.015), vec3<f32>(0.55, 0.50, 0.42), tri > r); k = select(k, vec3<f32>(0.010), abs(fract(g.y) - 0.04) < 0.05 || fract(g.x * 0.25) < 0.06); c = k * (BULB * 0.55 + 0.1) * dim * (0.3 + 0.6 * L.e); }
    // two lines face each other, sticks going down and up together; drums between them, and the hair dance
    let warm1 = (BULB * 0.95 + vec3<f32>(0.16)) * (0.38 + 0.66 * L.e + 0.22 * kick) * dim; let warm2 = (vec3<f32>(1.0, 0.86, 0.70) * 0.80 + L.wash2 * 0.20) * (0.38 + 0.66 * L.e) * dim; let back = (BULB * 0.55 + vec3<f32>(0.10, 0.16, 0.30)) * (0.35 + 0.5 * L.e) + vec3<f32>(1.0, 0.85, 0.7) * 0.9 * fire_ + L.key * 0.7;
    for (var k = 0; k < 15; k++) {
        var row = 0.0; var f = 0.0; var at_ = vec3<f32>(0.0); var flip = false; var tint_ = vec3<f32>(1.0); var size = 1.28;
        if (k < 2) { row = select(3.0, 2.0, k == 1); f = step_(2.0, 0.0); at_ = vec3<f32>(select(-1.0, 1.05, k == 1), BOARDS, 14.6); }
        else if (k < 12) {
            // far ones first
            let i = 4 - (k - 2) / 2; let right_ = (k % 2) == 1; let fi = f32(i); row = f32(i % 2); f = step_(2.0, 0.0); flip = right_; at_ = vec3<f32>(select(-1.0, 1.0, right_) * (3.05 + 0.27 * fi), BOARDS, 12.3 + 0.52 * fi);
        } else if (k < 14) { row = 4.0; f = step_(4.0, 0.06 * f32(k)); flip = k == 13; at_ = vec3<f32>(select(-1.75, 1.75, k == 13), BOARDS, 13.4); tint_ = select(vec3<f32>(1.0, 0.16, 0.22), vec3<f32>(0.14, 0.85, 0.42), k == 13) * 1.25; }
        else { row = 5.0; f = step_(2.0, 0.0); at_ = vec3<f32>(0.2 * sin(t * 0.4), BOARDS, 12.7); size = 1.34; }
        let m = someone(p, 1, row, f, at_, size, flip, L.zoom); if (m.a < 0.004) { continue; }
        // (the picture is grey: the dress takes the colour, the hair over it doesn't)
        tint_ = mix(tint_, vec3<f32>(1.0), smoothstep(1.28, 1.50, (p.y * at_.z / F - at_.y) / size));
        c = c * (1.0 - m.a) + (m.r * back + m.g * select(warm1, warm2, flip) + m.b * select(warm2, warm1, flip)) * tint_;
    }
    // small lamps on wires across the square
    for (var k = 0; k < 4; k++) {
        let f = f32(k); let z = 9.0 + 3.4 * f; let q_ = p * z / F; let sag = 3.35 + 0.35 * f + 0.028 * (q_.x - 1.5 * sin(f * 2.0)) * (q_.x - 1.5 * sin(f * 2.0)) + 0.03 * sin(t * 0.9 + q_.x * 0.6 + f); let d = q_.y - sag; if (abs(d) < 0.012) { c *= 0.35; }
        let cell = floor(q_.x / 0.72); let b = vec2<f32>((fract(q_.x / 0.72) - 0.5) * 0.72, d + 0.09); let chase = 0.55 + 0.45 * sin(cell * 1.3 - (u.show.y + u.rave.y) * PI); c += BULB * vec3<f32>(1.0, 1.1, 1.2) * dim * (0.45 + 0.55 * chase * L.e) * (smoothstep(0.055, 0.030, length(b)) * 2.2 + 0.16 * glow(length(b), 0.07));
    }
    return c;
}
/// The rifle, along x, 1.2 long, its middle at 0. Wood, silver bands. `blur`: how much it turns while the shutter's open.
fn yoola(q0: vec2<f32>, blur: f32) -> vec2<f32> {
    var a = 0.0; var shine = 0.0;
    for (var k = 0; k < 5; k++) {
        let q = rot((f32(k) - 2.0) * 0.25 * blur) * q0; let x = q.x; let bent = q.y + 0.05 * smoothstep(-0.18, -0.55, x);
        let thick = select(select(0.013, 0.024, x < 0.22), mix(0.026, 0.055, smoothstep(-0.20, -0.52, x)), x < -0.18); let in_ = smoothstep(0.006, -0.002, abs(bent) - thick) * step(abs(x), 0.62); a += in_;
        shine += in_ * (smoothstep(0.020, 0.012, abs(abs(x - 0.10) - 0.10)) + 0.7 * step(0.24, x) + 0.35 * smoothstep(0.012, 0.0, abs(bent - thick * 0.5)));
    }
    return vec2<f32>(a, shine) / 5.0;
}

// ---------------------------------------------------------------- disco
const BALL: vec3<f32> = vec3<f32>(0.0, 3.75, 10.5);
/// The spots a mirror ball throws, seen from it along `v`.
fn spots(v: vec3<f32>) -> f32 {
    let d = normalize(v); let turn = u.show.w * 0.16; let a = atan2(d.x, -d.z) / TAU + turn; let b = asin(clamp(d.y, -1.0, 1.0)) / PI; let row = floor(b * 24.0); let many = max(floor(46.0 * cos((row + 0.5) / 24.0 * PI)), 3.0); let g = vec2<f32>(fract(a) * many, b * 24.0); let id = vec2<f32>(floor(g.x), row); if (hash2(id + 5.0) < 0.42) { return 0.0; }
    return smoothstep(0.34, 0.16, length((fract(g) - 0.5) * vec2<f32>(1.0, 1.0))) * (0.5 + 0.5 * hash2(id));
}
fn disco_(p: vec2<f32>, L: Lit) -> vec3<f32> {
    let t = u.res.w; let kick = u.beat.x * u.beat.w; let n = floor(u.show.y + 0.5); let dim = (1.0 - 0.9 * u.show.x) * (0.3 + 0.7 * u.beat.w) * (1.0 - 0.4 * u.road.y);
    let H = 6.4; let Z = 22.0; let tc = select(999.0, H * F / max(p.y, 1e-4), p.y > 0.0); let z = min(Z, tc); let at = vec3<f32>(p * z / F, z); var c = vec3<f32>(0.0);
    if (z >= Z) {
        // a wall of big lit tiles, another picture every bar
        let g = (at.xy - vec2<f32>(0.0, DECK)) / 1.42; let id = floor(g + vec2<f32>(0.5, 0.0)); let o = fract(g + vec2<f32>(0.5, 0.0)) - 0.5; let look = i32(floor(n / 8.0)) % 4; var on = 0.0; let r = length(id - vec2<f32>(0.0, 2.0));
        if (look == 0) { on = step(0.5, fract((id.x + id.y + n) * 0.5)); } else if (look == 1) { on = smoothstep(1.6, 0.0, abs(fract((r - (u.show.y + u.rave.y)) * 0.125) * 8.0 - 4.0)); } else if (look == 2) { on = step(0.45, hash2(id + n)); } else { on = smoothstep(1.3, 0.0, abs(id.x - 6.5 * sin((u.show.y + u.rave.y) * PI * 0.25))); }
        let tile = pal(hash2(id + floor(n / 4.0)) * 0.9 + 0.1 * n); let hot_ = tile / max(max(tile.r, tile.g), max(tile.b, 0.05)); let box__ = smoothstep(0.47, 0.42, max(abs(o.x), abs(o.y))); let deep = 0.45 + 0.9 * exp(-dot(o, o) * 7.0);
        c = hot_ * box__ * deep * (0.045 + (0.22 + 0.75 * L.e + 0.35 * kick) * on) * L.wall * 1.2 + vec3<f32>(0.002);
    } else { let j = smoothstep(0.42, 0.5, abs(fract(at.z / 1.6) - 0.5)); c = (vec3<f32>(0.010) + (L.wash + L.wash2) * L.room * 0.05) * (0.6 + 0.6 * j); }
    c += vec3<f32>(1.0, 0.94, 0.86) * spots(at - BALL) * (0.10 + 0.32 * L.e) * dim;
    // on two rounds in front of it
    c *= mix(0.10, 1.0, smoothstep(0.05, 0.27, p.y * 0.55 + 0.30 * smoothstep(0.12, 0.62, abs(p.x))));
    let lit1 = L.wash * L.room * 2.4 + vec3<f32>(1.0, 0.86, 0.70) * (1.0 + 1.8 * L.e) * dim; let lit2 = L.wash2 * L.room * 2.4 + vec3<f32>(0.85, 0.90, 1.0) * (0.8 + 1.6 * L.e) * dim; let back = screen_glow(L.wall) * 2.2 + L.key * 1.6 + (L.wash + L.wash2) * L.room;
    for (var k = 0; k < 5; k++) {
        var f = step_(2.0, 0.0); var row = 4.0; var at_ = vec3<f32>(-1.15, BOARDS + 0.28, 12.4); var flip = false; if (k == 0) { row = 5.0; at_ = vec3<f32>(-3.4, BOARDS, 13.6); f = step_(4.0, 0.25); } else if (k == 1) { row = 4.0; at_ = vec3<f32>(3.4, BOARDS, 13.6); flip = true; f = step_(2.0, 0.5); } else if (k == 2) { row = 5.0; at_ = vec3<f32>(1.15, BOARDS + 0.28, 12.4); f = step_(4.0, 0.0); } else if (k == 3) { row = 6.0; at_ = vec3<f32>(0.0, BOARDS + 0.05, 13.4); f = step_(4.0, 0.1); }
        if (k == 2 || k == 4) { let r = p * at_.z / F - vec2<f32>(at_.x, at_.y - 0.19); let d = sd_rect(r, vec2<f32>(0.80, 0.17), 0.03); if (d < 0.0) { c = pal(0.3 * f32(k) + 0.1 * n) * (0.10 + 0.75 * smoothstep(0.05, 0.0, abs(r.y - 0.13))) * (0.3 + L.e) * dim; } }
        let m = someone(p, 0, row, f, at_, 1.46, flip, L.zoom); if (m.a < 0.004) { continue; } let sp = spots(vec3<f32>(at_.x, p.y * at_.z / F, at_.z) - BALL); c = c * (1.0 - m.a) + m.r * back + m.g * (lit1 + sp * 0.5) + m.b * (lit2 + sp * 0.5);
    }
    // the ball itself
    let s = px(BALL); let R = 1.10 * F / BALL.z; let d = (p - s) / R; let r = length(d); if (abs(d.x) < 0.03 && d.y > 0.0) { c *= 0.2; }
    if (r < 1.0) {
        let nn = vec3<f32>(d, -sqrt(1.0 - r * r)); let a = atan2(nn.x, -nn.z) / TAU + u.show.w * 0.16; let b = asin(clamp(nn.y, -1.0, 1.0)) / PI; let row = floor(b * 26.0); let many = max(floor(52.0 * cos((row + 0.5) / 26.0 * PI)), 3.0); let g = vec2<f32>(fract(a) * many, b * 26.0); let id = vec2<f32>(floor(g.x), row); let o = abs(fract(g) - 0.5); let h = hash2(id);
        let facet = smoothstep(0.49, 0.42, max(o.x, o.y)); let flash_ = pow(noise(vec2<f32>(h * 60.0 + u.show.w * 1.8, row)), 9.0) * 14.0; let sky = mix(pal(h * 0.8 + nn.x * 0.3), vec3<f32>(0.8), 0.35);
        c = sky * facet * (0.10 + 0.55 * h * h + flash_ * (0.6 + 1.2 * L.e)) * dim * (0.55 + 0.6 * max(nn.y, -0.3)) + vec3<f32>(0.004);
    }
    c += vec3<f32>(1.0, 0.95, 0.9) * (0.05 * glow(r, 1.4) + 0.02 * glow(r, 5.0)) * dim * (0.4 + L.e);
    for (var k = 0; k < 5; k++) { let f = f32(k); let h = hash2(vec2<f32>(f, floor(t * 3.0 + f * 0.37))); let q = d - 0.8 * vec2<f32>(cos(h * 40.0), sin(h * 17.0)); let w = fract(t * 3.0 + f * 0.37); c += vec3<f32>(1.0, 0.96, 0.9) * (exp(-abs(q.x) * 26.0) * exp(-abs(q.y) * 2.2) + exp(-abs(q.y) * 26.0) * exp(-abs(q.x) * 2.2)) * sin(w * PI) * 0.8 * dim; }
    return c;
}

// ---------------------------------------------------------------- a pop group in front of the big screen
fn group(p: vec2<f32>, bg: vec3<f32>, L: Lit) -> vec3<f32> {
    // the screen is dark behind them, or nobody would see them
    var c = min(bg, vec3<f32>(2.0)) * mix(0.05, 1.0, smoothstep(0.19, 0.34, p.y + 0.10 * smoothstep(0.25, 0.55, abs(p.x)))); let lit1 = L.wash * L.room * 1.2 + vec3<f32>(1.0, 0.95, 0.92) * (1.1 + 1.9 * L.e) * (1.0 - 0.8 * u.show.x) * u.beat.w; let lit2 = L.wash2 * L.room * 1.2 + vec3<f32>(0.92, 0.95, 1.0) * (0.9 + 1.7 * L.e) * (1.0 - 0.8 * u.show.x) * u.beat.w; let back = screen_glow(L.wall) * 2.6 + L.key * 1.8;
    // a walkway out into the crowd, light running along its edge
    let e_ = p * 11.5 / F - vec2<f32>(0.0, BOARDS); if (abs(e_.x) < 3.7 && e_.y < 0.02 && e_.y > -0.75) { c = vec3<f32>(0.004) + (lit1 + lit2) * 0.012 + pal(0.2 + 0.1 * floor(u.show.y / 8.0)) * smoothstep(0.045, 0.0, abs(e_.y + 0.05)) * (0.4 + 1.4 * step(0.6, fract(abs(e_.x) * 0.55 - (u.show.y + u.rave.y) * 0.5))) * (0.4 + L.e); }
    // they change places every eight bars, and one's always in the middle
    let part = (u.show.y + u.rave.y) / 32.0; let i = floor(part); let go_ = smoothstep(0.90, 1.0, fract(part));
    for (var k = 0; k < 5; k++) {
        let f = f32(k); let a = rest(f + i * 2.0, 5.0); let b = rest(f + i * 2.0 + 2.0, 5.0); let place = mix(a, b, go_) - 2.0; let deep = abs(mix(a, b, go_) - 2.0); let row = f32(k % 4);
        let at_ = vec3<f32>(place * 1.22, BOARDS, 11.2 + 0.30 * deep); let m = someone(p, 0, row, step_(4.0, 0.0), at_, 1.40, k == 4, L.zoom); if (m.a < 0.004) { continue; }
        c = c * (1.0 - m.a) + m.r * back + m.g * lit1 + m.b * lit2;
    }
    return c;
}
