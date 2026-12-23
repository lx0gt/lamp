// In the crowd at a show. Quiet: wide beams drift through the haze and people sway with their phones up.
// Loud: everyone jumps on the beat, lasers cut, it goes dark, and light bursts through the crowd from the stage.
// u.rave: how hard the song goes 0..1, where in the beat 0..1, the lights' own clock, the flash 0..1
// u.show: blackout 0..1, beats counted, the drop 0..1 (dies away over seconds), the crowd's own clock
fn capsule(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = p - a; let d = b - a;
    return length(q - d * clamp(dot(q, d) / dot(d, d), 0.0, 1.0)) - r;
}
/// One row of people as a distance (below 0 is inside). `size`: how tall a head is; `base`: how high they stand.
fn people(p: vec2<f32>, size: f32, base: f32, seed: f32, arms: bool) -> f32 {
    let e = u.rave.x;
    let x = p.x / (size * 1.9) + seed * 3.7;
    let id0 = floor(x);
    var d = 9.0;
    for (var j = -1; j <= 1; j++) {
        let id = id0 + f32(j);
        let h = hash2(vec2<f32>(id, seed)); let h2 = hash2(vec2<f32>(id, seed + 7.0)); let h3 = hash2(vec2<f32>(id, seed + 13.0));
        // nobody lands at quite the same moment
        let b = fract(u.rave.y + h * 0.16 - 0.08);
        let hop = 4.0 * b * (1.0 - b) * e * step(0.08, h2) * (0.65 + 0.55 * h);
        let sway = sin(u.show.w * 1.5 + h * 1.6 + seed) * (1.0 - 0.65 * e);
        let c = vec2<f32>((id + 0.5 + 0.34 * (h - 0.5) - seed * 3.7) * size * 1.9 + sway * size * 0.22, base + (h2 - 0.5) * size * 0.75 + hop * size * 1.05);
        let q = p - c;
        d = min(d, length(q * vec2<f32>(1.14, 1.0)) - size * 0.5);
        // neck, sloping shoulders, back
        d = min(d, capsule(q, vec2<f32>(0.0, -size * 0.3), vec2<f32>(0.0, -size * 0.8), size * 0.23));
        for (var s = -1.0; s <= 1.0; s += 2.0) { d = min(d, capsule(q, vec2<f32>(0.0, -size * 0.86), vec2<f32>(s * size * 0.72, -size * 1.16), size * 0.25)); }
        d = min(d, sd_rect(q + vec2<f32>(0.0, size * 3.4), vec2<f32>(size * (0.80 + 0.14 * h3), size * 2.4), size * 0.3));
        if (arms) {
            // more hands go up the harder it goes
            let up = smoothstep(h3 - 0.12, h3 + 0.12, 0.10 + 0.72 * e);
            if (up > 0.02) {
                let w = sin(u.show.w * (2.0 + h) + h3 * 9.0) * 0.30 + (h - 0.5) * 0.4;
                for (var s = -1.0; s <= 1.0; s += 2.0) {
                    if (s > 0.0 && h2 < 0.40) { continue; }
                    let sh = vec2<f32>(s * size * 0.78, -size * 1.0);
                    let el = sh + vec2<f32>(s * size * 0.36, size * 0.95 * up);
                    let ha = el + vec2<f32>((w - s * 0.16) * size, size * (0.35 + 1.0 * up));
                    d = min(d, min(capsule(q, sh, el, size * 0.19), capsule(q, el, ha, size * 0.15)));
                    d = min(d, length(q - ha - vec2<f32>(0.0, size * 0.13)) - size * 0.19);
                }
            }
        }
    }
    return d;
}
fn crowd(p: vec2<f32>, arms: bool) -> f32 {
    return min(people(p, 0.040, -0.215, 2.0, arms), people(p, 0.066, -0.335, 5.0, arms));
}
/// One moving light: a cone of haze from `o`, leaning by `a`.
fn cone(p: vec2<f32>, o: vec2<f32>, a: f32, wide: f32, fade: f32) -> f32 {
    let q = rot(-a) * (p - o);
    let l = -q.y;
    let w = 0.004 + l * wide;
    return step(0.0, l) * exp(-pow(q.x / max(w, 0.001), 2.0) * 1.7) * exp(-l * fade);
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let e = u.rave.x; let t = u.rave.z; let flash = u.rave.w; let dark = u.show.x; let drop = u.show.z;
    let count = floor(u.show.y + 0.5);
    // you're in there too: the view bounces a little with everyone
    let b0 = u.rave.y;
    let p = p0 * (1.0 - 0.015 * flash) - vec2<f32>(0.006 * sin(u.show.w * 0.7), (4.0 * b0 * (1.0 - b0) - 0.5) * 0.012 * e);
    let lit = 1.0 - 0.93 * dark;
    let haze = 0.40 + 0.95 * fbm(p * vec2<f32>(2.0, 2.8) + vec2<f32>(u.show.w * 0.07, -u.show.w * 0.05));
    let src = vec2<f32>(0.0, -0.055);

    // the stage: a dim wall of lamps that is the spectrum, and a glow over the heads
    var c = pal(0.62 + 0.02 * count) * 0.030 * exp(-abs(p.y + 0.05) * 5.0) * (0.5 + e) * lit;
    let wall = (p - vec2<f32>(0.0, 0.055)) / vec2<f32>(0.40, 0.135);
    if (abs(wall.x) < 1.0 && abs(wall.y) < 1.0) {
        let g = vec2<f32>(wall.x * 24.0, wall.y * 8.0);
        let k = abs(floor(g.x) + 0.5) / 24.0;
        let on = smoothstep(0.0, 0.12, band(k) * 1.15 - abs(floor(g.y) + 0.5) / 8.0);
        let dot_ = smoothstep(0.46, 0.22, length(fract(g) - 0.5));
        c += mix(pal(k * 0.7 + count * 0.07), vec3<f32>(1.0), flash * 0.7) * dot_ * (0.022 + on * (0.16 + 0.55 * e)) * lit;
    }

    // moving heads up on the truss
    for (var i = 0; i < 10; i++) {
        let k = f32(i) / 9.0; let s = k - 0.5;
        let o = vec2<f32>(s * u.res.z * 0.90, 0.53 - 0.05 * cos(s * 3.0));
        let fi = f32(i);
        // quiet: each wanders by itself. Loud: they move as one, and jump to a new place with the bar
        let alone = sin(t * 0.55 + fi * 1.9) * 0.52 + sin(t * 0.31 + fi * 0.7) * 0.22;
        let bar = floor(count / 4.0);
        let one = sin(t * 1.05 + abs(s) * (3.0 + 3.0 * hash2(vec2<f32>(bar, 1.0)))) * 0.80 * sign(s) + (hash2(vec2<f32>(bar, 3.0)) - 0.5) * 0.5;
        let a = mix(alone, one, smoothstep(0.35, 0.7, e)) - s * 0.55;
        let l = cone(p, o, a, mix(0.115, 0.040, e), mix(1.7, 0.9, e)) * haze;
        // when it goes hard they take turns
        let turn = mix(1.0, step(0.5, fract((fi + count) * 0.5)) * 1.35 + 0.12, smoothstep(0.5, 0.75, e));
        let col = pal(k * 0.55 + 0.05 * t + bar * 0.23);
        c += col * l * (0.17 + 0.62 * e) * turn * lit * (0.75 + 0.5 * u.beat.x);
        c += mix(col, vec3<f32>(1.0), 0.6) * glow(length(p - o), 0.007) * (0.35 + 1.4 * e) * turn * lit;
    }
    // lasers fan out of the stage once it's loud
    let las = smoothstep(0.50, 0.80, e);
    if (las > 0.01) {
        for (var s = -1.0; s <= 1.0; s += 2.0) {
            let o = vec2<f32>(s * 0.46, -0.03);
            let q = p - o;
            let r = length(q);
            let mid = PI * 0.5 + s * 0.35 + sin(t * 0.9 + s) * 0.38;
            let spread = 0.62 + 0.30 * sin(t * 0.7);
            let f = (atan2(q.y, q.x) - mid) / spread;
            let n = f * 7.0;
            let line = exp(-pow((fract(n) - 0.5) * spread / 7.0 * r / 0.0016, 2.0)) * step(abs(f), 1.0);
            c += pal(0.33 * (s + 1.0) + bandless(count)) * line * las * (0.55 + 0.9 * haze) * 0.85 * lit * smoothstep(0.02, 0.08, r);
        }
    }
    // smoke cannons on the drop
    for (var s = -1.0; s <= 1.0; s += 2.0) {
        let q = p - vec2<f32>(s * 0.60, -0.26);
        let w = 0.022 + q.y * 0.17;
        let puff = step(0.0, q.y) * exp(-pow(q.x / max(w, 0.002), 2.0)) * smoothstep(0.62 * drop + 0.02, 0.15 * drop, q.y);
        c += mix(pal(0.1), vec3<f32>(1.0), 0.6) * puff * drop * (0.35 + 0.9 * fbm(q * vec2<f32>(16.0, 7.0) - vec2<f32>(0.0, u.show.w * 5.0))) * 0.9;
    }

    // THE light: straight at you from the stage, cut into shafts by everyone in front of it
    let burst = flash * flash + 0.012 * e * (1.0 - dark) + 0.004;
    let away = p - src;
    var free = 0.0;
    let j = hash2(uv * u.res.xy + u.res.w);
    for (var i = 0; i < 14; i++) {
        let k = (f32(i) + j) / 14.0;
        free += smoothstep(-0.002, 0.008, crowd(p - away * k * 0.80, false)) * (1.0 - k * 0.35);
    }
    free /= 14.0 * 0.825;
    let r = length(away * vec2<f32>(0.82, 1.0));
    let ang = atan2(away.y, away.x);
    let spokes = 0.55 + 0.45 * noise(vec2<f32>(cos(ang), sin(ang)) * 6.0 + count * 3.1) + 0.3 * noise(vec2<f32>(cos(ang), sin(ang)) * 21.0 + count);
    let hue = pal(0.05 + floor(count / 4.0) * 0.21);
    let white = mix(hue, vec3<f32>(1.0, 0.97, 0.92), 0.25 + 0.6 * exp(-r * 3.5));
    let shaft = free * free * spokes * (0.60 * exp(-r * 2.1) + 0.05 / (r + 0.04));
    c += white * shaft * burst * 3.1;
    c += white * glow(length(away * vec2<f32>(0.40, 1.0)), 0.020) * burst * 5.0;

    // no gaps of light between their legs
    c *= smoothstep(-0.40, -0.25, p.y);
    // the crowd stands in front of it all, its edges catching the light
    for (var row = 0; row < 3; row++) {
        let f = f32(row);
        var d: f32;
        // a step toward the light: whoever is out in the open there gets lit on that side
        let to = p - normalize(away + vec2<f32>(0.0, -0.10)) * (0.0035 + 0.0020 * f);
        var open_: f32;
        if (row == 0) { d = people(p, 0.040, -0.215, 2.0, true); open_ = people(to, 0.040, -0.215, 2.0, true); }
        else if (row == 1) { d = people(p, 0.066, -0.335, 5.0, true); open_ = people(to, 0.066, -0.335, 5.0, true); }
        else { d = people(p, 0.112, -0.520, 9.0, false); open_ = people(to, 0.112, -0.520, 9.0, false); }
        let aa = 1.2 / u.res.y + 0.0016 * f * f * 0.5;
        let near = exp(-r * 1.9);
        let rim = smoothstep(0.0, 0.0022 + 0.0014 * f, open_) * smoothstep(-0.10, 0.06, p.y + 0.24 + 0.11 * f);
        var body = pal(0.62) * 0.006 * lit + vec3<f32>(0.0015);
        body += white * rim * burst * (0.30 + 1.6 * near);
        body += pal(0.2 + 0.05 * t) * rim * (0.07 + 0.22 * e) * lit;
        // haze between you and them, thicker further away
        body += white * shaft * burst * (0.30 - 0.13 * f) * 0.5;
        c = mix(c, body, smoothstep(aa, -aa, d));
    }
    // phones held up while it's calm
    let calm = (1.0 - smoothstep(0.18, 0.45, e)) * u.beat.w;
    if (calm > 0.01) {
        for (var i = 0; i < 16; i++) {
            let k = f32(i); let h = hash2(vec2<f32>(k, 41.0));
            let at = vec2<f32>((k / 15.0 - 0.5) * u.res.z * 1.02 + 0.03 * sin(u.show.w * 1.5 + h * 1.5), -0.150 - 0.15 * h + 0.008 * sin(u.show.w * 1.1 + k));
            let l = length(p - at);
            c += vec3<f32>(1.0, 0.95, 0.86) * (glow(l, 0.0028) * 1.5 + 0.030 * glow(l, 0.022)) * calm * (0.6 + 0.4 * h) * step(0.30, hash2(vec2<f32>(k, 5.0)));
        }
    }
    return c;
}
fn bandless(n: f32) -> f32 { return floor(n / 4.0) * 0.19; }
