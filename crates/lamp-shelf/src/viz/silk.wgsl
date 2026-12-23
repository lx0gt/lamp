// Folds of cloth in the song's colours. Bass moves the big folds, highs run along the threads.
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let t = u.run.x * 0.16;
    var p = rot(0.35) * p0 * 1.55;
    var h = 0.0; var a = 1.0;
    var g = vec2<f32>(0.0);
    for (var i = 0; i < 5; i++) {
        let k = f32(i);
        let ph = p.x * (1.7 + k * 0.9) + sin(p.y * (1.3 + k * 0.7) + t * (1.1 + k * 0.3) + k * 1.9) * (1.35 + 0.25 * u.now.x) + t * (0.9 - k * 0.22);
        h += sin(ph) * a; g += a * cos(ph) * vec2<f32>(1.7 + k * 0.9, 1.6);
        p = rot(0.7) * p + vec2<f32>(0.31, -0.17);
        a *= 0.62;
    }
    let n = normalize(vec3<f32>(-g * 0.42, 1.0));
    let l = normalize(vec3<f32>(0.5 * sin(t), 0.7, 0.55));
    let dif = max(dot(n, l), 0.0);
    let hi = pow(max(dot(reflect(-l, n), vec3<f32>(0.0, 0.0, 1.0)), 0.0), 22.0);
    let sheen = pow(1.0 - n.z, 2.2);
    let e = band(0.5 + 0.5 * sin(h * 1.7));
    var c = pal(h * 0.13 + t * 0.12) * (0.035 + 0.62 * dif * dif) * (0.65 + 0.55 * e);
    c += pal(h * 0.13 + 0.35) * sheen * (0.35 + 0.8 * u.beat.x);
    let thread = 0.5 + 0.5 * sin(dot(p0, vec2<f32>(620.0, 260.0)) + h * 9.0);
    c += vec3<f32>(1.0, 0.96, 0.9) * hi * (0.35 + 0.55 * u.now.z * thread);
    return c;
}
