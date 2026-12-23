// A striped sun going down behind the water. (From lx0's lamp.)
fn sky(p: vec2<f32>) -> vec3<f32> {
    var c = mix(u.c0.rgb * 0.62, u.c2.rgb * 0.10 + vec3<f32>(0.004, 0.003, 0.012), smoothstep(-0.05, 0.5, p.y));
    let r = 0.27 + 0.012 * u.beat.x;
    let q = p - vec2<f32>(0.0, 0.13);
    let d = length(q);
    let y = (q.y + r) / (2.0 * r);
    let gap = smoothstep(0.0, 0.03, abs(fract(y * 9.0 - u.run.x * 0.10) - 0.5) * 2.0 - (0.72 - y * 0.85));
    let sun = mix(mix(u.c0.rgb, vec3<f32>(1.0, 0.30, 0.35), 0.3), vec3<f32>(1.0, 0.83, 0.42), y);
    c = mix(c, sun * (1.35 + 0.7 * u.beat.x), smoothstep(r, r - 0.003, d) * clamp(gap, 0.0, 1.0));
    c += u.c0.rgb * 0.35 * exp(-max(d - r, 0.0) * 8.0) * (0.6 + 0.6 * u.now.w);
    // the skyline is the song
    let col = floor(p.x * 34.0);
    let h = 0.012 + 0.16 * band(clamp(abs(col) / 30.0, 0.0, 1.0)) * (0.55 + 0.45 * hash2(vec2<f32>(col, 3.0)));
    let win = step(0.55, hash2(vec2<f32>(col * 3.0 + floor(fract(p.x * 34.0) * 3.0), floor(p.y * 120.0)))) * step(0.25, fract(p.y * 120.0));
    let b = step(p.y, h) * step(0.06, fract(p.x * 34.0));
    return mix(c, vec3<f32>(0.004, 0.003, 0.009) + u.c1.rgb * win * 0.35 * step(p.y, h - 0.006), b);
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let p = p0 + vec2<f32>(0.0, 0.10);
    if (p.y > 0.0) { return sky(p); }
    let z = 0.05 / (0.012 - p.y);
    let rip = (noise(vec2<f32>(p.x * z * 5.0, z * 9.0 + u.run.x * 1.4)) - 0.5) * (0.05 + 0.05 * u.now.x) * -p.y * 6.0;
    let c = sky(vec2<f32>(p.x + rip, -p.y * 1.05 + abs(rip) * 0.6));
    return c * (0.62 - 0.6 * clamp(-p.y, 0.0, 0.5)) + u.c0.rgb * 0.02;
}
