// Flying down a tube papered with the cover. Its ribs light up with the bands.
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let t = u.run.x;
    let p = p0 - 0.10 * vec2<f32>(sin(t * 0.31), cos(t * 0.23));
    let a = atan2(p.y, p.x) + 0.25 * sin(t * 0.17);
    let r = pow(pow(abs(p.x), 5.0) + pow(abs(p.y), 5.0), 0.2) * 0.45 + length(p) * 0.55;
    let z = 0.30 / max(r, 0.004);
    let far = exp(-z * 0.20);
    let s = z + t * 1.35 + u.run.y * 0.5;
    var c = cover(vec2<f32>(a / PI * 1.0, s * 0.33), 1.0 + z * 0.35) * 0.55 * far;
    let cell = floor(s * 1.5);
    let e = band(fract(cell * 0.137));
    let rib = smoothstep(0.42, 0.5, abs(fract(s * 1.5) - 0.5));
    c += pal(cell * 0.11) * rib * (0.05 + 1.9 * e * e) * far;
    let lane = smoothstep(0.47, 0.5, abs(fract(a / TAU * 8.0) - 0.5));
    c += pal(0.4 + t * 0.03) * lane * far * (0.10 + 0.7 * u.now.z * band(0.8));
    c += pal(t * 0.05) * (0.10 + 0.9 * u.beat.x) * exp(-r * 13.0) * (0.4 + u.now.w);
    // the last picture, pushed outward: speed you can feel
    let q = p0 * 0.965; 
    return mix(c, max(c, before(vec2<f32>(q.x / u.res.z + 0.5, 0.5 - q.y)) * 0.93), 0.72 * keep(0.4));
}
