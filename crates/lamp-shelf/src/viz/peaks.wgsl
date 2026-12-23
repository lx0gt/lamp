// The last seconds of the song as a mountain range, seen from the air at night.
const FAR: f32 = 9.0;
fn ground(p: vec2<f32>) -> f32 {
    // the valley you fly along stays low; the past rolls away in front
    let x = clamp(abs(p.x) / 3.1, 0.0, 1.0);
    let v = textureSampleLevel(past, smp, vec2<f32>(0.015 + 0.97 * x, clamp(p.y / FAR, 0.004, 0.996)), 0.0).r;
    return v * v * 1.55 * smoothstep(0.02, 0.35, x) * (0.55 + 0.45 * smoothstep(0.0, 1.2, p.y));
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let t = u.run.x;
    let p = rot(0.05 * sin(t * 0.13)) * p0;
    let ro = vec3<f32>(0.28 * sin(t * 0.11), 0.95 + 0.06 * u.now.x, -0.55);
    let rd = normalize(vec3<f32>(p.x, p.y - 0.17, 0.80));
    // sky: the cover, far out of focus, and stars
    let sk = clamp(p0.y + 0.16, 0.0, 1.0);
    var sky = pal(0.08 + t * 0.01) * 0.55 * exp(-sk * 6.5) + u.c2.rgb * 0.10 * exp(-sk * 2.0);
    let g = p0 * 95.0; let id = floor(g);
    sky += vec3<f32>(1.0, 0.95, 0.88) * step(0.988, hash2(id)) * smoothstep(0.32, 0.0, length(fract(g) - 0.5)) * (0.25 + 0.75 * hash2(id + 7.0)) * smoothstep(0.02, 0.25, sk) * (0.6 + 0.7 * u.now.z);
    let sun = length(p0 - vec2<f32>(0.0, 0.115));
    sky += pal(0.0) * (smoothstep(0.150, 0.146, sun) * (0.65 + 0.5 * u.beat.x) + 0.20 * exp(-max(sun - 0.146, 0.0) * 9.0));
    var z = 0.25; var hit = -1.0; var prev = 0.25;
    for (var i = 0; i < 72; i++) {
        let q = ro + rd * z;
        let d = q.y - ground(q.xz);
        if (d < 0.004 * z) { hit = z; break; }
        if (z > FAR + 1.0 || q.y > 2.6) { break; }
        prev = z;
        z += max(d * 0.42, 0.018 + 0.012 * z);
    }
    if (hit < 0.0) { return sky; }
    var a = prev; var b = hit;
    for (var i = 0; i < 5; i++) { let m = (a + b) * 0.5; let q = ro + rd * m; if (q.y < ground(q.xz)) { b = m; } else { a = m; } }
    let q = ro + rd * b;
    let e = 0.03;
    let h = ground(q.xz);
    let n = normalize(vec3<f32>(h - ground(q.xz + vec2<f32>(e, 0.0)), e, h - ground(q.xz + vec2<f32>(0.0, e))));
    let col = pal(0.05 + h * 0.42 + abs(q.x) * 0.06);
    var c = col * (0.02 + 0.16 * max(dot(n, normalize(vec3<f32>(0.0, 0.5, 1.0))), 0.0));
    // contour lines of light, brighter the higher they are
    let grid = abs(fract(q.xz * vec2<f32>(5.0, 5.0) + vec2<f32>(0.0, u.run.w * 0.0)) - 0.5);
    let fw = 0.012 + 0.011 * b;
    let line = smoothstep(0.5 - fw * 2.2, 0.5, max(grid.x, grid.y));
    c += col * line * (0.12 + 1.9 * h) * (0.8 + 0.8 * u.beat.x);
    c += mix(col, vec3<f32>(1.0), 0.4) * pow(max(h - 0.55, 0.0), 2.0) * 1.3;
    return mix(c, sky + pal(0.08) * 0.10, smoothstep(FAR * 0.45, FAR, b));
}
