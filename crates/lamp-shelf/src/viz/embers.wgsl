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
    // drawn together while the song builds up, thrown open by the drop
    let burst = exp(-u.cam.y * 2.4) * u.beat.w; let r = (0.205 + 0.035 * u.now.x + 0.075 * w * (1.0 - 0.6 * u.road.y) + 0.02 * u.beat.x) * (1.0 - 0.42 * u.road.y * u.road.y) + 0.12 * burst;
    let d = abs(length(p) - r);
    let col = pal(a + t * 0.03);
    c += col * (1.0 * glow(d, 0.0036) + 0.055 * glow(d, 0.022)) * (0.35 + 0.65 * u.now.w + u.beat.x) * (0.30 + 0.70 * u.beat.w) * dt; // paused, it still glows
    let front = length(p) - 0.16 - u.cam.y * 0.95; c += col * glow(front, 0.010) * exp(-u.cam.y * 3.0) * step(u.cam.y, 1.4) * 1.6 * u.beat.w * dt;
    // flares: here and there it throws out a thread of light, which the air then carries off
    let cell = floor(a * 150.0); let when = t * 0.9 + hash2(vec2<f32>(cell, 3.0)) * 9.0; let life = fract(when);
    let hot = step(0.955 - 0.05 * u.beat.x, hash2(vec2<f32>(cell, floor(when)))) * sin(life * PI) * u.beat.w;
    let s = hot * glow(length(p) - r - 0.012, 0.0045) * glow((fract(a * 150.0) - 0.5) / 150.0 * TAU * r, 0.0022);
    return c + mix(col, vec3<f32>(1.0), 0.55) * s * (0.35 + 1.4 * u.now.z) * dt;
}
