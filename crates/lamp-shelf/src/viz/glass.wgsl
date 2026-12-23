// A drop of liquid glass that takes the shape of the sound, with the cover seen through it.
fn body(p: vec3<f32>) -> f32 {
    let t = u.run.x;
    let r = length(p);
    let d = p / max(r, 1e-3);
    let a = band(0.10 + 0.10 * sin(d.y * 2.0 + t * 0.3));
    let b = band(0.45 + 0.15 * sin(d.x * 3.0 - t * 0.2));
    let c = band(0.80 + 0.15 * d.z);
    var s = sin(d.x * 2.3 + t * 0.7) * sin(d.y * 2.1 - t * 0.6) * sin(d.z * 2.6 + t * 0.5) * (0.05 + 0.24 * a);
    s += sin(d.x * 6.1 - t * 1.1) * sin(d.y * 5.7 + t * 0.9) * sin(d.z * 6.4) * (0.01 + 0.07 * b);
    s += sin(d.x * 17.0 + t) * sin(d.y * 15.0) * sin(d.z * 16.0 - t) * 0.012 * c;
    return (r - 0.62 - 0.05 * u.beat.x - s) * 0.55;
}
fn room(d: vec3<f32>) -> vec3<f32> {
    let t = u.run.x;
    let m = 2.6 * sqrt(d.x * d.x + d.y * d.y + (d.z + 1.0) * (d.z + 1.0));
    var c = cover(d.xy / m + 0.5, 3.0) * 0.55;
    c += pal(0.0 + t * 0.02) * 3.2 * smoothstep(0.90, 0.97, dot(d, normalize(vec3<f32>(0.5, 0.8, -0.35))));
    c += pal(0.5 + t * 0.02) * 1.3 * smoothstep(0.75, 0.98, dot(d, normalize(vec3<f32>(-0.85, -0.1, -0.4))));
    return c;
}
fn draw(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let ro = vec3<f32>(0.0, 0.0, -2.6);
    let rd = normalize(vec3<f32>(p, 1.45));
    var bg = cover(vec2<f32>(p.x, -p.y) * 0.62 + 0.5, 3.6) * 0.16 * (1.0 - 0.8 * dot(p, p));
    let halo = length(p);
    bg += pal(u.run.x * 0.03) * 0.30 * exp(-max(halo - 0.30, 0.0) * 6.0) * (0.35 + 1.0 * u.beat.x);
    var t = 1.5; var ok = false; var near = 9.0;
    for (var i = 0; i < 56; i++) {
        let d = body(ro + rd * t);
        near = min(near, d);
        if (d < 0.0015) { ok = true; break; }
        t += d;
        if (t > 4.0) { break; }
    }
    if (!ok) { return bg; }
    let q = ro + rd * t;
    let e = vec2<f32>(0.004, 0.0);
    let n = normalize(vec3<f32>(body(q + e.xyy) - body(q - e.xyy), body(q + e.yxy) - body(q - e.yxy), body(q + e.yyx) - body(q - e.yyx)));
    let fr = pow(1.0 - max(dot(-rd, n), 0.0), 3.5);
    let back = room(reflect(rd, n));
    // each colour bends a little differently
    let a = refract(rd, n, 0.76); let b = refract(rd, n, 0.71);
    let thru = vec3<f32>(room(vec3<f32>(a.xy, -a.z)).r, room(vec3<f32>(mix(a.xy, b.xy, 0.5), -a.z)).g, room(vec3<f32>(b.xy, -b.z)).b);
    var c = thru * mix(vec3<f32>(1.0), pal(n.y * 0.2 + u.run.x * 0.02), 0.45) * 1.25;
    c = mix(c, back, clamp(0.10 + fr, 0.0, 1.0));
    c += (0.5 + 0.5 * cos(TAU * (vec3<f32>(0.0, 0.33, 0.67) + fr * 1.6 + n.y * 0.4))) * fr * 0.35;
    return mix(c, bg, smoothstep(0.55, 1.0, fr) * 0.25);
}
