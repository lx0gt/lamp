// Through a city, along the sea or out through the dunes at night, whichever the song gets, from the seat beside the driver. A street lamp goes by on every beat, a tunnel begins when the
// song builds up and ends exactly where it drops, slow songs get rain and wipers, and the columns of light on some of the
// towers are the song's own bands. highway.rs drives. Metres: x across (the road is 7.2 to both sides), y up, z ahead.
const EYE: f32 = 1.28;
const S: f32 = 28.0;      // from lamp to lamp, as in highway.rs
const TUBE: vec2<f32> = vec2<f32>(9.6, 6.1);
const SODIUM: vec3<f32> = vec3<f32>(1.0, 0.60, 0.26);
@group(0) @binding(10) var say: texture_2d<f32>;    // what they sing, see sung.rs
struct Ride { way: f32, fast: f32, from_: f32, to: f32, x: f32, wheel: f32, rain: f32, wipe: f32, boost: f32, swing: f32, dial: f32, e: f32, loud: f32, kick: f32, since: f32, build: f32, b: f32, px: f32, on: f32 };
fn ride() -> Ride {
    let a = u.pit[0]; let b = u.pit[1]; let c = u.pit[2]; let e = u.rave.x;
    return Ride(a.x, a.y, a.z, a.w, b.x, b.y, b.z, b.w, c.x, c.y, c.z, e, smoothstep(0.35, 0.70, e), u.beat.x * u.beat.w, u.cam.y, u.road.y, u.show.y + u.rave.y, 1.0 / u.res.y, 0.35 + 0.65 * u.beat.w);
}
fn gel(x: f32) -> vec3<f32> { let c = pal(x); let g = min(c.r, min(c.g, c.b)); let d = c - g * 0.8; return d / max(max(d.r, d.g), max(d.b, 0.06)); }

