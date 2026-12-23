// The song's own record, turning, its grooves cut by the sound. (From lx0's lamp.)
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let t = u.res.w;
    var c = cover(vec2<f32>(p0.x, -p0.y) * 0.5 + 0.5, 4.0) * 0.10;
    // seen at a slant
    let ro = vec3<f32>(0.0, 1.05, -1.35);
    let f = normalize(vec3<f32>(0.0, -0.80, 1.0));
    let up = normalize(cross(f, vec3<f32>(1.0, 0.0, 0.0)));
    let rd = normalize(f * 1.25 + vec3<f32>(1.0, 0.0, 0.0) * p0.x + up * p0.y);
    let k = -ro.y / rd.y;
    let q = (ro + rd * k).xz - vec2<f32>(0.10, 0.02);
    let r = length(q);
    let spin = u.run.x * 1.4;
    let a = atan2(q.y, q.x);
    c += pal(0.1) * 0.45 * exp(-max(r - 1.0, 0.0) * 5.0) * (0.15 + 0.9 * u.beat.x);
    if (r < 1.0) {
        var v = vec3<f32>(0.010);
        let g = band(1.0 - (r - 0.36) / 0.62);
        let groove = 0.5 + 0.5 * sin(r * 430.0 + ring_wav(a / TAU + spin / TAU) * 7.0 * g);
        let shine = pow(abs(cos(a - 0.7)), 34.0) + 0.7 * pow(abs(cos(a + 0.95)), 52.0);
        v += vec3<f32>(0.42, 0.41, 0.43) * shine * (0.35 + 0.65 * groove) * smoothstep(0.35, 0.42, r);
        // each groove glows as it plays
        v += pal(r * 0.8 + 0.1) * groove * g * g * (0.55 + 0.5 * u.beat.x) * smoothstep(0.35, 0.40, r) * smoothstep(1.0, 0.94, r);
        if (r < 0.34) {
            let l = rot(spin) * q / 0.68;
            v = cover(vec2<f32>(l.x, -l.y) + 0.5, 0.0) * 0.85;
            v = mix(v, vec3<f32>(0.02), smoothstep(0.021, 0.017, r));
        }
        c = mix(c, v, smoothstep(1.0, 0.996, r));
    }
    return c;
}
