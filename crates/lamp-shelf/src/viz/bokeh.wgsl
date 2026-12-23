// City lights, out of focus. (From lx0's lamp.)
fn draw(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let t = u.run.x;
    var c = mix(vec3<f32>(0.006, 0.006, 0.012), pal(0.6) * 0.05, uv.y);
    for (var l = 0; l < 4; l++) {
        let f = f32(l);
        let s = 2.2 + f * 1.55;
        let g = (p + vec2<f32>(t * 0.012 * (4.0 - f), 0.03 * sin(t * 0.1 + f))) * s + f * 17.3;
        let id = floor(g);
        for (var j = 0; j < 9; j++) {
            let o = vec2<f32>(f32(j % 3) - 1.0, f32(j / 3) - 1.0);
            let k = id + o;
            let h = hash2(k + f * 3.1);
            let at = o + 0.5 + 0.38 * (vec2<f32>(hash2(k + 1.7), hash2(k + 5.3)) * 2.0 - 1.0);
            let r = 0.18 + 0.24 * hash2(k + 9.1);
            // six blades, like a real lens
            let q = rot(0.4) * (fract(g) - at);
            let a = atan2(q.y, q.x);
            let d = length(q) * cos((fract(a / TAU * 6.0) - 0.5) * TAU / 6.0) / r;
            let e = band(h);
            let disc = smoothstep(1.0, 0.94, d) * (0.45 + 0.75 * smoothstep(0.55, 0.98, d));
            c += pal(h * 1.7) * disc * step(0.42, hash2(k + 2.2)) * (0.035 + 0.75 * e * e) * (1.0 - 0.18 * f);
        }
    }
    return c;
}