fn by_sea() -> bool { return u.pit[3].x == 1.0; }
fn in_sand() -> bool { return u.pit[3].x == 2.0; }
const MOON: vec2<f32> = vec2<f32>(-0.36, 0.215);
/// Over the roofs: a haze with the city's light in it, some stars, a very tall tower a long way off, lights that sweep.
fn heaven(q: vec2<f32>, w: Ride) -> vec3<f32> {
    let h = max(q.y, 0.0); let own = gel(0.10); let other = gel(0.55); var c = mix(vec3<f32>(0.018, 0.012, 0.026), vec3<f32>(0.0016, 0.0022, 0.008), smoothstep(0.0, 0.42, h));
    c += mix(own, other, smoothstep(-0.7, 0.7, q.x)) * (0.050 + 0.10 * w.loud) * exp(-h * 6.0) * (0.55 + 0.75 * fbm(q * vec2<f32>(2.2, 6.0) + vec2<f32>(u.res.w * 0.01, 0.0)));
    let g = floor(q * 190.0); c += vec3<f32>(0.75, 0.82, 1.0) * step(select(0.9975, 0.9935, in_sand()), hash2(g)) * smoothstep(select(0.16, 0.03, in_sand()), 0.45, h) * select(0.35, 0.80, in_sand()) * (0.5 + 0.5 * noise(g + u.res.w * 1.5));
    if (by_sea() || in_sand()) {
        // the moon: full over the sea, a thin one over the sand
        let m = q - MOON; let r = length(m); let full = smoothstep(0.0310 + w.px, 0.0310 - w.px, r); let bite = select(0.0, smoothstep(0.0285 - w.px, 0.0285 + w.px, length(m - vec2<f32>(0.0125, 0.0060))), in_sand()); let face = select(0.80 + 0.35 * fbm(m * 46.0 + 3.0), bite, in_sand());
        c = mix(c, vec3<f32>(1.0, 0.93, 0.80) * face, full * select(1.0, 0.98, in_sand()) * select(1.0, step(0.02, bite), in_sand())); c += vec3<f32>(0.75, 0.72, 0.80) * (0.10 * glow(r, 0.045) + 0.035 * exp(-r * 5.0)) * select(1.0, 0.45, in_sand());
    }
    // sweeping lights, once it's loud
    for (var i = 0; i < 4; i++) { let f = f32(i); let at = vec2<f32>(-0.52 + 0.36 * f, 0.02); let a = 0.55 * sin(w.b * 0.3927 + f * 1.9) + 0.12 * (f - 1.5); let d = vec2<f32>(sin(a), cos(a)); let v = q - at; let l = dot(v, d); let o = abs(v.x * d.y - v.y * d.x); if (l > 0.0) { c += gel(0.2 + 0.27 * f) * w.loud * 0.13 * smoothstep(0.012 + 0.05 * l, 0.0, o) * exp(-l * 2.1); } }
    // the tall one: it gets narrower in steps, and its lights climb with the bass
    let t = vec2<f32>(q.x - 0.135, q.y); let y = t.y / 0.47; if (y > 0.0 && y < 1.0) { let wide = 0.030 * (1.0 - floor(y * 9.0) / 10.5) * smoothstep(1.0, 0.86, y) + 0.0012; let i = smoothstep(wide + w.px * 1.5, wide, abs(t.x)); let climb = smoothstep(0.03, 0.0, y - 0.15 - 0.85 * u.now.x * 0.55 * (0.4 + w.loud)); let line = 0.4 + 0.6 * step(0.35, fract(t.x / max(wide, 0.002) * 2.5 + 0.5)); let step_ = smoothstep(0.012, 0.0, abs(fract(y * 9.0) - 0.02) / 9.0); c = mix(c, vec3<f32>(0.010, 0.012, 0.020) + own * (0.05 + 0.75 * climb * line * (0.35 + 0.65 * w.kick)) + vec3<f32>(1.0, 0.9, 0.7) * step_ * 0.35, i); }
    c += vec3<f32>(1.0, 0.08, 0.05) * glow(length(q - vec2<f32>(0.135, 0.475)), 0.0045) * step(0.5, fract(w.b * 0.25)) * 1.2;
    // roofs far away
    let far = q.x * 17.0; let id = floor(far); let k = hash2(vec2<f32>(id, 5.0)); let roof = (0.028 + 0.105 * k * k) * select(1.0, select(0.30, 0.13, by_sea()), in_sand() || by_sea() && q.x < 0.0); if (q.y < roof) { let win = step(0.62, hash2(floor(vec2<f32>(far * 7.0, q.y * 210.0)) + 3.0)); c = vec3<f32>(0.007, 0.007, 0.013) + own * 0.012 + vec3<f32>(1.0, 0.75, 0.45) * win * 0.085 * step(0.12, fract(far)); }
    return c;
}
/// What goes up over the roofs when it drops.
fn fire(q: vec2<f32>, w: Ride) -> vec3<f32> {
    var c = vec3<f32>(0.0); if (w.since > 5.0) { return c; }
    for (var i = 0; i < 6; i++) { let f = f32(i); let t = w.since - 0.18 - 0.42 * f; if (t < 0.0 || t > 2.2) { continue; } let h = hash2(vec2<f32>(f, floor(u.show.x + 7.0))); let v = q - vec2<f32>(0.46 * sin(f * 2.4 + 0.7), 0.30 + 0.10 * h); let r = length(v + vec2<f32>(0.0, 0.05 * t * t)); let a = atan2(v.x, v.y + 0.05 * t * t) / TAU * 26.0; let big = (0.13 + 0.06 * h) * (1.0 - exp(-3.2 * t)); let ray = smoothstep(0.42, 0.10, abs(fract(a) - 0.5)); let own = mix(gel(0.2 + 0.31 * f), vec3<f32>(1.0, 0.9, 0.75), 0.25);
        c += own * ray * smoothstep(0.030, 0.0, abs(r - big * (0.86 + 0.14 * hash2(vec2<f32>(floor(a), f))))) * exp(-t * 1.9) * 1.7 + own * exp(-r * 13.0) * exp(-t * 5.0) * 0.9; }
    return c;
}
/// The houses along the road: a wall or a front of one of them. w: how far, or -1.
fn houses(ro: vec3<f32>, q: vec2<f32>, w: Ride) -> vec4<f32> {
    let s = select(-1.0, 1.0, q.x > 0.0); let dx = abs(q.x); if (dx < 1e-3) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); } let ox = ro.x * s;
    for (var row = 0; row < 2; row++) {
        let r = f32(row); let near = 19.0 + 30.0 * r; let long = 32.0 + 9.0 * r; let z0 = (near - ox) / dx; let k0 = floor((z0 + w.way + ro.z) / long);
        for (var i = 0; i < 4; i++) {
            let k = k0 + f32(i); let seed = vec2<f32>(rest(k, 4096.0) + 17.0 * r, 3.0 + s + 11.0 * r); let h = hash2(seed); let h2 = hash2(seed + 41.0); let h3 = hash2(seed + 83.0);
            let x0 = near + 7.0 * h2; let x1 = x0 + 13.0 + 8.0 * h3; let a = k * long + 1.5 + 5.0 * h3 - w.way - ro.z; let b = (k + 1.0) * long - 2.0 - 4.0 * h - w.way - ro.z; let high = 9.0 + 16.0 * r + (52.0 + 46.0 * r) * h * h;
            let tx = (x0 - ox) / dx; let t0 = max(tx, a); let t1 = min((x1 - ox) / dx, b); if (t0 >= t1 || t0 <= 0.5) { continue; } let y = ro.y + q.y * t0; if (y > high || y < -0.5) { continue; }
            let side = tx > a; let along = select(dx * t0 + ox - x0, t0 - a, side); let wide = select(x1 - x0, b - a, side);
            let own = gel(0.1 + 0.7 * h2); var c = vec3<f32>(0.0075, 0.008, 0.0125) * (1.0 + 0.8 * f32(side)) + SODIUM * 0.040 * exp(-y * 0.16);
            // windows: some of them lit, warm or cold; far away only what's left of them
            let cell = vec2<f32>(1.9, 3.3); let g = vec2<f32>(along, y) / cell; let id = floor(g); let o = abs(fract(g) - 0.5); let foot = t0 * w.px * 1.6 / cell.x; let lit = hash2(id + seed * 7.0); let much = 0.30 + 0.25 * h3; let on = step(1.0 - much, lit); let warm = mix(vec3<f32>(1.0, 0.70, 0.38), vec3<f32>(0.62, 0.80, 1.0), step(0.72, hash2(id.yx + seed)));
            let pane = smoothstep(0.42, 0.42 - 0.10 - foot * 0.5, o.x) * smoothstep(0.38, 0.28 - foot * 0.5, o.y); c += mix(warm * on * pane * (0.35 + 0.65 * fract(lit * 77.0)), vec3<f32>(0.85, 0.70, 0.52) * much * 0.42, smoothstep(0.30, 1.1, foot)) * 0.26 * smoothstep(1.5, 4.0, y);
            if (h2 > 0.62) {
                // a front of light: each column as high as its band is loud
                let n = floor(wide / 2.3); let col = floor(along / wide * n); let up = y / high; let loud = clamp(band(fract(col * 0.618 + h)) * (0.35 + 0.60 * w.loud) + 0.05, 0.0, 1.0); let bar = smoothstep(0.46, 0.36, abs(fract(along / wide * n) - 0.5)); let rows = 0.55 + 0.45 * step(0.3, fract(y / 1.3)); c += mix(own, gel(0.6 + 0.3 * h2), up) * bar * mix(rows, 0.8, smoothstep(0.3, 1.0, foot)) * smoothstep(0.03, -0.03, up - loud) * 0.75 * smoothstep(3.0, 6.0, y);
            } else if (h3 > 0.45) {
                // or its edges, in a tube of light, brighter on the kick
                let d = min(min(along, wide - along), high - y); c += own * (smoothstep(0.35 + foot, 0.05, d) * 1.6 + 0.16 * exp(-d * 0.9)) * (0.35 + 0.30 * w.loud + 0.85 * w.kick * (0.3 + w.loud));
            }
            let haze = 1.0 - exp(-t0 * 0.0042); return vec4<f32>(mix(c, mix(gel(0.10), gel(0.55), smoothstep(-0.7, 0.7, q.x)) * 0.05 + vec3<f32>(0.008, 0.006, 0.012), haze), t0);
        }
    }
    return vec4<f32>(0.0, 0.0, 0.0, -1.0);
}
/// Dunes: four rows of them, each a wall along the road with sand on it up to the ridge.
fn ridge(l: f32, f: f32, s: f32) -> f32 { let a = noise(vec2<f32>(l, f * 9.0 + s)); let b = abs(noise(vec2<f32>(l * 2.3 + 5.0, f * 3.0 + s)) - 0.5) * 2.0; return 0.6 + 2.6 * f + (4.2 + 7.5 * f) * a * a * 1.6 + (1.6 + 2.4 * f) * (1.0 - b); }
fn dunes(ro: vec3<f32>, q: vec2<f32>, w: Ride) -> vec4<f32> {
    let s = select(-1.0, 1.0, q.x > 0.0); let dx = max(abs(q.x), 1e-4);
    for (var i = 0; i < 4; i++) {
        let f = f32(i); let t = (14.5 + 12.0 * f + 10.0 * f * f - ro.x * s) / dx; if (t > 1400.0) { break; } let y = ro.y + q.y * t; if (y < -0.4) { continue; }
        let long = 0.016 / (1.0 + 0.55 * f); let l = (t + w.way + ro.z) * long + 31.0 * f; let h = ridge(l, f, s); if (y > h) { continue; }
        // one side of a ridge has the moon on it, the other hasn't; the wind has drawn lines on both
        let lean = (ridge(l + 0.03, f, s) - h) / 0.03 * long; let lit = smoothstep(-0.16, 0.22, lean * -s); let down = h - y; let line = 0.86 + 0.28 * noise(vec2<f32>((t + w.way + ro.z) * 0.9, y * 5.0 + 2.0 * noise(vec2<f32>(l * 40.0, 1.0)))) * smoothstep(160.0, 20.0, t);
        let near = exp(-f * 1.5); let along = (fract((t + w.way + ro.z) / S + 0.5) - 0.5) * S; var c = vec3<f32>(0.036, 0.029, 0.026) * (0.22 + 1.25 * lit) * line * (0.55 + 0.45 * exp(-down * 0.25)) + vec3<f32>(0.075, 0.062, 0.055) * lit * smoothstep(0.35 + t * w.px * 1.5, 0.0, down);
        c += mix(SODIUM, gel(0.12), 0.3) * 0.085 * near * exp(-y * 0.30) * (0.35 + 0.65 * exp(-along * along / 60.0)) * line * w.on; c += gel(0.12) * 0.05 * near * w.kick * w.loud;
        return vec4<f32>(mix(c, mix(gel(0.10), gel(0.55), smoothstep(-0.7, 0.7, q.x)) * 0.030 + vec3<f32>(0.012, 0.009, 0.013), 1.0 - exp(-t * 0.0026)), t);
    }
    return vec4<f32>(0.0, 0.0, 0.0, -1.0);
}
/// The sea on the left, lower than the road: the moon and the city lie on it in pieces.
fn water(ro: vec3<f32>, q: vec2<f32>, w: Ride) -> vec4<f32> {
    if (q.y > -1e-4 || q.x > 0.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); } let t = (ro.y + 2.4) / -q.y; let x = ro.x + q.x * t; if (x > -9.0) { return vec4<f32>(0.0, 0.0, 0.0, -1.0); }
    let along = t + w.way + ro.z; let far = smoothstep(20.0, 500.0, t); let a = noise(vec2<f32>(x * 0.42 + u.res.w * 0.5, along * 0.16 - u.res.w * 0.35)); let b = noise(vec2<f32>(x * 1.5 - u.res.w * 0.8, along * 0.55 + u.res.w * 0.6)); let wave = mix(a * 0.6 + b * 0.4, 0.5, far * 0.6);
    let m = vec2<f32>(q.x + (wave - 0.5) * 0.10, -q.y); var c = vec3<f32>(0.0035, 0.006, 0.012) + mix(gel(0.10), gel(0.55), smoothstep(-0.7, 0.0, q.x)) * (0.055 + 0.07 * w.loud) * exp(-m.y * 6.0) * (0.25 + 1.5 * wave * wave) + vec3<f32>(0.030, 0.036, 0.052) * smoothstep(0.56, 0.80, wave) * (1.0 - 0.6 * far);
    let path = (q.x - MOON.x) / (0.034 + 0.45 * m.y); let glint = smoothstep(0.56 - 0.10 * far, 0.80, a * 0.5 + b * 0.5 + 0.10 * noise(vec2<f32>(x * 5.0, along * 2.0 + u.res.w * 2.0))); c += vec3<f32>(1.0, 0.93, 0.80) * exp(-path * path) * (0.045 + 0.80 * glint + 0.16 * far);
    // surf along the stones
    let edge = -24.0 - x - 3.0 * noise(vec2<f32>(along * 0.12, u.res.w * 0.35)); c += vec3<f32>(0.10, 0.11, 0.13) * smoothstep(2.6, 0.2, abs(edge - 0.8)) * (0.3 + 0.9 * b) * exp(-t * 0.006);
    return vec4<f32>(c, t);
}
fn beside(ro: vec3<f32>, q: vec2<f32>, w: Ride) -> vec4<f32> { if (in_sand()) { return dunes(ro, q, w); } if (by_sea() && q.x < 0.0) { return water(ro, q, w); } return houses(ro, q, w); }
/// Palms, halfway between the lamps, so one goes by on every other half of a beat. Somebody has wound lights round them.
fn palms(c0: vec3<f32>, ro: vec3<f32>, q: vec2<f32>, w: Ride, far: f32) -> vec3<f32> {
    var c = c0; let k0 = floor(w.way / S + 0.5);
    for (var i = 6; i >= 0; i--) {
        let k = k0 + f32(i); let z = (k + 0.5) * S - w.way; if (z < 1.2 || z > w.from_ && w.to > 0.0) { continue; }
        for (var j = 0; j < 2; j++) {
            let sx = select(-1.0, 1.0, j == 1); let h = hash2(vec2<f32>(rest(k, 4096.0), 7.0 + sx)); let o = vec2<f32>((q.x * z + ro.x) * sx - select(11.6 + 0.8 * h, 9.7, by_sea() && j == 0), EYE + q.y * z); let tall = 6.2 + 2.6 * h; if (o.y < 0.0 || o.y > tall + 2.4 || abs(o.x) > 3.4) { continue; }
            let foot = z * w.px; let k_ = o.y / tall; let mid = (h - 0.5) * 1.6 * k_ * k_; let thick = 0.19 - 0.07 * k_ + 0.05 * exp(-o.y * 2.0); let trunk = smoothstep(thick + foot, thick - foot, abs(o.x - mid)) * step(o.y, tall);
            let v = o - vec2<f32>((h - 0.5) * 1.6, tall); let r = length(v); let turn = atan2(v.x, v.y + 0.30 * r * r - 0.10 * r) / TAU * 17.0 + h * 5.0; let off = abs(fract(turn) - 0.5) / 17.0 * TAU * r; let long = 2.6 + 0.7 * hash2(vec2<f32>(floor(turn), h)); let leaf = 0.20 * smoothstep(0.0, 0.5, r) * smoothstep(long, 1.0, r) * (0.40 + 0.60 * smoothstep(0.0, 0.5, fract(r * 5.0 - off * 5.0))); let crown = smoothstep(leaf + foot, leaf - foot * 0.5, off) * step(r, long) * smoothstep(-2.4, -1.6, v.y - abs(v.x) * 0.25);
            let sod = mix(SODIUM, gel(0.12), 0.3); c = mix(c, vec3<f32>(0.007, 0.009, 0.006) + sod * 0.030 * (0.4 + 0.6 * k_) * w.on + gel(0.12) * 0.02 * w.kick, max(trunk, crown) * 0.98);
            // round and round, up to where the leaves begin; they run upwards with the song
            let coil = fract(o.y * 2.6 + (o.x - mid) * 1.1); let bead = smoothstep(0.30 + foot * 3.0, 0.10, abs(coil - 0.5)) * mix(smoothstep(0.42, 0.20, abs(fract((o.x - mid) * 9.0) - 0.5)), 0.6, smoothstep(0.02, 0.07, foot)); let run = 0.45 + 0.35 * w.kick + 0.9 * exp(-6.0 * fract(k_ * 0.8 - (w.b) * 0.5)) * (0.25 + w.loud); let own = mix(vec3<f32>(1.0, 0.72, 0.36), gel(0.12 + 0.43 * step(0.5, fract(k * 0.5))), 0.35 + 0.45 * w.loud);
            c += own * (trunk * bead * step(k_, 0.93) * 0.85 + 0.035 * exp(-max(abs(o.x - mid) - thick, 0.0) * 2.6) * step(k_, 0.98)) * run * w.on / (1.0 + z * 0.012);
        }
    }
    return c;
}
/// The lamps over the road, and how they smear while the shutter is open. `tall`: stretched, for the wet road.
fn lamps(ro: vec3<f32>, q: vec2<f32>, w: Ride, tall: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0); let k0 = floor((w.way + ro.z) / S) + 1.0; let own = mix(SODIUM, gel(0.12), 0.30 + 0.25 * w.loud);
    for (var i = 0; i < 9; i++) {
        let z = (k0 + f32(i)) * S - w.way - ro.z; if (z < 0.4 || z > w.from_ && z < w.to) { continue; } let z2 = z + w.fast * (0.010 + 0.020 * w.boost);
        for (var j = 0; j < 2; j++) { let x = select(-6.9, 6.9, j == 1); let a = vec2<f32>(x - ro.x, 8.7 - ro.y) / z; let b = vec2<f32>(x - ro.x, 8.7 - ro.y) / z2; let d = b - a; let t = clamp(dot(q - a, d) / max(dot(d, d), 1e-7), 0.0, 1.0); var v = q - a - d * t; v.y /= tall; let r = length(v); let size = 0.26 / z + w.px * 0.8;
            c += own * (smoothstep(size * 1.3, size * 0.4, r) * 5.0 + 0.055 * glow(r, 0.55 / z + 0.004) + 0.8 * glow(r, size)) * exp(-z * 0.004) * w.on; }
    }
    return c;
}
/// A rectangle's inside, soft by about a pixel.
fn box_in(q: vec2<f32>, at: vec2<f32>, half: vec2<f32>, soft: f32) -> f32 { let d = abs(q - at) - half; return smoothstep(soft, -soft, max(d.x, d.y)); }
/// Everybody else: red lights ahead, white ones coming.
fn traffic(c0: vec3<f32>, ro: vec3<f32>, q: vec2<f32>, w: Ride, inside: bool) -> vec3<f32> {
    var c = c0;
    for (var i = 5; i >= 0; i--) {
        let f = f32(i); let z = 9.0 + 185.0 * fract(hash2(vec2<f32>(f, 9.0)) * 0.12 + f / 6.0 - w.way * 0.34 / 185.0); let x = select(-1.8, -5.4, i % 2 == 0) - ro.x; let at = vec2<f32>(x, 0.78 - ro.y) / z; let s = w.px + 0.02 / z; let body = max(box_in(q, at, vec2<f32>(0.92, 0.46) / z, s), box_in(q, at + vec2<f32>(0.0, 0.62 / z), vec2<f32>(0.70, 0.30) / z, s));
        c = mix(c, vec3<f32>(0.006, 0.005, 0.008) + gel(0.3) * 0.010, body * 0.96); for (var j = 0; j < 2; j++) { let l = at + vec2<f32>(select(-0.70, 0.70, j == 1), 0.10) / z; let v = (q - l) * vec2<f32>(0.62, 1.0); let r = length(v); c += vec3<f32>(1.0, 0.055, 0.030) * (smoothstep(0.13 / z + w.px, 0.05 / z, r) * 2.2 + 0.30 * glow(r, 0.16 / z + 0.0015)) * smoothstep(190.0, 130.0, z); }
        // and red on the wet road under them
        let m = vec2<f32>(x, -0.88 - ro.y) / z; c += vec3<f32>(1.0, 0.05, 0.03) * exp(-abs(q.x - m.x) * z * 0.9) * exp(-abs(q.y - m.y) * z * 1.1) * 0.10 * (0.4 + w.rain) * step(q.y, -ro.y / z);
    }
    if (inside || by_sea()) { return c; }
    for (var i = 0; i < 7; i++) {
        let f = f32(i); let z = 3.0 + 262.0 * fract(f / 7.0 + hash2(vec2<f32>(f, 4.0)) * 0.10 - w.way * 1.85 / 262.0); let x = select(-13.2, -17.0, i % 2 == 0) - ro.x; let at = vec2<f32>(x, 0.70 - ro.y) / z; if (z > w.from_ && w.to > 0.0) { continue; }
        for (var j = 0; j < 2; j++) { let r = length(q - at - vec2<f32>(select(-0.68, 0.68, j == 1), 0.0) / z); c += vec3<f32>(0.92, 0.96, 1.0) * (smoothstep(0.17 / z + w.px, 0.05 / z, r) * 4.0 + 0.45 * glow(r, 0.28 / z + 0.0015)) * smoothstep(265.0, 180.0, z); }
    }
    return c;
}
/// In the tunnel: tiles, a strip of light on both sides, and rings that come faster and faster.
fn tube(p: vec3<f32>, z: f32, w: Ride) -> vec3<f32> {
    let along = p.z + w.way; let up = p.y / TUBE.y; let wall = step(TUBE.x - 0.02, abs(p.x)); let round_ = select(p.x, p.y, wall > 0.5);
    let a = gel(0.12); let b = gel(0.55); let id = floor(along / 14.0); let ring = abs(fract(along / 14.0) - 0.5) * 14.0; let turn = 0.5 + 0.5 * sin(id * 0.9 - w.b * TAU * 0.5); let lit = (0.10 + 0.55 * turn) * (0.45 + 0.75 * w.kick) + 1.1 * w.build * step(0.5, fract(id * 0.5 + floor(w.b * select(1.0, 2.0, w.build > 0.6)) * 0.5));
    let tile = 0.75 + 0.25 * step(0.04, fract(along / 2.4)) * step(0.06, fract(round_ / 1.2)); var c = vec3<f32>(0.016, 0.017, 0.022) * tile * (0.6 + 0.7 * up);
    let own = mix(a, b, step(0.5, fract(id * 0.5))); let soft = 0.10 + z * w.px * 2.0; c += own * lit * (smoothstep(0.20 + soft, 0.12, ring) * 2.3 + 0.34 * exp(-ring * 0.55));
    let strip = abs(p.y - 4.7) * wall + 9.0 * (1.0 - wall); c += mix(vec3<f32>(1.0, 0.85, 0.62), a, 0.35) * (smoothstep(0.16 + soft, 0.06, strip) * (0.5 + 0.5 * step(0.18, fract(along / 7.0))) * 1.5 + 0.16 * exp(-strip * 1.3)) * w.on;
    return c * exp(-z * 0.0055);
}
/// The road and what lies on it, `z` metres ahead.
fn road(ro: vec3<f32>, q: vec2<f32>, z: f32, w: Ride, inside: bool) -> vec3<f32> {
    let x = ro.x + q.x * z; let along = z + w.way + ro.z; let foot = z * w.px * 2.0; let grit = noise(vec2<f32>(x * 9.0, along * 2.0)); let worn = 0.8 + 0.35 * fbm(vec2<f32>(x * 0.8, along * 0.05)); var a = vec3<f32>(0.050, 0.050, 0.056) * worn * (0.85 + 0.3 * grit * smoothstep(0.4, 0.0, foot));
    let far = z * z * w.px / EYE; let dash = smoothstep(0.5 + far * 0.6, 0.5 - far * 0.6 - 0.02, abs(fract(along / 12.0) - 0.5) * 3.0); for (var k = -1; k < 2; k++) { a = mix(a, vec3<f32>(0.62), dash * smoothstep(0.075 + foot, 0.05, abs(x - 3.6 * f32(k))) * 0.8 * min(1.0, 0.09 / (foot + 0.03))); }
    a = mix(a, vec3<f32>(0.62, 0.45, 0.12), smoothstep(0.09 + foot, 0.05, abs(abs(x) - 7.2)) * 0.8 * min(1.0, 0.12 / (foot + 0.03))); if (abs(x) > 9.4 && !inside) { a = vec3<f32>(0.036, 0.034, 0.033) * worn; }
    if (in_sand()) { let t = u.res.w; let blown = noise(vec2<f32>(x * 0.45 - t * 1.6, along * 0.05 + 3.0)) * noise(vec2<f32>(x * 1.6 - t * 3.4, along * 0.22)); a = mix(a, vec3<f32>(0.21, 0.165, 0.12), clamp(smoothstep(0.22, 0.55, blown) * 0.55 + smoothstep(5.8, 9.0, abs(x) + 1.4 * noise(vec2<f32>(along * 0.13, 4.0))) * 0.8, 0.0, 0.9)); }
    // light: from the lamps, and from this car
    let l = (fract(along / S + 0.5) - 0.5) * S; var light = vec3<f32>(0.10) * (gel(0.1) * 0.25 + 0.10); if (!inside) { for (var j = 0; j < 2; j++) { let d = x - select(-5.8, 5.8, j == 1); light += mix(SODIUM, gel(0.12), 0.3) * 1.25 * exp(-(d * d) / 26.0 - l * l / 46.0) * w.on; } } else { let id = floor(along / 14.0); let ring = abs(fract(along / 14.0) - 0.5) * 14.0; light += mix(gel(0.12), gel(0.55), step(0.5, fract(id * 0.5))) * 0.55 * exp(-ring * 0.35) * (0.4 + 0.7 * w.kick + w.build) + vec3<f32>(1.0, 0.85, 0.62) * 0.10; }
    let own = x - w.x; light += vec3<f32>(0.95, 0.97, 1.0) * 1.5 * exp(-own * own / (2.2 + z * z * 0.020)) * smoothstep(2.5, 9.0, z) * 60.0 / (z * z + 120.0) * w.on; return a * light * exp(-z * 0.0035);
}
/// Water on the windscreen: which way each drop bends what's behind it, and how much of one there is.
fn drops(p: vec2<f32>, w: Ride) -> vec3<f32> {
    if (w.rain < 0.02) { return vec3<f32>(0.0); }
    // two wipers, side by side, there and back in four beats of a slow song
    var dry = 1.0; for (var j = 0; j < 2; j++) { let v = p - vec2<f32>(select(-0.292, 0.068, j == 1) * u.res.z, -0.40); let r = length(v); let a = atan2(v.y, v.x) / PI; let k = clamp((0.93 - a) / 0.80, 0.0, 1.0); if (r < 0.405 * u.res.z && a > 0.05 && a < 0.96) { let c = acos(1.0 - 2.0 * k) / TAU; dry = min(dry, min(fract(w.wipe - c), fract(w.wipe + c))); } }
    let wet = smoothstep(0.02, 0.62, dry) * w.rain; var o = vec3<f32>(0.0);
    for (var i = 0; i < 2; i++) { let f = f32(i); let g = p * (24.0 + 23.0 * f) + vec2<f32>(3.7 * f, 0.10 * u.res.w * (1.0 - f)); let id = floor(g); let h = hash2(id + 7.0 * f); let h2 = hash2(id.yx + 3.0); let v = fract(g) - 0.5 - (vec2<f32>(h, h2) - 0.5) * 0.5; let r = 0.10 + 0.22 * h2 * h2; let d = length(v * vec2<f32>(1.0, 0.85)); if (hash2(id + 31.0) < wet * 0.75 && d < r) { let n = v / r; o = vec3<f32>(n * dot(n, n), smoothstep(r, r * 0.7, d)); } }
    return o;
}
/// The arm of a wiper across the picture.
fn arms(p: vec2<f32>, w: Ride) -> f32 { if (w.rain < 0.1) { return 0.0; } var m = 0.0; let th = (0.93 - 0.80 * (0.5 - 0.5 * cos(w.wipe * TAU))) * PI; for (var j = 0; j < 2; j++) { let v = p - vec2<f32>(select(-0.292, 0.068, j == 1) * u.res.z, -0.40); let d = vec2<f32>(cos(th), sin(th)); let l = clamp(dot(v, d), 0.0, 0.393 * u.res.z); m = max(m, smoothstep(0.0062 + w.px, 0.0040, length(v - d * l) - 0.002 * step(l, 0.35))); } return m; }

