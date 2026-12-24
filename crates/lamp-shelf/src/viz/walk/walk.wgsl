// LX22 on his way through the city at night, music in his ears: a black shape against fog and lights that are far out of
// focus. He and the fog are filmed; every light in it is made here, so it can follow the song. The louder it gets, the more
// his outline comes off him and streams away. All of it wears the cover's colours (c0, c1, c2; see skin.rs).
// When it's as big as it gets the street is pulled into his head and it's him, in the dark, with all of it inside him.
// u.more: how far into that, and for how many seconds. u.road: nothing, metres walked, rain, seconds walked. u.gait: which layer is first, how far to the other, his move.
@group(0) @binding(8) var him: texture_2d_array<f32>;
@group(0) @binding(9) var fog: texture_2d_array<f32>;
const LENS: f32 = 3.1;
const EYE: f32 = 1.60;
const HZ: f32 = -0.022;
/// How much of what's here is people passing: see street.
var<private> bodies: f32 = 0.0;
fn grey(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.35, 0.50, 0.15)); }
/// How bright a colour looks here: blue isn't as dark as it measures.
fn looks(c: vec3<f32>) -> f32 { return 0.5 * grey(c) + 0.5 * max(c.r, max(c.g, c.b)); }
fn sat(c: vec3<f32>) -> f32 { return 1.0 - min(c.r, min(c.g, c.b)) / max(max(c.r, max(c.g, c.b)), 1e-5); }
/// Never greyer than this: orange turning into blue goes past magenta instead of mud.
fn rich(c: vec3<f32>, least: f32) -> vec3<f32> {
    let m = max(max(c.r, c.g), max(c.b, 1e-5)); return vec3<f32>(m) - (vec3<f32>(m) - c) * max(1.0, least / max(sat(c), 0.08));
}
/// The cover's colours, going round. As pale or as strong as they are there.
fn skin(x: f32) -> vec3<f32> {
    let t = fract(x) * 3.0; let k = smoothstep(0.0, 1.0, fract(t)); var a = u.c0.rgb; var b = u.c1.rgb; if (t >= 2.0) { a = u.c2.rgb; b = u.c0.rgb; } else if (t >= 1.0) { a = u.c1.rgb; b = u.c2.rgb; }
    return max(rich(mix(a, b, k), mix(sat(a), sat(b), k) * 0.95), vec3<f32>(0.0));
}
/// Something this bright, in the cover's colour.
fn tone(warm: vec3<f32>, x: f32) -> vec3<f32> { let own = skin(x); return own * looks(warm) / looks(own); }
/// What was left of the trails there in the picture before: everything that wasn't street (its brightness is kept in alpha).
fn left(uv: vec2<f32>, street: vec3<f32>) -> vec3<f32> {
    let b = textureSampleLevel(last, rep, uv, 0.0);
    // nothing but black out there: a little of what's inside him gets out with it
    if (u.more.x > 0.55) { return b.rgb * max(1.0 - 0.96 * b.a / max(grey(b.rgb), 1e-4), 0.0); }
    return max(b.rgb - street * b.a * 1.02 - 0.0012, vec3<f32>(0.0)); }
