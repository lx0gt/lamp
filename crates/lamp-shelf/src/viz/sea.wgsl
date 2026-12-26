// Out at sea at night. The cover is the moon, its light a road on the water, and the bands are the northern lights. The bass
// is the swell under you; quiet songs lie flat.
fn moon_at() -> vec3<f32> { return normalize(vec3<f32>(0.30 + 0.05 * sin(u.run.x * 0.017), 0.205, 1.0)); }
fn sky(d: vec3<f32>, soft: f32) -> vec3<f32> {
    let on = u.beat.w; let y = max(d.y, 0.0); let t = u.run.x;
    var c = mix(pal(0.10) * 0.032 + vec3<f32>(0.004, 0.007, 0.014), vec3<f32>(0.0015, 0.003, 0.009) + pal(0.6) * 0.006, smoothstep(0.0, 0.42, y));
    let m = moon_at(); let near = dot(d, m);
    // the moon wears the cover
    let r = 0.086; let s = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), m)); let v = cross(m, s); let q = vec2<f32>(dot(d, s), dot(d, v)) / r;
    let l = length(q); let shape = smoothstep(1.0 + 0.6 * soft, 0.97 - 0.8 * soft, l) * step(0.0, near);
    let face = cover(q * vec2<f32>(0.5, -0.5) * 0.98 + 0.5, 0.9 + 3.0 * soft);
    let ball = sqrt(max(1.0 - l * l, 0.0));
    let shine = face * (0.55 + 0.75 * ball) + vec3<f32>(1.0, 0.94, 0.84) * 0.10;
    let halo = pow(max(near, 0.0), 260.0) * 0.55 + pow(max(near, 0.0), 26.0) * 0.10;
    // curtains of light, hung on the wind; each part of the sky has its band
    var glow_ = vec3<f32>(0.0);
    if (d.y > 0.0) {
        let x = d.x / (0.35 + d.z * 0.65);
        for (var i = 0; i < 3; i++) {
            let k = f32(i); let line = 0.155 + 0.095 * k + 0.070 * sin(x * (2.6 + k * 0.7) + t * 0.10 + k * 2.0) + 0.055 * noise(vec2<f32>(x * 3.0 + t * 0.12, k * 7.0 + t * 0.05));
            let b = band(clamp(0.10 + 0.40 * (x + 0.95) + 0.06 * k, 0.0, 1.0)) * on;
            let ray = 0.35 + 0.65 * noise(vec2<f32>(x * 26.0 + k * 11.0 + 2.0 * sin(t * 0.21 + x * 3.0), t * 0.55 + k)) ;
            let up = d.y - line; let tall = 0.045 + 0.17 * b + 0.07 * u.show.z;
            let sheet = smoothstep(0.0, 0.10, d.y) * smoothstep(-0.012 - 0.12 * soft, 0.006 + 0.10 * soft, up) * exp(-max(up, 0.0) / tall) * ray;
            glow_ += mix(pal(0.33 + 0.16 * k + t * 0.006), pal(0.70 + 0.1 * k), clamp(up / (tall * 2.2), 0.0, 1.0)) * sheet * (0.05 + 0.75 * b * b + 0.40 * u.show.z) * (0.85 - 0.2 * k);
        }
    }
    let high = vec2<f32>(d.x, d.y) / (0.25 + d.z) * 34.0; let id = floor(high); let h = hash2(id);
    let star = step(0.93, h) * smoothstep(0.10, 0.0, length(fract(high) - 0.5 - 0.6 * (vec2<f32>(hash2(id + 1.0), hash2(id + 2.0)) - 0.5))) * smoothstep(0.02, 0.20, y) * (0.5 + 0.5 * sin(h * 700.0 + u.res.w * (1.0 + 2.0 * fract(h * 90.0))));
    c += (star * (1.0 - soft) * 0.8 + 0.0) * vec3<f32>(0.9, 0.95, 1.0) * (1.0 - shape) + glow_ * (1.0 - 0.75 * shape);
    let around = cover(clamp(q * 0.16, vec2<f32>(-0.4), vec2<f32>(0.4)) + 0.5, 5.6);
    c += (around * 0.7 + vec3<f32>(1.0, 0.92, 0.80) * 0.4) * halo * (0.75 + 0.45 * u.beat.x * on);
    return mix(c, shine * (1.05 + 0.45 * u.beat.x * on), shape);
}
/// How high the water stands. `fine`: how many of the small waves count.
fn water(q: vec2<f32>, fine: i32) -> f32 {
    let t = u.res.w * 0.62 + u.run.y * 0.25; let on = u.beat.w; let big = (0.20 + 0.34 * u.now.x * on * u.rave.x + 0.30 * u.show.z) * (1.0 - 0.55 * u.more.y);
    var p = q; var h = big * (sin(p.y * 0.42 - t * 0.85 + 0.6 * sin(p.x * 0.21 + t * 0.2)) * 0.62 + sin(p.x * 0.33 + p.y * 0.27 - t * 0.6) * 0.38);
    var a = 0.115 * (0.55 + 0.9 * u.rave.x * on); var f = 0.95;
    for (var i = 0; i < fine; i++) {
        let w = p * f + vec2<f32>(t * 0.72, -t * 0.95) * (0.75 + 0.20 * f32(i));
        let s = vec2<f32>(sin(w.x + 1.3 * noise(w * 0.6)), sin(w.y + 1.3 * noise(w * 0.6 + 7.0)));
        // sharp on top, round below
        h += a * (1.0 - pow(abs(s.x * s.y) * 0.5 + 0.5 * abs(s.x + s.y) * 0.5, 0.75)) * 1.25;
        p = rot(0.93) * p; f *= 1.86; a *= 0.47;
    }
    return h;
}
fn draw(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let on = u.beat.w; let t = u.res.w;
    let me = vec2<f32>(0.55 * sin(t * 0.03), t * 0.55); let ride = water(me, 0);
    let ro = vec3<f32>(me.x, 1.28 + ride * 0.75, me.y);
    let roll = 0.030 * sin(t * 0.31) + 0.020 * ride; let q = rot(roll) * p;
    let rd = normalize(vec3<f32>(q.x, q.y + 0.075 + 0.020 * sin(t * 0.23), 1.18));
    let line = smoothstep(0.004, -0.004, rd.y);
    var c = sky(rd, 0.0);
    if (rd.y < 0.012) {
        // down the ray to the water: big strides first, then halves
        let dy = min(rd.y, -0.004); var a = max((ro.y - 1.35) / -dy, 0.3); var b = (ro.y + 0.9) / -dy; b = min(b, 90.0); a = min(a, b);
        var z = a; var was = a;
        // (small steps close by, where a wave could slip through between two of them)
        for (var i = 1; i < 37; i++) { let x = ro + rd * z; if (x.y < water(x.xz, 3)) { break; } was = z; let k = f32(i) / 36.0; z = a + (b - a) * k * k * (0.25 + 0.75 * k); }
        var lo = was; var hi = z; for (var i = 0; i < 5; i++) { let m = 0.5 * (lo + hi); let x = ro + rd * m; if (x.y < water(x.xz, 3)) { hi = m; } else { lo = m; } }
        let x = ro + rd * hi; let e = 0.012 + 0.0035 * hi; let h = water(x.xz, 5);
        var n = normalize(vec3<f32>(h - water(x.xz + vec2<f32>(e, 0.0), 5), e, h - water(x.xz + vec2<f32>(0.0, e), 5)));
        n = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), smoothstep(6.0, 75.0, hi) * 0.86));
        var r = reflect(rd, n); r.y = abs(r.y); r = normalize(r);
        let fr = 0.025 + 0.975 * pow(1.0 - max(dot(-rd, n), 0.0), 5.0);
        let deep = pal(0.15) * 0.010 + vec3<f32>(0.001, 0.004, 0.008);
        var w = deep + pal(0.35) * 0.055 * max(h, 0.0) * (0.4 + 0.6 * max(dot(n, moon_at()), 0.0)) + sky(r, 0.55) * fr * 0.95;
        // the road of light, broken up by the waves
        let g = pow(max(dot(r, moon_at()), 0.0), 190.0);
        w += (cover(vec2<f32>(0.5), 6.0) * 0.8 + vec3<f32>(1.0, 0.90, 0.76) * 0.5) * g * (1.1 + 1.4 * u.beat.x * on);
        // foam where a wave stands too steep
        let crest = h - water(x.xz, 0); let lace = 1.0 - abs(2.0 * noise(x.xz * 5.0 + vec2<f32>(t * 0.30, 0.0) + 1.6 * noise(x.xz * 2.3)) - 1.0); let fine = noise(x.xz * 23.0 - t * 0.5);
        let foam = smoothstep(0.17, 0.40, crest) * smoothstep(0.62, 0.98, lace * (0.72 + 0.45 * fine)) * u.rave.x * on;
        w += vec3<f32>(0.75, 0.85, 1.0) * foam * 0.13 * exp(-hi * 0.05);
        // mist hangs over the horizon
        w = mix(w, sky(normalize(vec3<f32>(rd.x, 0.012, rd.z)), 0.3), smoothstep(22.0, 88.0, hi) * 0.80);
        c = mix(c, w, line);
    }
    return c;
}
