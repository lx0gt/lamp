// What plays on the wall behind the DJ: ten loops made from the song, and midnite's logo in chrome.
// `q` is the picture with 1 at the top and -1 at the bottom, as wide as it is.
@group(0) @binding(7) var mark: texture_2d<f32>;

/// The song's colours, loud.
fn neon(x: f32) -> vec3<f32> {
    let a = pal(x); let m = max(max(a.r, a.g), max(a.b, 0.04)); let g = min(a.r, min(a.g, a.b));
    let b = (a - g * 0.85) / max(m - g * 0.85, 0.02);
    return mix(b, 0.5 + 0.5 * cos(TAU * (x + vec3<f32>(0.0, 0.33, 0.67))), 0.30);
}
/// How hard the beat pushes a loop: every beat, or every other one in very fast songs, so it never flickers.
fn push(hard: f32) -> f32 { return u.beat.x * (0.25 + 0.75 * hard) * u.beat.w * select(1.0, step(0.25, fract(floor(u.show.y + 0.5) * 0.5)), u.cam.w > 0.5); }
/// What a mirror would see: a bright edge at the horizon, dark under it, coloured tubes on both sides.
fn studio(d: vec3<f32>, t: f32) -> vec3<f32> {
    let up = smoothstep(0.0, 0.9, d.y); let down = smoothstep(0.0, -0.8, d.y);
    var c = select(mix(vec3<f32>(0.02), neon(0.55) * 0.35 + 0.06, down), mix(vec3<f32>(1.15), neon(0.1) * 0.28, sqrt(up)), d.y > 0.0);
    c += neon(0.35) * 2.6 * smoothstep(0.90, 0.98, sin(d.x * 5.0 + d.y * 2.0 + t)) + neon(0.8) * 2.2 * smoothstep(0.93, 0.99, sin(d.x * 4.0 - d.y * 5.0 - t * 0.7));
    return c;
}
/// 1: metal that never sets.
fn melt(p0: vec2<f32>, t: f32, k: f32) -> f32 {
    var p = p0;
    for (var i = 1.0; i < 5.0; i += 1.0) { p += vec2<f32>(sin(p.y * 1.5 * i + t * 0.9 + i * 1.3), cos(p.x * 1.4 * i - t * 0.7 + i * 2.1)) * (0.52 + 0.16 * k) / i; }
    return sin(p.x * 2.1 + p.y) * 0.5 + 0.5 * cos(p.y * 1.9 - p.x * 0.6);
}
fn v_metal(q: vec2<f32>, t: f32, k: f32) -> vec3<f32> {
    let p = q * (1.15 - 0.10 * k); let e = 0.02;
    let h = melt(p, t, k); let g = vec2<f32>(melt(p + vec2<f32>(e, 0.0), t, k) - h, melt(p + vec2<f32>(0.0, e), t, k) - h) / e;
    let n = normalize(vec3<f32>(-g * 0.55, 1.0)); let r = reflect(vec3<f32>(q * 0.25, -1.0), n);
    var c = studio(normalize(r), t * 0.5);
    c = mix(c, c * neon(h * 0.6 + n.x * 0.5 + t * 0.05) * 1.7, 0.60);
    return c * (0.75 + 0.5 * k) + vec3<f32>(1.0) * pow(max(dot(n, normalize(vec3<f32>(0.4, 0.6, 0.7))), 0.0), 50.0) * 1.5;
}
/// 2: down a tunnel whose ribs are the song's bands.
fn v_tunnel(q0: vec2<f32>, t: f32, k: f32, seed: f32) -> vec3<f32> {
    let q = q0 + vec2<f32>(sin(t * 0.7), cos(t * 0.9)) * 0.22;
    let sq = seed > 0.5; let r = max(select(length(q), pow(pow(abs(q.x), 6.0) + pow(abs(q.y), 6.0), 1.0 / 6.0), sq), 0.02);
    let z = 1.0 / r; let run = t * 2.2;
    let a = atan2(q.y, q.x) / TAU + 0.10 * sin(z * 0.35 - t * 0.6) + t * 0.02;
    let sides = select(12.0, 16.0, sq); let ca = a * sides; let cz = z * 1.1 + run;
    let cell = vec2<f32>(floor(ca), floor(cz)); let f = abs(fract(vec2<f32>(ca, cz)) - 0.5);
    let on = band(fract(hash2(vec2<f32>(rest(cell.x, sides), cell.y))) * 0.9);
    let soft = 0.02 + 0.03 * z * 0.5; let line = smoothstep(0.5 - 0.05 - soft, 0.5 - 0.02, max(f.x, f.y));
    let chk = step(0.5, fract((cell.x + cell.y) * 0.5));
    let c = neon(cell.y * 0.07 + 0.1) * (on * on * on * 2.6 * (1.0 - line) + chk * 0.03) + mix(vec3<f32>(1.0), neon(cell.y * 0.07 + 0.4), 0.6) * line * (0.5 + 0.9 * k);
    return c * smoothstep(0.03, 0.55, r) * exp(-z * 0.05) + neon(0.2) * (0.02 + 0.06 * k) * z;
}
/// 3: rings through rings, each colour a hair out of step.
fn v_moire(q: vec2<f32>, t: f32, k: f32, seed: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0); let f = 26.0 + 10.0 * seed;
    let tint = array<vec3<f32>, 3>(neon(0.05), neon(0.38), neon(0.72));
    for (var i = 0; i < 3; i++) {
        let o = f32(i) * (0.035 + 0.05 * k);
        let a = vec2<f32>(sin(t * 0.53 + o), cos(t * 0.41 + o)) * 0.75; let b = vec2<f32>(cos(t * 0.37 - o), sin(t * 0.61 - o)) * 0.75;
        let da = length(q - a); let db = length(q - b);
        let v = sin(da * f - t * 3.0) + sin(db * f + t * 2.0) + 0.8 * sin((q.x * cos(t * 0.2) + q.y * sin(t * 0.2)) * f * 0.5);
        c += select(tint[i], vec3<f32>(f32(i == 0), f32(i == 1), f32(i == 2)) * 1.2, seed > 0.5) * smoothstep(-0.18, 0.18, v);
    }
    return c * (0.55 + 0.45 * k);
}
/// 4: an ink blot that keeps turning into somebody.
fn v_blot(q0: vec2<f32>, t: f32, k: f32, seed: f32) -> vec3<f32> {
    let q = vec2<f32>(abs(q0.x), q0.y) * (1.12 - 0.14 * k); let s = seed * 40.0;
    let w = vec2<f32>(fbm(q * 1.6 + vec2<f32>(s, t * 0.22)), fbm(q * 1.6 + vec2<f32>(5.2 + s, -t * 0.18)));
    let v = fbm(q * 1.5 + w * 2.4 + vec2<f32>(0.0, t * 0.10)); let r = length(q * vec2<f32>(0.80, 0.86));
    let body = v * 1.55 + 0.42 - r + 0.12 * band(clamp(r * 0.7, 0.0, 1.0)) ;
    let m = smoothstep(0.32, 0.36, body); let l = fract(body * 5.0 - t * 0.35);
    let line = smoothstep(0.10, 0.0, abs(l - 0.5) - 0.03); let inside = smoothstep(0.62, 0.80, body);
    let eyes = glow(length(q - vec2<f32>(0.26 + 0.04 * sin(t * 0.3), 0.20 + 0.10 * (w.x - 0.5))), 0.055 + 0.03 * k);
    var c = neon(body * 0.9 + t * 0.03) * (line * (0.9 + 1.2 * k) + 0.10 + 0.30 * inside * w.y) * m;
    c += vec3<f32>(1.0, 0.95, 0.9) * eyes * eyes * 2.2 * m;
    return c + neon(0.6 + r * 0.2) * 0.35 * smoothstep(0.10, 0.0, abs(body - 0.34) - 0.01);
}
/// 5: a spiked thing, turning, that breathes with the bass.
fn spikes(p: vec3<f32>, t: f32, k: f32) -> f32 {
    let r = length(p); let d = p / max(r, 0.001);
    let s = sin(d.x * 9.0 + t) * sin(d.y * 9.0 - t * 0.8) * sin(d.z * 9.0 + t * 0.6);
    return (r - 0.56 - 0.05 * k - (0.10 + 0.34 * k + 0.10 * u.now.y * 0.5) * abs(s) * sqrt(abs(s))) * 0.42;
}
fn turn(p: vec3<f32>, a: f32, b: f32) -> vec3<f32> { let x = rot(a) * p.xz; let y = rot(b) * vec2<f32>(p.y, x.y); return vec3<f32>(x.x, y.x, y.y); }
fn v_spikes(q: vec2<f32>, t: f32, k: f32) -> vec3<f32> {
    let rd = normalize(vec3<f32>(q, -2.4)); var z = 1.5; var hit = false; var least = 9.0;
    if (length(q) < 1.25) { for (var i = 0; i < 40; i++) { let d = spikes(turn(vec3<f32>(0.0, 0.0, 2.7) + rd * z, t * 0.5, t * 0.31), t, k); least = min(least, d); if (d < 0.003) { hit = true; break; } z += d; if (z > 4.2) { break; } } }
    let a = atan2(q.y, q.x) / TAU; let r = length(q);
    // rays behind it
    var c = neon(0.6 + 0.1 * r) * smoothstep(0.42, 0.5, abs(fract(a * 18.0 + t * 0.12) - 0.5)) * (0.12 + 0.75 * band(fract(r * 0.8 - t * 0.6))) * smoothstep(0.3, 1.2, r);
    c += neon(0.25) * 0.020 / (0.02 + max(least, 0.0)) * 0.5 * smoothstep(1.24, 0.70, r);
    if (hit) {
        let p = turn(vec3<f32>(0.0, 0.0, 2.7) + rd * z, t * 0.5, t * 0.31); let e = vec2<f32>(0.006, -0.006);
        let n = normalize(e.xyy * spikes(p + e.xyy, t, k) + e.yyx * spikes(p + e.yyx, t, k) + e.yxy * spikes(p + e.yxy, t, k) + e.xxx * spikes(p + e.xxx, t, k));
        let v = turn(rd, t * 0.5, t * 0.31); let f = pow(1.0 - max(dot(n, -v), 0.0), 3.0);
        c = studio(reflect(v, n), t) * mix(vec3<f32>(0.9), neon(length(p) * 1.2), 0.45) + neon(0.9) * f * 1.6 + neon(length(p) * 2.0) * smoothstep(0.62, 0.95, length(p)) * k * 1.4;
    }
    return c;
}
/// 6: a corridor tiled with the last seconds of the song, coming at you.
fn v_hall(q0: vec2<f32>, t: f32, k: f32) -> vec3<f32> {
    let q = rot(0.25 * sin(t * 0.3)) * q0; let wide = 1.9;
    let side = abs(q.x) / wide > abs(q.y); let d = 1.0 / max(max(abs(q.x) / wide, abs(q.y)), 0.02);
    let along = select(q.x * d / wide, q.y * d, side); let age = (d - 1.0) * 0.060;
    let b = select(abs(along), 1.0 - abs(along) * 0.5, side) ; let g = vec2<f32>(along * 8.0, d * 2.0 + t * 2.6);
    let f = abs(fract(g) - 0.5); let gap = smoothstep(0.47, 0.40 - 0.02 * d, max(f.x, f.y));
    let v = textureSampleLevel(past, smp, vec2<f32>(clamp((floor(b * 8.0) + 0.5) / 8.0, 0.0, 1.0), clamp(age, 0.0, 1.0)), 0.0).r;
    let c = neon(0.15 + 0.55 * b + age * 0.6) * (0.05 + 2.4 * v * v) * gap + mix(vec3<f32>(1.0), neon(age), 0.7) * (1.0 - gap) * 0.10;
    return c * smoothstep(17.0, 3.0, d) * (0.7 + 0.5 * k) + neon(0.5) * smoothstep(9.0, 40.0, d) * (0.6 + 1.4 * k);
}
/// 7: the sound itself, drawn as a ring that keeps falling away from you.
fn v_scope(q0: vec2<f32>, t: f32, k: f32, seed: f32) -> vec3<f32> {
    var c = vec3<f32>(0.0); let q = q0;
    let a = atan2(q.x, q.y) / TAU; let r = length(q);
    for (var i = 0; i < 9; i++) {
        let f = (f32(i) + fract(t * 0.8)) / 9.0; let s = 0.10 + 1.9 * f * f; let tw = a + f * 0.35 * sin(t * 0.4);
        let m = abs(fract(tw * 1.0) * 2.0 - 1.0); let w = wav(m) * 0.34 + (band(m) - 0.3) * 0.30 * seed;
        let d = abs(r - s * (1.0 + w)); let th = 0.004 + 0.012 * f;
        c += neon(f * 0.7 + t * 0.05) * (glow(d, th) * 1.7) * smoothstep(0.0, 0.12, f) * smoothstep(1.0, 0.7, f);
    }
    let line = abs(q.y - wav(clamp(q.x / 4.267 + 0.5, 0.0, 1.0)) * (0.55 + 0.4 * k));
    return c + vec3<f32>(1.0, 0.97, 0.94) * glow(line, 0.012) * 1.5 * seed + neon(0.3) * glow(line, 0.05) * 0.5 * seed;
}
/// 8: the cover, melting, or folded into a flower.
fn v_cover(q0: vec2<f32>, t: f32, k: f32, seed: f32) -> vec3<f32> {
    var q = q0;
    if (seed > 0.5) {
        let r = length(q); let n = 5.0; var a = atan2(q.y, q.x) / TAU + t * 0.03; a = abs(fract(a * n) - 0.5) / n * TAU;
        q = vec2<f32>(cos(a), sin(a)) * (r * (0.75 - 0.18 * k)) + vec2<f32>(sin(t * 0.23), cos(t * 0.19)) * 0.6;
    } else {
        let col = floor(q.x * 34.0) / 34.0; let edge = 0.55 - 1.3 * band(abs(col) * 0.48) - 0.35 * noise(vec2<f32>(col * 9.0, t * 0.7));
        q.y = max(q.y, edge) + min(q.y - edge, 0.0) * 0.045;
    }
    let sp = vec2<f32>(0.012 + 0.05 * k, 0.0); let u0 = q * vec2<f32>(0.42, -0.42) + 0.5;
    let c = vec3<f32>(cover(u0 + sp, 0.5).r, cover(u0, 0.5).g, cover(u0 - sp, 0.5).b); let l = dot(c, vec3<f32>(0.3, 0.55, 0.15));
    return mix(c * 2.0, neon(l * 1.3 + 0.1 * length(q0) - t * 0.06) * (0.06 + 2.0 * l), 0.45) + neon(0.5) * 0.02;
}
/// 9: raw data, scrolling too fast to read.
fn v_data(q: vec2<f32>, t: f32, k: f32, seed: f32) -> vec3<f32> {
    let n = floor(u.show.y + 0.5); let rows = 9.0; let row = floor((q.y * 0.5 + 0.5) * rows); let h = hash2(vec2<f32>(row, 3.0 + floor(n / 2.0)));
    let b = band(row / rows); let x = q.x * (3.0 + 26.0 * h * h) + t * (h - 0.5) * 22.0; let i = floor(x);
    let on = step(1.02 - 0.30 - 0.55 * b, hash2(vec2<f32>(i, row * 7.0))); let f = fract((q.y * 0.5 + 0.5) * rows);
    let hot = step(0.93, hash2(vec2<f32>(i, row + n)));
    var c = mix(vec3<f32>(0.92, 0.97, 1.0), neon(0.2 + row * 0.08), 0.35) * on * smoothstep(0.0, 0.05, f) * smoothstep(1.0, 0.95, f) * (0.55 + 0.5 * k);
    c = mix(c, neon(h) * 1.6, hot * on);
    // one block wide open with the wave in it
    let m = step(abs(q.x - 0.7 * sin(floor(n / 4.0) * 2.3)), 0.62) * step(abs(q.y), 0.56);
    let w = wav(clamp(q.x * 0.4 + 0.5, 0.0, 1.0)); return mix(c, neon(0.35) * glow(q.y - w * 0.5, 0.02) * 2.2 + vec3<f32>(0.0, 0.0, 0.0), m);
}
/// 10: a pressed pill going under and coming apart, its colours running into the water.
fn v_pill(q0: vec2<f32>, t: f32, k: f32, seed: f32) -> vec3<f32> {
    let cyc = t * 0.10 + 0.13 + seed * 0.37; let life = fract(cyc); let lap = floor(cyc) + seed * 7.0;
    // you look at it through moving water
    let q = q0 + (vec2<f32>(noise(q0 * 2.6 + vec2<f32>(t * 0.5, 0.0)), noise(q0 * 2.6 + vec2<f32>(5.0, -t * 0.4))) - 0.5) * (0.10 + 0.10 * k);
    let sink = 1.0 - exp(-life * 26.0); let at = vec2<f32>(0.10 * sin(t * 0.33), mix(2.0, 0.06 - 0.22 * life + 0.03 * sin(t * 0.9), sink));
    let gone = smoothstep(0.03, 0.95, life); let rad = 0.70 * (1.0 - 0.50 * gone);
    // the colours: ink that curls away from it, and more of it the longer it lies there
    var v = q - at; let far0 = length(v);
    for (var i = 1.0; i < 5.0; i += 1.0) { v += vec2<f32>(sin(v.y * 2.3 * i + t * 0.55 + i * 1.7 + lap), cos(v.x * 2.0 * i - t * 0.45 + i * 2.9)) * (0.16 + 0.34 * smoothstep(0.2, 1.4, far0)) / i; }
    let d = length(v * vec2<f32>(0.92, 1.0) + vec2<f32>(0.0, -0.10)); let grain = fbm(v * 2.4 + vec2<f32>(0.0, -t * 0.25));
    let ink = exp(-max(d - rad * 0.55, 0.0) * mix(4.6, 0.75, gone)) * smoothstep(0.0, 0.10, life);
    let wisp = abs(sin(d * 8.0 - t * 1.5 + grain * 5.0)); let fine = abs(sin(d * 21.0 - t * 2.1 + grain * 11.0));
    let hue_ = d * 0.55 - t * 0.07 + grain * 0.75;
    var c = neon(hue_) * ink * (0.10 + 1.25 * pow(wisp, 3.0) + 0.55 * pow(fine, 6.0)) * (0.75 + 0.6 * k) + neon(hue_ + 0.4) * ink * grain * grain * 0.7;
    // light from above, broken by the surface
    let ca = abs(sin(q.x * 4.0 + 2.0 * noise(q * 2.0 + t * 0.4) * 3.0) + sin(q.y * 5.0 - t * 0.6 + 3.0 * noise(q * 2.3 - t * 0.3)));
    c += neon(0.55) * pow(clamp(1.0 - ca, 0.0, 1.0), 5.0) * 0.30 * smoothstep(-1.2, 1.0, q.y) + neon(0.6) * 0.018 * (1.0 + q.y);
    // the pill: it turns over slowly, stamped, speckled, eaten away from the edge
    let turn_ = 0.62 + 0.38 * cos(t * 0.45 + lap); var l = rot(t * 0.22 + lap * 1.9) * (q - at); l.y /= turn_;
    let r = length(l); let eat = fbm(l * 4.2 + lap * 3.0) * 1.0 + 0.35 * noise(l * 15.0); let e = rad * (1.0 - 0.62 * gone * eat) - r;
    let on = smoothstep(0.0, 0.018, e);
    // seen from the side it has a rim as well
    var l2 = rot(t * 0.22 + lap * 1.9) * (q - at + vec2<f32>(0.0, 0.16 * (1.0 - turn_) + 0.05)); l2.y /= turn_; let rim_ = smoothstep(0.0, 0.02, rad * (1.0 - 0.62 * gone * eat) - length(l2)) * (1.0 - on);
    let own = mix(neon(lap * 0.37 + 0.15), vec3<f32>(1.0), 0.22);
    let bevel = smoothstep(0.0, 0.16, e); let n = normalize(vec3<f32>(l / max(r, 0.01) * (1.0 - bevel) * 1.3, 1.0)); let lit = 0.25 + 0.95 * max(dot(n, normalize(vec3<f32>(-0.45, 0.65, 0.65))), 0.0);
    let speck = step(0.80, noise(l * 34.0)) * 0.35; let sz = max(rad, 0.1) * 1.05;
    let cut = smoothstep(-0.010, 0.012, logo(l / sz)) ; let lip = smoothstep(-0.010, 0.012, logo((l + vec2<f32>(0.016, -0.020)) / sz)) - cut;
    let face = own * lit * (1.0 - 0.45 * cut - speck * 0.6) + vec3<f32>(0.55) * max(lip, 0.0) - own * 0.35 * max(-lip, 0.0) + vec3<f32>(1.0) * pow(max(dot(n, normalize(vec3<f32>(-0.2, 0.45, 1.0))), 0.0), 40.0) * 0.12;
    c = mix(c, own * 0.22, rim_); c = mix(c, max(face, vec3<f32>(0.0)) * (0.95 + 0.35 * k), on * (1.0 - smoothstep(0.90, 1.0, life)));
    // fizz
    for (var i = 0; i < 3; i++) {
        let f = 4.0 + 3.5 * f32(i); let g = vec2<f32>(q.x + 0.05 * sin(q.y * 6.0 + t * 1.3 + f), q.y - t * (0.34 + 0.12 * f32(i))) * f; let id = floor(g); let h = hash2(id + f * 3.0);
        if (h > 0.16 + 0.26 * gone) { continue; } let o = fract(g) - 0.5 - 0.5 * (vec2<f32>(hash2(id + 2.0), hash2(id + 7.0)) - 0.5); let s = 0.06 + 0.16 * h; let b = length(o);
        c += (vec3<f32>(0.7, 0.85, 1.0) * smoothstep(0.035, 0.0, abs(b - s)) * 0.55 + vec3<f32>(1.0) * smoothstep(0.05, 0.0, length(o - vec2<f32>(-0.35, 0.4) * s)) * 0.8) * smoothstep(1.1, 0.2, abs(q.x - at.x));
    }
    return c;
}
fn loop_(q: vec2<f32>, which: i32, t: f32, k: f32, seed: f32) -> vec3<f32> {
    switch which {
        case 0: { return v_spikes(q, t, k); }
        case 1: { return v_tunnel(q, t, k, seed); }
        case 2: { return v_blot(q, t, k, seed); }
        case 3: { return v_metal(q, t, k); }
        case 4: { return v_hall(q, t, k); }
        case 5: { return v_moire(q, t, k, seed); }
        case 6: { return v_scope(q, t, k, seed); }
        case 7: { return v_cover(q, t, k, seed); }
        case 8: { return v_pill(q, t, k, seed); }
        default: { return v_data(q, t, k, seed); }
    }
}
/// midnite's logo, 1 at the top of the picture: how far inside its edge.
fn logo(q: vec2<f32>) -> f32 { return textureSampleLevel(mark, smp, vec2<f32>(q.x / 3.556 + 0.5, 0.5 - q.y * 0.5), 0.0).r; }
fn solid(p: vec3<f32>) -> f32 {
    let w = vec2<f32>(-logo(p.xy / 1.22 - vec2<f32>(0.0, 0.0)) * 1.22 + 0.035, abs(p.z) - 0.15);
    return min(max(w.x, w.y), 0.0) + length(max(w, vec2<f32>(0.0))) - 0.035;
}
/// The logo cast in chrome, swinging round; alpha says where it is.
fn chrome(q: vec2<f32>, t: f32, k: f32) -> vec4<f32> {
    let yaw = 0.75 * sin(t * 0.9); let tilt = 0.18 * sin(t * 0.7); let far = 3.6 - 0.25 * k;
    let rd = turn(normalize(vec3<f32>(q, -3.3)), yaw, tilt); let o = turn(vec3<f32>(0.0, 0.0, far), yaw, tilt);
    var z = far - 1.1; var hit = false;
    for (var i = 0; i < 48; i++) { let d = solid(o + rd * z); if (d < 0.004) { hit = true; break; } z += d * 0.9; if (z > far + 1.3) { break; } }
    if (!hit) { return vec4<f32>(0.0); }
    let p = o + rd * z; let e = vec2<f32>(0.012, -0.012);
    let n = normalize(e.xyy * solid(p + e.xyy) + e.yyx * solid(p + e.yyx) + e.yxy * solid(p + e.yxy) + e.xxx * solid(p + e.xxx));
    let bend = normalize(n + vec3<f32>(sin(p.y * 3.0 + t) * 0.10, sin(p.x * 2.4 - t * 1.3) * 0.16, 0.0)); let r = reflect(rd, bend);
    return vec4<f32>(studio(r, t * 1.4) * 1.05 + vec3<f32>(0.10) + neon(0.3) * pow(1.0 - abs(dot(n, rd)), 3.0) * 1.2, 1.0);
}