fn edge(d: f32, b: f32) -> f32 { return smoothstep(b * 0.5, -b * 0.5, d); }
/// A light out of focus, a little taller than wide like an anamorphic lens draws it.
fn disc(p: vec2<f32>, at: vec2<f32>, r: f32) -> f32 {
    let q = (p - at) * vec2<f32>(1.10, 1.0); let d = length(q);
    return smoothstep(r * 1.08, r * 0.80, d) * (0.82 + 0.25 * smoothstep(r * 0.4, r * 0.95, d)) + 0.075 * exp(-d / (r * 1.6));
}
/// The filmed fog at one of its four moments.
fn plate(uv: vec2<f32>, k: f32) -> vec3<f32> {
    // a few taps wide: the film's colours come in blocks that would show
    var v = vec3<f32>(0.0); for (var i = 0; i < 9; i++) { let w = f32(i) * 2.4; v += textureSampleLevel(fog, smp, uv + vec2<f32>(cos(w), sin(w) * 1.7) * 0.011 * sqrt(f32(i) / 9.0), i32(k) & 3, 0.0).rgb / 9.0; } let l = pow(v * v, vec3<f32>(2.2)); return -log(max(1.0 - l, vec3<f32>(0.05))) / 1.25;
}
/// One of the five passers-by, as big as `size` says (how high his picture is): how much of him is here. He looks left.
/// The lens is on lx0's face, so his pictures are already far out of focus.
fn passer(q: vec2<f32>, who: i32, step_: f32, size: f32) -> f32 {
    let all = vec2<f32>(textureDimensions(him)); let f = 15.0 - abs(step_ - 30.0 * floor(step_ / 30.0) - 15.0); let f0 = i32(f); let px = 133.0 * 0.86 / size;
    let at = vec2<f32>(q.x * px + 77.4, 18.6 - q.y * px); if (at.x < 2.0 || at.x > 174.0 || at.y < 1.0) { return 0.0; }
    var a = 0.0;
    for (var k = 0; k < 2; k++) {
        let c = who * 16 + min(f0 + k, 15); let n = c % 25; let s = textureSampleLevel(him, smp, (vec2<f32>(f32(n % 5) * 176.0, f32(n / 5) * 133.0) + vec2<f32>(at.x, min(at.y, 131.0))) / all, 2 + c / 50, 0.0).rg;
        a += select(s.x, s.y, (c / 25) % 2 == 1) * select(1.0 - fract(f), fract(f), k == 1);
    }
    return a;
}
/// The others on the sidewalk, now and then one: most come towards him, a few he slowly walks past.
fn folk(p: vec2<f32>, lane: f32, every: f32, top: f32, size: f32) -> f32 {
    let t = u.road.w / every + lane * 0.37; let wide = u.res.z * 0.5 + size * 0.75; var a = 0.0;
    for (var i = 0; i < 2; i++) {
        let n = floor(t) - f32(i); let h = hash2(vec2<f32>(n, lane + 5.0)); let h2 = hash2(vec2<f32>(n, lane + 23.0)); let h3 = hash2(vec2<f32>(n, lane + 51.0)); if (h3 < 0.22) { continue; }
        let along = h > 0.72; let v = size * select(0.86 + 0.30 * h2, 0.34 + 0.10 * h2, along); let x = -wide + (t - n - 0.2 * h2) * every * v; if (abs(p.x - x) > size * 0.85) { continue; }
        // who comes towards him looks the other way
        let q = vec2<f32>((p.x - x) * select(-1.0, 1.0, along), p.y - top + 0.05 * size * h3); a = max(a, passer(q, i32(h2 * 4.999), u.road.w * 24.0 + h * 30.0, size));
    }
    return a;
}
/// Someone brushing past between you and him, so close that they're only a dark blur. Hardly ever.
fn brush_by(p: vec2<f32>) -> f32 {
    let lap = u.road.w / 23.0; let n = floor(lap); let h = hash2(vec2<f32>(n, 3.0)); if (h < 0.35) { return 0.0; } let t = fract(lap) * 23.0 - 9.0;
    let x = -1.75 + (t + 0.45) * (3.6 + 0.8 * h); if (abs(p.x - x) > 1.3) { return 0.0; }
    let q = vec2<f32>(p.x - x, p.y + 0.03 * cos(t * 9.0) - 0.10 * h); let head = length((q - vec2<f32>(0.04, 0.16)) * vec2<f32>(1.0, 0.82)) - 0.20; let body = length(max(abs(q - vec2<f32>(-0.02, -0.62)) - vec2<f32>(0.16, 0.34), vec2<f32>(0.0))) - 0.28;
    return smoothstep(0.16, -0.16, min(head, body)) * 0.94;
}
/// Everything behind him slides to the right as he goes; the further, the slower.
fn street(p: vec2<f32>, lift: f32) -> vec3<f32> {
    let s = u.road.y; let t = u.road.w; let e = u.rave.x; let wet = u.road.z; let wide = u.res.z;
    // the fog: two moments at a time, each sliding by and gone before it runs out, folding slowly over itself
    var c = vec3<f32>(0.0); let slow = s * 0.042; let warp = (vec2<f32>(fbm(p * 1.9 + vec2<f32>(-slow * 2.0, t * 0.05)), fbm(p * 1.9 + vec2<f32>(9.0 - slow * 2.0, -t * 0.04))) - 0.47);
    for (var i = 0; i < 2; i++) {
        let q = slow / 0.42 + f32(i) * 0.5; let k = floor(q); let f = q - k; let w = 0.5 - 0.5 * cos(TAU * f); let uv = vec2<f32>(p.x / wide + 0.5, 0.5 - p.y);
        c += plate((uv - vec2<f32>((f - 0.5) * 0.21, 0.0) - 0.5) * vec2<f32>(0.80, 0.90) + 0.5 + vec2<f32>(-0.02, -0.02) + warp * vec2<f32>(0.10, 0.13), k * 2.0 + f32(i)) * w;
    }
    c = c * (0.80 + 0.45 * (fbm(p * 2.6 + warp * 2.0 + vec2<f32>(-slow * 2.6 - t * 0.03, t * 0.02)) - 0.47) * 2.0);
    // it keeps the light and dark of the film and puts on the cover's colours: mostly the first, the second where the street was redder. Loud, all three drift through
    let hot = smoothstep(0.36, 0.85, e); let sw = fbm(p * 1.3 + warp * 2.5 + vec2<f32>(t * 0.07, -t * 0.05)); let l0 = looks(c); let red = smoothstep(2.4, 4.2, c.r / max(c.g, 0.001));
    let calm = 0.23 * smoothstep(0.30, 1.05, sw + 0.35 * red); let wild = 0.64 * smoothstep(0.24, 0.68, sw + 0.10 * sin(u.show.y * 0.11)) - 0.18; let own = skin(mix(calm, wild, hot));
    c = own * l0 / looks(own); let gold = clamp((min(c.r, c.g) - c.b) / max(c.r, 0.001), 0.0, 1.0) * step(c.g, c.r * 1.25);
    c.g *= 1.0 - 0.30 * gold * smoothstep(0.55, 0.05, l0); c *= 1.0 + 0.60 * gold * smoothstep(0.4, 0.9, c.g / max(c.r, 0.001)); // dark yellow is olive, dark gold isn't
    c = mix(c, vec3<f32>(looks(c)), 0.24 * smoothstep(0.10, 0.42, l0) * (1.0 - 0.5 * hot) * (1.0 - 0.7 * gold)); c *= (1.0 - 0.45 * hot) * mix(1.0, clamp(l0 / 0.20, 0.2, 1.5), 0.65 * hot) * (1.0 + 1.0 * lift);
    let ground = smoothstep(HZ + 0.02, HZ - 0.10, p.y); let dim = mix(1.0, 0.45, smoothstep(0.35, 0.95, p.x / wide * 1.78));
    // lights along the road
    var l = vec3<f32>(0.0);
    for (var ly = 0; ly < 2; ly++) {
        let near_ = ly == 1; let sp = select(0.030, 0.058, near_); let cell = select(0.088, 0.31, near_); let q = p.x - s * sp; let id0 = floor(q / cell);
        for (var i = -1; i <= 1; i++) {
            let id = id0 + f32(i); let h = hash2(vec2<f32>(id, 11.0 + f32(ly))); let h2 = hash2(vec2<f32>(id, 37.0 + f32(ly))); let h3 = hash2(vec2<f32>(id, 71.0 + f32(ly))); if (h < select(0.22, 0.30, near_)) { continue; }
            let at = vec2<f32>((id + 0.5 + 0.55 * (h2 - 0.5)) * cell + s * sp, HZ + select(0.030 + 0.055 * h3, 0.12 + 0.11 * h3, near_)); let r = select(0.0235, 0.0265, near_) * (0.90 + 0.18 * h2);
            var col = vec3<f32>(1.0, 0.115, 0.10); if (h2 > 0.42) { col = vec3<f32>(1.0, 0.52, 0.20); } if (h2 > 0.62) { col = vec3<f32>(0.60, 0.78, 0.76); } if (h2 > 0.80) { col = vec3<f32>(0.09, 0.90, 0.62); }
            // some of them are in on it
            let sing = select(1.0, 0.45 + 1.5 * band(h3 * 0.8), h > 0.58); let k = select(0.13, 0.80, near_) * (0.5 + 0.7 * h) * mix(1.0, sing, smoothstep(0.25, 0.65, e));
            let own = skin(0.34 + 0.5 * h2); let lamp = mix(own * looks(col) / looks(own), vec3<f32>(looks(col)), 0.12); col = mix(col, lamp, 0.78 + 0.14 * hot); l += col * disc(p, at, r) * k * dim; let m = 2.0 * HZ - at.y - 0.02; l += col * exp(-pow((p.x - at.x) / (r * 1.3), 2.0)) * smoothstep(0.22, 0.0, abs(p.y - m)) * k * ground * (0.03 + 0.10 * wet);
        }
    }
    // cars, slow, both ways
    for (var i = 0; i < 4; i++) {
        let fi = f32(i); let away = i != 2; let v = select(-0.060, 0.030, away); let q = t * v + fi * 0.27 + s * 0.012; let lap = floor(q); let h = hash2(vec2<f32>(lap, fi + 60.0)); if (h < 0.15) { continue; }
        let x = select(1.2, -1.2, away) + fract(q) * 2.4 * select(-1.0, 1.0, away); let y = HZ + 0.022 - 0.010 * fi; let r = 0.0255 + 0.0015 * fi; let gap = 0.108 + 0.012 * fi; let real = select(vec3<f32>(1.0, 0.90, 0.72) * 1.5, vec3<f32>(1.0, 0.13, 0.075) * 1.15, away); let col = mix(real, tone(real, 0.30), select(0.35, 0.55, away)) * dim; let body = length((p - vec2<f32>(x, y + 0.012)) / vec2<f32>(gap * 0.95, 0.060)); 
        c *= 1.0 - 0.45 * smoothstep(1.2, 0.5, body);
        for (var k = -1.0; k < 2.0; k += 2.0) { let at = vec2<f32>(x + k * gap * 0.5, y); l += col * disc(p, at, r); l += col * exp(-pow((p.x - at.x) / (r * 1.4), 2.0)) * smoothstep(0.24, 0.0, y - p.y) * step(p.y, y) * ground * (0.035 + 0.13 * wet); }
    }
    // hardly anyone is out: now and then somebody further off with the haze between, or right behind him
    let far = folk(p, 1.0, 8.3, 0.165, 0.60); let near = folk(p, 0.0, 11.5, 0.330, 1.02);
    bodies = max(near, far * 0.75);
    let o = mix(c + l, c * 0.17 + l * 0.02 + own * 0.0035, far * 0.97);
    return mix(o, c * 0.022 + own * 0.0014, near * 0.985);
}
fn rain(p: vec2<f32>) -> f32 {
    if (u.road.z < 0.02) { return 0.0; }
    var r = 0.0; let t = u.res.w; var sc = array<f32, 3>(13.0, 27.0, 46.0); var am = array<f32, 3>(0.40, 0.75, 0.50);
    for (var i = 0; i < 3; i++) {
        let f = f32(i); let q = vec2<f32>(p.x + p.y * 0.13 - u.road.y * 0.03 * (3.0 - f), p.y); let col = floor(q.x * sc[i]); let h = hash2(vec2<f32>(col, f)); let y = q.y * (0.8 + 0.4 * f) + t * (1.9 + 0.5 * h) * (1.0 + 0.2 * f) + h * 9.0; let h2 = hash2(vec2<f32>(col + 3.0, floor(y))); if (h2 > u.road.z * 0.62) { continue; }
        r += smoothstep(select(0.07, 0.17, i == 0), 0.0, abs(fract(q.x * sc[i]) - 0.5 - (h2 - 0.3) * 0.5)) * smoothstep(0.0, 0.05, fract(y)) * smoothstep(0.40, 0.08, fract(y)) * am[i];
    }
    return r;
}
/// x how much of him is here, y the light on him.
fn figure(p0: vec2<f32>) -> vec2<f32> {
    let hard = smoothstep(0.35, 0.85, u.rave.x);
    // in loud parts he means it: a little more nod, turned round the neck
    let low = 0.5 + 0.5 * cos(TAU * u.cam.w); let pivot = vec2<f32>(0.24, -0.44); let step_ = u.road.y * 0.72 * TAU; var p = rot(-(low - 0.45) * (0.022 + 0.060 * hard) + 0.0045 * sin(step_ * 0.5)) * (p0 + vec2<f32>(0.0022 * sin(step_ * 0.5 + 1.0), 0.0048 * abs(sin(step_ * 0.5)) - 0.0024) - pivot) + pivot; p.y += (low - 0.5) * (0.004 + 0.012 * hard);
    // the film's frame is 16 by 9; a wider window shows more street, a taller one keeps his face
    let k = 0.965; let shift = min((u.res.z - 1.7778) * 0.10, 0.10); let q = vec2<f32>((p.x - shift) * k / 1.7778 + 0.5, 0.5 - (p.y + 0.012) * k);
    let uv = vec2<f32>((q.x * 1920.0 - 600.0) / 1260.0, q.y); if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0) { return vec2<f32>(0.0); }
    // between two pictures both are slid along the way his head went; his chest hardly moves
    let top = 1.0 - smoothstep(0.62, 0.92, uv.y); let go = u.gait.zw * vec2<f32>(1080.0 / 1260.0, 1.0) * top; let t = u.gait.y; let la = i32(u.gait.x);
    let a = textureSampleLevel(him, smp, uv - go * t, la, 0.0).rg; let b = textureSampleLevel(him, smp, uv + go * (1.0 - t), 1 - la, 0.0).rg; let m = mix(a, b, t);
    // where the two don't agree the edge is somewhere between them, not half of each
    let soft = mix(0.30, 0.13, smoothstep(0.1, 0.5, abs(a.x - b.x))); return vec2<f32>(smoothstep(0.51 - soft, 0.51 + soft, m.x), m.y);
}
/// Where the street goes, and where everything in there comes from.
const MIND: vec2<f32> = vec2<f32>(0.20, 0.10);
/// What's inside him when nothing else is left: a flight through clouds and stars in the song's colours, pushed by the bass.
fn inside(p: vec2<f32>, lift: f32) -> vec3<f32> {
    let t = u.res.w; let run = u.run.x * 0.16 + u.run.y * 0.13; let v = p - MIND - 0.03 * vec2<f32>(sin(t * 0.5), cos(t * 0.4)); let r = length(v); let turn_ = rot(0.10 * t + 0.5 * exp(-r * 2.0));
    var c = vec3<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let d = fract(f32(i) * 0.25 + run); let s = exp2(mix(2.6, -1.5, d)); let q = turn_ * v * s * 1.5 + f32(i) * 9.7 + floor(f32(i) * 0.25 + run) * 3.1;
        let w = fbm(q * 0.8 + vec2<f32>(0.0, t * 0.06)); let n = fbm(q + vec2<f32>(w * 2.6, -w * 1.8)); let vein = pow(1.0 - abs(2.0 * n - 0.95), 9.0);
        c += sin(PI * d) * (skin(w * 1.6 + f32(i) * 0.13 + t * 0.03) * (1.35 * n * n * n + 0.65 * vein * (0.5 + 1.5 * lift)) + skin(w * 1.6 + 0.45) * 0.5 * vein * vein);
    }
    // stars, long when it's fast
    for (var i = 0; i < 5; i++) {
        let d = fract(f32(i) * 0.2 + run * 2.2); let z = exp(-3.0 * d) * 3.2; let g = turn_ * v * z * 5.0 + f32(i) * 13.0; let id = floor(g); let h = hash2(id + f32(i) * 5.0); if (h > 0.42) { continue; }
        let o = fract(g) - 0.5 - 0.6 * (vec2<f32>(hash2(id + 3.0), hash2(id + 7.0)) - 0.5); let a = turn_ * v / max(r, 0.02); let e = vec2<f32>(dot(o, a) / (1.0 + 2.5 * d + 5.0 * lift * d), dot(o, vec2<f32>(-a.y, a.x)));
        c += mix(vec3<f32>(1.0), skin(h * 5.0), 0.35) * glow(length(e), 0.018 + 0.030 * h) * smoothstep(0.42, 0.10, length(o)) * sin(PI * d) * 1.3;
    }
    // every sound a ring that comes past
    let k = log(r + 0.03) * 1.15 - run * 3.2; let b = band(0.08 + 0.75 * fract(floor(k) * 0.381)); c += skin(floor(k) * 0.29) * smoothstep(0.42, 0.50, abs(fract(k) - 0.5)) * b * b * b * 1.6 * smoothstep(0.03, 0.20, r);
    c *= 0.12 + 1.75 * smoothstep(0.30, 0.68, fbm(turn_ * v * 2.3 + vec2<f32>(run * 0.6, 4.0 - t * 0.05)));
    c = c * c / (c + 0.30) * 1.55;
    return c * (0.55 + 0.75 * lift) * smoothstep(0.0, 0.12, r) + (vec3<f32>(1.0, 0.93, 0.86) * 0.8 + skin(0.1)) * (0.035 + 0.05 * lift) / (0.02 + r * r * 9.0) * 0.16;
}
fn hue(c: vec3<f32>, a: f32) -> vec3<f32> { let k = vec3<f32>(0.57735); return c * cos(a) + cross(k, c) * sin(a) + k * dot(k, c) * (1.0 - cos(a)); }

fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let e = u.rave.x; let trip = smoothstep(0.56, 0.84, e) * u.beat.w; let t = u.show.w; let beat = u.beat.x * u.beat.w; let f60 = u.beat.z * 60.0;
    let lift = beat * (0.10 + 0.90 * smoothstep(0.2, 0.7, e)) + 1.2 * u.show.z; let hand = (vec2<f32>(noise(vec2<f32>(t * 0.6, 3.0)), noise(vec2<f32>(t * 0.5, 9.0))) - 0.5) * 0.010; let p = p0 + hand;
    var q = p + (vec2<f32>(fbm(p * 3.0 + vec2<f32>(0.0, t * 0.25)), fbm(p * 3.0 + vec2<f32>(7.0, -t * 0.22))) - 0.47) * 0.060 * trip;
    // the street goes round and into his head, like down a drain
    let gone = u.more.x * u.more.x * (3.0 - 2.0 * u.more.x); var here = 1.0;
    if (gone > 0.0) { let v = q - MIND; let l = length(v); q = MIND + rot(gone * gone * 5.5 * exp(-l * 0.9)) * v / max(1.0 - 0.99 * pow(gone, 0.75), 0.004); here = smoothstep(1.30, 0.80, length((q - MIND) * vec2<f32>(0.72, 1.0))) * smoothstep(0.995, 0.90, gone); }
    var c = vec3<f32>(0.0); if (here > 0.001) { c = street(q, lift) * here * (1.0 + 2.5 * gone); } bodies *= here;
    // light in the fog right behind his face: it breathes with the bass and opens on a drop
    let d = length((p - vec2<f32>(-0.24, 0.05)) * vec2<f32>(0.85, 1.0)); let haze = 0.45 + 1.1 * fbm(p * 2.6 + vec2<f32>(t * 0.10, -t * 0.06));
    c += tone(vec3<f32>(1.0, 0.40, 0.11), 0.04) * exp(-d * 3.6) * haze * (0.012 + 0.07 * max(u.now.x - 0.6, 0.0) * u.beat.w + 0.26 * lift) * (1.0 - 0.82 * bodies) * (1.0 - gone);
    c += (c * 0.85 + vec3<f32>(0.0085)) * rain(p) * 1.25 * (1.0 - gone);
    let w = figure(p); var tr = vec3<f32>(0.0); var halo = 0.0; if (trip > 0.003) { for (var i = 0; i < 5; i++) { let a = f32(i) * 1.2566 + 0.4; let v = vec2<f32>(cos(a), sin(a)); halo += 0.6 * figure(p + v * 0.0055).x + 0.4 * figure(p + v.yx * 0.0125).x; } halo = smoothstep(0.02, 0.75, halo / 5.0); }

    // what the loud parts do: his outline leaves him, one beat after the other, and everything bright drags behind itself
    if (trip > 0.003) {
        let ctr = vec2<f32>(0.20, 0.00); let r = p0 - ctr; let zoom = 1.0 - (0.0056 + 0.0070 * beat) * f60; let swirl = (vec2<f32>(fbm(p0 * 2.1 + vec2<f32>(0.0, t * 0.22)), fbm(p0 * 2.1 + vec2<f32>(9.0, -t * 0.19))) - 0.47) * 0.012 * trip * f60;
        // in there it doesn't only leave him, it burns off him: up and back, in curls
        let curl = (vec2<f32>(noise(p0 * 5.0 + vec2<f32>(3.0, t * 0.9)), noise(p0 * 5.0 + vec2<f32>(11.0, -t * 0.8))) - 0.5) * 0.020 * gone * f60;
        let b = rot(0.0040 * sin(t * 0.55) * f60) * r * zoom + ctr + swirl + curl - vec2<f32>(0.0022, 0.0034) * gone * f60 * (0.4 + 1.6 * beat); let bu = vec2<f32>(b.x / u.res.z + 0.5, 0.5 - b.y); let sp = (bu - uv) * 0.45;
        c *= 1.0 - 0.20 * trip; let st = c / max(grey(c), 1e-4);
        let l1 = left(bu + sp, st); let l2 = left(bu, st); let l3 = left(bu - sp, st); var o = vec3<f32>(0.5 * (l1.r + l2.r), 0.7 * l2.g + 0.15 * (l1.g + l3.g), 0.5 * (l2.b + l3.b)); let m = max(o.r, max(o.g, o.b)); o *= min(1.0, 1.5 / max(m, 0.01));
        tr = max(hue(o, 0.0035 * trip * f60), vec3<f32>(0.0)) * keep(mix(mix(0.002, 0.42, trip), 0.075, gone));
        // a new line on every beat, in the song's colours
        let line = max(halo - w.x, 0.0); let ang = 0.12 * sin(atan2(r.y, r.x) + t * 0.4); let own = skin(ang + floor(u.show.y + 0.5) * 0.3333); tr = max(tr, mix(own, vec3<f32>(1.0), 0.16) * (0.75 / looks(own)) * line * trip * (0.03 + 2.6 * beat * beat));
        if (gone > 0.0) { let fire = pow(noise(p0 * vec2<f32>(26.0, 26.0) + vec2<f32>(t * 1.9, -t * 2.6)), 2.0) * line * gone; tr = max(tr, mix(skin(0.5 * noise(p0 * 3.0 + t * 0.3) + t * 0.07), vec3<f32>(1.0), 0.10) * fire * (0.35 + 2.4 * beat)); }
    }
    // him: next to nothing, what the film has of him, and the light behind him creeping round the edge
    let v = w.y / 4.5 + 0.018; var own = pow(vec3<f32>(v), vec3<f32>(2.2)) * mix(vec3<f32>(1.0), u.c0.rgb / looks(u.c0.rgb), 0.18) * (0.80 + 0.5 * lift); let ov = vec2<f32>(-0.0022, 0.0011); let rim = max(w.x - (figure(p + ov).x + figure(p + ov * 2.2).x + figure(p + ov * 4.0).x) / 3.0, 0.0) * smoothstep(0.10, -0.12, p.x);
    // people are between the trails and you
    tr *= 1.0 - 0.90 * bodies;
    if (gone > 0.001) {
        let l = length(p - MIND); let since = u.cam.y;
        // what's inside him, brightest where it lies deepest, and his outline against nothing
        let deep = smoothstep(0.55, 1.0, w.x); own = mix(own, inside(p, lift) * deep, smoothstep(0.35, 1.0, gone));
        own += mix(skin(l * 0.6 + t * 0.05), vec3<f32>(1.0), 0.45) * w.x * (1.0 - smoothstep(0.75, 1.0, figure(p * 0.992 + MIND * 0.008).x * figure(p + vec2<f32>(0.006, 0.0)).x)) * gone * (0.10 + 0.9 * beat);
        // when the street arrives it all goes off once
        let shock = exp(-pow((l - since * 1.5 - 0.05) / (0.018 + 0.05 * since), 2.0)) * exp(-since * 1.9) * step(since, 3.0) * gone; c += mix(skin(l + 0.2), vec3<f32>(1.0), 0.5) * shock * 1.6;
    }
    c = mix(c + tr, own + tone(vec3<f32>(1.0, 0.50, 0.20), 0.06) * rim * (0.012 + 0.34 * lift) * (1.0 - gone), w.x);
    c *= 1.0 - brush_by(p) * (1.0 - gone);
    // the lens: a thin flare across, corners falling off, film
    c += tone(vec3<f32>(1.0, 0.40, 0.12), 0.0) * exp(-abs(p.y - 0.03) * 70.0) * exp(-abs(p.x + 0.55) * 1.8) * 0.030 * lift * (1.0 - w.x) * (1.0 - gone);
    let corner = 1.0 - 0.22 * dot(p0 * vec2<f32>(0.8, 1.0), p0); c *= corner; let l = grey(c); c += (hash2(uv * u.res.xy + fract(u.res.w * 7.1) * 91.0) + hash2(floor(uv * u.res.xy * 0.5) + fract(u.res.w * 3.3) * 57.0) - 1.0) * (0.0010 + 0.055 * l / (1.0 + 2.0 * l));
    c = max(c + vec3<f32>(0.00062, 0.00060, 0.00058) * (1.0 - gone), vec3<f32>(0.0)); alpha = max(grey(c) - grey(tr) * corner * (1.0 - w.x), 0.0); return c;
}
