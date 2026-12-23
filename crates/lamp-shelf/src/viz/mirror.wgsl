// The cover in a kaleidoscope.
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let t = u.run.x;
    let n = 6.0 + 2.0 * floor(fract(u.beat.y / 32.0) * 3.0);
    var p = rot(t * 0.045) * p0;
    let r = length(p);
    var a = atan2(p.y, p.x);
    let w = TAU / n;
    a = abs(fract(a / w) * w - w * 0.5);
    p = vec2<f32>(cos(a), sin(a)) * r;
    var q = rot(t * 0.09) * (p * (1.15 - 0.10 * u.now.x) - vec2<f32>(0.32 + 0.12 * sin(t * 0.21), 0.10));
    q = abs(q) - 0.18;
    q = rot(0.8 + 0.2 * sin(t * 0.11)) * q;
    let e = band(clamp(r * 1.25, 0.0, 1.0));
    var c = cover(q * 1.05 + vec2<f32>(0.5 + 0.1 * sin(t * 0.07), 0.5), 0.6) * (0.42 + 1.35 * e);
    // light along the seams
    let seam = exp(-abs(a) * r * 60.0) + exp(-abs(a - w * 0.5) * r * 60.0);
    c += pal(r * 1.4 - t * 0.12) * seam * (0.12 + 0.8 * e * e);
    let ring = fract(r * 2.4 - u.run.y * 0.35);
    c += pal(r + 0.3) * exp(-abs(ring - 0.5) * 26.0) * 0.55 * u.beat.x;
    let z = p0 * (0.985 - 0.012 * u.beat.x);
    return mix(c, before(vec2<f32>(z.x / u.res.z + 0.5, 0.5 - z.y)), 0.55 * keep(0.35));
}
