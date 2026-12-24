// Flying down a tube papered with the cover. Its rings light up with the bands, a new one comes at you on every beat,
// and when the song goes big it opens out, bends harder and the light starts to streak.
fn bend(z: f32, t: f32) -> vec2<f32> {
    return vec2<f32>(sin(z * 0.21 + t * 0.23) + 0.5 * sin(z * 0.37 - t * 0.17), cos(z * 0.18 - t * 0.19) + 0.4 * sin(z * 0.31 + t * 0.29));
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let t = u.res.w; let e = u.rave.x * u.beat.w; let beat = u.beat.x * u.beat.w; let f60 = u.beat.z * 60.0;
    let big = smoothstep(0.50, 0.85, e);
    let go = u.run.x * 1.5 + u.run.y * 0.7;
    // a real tube: walk down the ray until it meets the wall, which winds
    let roll = 0.28 * sin(t * 0.17) + 0.10 * big * sin(u.rave.z * 0.6);
    let fov = 0.95 - 0.16 * big - 0.05 * beat;
    let rd = normalize(vec3<f32>(rot(roll) * p0, fov));
    let sway = 0.10 + 0.10 * e; let here = bend(go, t) * sway;
    var z = 0.05; var q = vec2<f32>(0.0); var r = 0.0;
    for (var i = 0; i < 26; i++) {
        let at = rd * z; q = at.xy - (bend(go + at.z, t) * sway - here);
        // squarish, breathing with the bass
        let s = pow(pow(abs(q.x), 4.0) + pow(abs(q.y), 4.0), 0.25);
        r = mix(length(q), s, 0.45);
        let gap = 0.62 + 0.035 * sin(at.z * 1.7 - go * 0.5) - r;
        if (gap < 0.004) { break; }
        z += gap / max(length(rd.xy), 0.06) * 0.72;
        if (z > 34.0) { break; }
    }
    let far = exp(-z * 0.105); let s = go + z;
    let a = atan2(q.y, q.x) / TAU;
    let soft = 0.6 + z * 0.22;
    // the cover, twice round, each panel set in a dark frame
    let cell = vec2<f32>(a * 6.0 + 1.0, s * 1.54); let id = floor(cell); let f = fract(cell);
    let frame = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y));
    let bev = smoothstep(0.02, 0.075, frame);
    // the cover three times round, the right way up from in here; the lights hide where one ends and the next begins
    let tile = vec2<f32>(fract(a * 3.0 + 0.5), 1.0 - fract(s * 0.77 + 0.5)); let art = cover(tile, soft) * 1.25;
    let pane = band(fract(id.y * 0.073 + abs(id.x) * 0.061));
    let sheen = pow(max(1.0 - abs(f.x + f.y - 1.0 - 0.6 * sin(s * 0.3)), 0.0), 14.0);
    var c = art * bev * (0.16 + 0.95 * pane * pane + 0.25 * beat) + pal(0.2 + s * 0.02) * sheen * bev * (0.02 + 0.10 * u.now.z * band(0.85));
    // light strips along it, and rings across it
    let strip = exp(-abs(fract(a * 3.0 + 0.5) - 0.5) * (150.0 / (1.0 + z * 0.35)));
    c += pal(0.45 + t * 0.03 + s * 0.015) * strip * (0.35 + 2.1 * band(0.25) * band(0.25) + 1.2 * beat);
    let ring = floor(s * 0.385 + 0.25); let rf = abs(fract(s * 0.385 + 0.25) - 0.5); let lit = band(fract(ring * 0.137));
    let tube = exp(-max(0.5 - rf, 0.0) * 46.0 / (1.0 + z * 0.16));
    c += pal(ring * 0.11) * tube * (0.12 + 4.2 * lit * lit);
    c += pal(ring * 0.11) * exp(-max(0.5 - rf, 0.0) * 7.0) * 0.30 * lit * lit;
    // one more, sent toward you by the beat
    let wave = 26.0 * (1.0 - u.rave.y) * (1.0 - u.rave.y) + 0.2;
    c += mix(pal(t * 0.04), vec3<f32>(1.0), 0.25) * exp(-pow((z - wave) * 1.1 / (1.0 + wave * 0.10), 2.0)) * (0.25 + 1.5 * e) * u.beat.w * (1.0 - u.rave.y);
    c *= far;
    c += pal(t * 0.05) * exp(-dot(p0, p0) * 60.0) * (0.05 + 0.35 * beat) + pal(0.3 + t * 0.05) * (1.0 - far) * 0.045;
    // the last picture, pushed outward: speed you can feel
    let push = p0 * (1.0 - (0.010 + 0.022 * big + 0.012 * beat) * f60);
    let o = before(vec2<f32>(push.x / u.res.z + 0.5, 0.5 - push.y));
    return mix(c, max(c, o * 0.97), (0.45 + 0.30 * big) * keep(0.4));
}
