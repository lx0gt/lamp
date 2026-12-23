// Stage lights in the haze. (From lx0's lamp.)
fn draw(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let t = u.run.x;
    let haze = 0.45 + 0.9 * fbm(p * vec2<f32>(2.2, 3.0) + vec2<f32>(t * 0.10, -t * 0.05));
    var c = pal(0.7) * 0.012;
    for (var i = 0; i < 9; i++) {
        let k = f32(i) / 8.0;
        let e = band(0.04 + 0.9 * abs(k - 0.5) * 2.0);
        let o = vec2<f32>((k - 0.5) * u.res.z * 0.92, 0.56);
        let a = sin(t * (0.34 + 0.05 * f32(i % 3)) + k * 6.0) * 0.55 - (k - 0.5) * 0.9;
        let q = rot(-a) * (p - o);
        let along = -q.y;
        let wide = 0.006 + along * (0.055 + 0.05 * e);
        let edge = exp(-pow(q.x / max(wide, 0.001), 2.0) * 1.6);
        let b = step(0.0, along) * edge * exp(-along * 1.15) * haze;
        c += pal(k * 0.9 + floor(u.beat.y / 8.0) * 0.21) * b * (0.05 + 1.25 * e * e + 0.35 * u.beat.x);
        c += mix(pal(k * 0.9), vec3<f32>(1.0), 0.6) * glow(length(p - o - vec2<f32>(0.0, -0.05)), 0.012) * (0.15 + 2.2 * e * e);
    }
    // the crowd
    let x = p.x * 15.0; let id = floor(x);
    let up = 0.030 * u.beat.x * step(0.35, hash2(vec2<f32>(id, 2.0)));
    var head = 1.0;
    for (var j = -1; j <= 1; j++) {
        let n = id + f32(j);
        let hh = -0.415 + 0.055 * hash2(vec2<f32>(n, 8.0)) + up;
        let hx = (n + 0.5 + 0.3 * (hash2(vec2<f32>(n, 5.0)) - 0.5)) / 15.0;
        head = min(head, min(length((p - vec2<f32>(hx, hh)) * vec2<f32>(1.15, 1.0)) - 0.024, sd_rect(p - vec2<f32>(hx, hh - 0.115), vec2<f32>(0.038, 0.085), 0.03)));
    }
    return mix(c, vec3<f32>(0.0) + pal(0.5) * 0.02, smoothstep(0.002, -0.002, head));
}
