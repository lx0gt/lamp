// A harp of light: every string is one band, and it swings when that band plays.
fn draw(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let t = u.run.x;
    var c = vec3<f32>(0.0);
    let x = uv.x;
    let env = sin(clamp(x, 0.0, 1.0) * PI);
    for (var i = 0; i < 26; i++) {
        let k = f32(i) / 25.0;
        let e = u.spec[(i + 2) / 4][(i + 2) % 4];
        let y0 = (k - 0.5) * 0.80 + 0.045 * sin(x * 2.2 + t * 0.2 + k * 2.0);
        let n = 1.0 + floor(k * 5.0);
        let swing = sin(x * PI * n) * cos(t * (5.0 + 9.0 * k) + k * 9.0) * e * e * 0.060 + wav(fract(x * 0.9 + k * 0.07)) * e * 0.028 * env;
        let d = abs(p.y - y0 - swing);
        let w = pal(k * 0.8 + t * 0.02) * (0.05 + 1.75 * e * e);
        c += w * (glow(d, 0.0013 + 0.0010 * e) + 0.055 * glow(d, 0.016));
        // a bright bead runs along it
        let bead = length(vec2<f32>((x - fract(t * (0.05 + 0.05 * k) + k * 3.7)) * u.res.z, p.y - y0 - swing));
        c += mix(w, vec3<f32>(1.0), 0.3) * glow(bead, 0.0035) * 1.6 * e;
    }
    return max(c * 0.85, before(uv) * keep(0.004)) + cover(vec2<f32>(p.x, -p.y) * 0.5 + 0.5, 4.0) * 0.022;
}
