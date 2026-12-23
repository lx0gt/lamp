// Rain on the window, the cover blurred behind it. (From lx0's lamp.)
fn drops(uv: vec2<f32>, t: f32, s: f32) -> vec3<f32> {
    let g0 = uv * vec2<f32>(s * 2.0, s);
    let col = floor(g0.x);
    let speed = 0.35 + 0.5 * hash2(vec2<f32>(col, 1.0));
    var g = vec2<f32>(g0.x, g0.y + t * speed + hash2(vec2<f32>(col, 4.0)) * 9.0);
    let id = floor(g); let f = fract(g) - 0.5;
    let h = hash2(id);
    let slip = fract(t * speed * 0.6 + h * 7.0);
    let y = -0.42 + 0.84 * (1.0 - slip * slip);
    let x = (h - 0.5) * 0.55 + 0.07 * sin(uv.y * 34.0 + h * 9.0);
    let q = (f - vec2<f32>(x, -y)) / vec2<f32>(2.0, 1.0);
    let d = smoothstep(0.055, 0.0, length(q));
    let trail = smoothstep(0.028, 0.0, abs(q.x)) * smoothstep(-y, 0.5, -f.y + 0.5) * step(f.y, -y) * 0.25;
    return vec3<f32>(q * d * 7.0, d + trail);
}
fn draw(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let t = u.run.x * 0.55;
    let q = vec2<f32>(p.x, p.y);
    let a = drops(q, t, 4.0); let b = drops(q * 1.7 + 3.1, t * 0.8, 5.0);
    let still = hash2(floor(q * 58.0)); 
    let sd = smoothstep(0.34, 0.1, length(fract(q * 58.0) - 0.5 - 0.3 * (vec2<f32>(hash2(floor(q * 58.0) + 3.0), still) - 0.5))) * step(0.86, still) * (0.5 + 0.5 * sin(t + still * 40.0));
    let n = a.xy + b.xy;
    let wet = clamp(a.z + b.z + sd * 0.7, 0.0, 1.0);
    let look = vec2<f32>(p.x, -p.y) * 0.62 + 0.5 + vec2<f32>(0.02 * sin(t * 0.13), 0.0);
    var c = cover(look, 4.3) * 0.36;
    c = mix(c, cover(look - n * 0.35, 1.6) * 0.85, wet);
    // lightning far away, on the beat
    c += pal(0.3) * u.beat.x * 0.10 * smoothstep(-0.5, 0.6, p.y + 0.3 * noise(p * 3.0 + floor(u.beat.y)));
    c += vec3<f32>(1.0) * smoothstep(0.55, 0.95, wet) * max(n.y - n.x, 0.0) * 0.55;
    // neon signs down in the street
    for (var i = 0; i < 5; i++) {
        let k = f32(i);
        let at = vec2<f32>((k - 2.0) * 0.33 + 0.08 * sin(k * 7.0), -0.26 + 0.07 * sin(k * 3.0));
        let e = band(0.15 + k * 0.18);
        c += pal(k * 0.23) * 0.55 * e * e * exp(-length((p + n * 0.3 - at) * vec2<f32>(1.0, 0.7)) * 9.0);
    }
    return c;
}
