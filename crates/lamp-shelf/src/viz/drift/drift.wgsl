// A phone film of an old saloon going sideways, cut to the song the way people cut them: it jumps at you on the beat.
// (Everything in the film itself is made by drift.rs.) u.road: zoom, across, up, tilt. u.gait: flash, colours apart, pop, grey. u.tune.w: black.
@group(0) @binding(8) var film: texture_2d_array<f32>;
fn rgb(uv: vec2<f32>) -> vec3<f32> { let y = textureSampleLevel(film, smp, uv, 0, 0.0).rgb; return vec3<f32>(y.x + 1.402 * y.z, y.x - 0.344 * y.y - 0.714 * y.z, y.x + 1.772 * y.y); }
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let p = rot(u.road.w) * p0 / u.road.x + u.road.yz; let q = vec2<f32>(p.x / u.res.z + 0.5, 0.5 - p.y); let off = vec2<f32>(u.gait.y, 0.0) * (0.3 + length(p0));
    var c = vec3<f32>(rgb(q + off).r, rgb(q).g, rgb(q - off).b); if (u.road.x > 1.02) { let z = (q - 0.5) * (u.road.x - 1.0) * 0.16; c = c * 0.5 + 0.25 * (rgb(q - z) + rgb(q - z * 2.0)); }
    let g = dot(c, vec3<f32>(0.3, 0.6, 0.1)); c = mix(vec3<f32>(g), c, 1.0 + 0.45 * u.gait.z); c = mix(c, smoothstep(vec3<f32>(0.0), vec3<f32>(1.0), c), 0.5 * u.gait.z); c = clamp(c + u.gait.x * 0.55, vec3<f32>(0.0), vec3<f32>(0.985));
    // on its roof: no colour left, and then nothing at all
    c = mix(c, smoothstep(vec3<f32>(0.0), vec3<f32>(1.0), vec3<f32>(dot(c, vec3<f32>(0.3, 0.6, 0.1)))), u.gait.w) * (1.0 - u.tune.w);
    // straight to the screen: undo what the last pass is going to do
    let v = uv - 0.5; let t = pow(c, vec3<f32>(2.2)); let m = max(t.r, max(t.g, max(t.b, 1e-4))); let k = -log(1.0 - min(m, 0.975)) / 1.25; let o = t / m * k; return min(o, vec3<f32>(3.0)) / (1.0 - 0.55 * dot(v, v)) * (1.0 - 0.16 * smoothstep(0.65, 1.6, k));
}
