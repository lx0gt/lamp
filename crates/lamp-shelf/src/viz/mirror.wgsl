// A kaleidoscope with no end: wheels of cut glass, one inside the other, each turning against the next, with the cover
// seen through all of them. Every beat pulls you a little further in; when the song goes big there are more mirrors.
fn glassy(q: vec2<f32>, tilt: vec2<f32>, blur: f32) -> vec3<f32> {
    // each colour bends a little differently
    return vec3<f32>(cover(q + tilt * 0.90, blur).r, cover(q + tilt, blur).g, cover(q + tilt * 1.10, blur).b);
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let t = u.run.x; let e = u.rave.x * u.beat.w; let beat = u.beat.x * u.beat.w;
    let p = rot(t * 0.035 + 0.12 * sin(t * 0.11)) * p0; let r = max(length(p), 1e-3);
    let n = 6.0 + 2.0 * floor(fract(floor(u.beat.y / 32.0) * 0.37) * 3.0) + 4.0 * step(0.5, u.show.z);
    // rings of the same width in the eye's way of counting: each is so many times bigger than the one inside it
    let z = log(r) * 1.55 - t * 0.10 - 0.16 * u.run.y * 0.25 - 0.055 * beat; let k = floor(z); let f = fract(z);
    let way = select(-1.0, 1.0, fract(k * 0.5) > 0.25);
    let w = TAU / n; let a0 = atan2(p.y, p.x) + way * (t * 0.075 + 0.05 * u.run.y * 0.4);
    let a = abs(fract(a0 / w + 0.5 * step(0.0, way)) - 0.5) * w; let side = a / (w * 0.5);
    // the wedge of this wheel, laid flat
    let v = f; let q = vec2<f32>(side * 0.55, v);
    // cut like a stone: four faces that lean different ways
    let d1 = q.y - 0.30 - q.x * 0.62; let d2 = q.y - 0.86 + q.x * 0.78; let d3 = q.x - 0.31 - 0.10 * q.y;
    let face = select(0.0, 1.0, d1 > 0.0) + select(0.0, 2.0, d2 > 0.0) + select(0.0, 4.0, d3 > 0.0);
    let lean = vec2<f32>(hash2(vec2<f32>(face, 1.0)), hash2(vec2<f32>(face, 2.0))) - 0.5;
    let turn = rot(k * 2.1 + 0.25 * sin(t * 0.13 + k)); let scale = 0.62 + 0.10 * sin(t * 0.17 + k * 1.7);
    let at = vec2<f32>(0.5) + turn * (q - vec2<f32>(0.28, 0.5)) * scale + vec2<f32>(0.10 * sin(t * 0.09 + k), 0.10 * cos(t * 0.07 + k * 2.0));
    let lit = band(clamp(0.08 + 0.13 * (k - floor(log(0.03) * 1.55 - t * 0.10)), 0.0, 1.0) * 0.9);
    let level = 0.5 + 0.5 * dot(normalize(vec3<f32>(lean * 2.0, 0.8)), normalize(vec3<f32>(sin(t * 0.23 + k), cos(t * 0.19), 0.9)));
    var c = glassy(at, lean * 0.34, 0.9) * (0.045 + 0.46 * level * level * level + 0.85 * lit * lit);
    c = c * (0.55 + 0.9 * dot(c, vec3<f32>(0.3, 0.5, 0.2)));
    // it gets thin and dark toward each cut
    let inner = min(min(min(abs(d1), abs(d2)), abs(d3)), min(side * 0.55, (1.0 - side) * 0.55));
    c *= (0.30 + 0.70 * smoothstep(0.0, 0.10, inner)) * 0.72;
    c = mix(c, c * (0.45 + 1.5 * pal(k * 0.21 + face * 0.07 + t * 0.02)), 0.42);
    // a flash off each face as the light comes round
    c += mix(pal(k * 0.21 + 0.3), vec3<f32>(1.0), 0.55) * pow(level, 18.0) * (0.05 + 0.40 * lit + 0.35 * beat);
    // light in the cuts
    let thin = 0.010 + 0.004 * e;
    let cut = thin / (min(min(abs(d1), abs(d2)), abs(d3)) * r * 0.9 + thin) * 0.10;
    let seam = glow(a * r, 0.0024) + glow((w * 0.5 - a) * r, 0.0024);
    let rim = glow(min(f, 1.0 - f) * r * 0.6, 0.0034);
    c += pal(k * 0.21 + 0.15) * (cut * 0.8 + 0.30 * seam * (0.25 + 1.3 * lit) + rim * (0.30 + 1.5 * lit + 1.0 * beat));
    // the beat as a ring running out through the wheels
    let ring = 0.04 + 1.05 * u.rave.y * u.rave.y;
    c += mix(pal(0.6 + t * 0.03), vec3<f32>(1.0), 0.3) * glow(r - ring, 0.012 + 0.03 * ring) * (1.0 - u.rave.y) * u.beat.w * (0.10 + 0.75 * e);
    // the far end glows
    c += pal(t * 0.04) * exp(-r * 16.0) * (0.35 + 1.5 * beat + 2.2 * u.show.z);
    c *= smoothstep(0.0, 0.05, r) * 0.9 + 0.1;
    let back = p0 * (0.985 - 0.014 * beat - 0.02 * u.show.z);
    return mix(c, before(vec2<f32>(back.x / u.res.z + 0.5, 0.5 - back.y)), (0.30 + 0.25 * u.show.z) * keep(0.35));
}
