// A dance floor that lights up under the song. (From lx0's lamp.)
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let t = u.run.x;
    let p = rot(0.04 * sin(t * 0.2)) * p0;
    let y = p.y - 0.12;
    let hall = exp(-abs(y) * 5.0);
    var c = pal(0.6) * 0.05 * hall + pal(0.2) * 0.20 * hall * u.beat.x;
    if (y < 0.0) {
        let z = 0.20 / -y;
        let w = vec2<f32>(p.x * z * 2.6, z * 1.7 + t * 0.35);
        let id = floor(w); let f = abs(fract(w) - 0.5);
        let h = hash2(id);
        let e = band(fract(h * 5.3 + floor(u.beat.y) * 0.17));
        let on = step(0.45, fract(h + floor(u.beat.y) * 0.37));
        let tile = smoothstep(0.49, 0.44, max(f.x, f.y));
        let lamp = 0.55 + 0.45 * smoothstep(0.5, 0.0, length(f));
        let fade = exp(-z * 0.13);
        c += pal(h * 1.3 + 0.05 * floor(u.beat.y)) * tile * lamp * fade * (0.025 + on * (0.10 + 1.5 * e * e) * (0.55 + 0.9 * u.beat.x));
        c += vec3<f32>(0.5) * 0.02 * tile * fade;
    } else {
        // the ball, and its dots on the wall
        let b = p - vec2<f32>(0.0, 0.33);
        let d = length(b) / 0.105;
        if (d < 1.0) {
            let n = vec3<f32>(b / 0.105, sqrt(1.0 - d * d));
            let lon = atan2(n.x, n.z) + t * 0.5; let lat = asin(n.y);
            let g = vec2<f32>(lon * 5.5 * cos(floor(lat * 6.0) / 6.0), lat * 6.0);
            let id = floor(g);
            let s = pow(hash2(id + floor(t * 1.5)), 5.0);
            c = (pal(hash2(id)) * 0.10 * n.z + vec3<f32>(1.0, 0.97, 0.9) * s * (0.4 + 1.4 * u.now.w)) * smoothstep(0.5, 0.42, max(abs(fract(g.x) - 0.5), abs(fract(g.y) - 0.5)));
        } else {
            let a = atan2(b.y, b.x) + t * 0.13; let r = length(b);
            let g = vec2<f32>(a * 9.0, log(r) * 5.0); let id = floor(g);
            c += pal(hash2(id) * 1.5) * smoothstep(0.30, 0.10, length(fract(g) - 0.5)) * step(0.55, hash2(id + 3.0)) * (0.05 + 0.65 * band(hash2(id + 6.0)) * u.now.w) * smoothstep(0.12, 0.3, r);
        }
    }
    return c;
}
