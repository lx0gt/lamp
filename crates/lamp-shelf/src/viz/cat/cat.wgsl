// The cat. While a song is quiet it stands there and looks at you. Then the beat comes in and it spins, faster the harder
// it goes, until there are far too many of them.
// u.road: turns so far, turns a second, how wild 0..1, how many 0..1. u.gait: hop 0..1, squash, turns of the ring, punch.
@group(0) @binding(8) var cat: texture_2d_array<f32>;
const SHOTS: f32 = 72.0;
const FLOOR: f32 = -0.36;
fn vivid(x: f32) -> vec3<f32> {
    let a = pal(x); let m = max(max(a.r, a.g), max(a.b, 0.04)); let g = min(a.r, min(a.g, a.b));
    return mix((a - g * 0.85) / max(m - g * 0.85, 0.02), 0.5 + 0.5 * cos(TAU * (x + vec3<f32>(0.0, 0.33, 0.67))), 0.35);
}
fn shot(uv: vec2<f32>, turn: f32) -> vec4<f32> {
    let c = textureSampleLevel(cat, smp, uv, i32(floor(fract(turn) * SHOTS + 0.5)) % 72, 0.0); return vec4<f32>(pow(c.rgb, vec3<f32>(2.2)), c.a);
}
/// The cat with its feet at `at`, this tall. Fast spins smear over the angles it went through in the meantime.
fn puss(p: vec2<f32>, at: vec2<f32>, tall: f32, turn: f32, speed: f32, squash: f32) -> vec4<f32> {
    let q = (p - at) / tall / vec2<f32>(1.0 + squash * 0.5, 1.0 - squash); let uv = vec2<f32>(q.x + 0.5, 0.93 - q.y);
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { return vec4<f32>(0.0); }
    let went = clamp(speed * 0.0075, 0.0, 0.05); if (went * SHOTS < 1.0) { return shot(uv, turn); }
    var s = vec4<f32>(0.0); for (var i = 0.0; i < 4.0; i += 1.0) { let c = shot(uv, turn - went * i / 4.0); s += vec4<f32>(c.rgb * c.a, c.a) * (1.6 - 0.4 * i); }
    return vec4<f32>(s.rgb / max(s.a, 0.001), min(s.a / 4.0, 1.0));
}
fn under(p: vec2<f32>, at: vec2<f32>, tall: f32) -> f32 { let s = (p - at) / vec2<f32>(0.31, 0.050) / tall; return exp(-dot(s, s)); }

fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let turn = u.road.x; let speed = u.road.y; let wild = u.road.z; let many = u.road.w; let hop = u.gait.x; let punch = u.gait.w; let t = u.res.w; let beat = u.beat.x * u.beat.w; let n = floor(u.show.y + 0.5);
    // the picture itself gets hit by the beat
    let shake = (vec2<f32>(noise(vec2<f32>(t * 17.0, 1.0)), noise(vec2<f32>(t * 15.0, 7.0))) - 0.5) * 0.045 * punch * wild;
    let p = rot(0.05 * wild * sin(n * 2.4) * beat) * p0 / (1.0 + 0.16 * punch * wild + 0.02 * beat) + shake;

    // calm: a photo studio, light grey, a soft floor
    let ground = smoothstep(FLOOR + 0.16, FLOOR - 0.02, p.y); var c = mix(vec3<f32>(0.58, 0.59, 0.60), vec3<f32>(0.70, 0.70, 0.70), ground) * (1.0 - 0.32 * dot(p * vec2<f32>(0.62, 0.9), p * vec2<f32>(0.62, 0.9)));
    c = mix(c, c * (vivid(0.05) * 0.5 + 0.6), 0.40);
    // wild: rays in the song's colours turning round it, rings going out with every beat, and a floor that shines
    let c1 = vivid(0.10 + n * 0.0417); let c2 = vivid(0.52 + n * 0.0417);
    if (wild > 0.003) {
        let o = p - vec2<f32>(0.0, 0.02); let r = length(o); let a = atan2(o.y, o.x) / TAU; let k = smoothstep(0.42, 0.58, abs(fract(a * 14.0 + u.gait.z * 1.6) - 0.5) * 2.0);
        var w = mix(c1 * 0.62, c2 * 0.30, k) * (0.35 + 0.75 * smoothstep(0.0, 0.9, r));
        w += vivid(a * 2.0 + t * 0.1) * 0.30 * pow(0.5 + 0.5 * sin(r * 26.0 - u.run.x * 5.0 + a * TAU * 3.0), 6.0) * smoothstep(0.1, 0.5, r);
        let age = u.rave.y; w += mix(c1, vec3<f32>(1.0), 0.4) * smoothstep(0.045, 0.0, abs(r - age * 1.25)) * (1.0 - age) * 0.8;
        let f = FLOOR + 0.15 - p.y;
        if (f > 0.0) {
            let sq = floor(vec2<f32>(p.x / (f + 0.10) * 1.7, 0.62 / (f + 0.10) - u.run.x * 0.4)); let lit = step(0.55, hash2(sq + n));
            w = mix(w * 0.35, vivid(hash2(sq) + n * 0.1) * (0.10 + 0.75 * lit * (0.35 + 0.65 * beat)), smoothstep(0.0, 0.03, f) * 0.85);
        }
        c = mix(c, w, smoothstep(0.0, 0.35, wild));
    }
    let party = mix(vec3<f32>(1.0), mix(vec3<f32>(1.42), c1 * 1.6 + 0.55, 0.22), wild); let up = 0.060 * hop;

    for (var side = 0; side < 2; side++) {
        // the others: on a ring that turns round it, more and more of them. First the ones behind
        for (var i = 0.0; i < 10.0; i += 1.0) {
            let here = smoothstep(i / 10.0, i / 10.0 + 0.10, many); if (here <= 0.0) { continue; }
            let a = TAU * (i * 0.3 + u.gait.z * 0.22); let z = sin(a); if ((z > 0.0) != (side == 0)) { continue; }
            let far = 1.0 / (1.85 + 0.85 * z); let tall = 0.74 * far * here; let feet = vec2<f32>(cos(a) * 1.75 * far, FLOOR - 0.50 * far + 0.31); let jump = vec2<f32>(0.0, up * (1.0 + 1.3 * hash2(vec2<f32>(i, n))));
            c *= 1.0 - 0.45 * here * under(p, feet, tall);
            let k = puss(p, feet + jump, tall, turn * select(1.0, -1.0, i32(i) % 2 == 1) + i * 0.137, speed, u.gait.y); c = mix(c, k.rgb * mix(party, vivid(i * 0.17 + n * 0.08) * 1.8 + 0.30, 0.32) * (0.55 + 0.45 * smoothstep(1.0, -1.0, z)), k.a);
        }
        if (side == 1) { continue; }
        // the one and only
        let tall = 0.92 + 0.05 * wild; let feet = vec2<f32>(0.0, FLOOR); let at = feet + vec2<f32>(0.0, up); c *= 1.0 - (0.46 - 0.18 * hop) * under(p, feet, tall);
        let k = puss(p, at, tall, turn, speed, u.gait.y);
        if (wild > 0.3 && punch > 0.02) {
            let off = vec2<f32>(0.012 * punch * wild, 0.0); let kr = puss(p + off, at, tall, turn, speed, u.gait.y); let kb = puss(p - off, at, tall, turn, speed, u.gait.y);
            c = vec3<f32>(mix(c.r, kr.r * party.r, kr.a), mix(c.g, k.g * party.g, k.a), mix(c.b, kb.b * party.b, kb.a));
        } else { c = mix(c, k.rgb * party, k.a); }
    }
    // when it goes hard, what was there a moment ago hangs on
    let b = p0 * (1.0 - 0.03 * punch); c = mix(c, before(vec2<f32>(b.x / u.res.z + 0.5, 0.5 - b.y)), wild * 0.42 * keep(0.0001) * smoothstep(0.55, 1.0, u.rave.x));
    return max(c * (1.0 - 0.25 * dot(p0, p0) * wild), vec3<f32>(0.0));
}
