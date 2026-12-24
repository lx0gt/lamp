// The wave as a ring of fire; what it leaves behind drifts outward through moving air.
fn draw(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let dt = u.beat.z * 60.0;
    let t = u.run.x;
    let n = vec2<f32>(fbm(p * 3.1 + vec2<f32>(t * 0.23, 1.7)), fbm(p * 3.1 + vec2<f32>(5.2, -t * 0.19))) - 0.47;
    var q = p * (1.0 - (0.0075 + 0.013 * u.beat.x) * dt);
    q = rot(0.0035 * sin(t * 0.13) * dt) * q + n * 0.0105 * dt;
    let back = vec2<f32>(q.x / u.res.z + 0.5, 0.5 - q.y);
    var c = before(back) * keep(0.10);
    // colours turn a little as they age
    c = mix(c, c.gbr, 0.010 * dt * step(0.001, 1.0));
    let a = atan2(p.y, p.x) / TAU + 0.5;
    let w = ring_wav(a + t * 0.02);
    let r = 0.205 + 0.035 * u.now.x + 0.075 * w + 0.02 * u.beat.x;
    let d = abs(length(p) - r);
    let col = pal(a + t * 0.03);
    c += col * (1.0 * glow(d, 0.0036) + 0.055 * glow(d, 0.022)) * (0.35 + 0.65 * u.now.w + u.beat.x) * (0.30 + 0.70 * u.beat.w) * dt; // paused, it still glows
    // sparks thrown off on the beat
    let g = floor(p * 46.0 + vec2<f32>(0.0, floor(t * 6.0)));
    let s = step(0.9975 - 0.004 * u.beat.x, hash2(g)) * smoothstep(0.5, 0.15, length(fract(p * 46.0) - 0.5)) * step(r, length(p)) * smoothstep(r + 0.22, r, length(p));
    return c + mix(col, vec3<f32>(1.0), 0.5) * s * 2.5 * u.now.z * u.beat.w;
}
