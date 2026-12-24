// A black hole. Light falls round it, so the disc behind it is seen over the top and under the bottom at once. The disc is
// the song: every ring of it a band, the inside deep and fast. The beat runs outward through it, and a drop lights the jets.
fn stars(d: vec3<f32>) -> vec3<f32> {
    // the sky as a cube of six squares, so nothing is squeezed at the poles
    let a = abs(d); var f = vec3<f32>(d.yz / a.x, 1.0);
    if (a.y > a.x && a.y > a.z) { f = vec3<f32>(d.xz / a.y, 2.0); } else if (a.z > a.x) { f = vec3<f32>(d.xy / a.z, 3.0); }
    f.z += 3.0 * step(0.0, dot(d, vec3<f32>(select(0.0, 1.0, f.z < 1.5), select(0.0, 1.0, abs(f.z - 2.0) < 0.5), select(0.0, 1.0, f.z > 2.5))));
    var c = vec3<f32>(0.0);
    for (var i = 0; i < 2; i++) {
        let g = f.xy * (26.0 + 34.0 * f32(i)) + f.z * 17.0; let id = floor(g); let h = hash2(id + f32(i) * 5.0);
        let at = fract(g) - 0.5 - 0.7 * (vec2<f32>(hash2(id + 1.0), hash2(id + 2.0)) - 0.5);
        let on = step(0.90, h) * smoothstep(0.11, 0.0, length(at)) * (0.4 + 0.6 * sin(h * 900.0 + u.res.w * 1.3) + 0.8 * u.now.z * u.beat.w * step(0.97, h));
        c += mix(vec3<f32>(1.0, 0.86, 0.72), vec3<f32>(0.72, 0.84, 1.0), hash2(id + 9.0)) * max(on, 0.0) * 0.9;
    }
    // dust far away, in the cover's colours
    let n = fbm(d.xy * 2.1 + d.z * 1.3 + 4.0);
    return c + cover(d.xy * 0.45 + 0.5 + 0.12 * n, 4.4) * (0.02 + 0.16 * smoothstep(0.35, 0.75, n));
}
fn disc(q: vec3<f32>, d: vec3<f32>) -> vec4<f32> {
    let r = length(q.xz); let k = (r - 2.25) / 5.4;
    if (k < 0.0 || k > 1.0) { return vec4<f32>(0.0); }
    let on = u.beat.w; let e = u.rave.x * on;
    let speed = 1.9 / pow(r, 1.5); let a = atan2(q.z, q.x);
    // two copies of the swirl, one fading in as the other winds up too tight
    let t = u.run.x * 1.35 + u.run.y * 0.25; var gas = 0.0;
    for (var i = 0; i < 2; i++) {
        let w = fract(t * 0.05 + f32(i) * 0.5); let turn = a + speed * (w - 0.5) * 34.0;
        let at = vec2<f32>(cos(turn), sin(turn)) * r;
        let n = fbm(at * vec2<f32>(1.1, 1.1) + f32(i) * 7.0) * 0.6 + 0.55 * noise(vec2<f32>(r * 7.5 + 3.0 * noise(at * 0.9), turn * 1.5 + f32(i) * 9.0));
        gas += n * (1.0 - abs(w * 2.0 - 1.0));
    }
    gas = smoothstep(0.24, 0.92, gas);
    let b = band(0.02 + 0.90 * k) * on;
    let wave = glow(k - 1.25 * u.rave.y, 0.045) * (1.0 - u.rave.y) * on;
    let edge = smoothstep(0.0, 0.05, k) * smoothstep(1.0, 0.45, k);
    let heat = (0.22 + 1.7 * b * b + 1.5 * wave * (0.25 + e) + 0.95 * u.show.z) * (0.30 + 1.30 * gas) * edge * (1.0 + 2.6 * exp(-k * 9.0));
    // coming toward you it's brighter and bluer, going away dimmer and redder
    let to = dot(normalize(vec3<f32>(-q.z, 0.0, q.x)), -d); let boost = pow(1.0 + 0.50 * to, 2.1);
    let col = mix(mix(vec3<f32>(1.0, 0.90, 0.78), pal(0.05 + k * 0.55 + u.run.x * 0.01), smoothstep(-0.05, 0.42, k)), vec3<f32>(0.80, 0.90, 1.0), clamp(to * 0.45, 0.0, 0.4));
    return vec4<f32>(col * heat * boost * 0.88, clamp(edge * (0.35 + 0.75 * gas), 0.0, 0.93));
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let on = u.beat.w; let t = u.run.x; let beat = u.beat.x * on;
    let far = 12.4 - 1.1 * u.rave.x * on - 0.45 * beat - 1.6 * u.show.z; let up = 0.155 + 0.075 * sin(t * 0.047); let round = t * 0.030;
    let p = rot(0.20 + 0.10 * sin(t * 0.031)) * p0;
    let ro = far * vec3<f32>(cos(up) * sin(round), sin(up), cos(up) * cos(round));
    let w = normalize(-ro); let s = normalize(cross(w, vec3<f32>(0.0, 1.0, 0.0))); let v = cross(s, w);
    var d = normalize(s * p.x + v * p.y + w * 1.02); var q = ro;
    let h = cross(q, d); let spin = dot(h, h);
    var c = vec3<f32>(0.0); var left = 1.0; var fell = false; var jet = 0.0;
    let grain = hash2(p0 * 913.0 + fract(u.res.w)) * 0.25;
    q += d * grain;
    for (var i = 0; i < 110; i++) {
        let r2 = dot(q, q); let r = sqrt(r2);
        if (r < 1.0) { fell = true; break; }
        if (r > far + 4.0 && dot(q, d) > 0.0) { break; }
        let step_ = clamp(r * 0.105, 0.05, 1.1);
        // light bends toward it, more the nearer it comes
        d += -1.5 * spin * q / (r2 * r2 * r) * step_;
        let n = q + d * step_;
        if (q.y * n.y < 0.0) {
            let at = q + (n - q) * (q.y / (q.y - n.y)); let g = disc(at, normalize(d));
            c += g.rgb * left; left *= 1.0 - g.a;
        }
        let axis = length(n.xz); let high = abs(n.y);
        jet += step_ * exp(-axis * axis / (0.030 + 0.012 * high * high)) * smoothstep(0.7, 1.5, high) * exp(-high * 0.20) * (0.6 + 0.4 * sin(high * 3.0 - u.res.w * 14.0));
        q = n;
    }
    if (!fell) { c += stars(normalize(d)) * left; }
    c += mix(pal(0.45 + t * 0.01), vec3<f32>(1.0), 0.45) * jet * left * (0.02 * u.now.x * on + 0.16 * beat * u.rave.x + 1.5 * u.show.z);
    // everything smears a little when it goes off
    let k = p0 * (1.0 - 0.018 * u.show.z);
    return mix(c, before(vec2<f32>(k.x / u.res.z + 0.5, 0.5 - k.y)), (0.12 + 0.34 * u.show.z) * keep(0.3));
}