/// Inside the car: the dashboard, the wheel, a screen with the song on it, the mirror and what hangs there.
fn cabin(c0: vec3<f32>, p: vec2<f32>, w: Ride) -> vec3<f32> {
    var c = c0; let passing = exp(-pow((fract((w.way) / S + 0.12) - 0.5) / 0.16, 2.0)) * select(1.0, 0.0, w.from_ < 0.0 && w.to > 0.0); let warm = mix(SODIUM, gel(0.12), 0.3) * passing * w.on; let ring = mix(gel(0.12), gel(0.55), step(0.5, fract(floor(w.way / 14.0) * 0.5))) * step(w.from_, 0.0) * step(0.0, w.to) * (0.3 + 0.7 * w.kick);
    let bounce = warm * 0.75 + ring * 0.55 + vec3<f32>(1.0, 0.95, 0.9) * exp(-w.since * 3.5) * 0.8 + gel(0.1) * 0.10; let px = w.px * 1.2;
    // the bonnet, with the lamps sliding over it
    let hood = -0.262 - 0.55 * (p.x + 0.04) * (p.x + 0.04); if (p.y < hood) { let k = (hood - p.y) / 0.09; let slide = fract(w.way / S); let shine = exp(-pow((k - 1.15 + slide * 1.3) / 0.16, 2.0)) * exp(-pow((abs(p.x + 0.04) - 0.30 + 0.12 * k) / 0.10, 2.0)); c = mix(c, vec3<f32>(0.005, 0.005, 0.008) + c0 * 0.10 + mix(SODIUM, gel(0.12), 0.35) * shine * 0.55 * w.on * select(1.0, 0.0, w.from_ < 0.0 && w.to > 0.0) + ring * 0.05 + smoothstep(0.10, 0.0, k) * bounce * 0.18, smoothstep(0.0, px, hood - p.y)); }
    let wipe = arms(p, w); c = mix(c, vec3<f32>(0.004), wipe);
    // the hook, thrown onto the windscreen from below
    if (u.say.x > 0.004) { let in_ = exp(-u.say.y * 9.0); var h = (p - vec2<f32>(0.02, -0.135 - 0.05 * in_)) / (0.94 + 0.03 * w.kick); h.x *= 1.0 + 0.9 * h.y; let at = vec2<f32>(h.x / 0.44 + 0.5, 0.5 - h.y / 0.206); if (at.x > 0.0 && at.x < 1.0 && at.y > 0.0 && at.y < 1.0) { let k = (textureSampleLevel(say, smp, at, 0.0).r - 0.502) * 0.2677; let line = 0.80 + 0.20 * step(0.5, fract(p.y / (w.px * 4.0))); let own = mix(gel(0.12 + 0.17 * u.say.z), vec3<f32>(1.0), 0.35); c = c * (1.0 - 0.55 * smoothstep(-0.05, 0.0, k) * u.say.x) + own * (smoothstep(-0.014, 0.014, k) * line * (0.95 + 0.4 * w.kick) + 0.16 * exp(min(k, 0.0) * 26.0)) * u.say.x * (1.0 - 0.7 * in_); } }
    let top = -0.338 + 0.016 * cos(p.x * 2.6) + 0.022 * smoothstep(0.20, 0.0, abs(p.x + 0.45) - 0.10); let d = top - p.y; if (d > -px) {
        let grain = 0.8 + 0.4 * noise(p * 420.0); var i = vec3<f32>(0.0045, 0.0042, 0.0050) * grain + bounce * 0.055 * exp(-d * 30.0) * grain + bounce * 0.012;
        // the dials: how fast, and the song's three
        let g = p - vec2<f32>(-0.45, -0.405); let r = length(g); let a = atan2(g.x, g.y); let own = gel(0.12); if (r < 0.085) { let turn = -2.1 + 4.2 * w.dial; i += own * (smoothstep(0.0030 + px, 0.0010, abs(r - 0.074)) * 0.45 + step(abs(a), 2.12) * smoothstep(0.006, 0.003, abs(r - 0.064)) * step(0.35, fract(a * 5.0)) * 0.35 + step(abs(a), 2.12) * step(a, turn) * smoothstep(0.012, 0.006, abs(r - 0.064)) * 0.40); let n = vec2<f32>(sin(turn), cos(turn)); let l = clamp(dot(g, n), 0.0, 0.060); i += vec3<f32>(1.0, 0.16, 0.08) * smoothstep(0.0028 + px, 0.0010, length(g - n * l)) * 1.5; }
        // the screen in the middle: the cover, and its bands
        let m = p - vec2<f32>(0.13, -0.425); let half = vec2<f32>(0.128, 0.058); let e = abs(m) - half; if (max(e.x, e.y) < 0.0) { let at = (m + half) / (2.0 * half.y); if (at.x < 1.0) { i = cover(vec2<f32>(at.x, 1.0 - at.y), 1.0) * 0.55; } else { let x = (at.x - 1.0) / (half.x / half.y - 1.0); let k = floor(x * 10.0); let up = clamp(band((k + 0.5) / 10.0), 0.0, 1.2) * 0.75; i = vec3<f32>(0.004, 0.005, 0.008) + mix(gel(0.12), gel(0.55), x) * step(0.22, fract(x * 10.0)) * step(at.y - 0.10, up) * step(0.10, at.y) * 0.75; } } else { i += gel(0.12) * 0.030 * exp(-max(max(e.x, e.y), 0.0) * 40.0) * (0.6 + 0.6 * w.kick); }
        c = mix(c, i, smoothstep(-px, px, d));
    }
    // the wheel
    let v = rot(-w.wheel * 5.0) * (p - vec2<f32>(-0.45, -0.520)); let r = length(v * vec2<f32>(1.0, 1.10)); let rim = abs(r - 0.205) - 0.0135; let spoke = max(abs(v.y + 0.010) - 0.016, abs(r - 0.10) - 0.10); let hub = r - 0.060; let q = min(rim, min(spoke, hub)); if (q < px) { let lit = smoothstep(0.35, 1.0, v.y / max(r, 0.01)); let tube_ = sqrt(max(1.0 - pow(rim / 0.0135 + 1.0 - 1.0, 2.0), 0.0)); c = mix(c, vec3<f32>(0.006, 0.0055, 0.006) + bounce * lit * 0.22 * tube_ * step(rim, 0.0), smoothstep(px, -px, q)); }
    // the mirror: what's behind, red with their own lights, and the lamps going away
    let mm = p - vec2<f32>(0.055, 0.415); let me = length(max(abs(mm) - vec2<f32>(0.105, 0.016), vec2<f32>(0.0))) - 0.016; if (me < px) { var i = vec3<f32>(0.006) + bounce * 0.05; if (me < -0.0045) { let z = 18.0; i = vec3<f32>(0.010, 0.008, 0.014) + gel(0.55) * 0.05 * exp(-abs(mm.y + 0.004) * 60.0); for (var k = 0; k < 5; k++) { let zz = (f32(k) + fract(w.way / S)) * S + 4.0; for (var s_ = -1.0; s_ < 2.0; s_ += 2.0) { let l = length(mm - vec2<f32>(s_ * 1.5, 0.95) / zz * 0.9 * vec2<f32>(1.0, 0.35)); i += mix(SODIUM, gel(0.12), 0.3) * (smoothstep(0.0035, 0.001, l) + 0.15 * glow(l, 0.006)) * w.on; } } } c = mix(c, i, smoothstep(px, -px, me)); }
    let hang = vec2<f32>(0.055, 0.386); let dir = vec2<f32>(sin(w.swing), -cos(w.swing)); let h = p - hang; let l = clamp(dot(h, dir), 0.0, 0.085); c = mix(c, vec3<f32>(0.010) + bounce * 0.10, smoothstep(0.0012 + px, 0.0004, length(h - dir * l)) * 0.9); let tag = rot(-w.swing) * (h - dir * 0.112); let shape_ = max(abs(tag.x) * 0.95 + abs(tag.y) * 0.62 - 0.020, abs(tag.y) - 0.027); c = mix(c, gel(0.12) * (0.05 + 0.25 * w.kick) + bounce * 0.35 + vec3<f32>(0.01), smoothstep(px, -px, shape_)); c += gel(0.12) * 0.05 * (0.3 + w.kick) * exp(-max(shape_, 0.0) * 60.0);
    // the pillars, and the roof's edge
    let pil = u.res.z * 0.5 - 0.075 - (0.5 - p.y) * 0.10 + 0.05; let po = max(-(p.x) - pil, p.x - pil); let roof = p.y - 0.468 + 0.05 * p.x * p.x; let dark = max(smoothstep(-px * 2.0, px * 2.0, po), smoothstep(-px * 2.0, px * 2.0, roof)); return mix(c, vec3<f32>(0.0035) + bounce * 0.012, dark);
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let w = ride(); let hit = exp(-w.since * 4.0) * w.boost; let t = u.res.w;
    // it's never quite still in a car
    var p = p0 + vec2<f32>(noise(vec2<f32>(t * 7.0, 2.0)) - 0.5, noise(vec2<f32>(t * 9.0, 5.0)) - 0.5) * (0.0022 + 0.010 * hit) + vec2<f32>(0.0, -0.003 * w.kick * w.loud);
    let wet = drops(p, w); let lens = 0.86 - 0.17 * w.boost; var q = (p + wet.xy * wet.z * -0.075 - vec2<f32>(-w.wheel * 0.35, 0.050)) / lens; q = rot(w.wheel * 0.25) * q;
    let ro = vec3<f32>(w.x, EYE, 0.0); let up = q.y > 0.0; let inside = w.from_ < 0.0 && w.to > 0.0;
    // how far until the road, or a wall of the tunnel if there were one all the way
    let flat_ = select(EYE / max(-q.y, 1e-4), 1e5, up); let wall = select(-TUBE.x - ro.x, TUBE.x - ro.x, q.x > 0.0) / select(min(q.x, -1e-4), max(q.x, 1e-4), q.x > 0.0); let lid = select(1e5, (TUBE.y - EYE) / max(q.y, 1e-4), up); let z = min(min(flat_, wall), lid);
    var c = vec3<f32>(0.0); var open = true;
    if (w.to > 0.0 && z > w.from_ && z < w.to) {
        open = false; if (z == flat_) { c = road(ro, q, z, w, true); let m = vec2<f32>(q.x, -q.y); let zz = min(wall, (TUBE.y + EYE) / max(m.y, 1e-4)); if (zz < w.to) { c += tube(vec3<f32>(ro.x + q.x * zz, clamp(m.y * zz - EYE, 0.0, TUBE.y), zz), zz, w) * (0.10 + 0.30 * smoothstep(0.35, 0.0, -q.y)); } } else { c = tube(vec3<f32>(ro.x + q.x * z, EYE + q.y * z, z), z, w); }
    } else {
        let h = beside(ro, q, w); let far = select(1e5, h.w, h.w > 0.0); c = select(heaven(q, w) + fire(q, w), h.rgb, h.w > 0.0);
        let ashore = !by_sea() || ro.x + q.x * flat_ > -9.0;
        if (flat_ < far && ashore) {
            c = road(ro, q, flat_, w, false);
            // wet, or worn smooth: the city upside down
            let zz = flat_ + w.way; let n = (vec2<f32>(noise(vec2<f32>((ro.x + q.x * flat_) * 2.2, zz * 0.9)), noise(vec2<f32>((ro.x + q.x * flat_) * 1.4 + 9.0, zz * 0.35))) - 0.5) * vec2<f32>(0.05, 0.11) * smoothstep(90.0, 5.0, flat_); let grain = vec2<f32>(hash2(uv * u.res.xy + fract(t) * 37.0), hash2(uv.yx * u.res.yx + fract(t) * 53.0)) - 0.5; let m = vec2<f32>(q.x, -q.y) + n * (0.4 + 0.6 * w.rain) + grain * vec2<f32>(0.020, 0.10) * (1.0 - 0.8 * w.rain) * smoothstep(0.0, 0.12, -q.y); let at = vec3<f32>(ro.x + q.x * flat_, 0.0, flat_); let away = min(1.0, pow(1.0 - clamp(-q.y * 0.9, 0.0, 1.0), 5.0)); let much = (0.10 + 0.55 * away) * (0.45 + 0.75 * w.rain); let over = beside(vec3<f32>(at.x, 0.05, at.z), m, w); c += select(heaven(m, w) + fire(m, w), over.rgb, over.w > 0.0) * much; c += lamps(ro * vec3<f32>(1.0, -1.0, 1.0) , m + vec2<f32>(0.0, 0.0), w, 5.0) * much * 0.55;
            // a low wall on both sides, with reflectors
        }
        for (var k = 0; k < 2; k++) { let x = select(-9.2, 9.2, k == 1) - ro.x; let zw = x / select(min(q.x, -1e-4), max(q.x, 1e-4), q.x > 0.0); if (zw > 0.4 && zw < far && x * q.x > 0.0) { let y = EYE + q.y * zw; let foot = zw * w.px; let rail = k == 1 || !by_sea() || abs(y - 0.78) < 0.035 + foot * 0.5 || abs(y - 0.42) < 0.022 + foot * 0.4 || y < 0.10 || fract((zw + w.way) / 2.8) < 0.025 + foot * 0.2 && zw < 60.0; if (y > 0.0 && y < 0.82 && rail) { let along = zw + w.way; let l = (fract(along / S + 0.5) - 0.5) * S; c = vec3<f32>(0.040, 0.038, 0.040) * (0.35 + 0.65 * y) * (mix(SODIUM, gel(0.12), 0.3) * 1.1 * exp(-l * l / 60.0) * w.on + 0.12 + 1.4 / (1.0 + zw * 0.10)) + gel(0.12) * smoothstep(0.08 + zw * w.px, 0.02, abs(y - 0.70)) * (0.10 + 0.55 * w.kick * w.loud) + vec3<f32>(1.0, 0.45, 0.12) * smoothstep(0.10, 0.05, length(vec2<f32>((fract(along / 7.0) - 0.5) * 7.0, y - 0.45))) * 0.9 / (1.0 + zw * 0.03); } } }
        // the poles
        let k0 = floor(w.way / S) + 1.0; for (var i = 5; i >= 0; i--) { let zp = (k0 + f32(i)) * S - w.way; if (zp > far || zp > w.from_ && w.to > 0.0) { continue; } for (var j = 0; j < 2; j++) { let sx = select(-1.0, 1.0, j == 1); let o = vec2<f32>(q.x * zp + ro.x - sx * 9.6, EYE + q.y * zp); let y = o.y; if (y > 0.0 && y < 9.2) { let bend = smoothstep(6.6, 8.9, y); let arm = min(abs(o.x + sx * 2.6 * bend * bend) - 0.07, 1.0); let across_ = max(abs(y - 8.85) - 0.05, max(-(o.x * sx + 2.9), o.x * sx - 0.1)); c = mix(c, vec3<f32>(0.010, 0.010, 0.013) + SODIUM * 0.05 * smoothstep(5.0, 9.0, y), smoothstep(zp * w.px, -zp * w.px, min(arm, across_))); } } }
        if (in_sand() || by_sea()) { c = palms(c, ro, q, w, far); }
        if (w.from_ > 0.0 && w.to > 0.0 && w.from_ < far) {
            // the mouth of the tunnel
            let o = vec2<f32>(ro.x + q.x * w.from_, EYE + q.y * w.from_); if (o.y > 0.0 && o.y < 9.5 + 1.2 * cos(o.x * 0.06) && abs(o.x) < 46.0 && (abs(o.x) > TUBE.x || o.y > TUBE.y)) { let e = max(abs(o.x) - TUBE.x, o.y - TUBE.y); c = vec3<f32>(0.020, 0.019, 0.022) * (0.7 + 0.5 * fbm(o * 0.7)) * (0.4 + 40.0 / (w.from_ + 40.0)) + gel(0.12) * (smoothstep(0.35, 0.15, abs(e - 0.45)) * 1.6 + 0.25 * exp(-e * 0.7)) * (0.5 + 0.8 * w.kick); }
        }
        c += lamps(ro, q, w, 1.0) * step(0.0, 1.0);
    }
    c = traffic(c, ro, q, w, inside);
    // the end of the tunnel, and the light when you're out
    if (inside) { let g = length((q - vec2<f32>(-ro.x, 1.6) / max(w.to, 6.0)) * vec2<f32>(0.75, 1.0)); c += (gel(0.55) * 0.5 + 0.5) * (0.9 * glow(g, 3.2 / max(w.to, 6.0)) + 0.22 * exp(-w.to / 22.0)) * smoothstep(420.0, 30.0, w.to); }
    c += mix(gel(0.55), vec3<f32>(1.0), 0.6) * hit * hit * 1.6;
    if (wet.z > 0.0) { c = c * (1.0 - 0.25 * wet.z) + (gel(0.1) * 0.03 + 0.012) * wet.z * smoothstep(-0.2, 0.8, wet.y); }
    c = cabin(c, p, w); let v = length(p0 * vec2<f32>(0.50, 0.80)); c *= 1.05 - 0.55 * v * v; c += (hash2(uv * u.res.xy + fract(t) * 61.0) - 0.5) * 0.008; return max(c, vec3<f32>(0.0)) * 1.15 * (1.0 - 0.62 * u.show.x);
}
