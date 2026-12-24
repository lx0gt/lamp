// A sheet of satin in the song's colours, wind under it. The beat goes through it as one long wave, the bass lifts the
// big folds, and the light runs along the threads.
fn fold(x: f32, k: f32) -> f32 {
    // round on top, creased below, the way hanging cloth falls
    let s = 0.5 + 0.5 * sin(x);
    return s * s * (1.0 - k) + (1.0 - sqrt(1.0 - s * s * 0.985)) * k;
}
fn sheet(p: vec2<f32>) -> f32 {
    let t = u.run.x * 0.20; let e = u.rave.x * u.beat.w;
    var q = p + 0.32 * vec2<f32>(sin(p.y * 1.7 + t * 0.9) + 0.5 * sin(p.y * 3.1 - t * 0.7 + 1.0), sin(p.x * 1.3 - t * 0.6) + 0.5 * sin(p.x * 2.9 + t * 0.5));
    let big = 0.62 + 0.22 * u.now.x * u.beat.w;
    var h = big * fold(q.x * 3.4 + q.y * 1.5 + t * 1.3 + 0.9 * sin(q.y * 1.1 - t), 0.55);
    q = rot(0.55) * q + 0.10 * vec2<f32>(sin(q.y * 4.3 + t * 1.7), cos(q.x * 3.7 - t * 1.4));
    h += (0.30 + 0.16 * e) * fold(q.x * 6.1 - q.y * 1.2 - t * 1.6 + 1.3 * sin(q.y * 1.9 + t * 0.8), 0.65);
    q = rot(-0.95) * q;
    h += 0.105 * fold(q.x * 11.0 + 2.0 * sin(q.y * 2.6 - t * 1.2) + t * 2.0, 0.5);
    // the beat, on its way across
    let far = dot(p, vec2<f32>(0.80, 0.42)); let at = -1.5 + 3.2 * u.rave.y;
    h += (0.16 + 0.34 * e) * u.beat.w * exp(-pow((far - at) * 3.6, 2.0)) * (1.0 - u.rave.y * 0.55) * (1.0 - 0.6 * u.more.y);
    return h;
}
fn draw(uv: vec2<f32>, p0: vec2<f32>) -> vec3<f32> {
    let t = u.run.x * 0.20; let p = p0 * (1.30 - 0.05 * u.beat.x * u.beat.w) + vec2<f32>(t * 0.12, 0.05 * sin(t * 0.7));
    let e = 0.006; let h = sheet(p);
    let g = vec2<f32>(sheet(p + vec2<f32>(e, 0.0)) - sheet(p - vec2<f32>(e, 0.0)), sheet(p + vec2<f32>(0.0, e)) - sheet(p - vec2<f32>(0.0, e))) / (2.0 * e);
    let n = normalize(vec3<f32>(-g * 0.42, 1.0));
    let v = vec3<f32>(0.0, 0.0, 1.0);
    let l1 = normalize(vec3<f32>(-0.55 + 0.25 * sin(t * 0.8), 0.72, 0.62)); let l2 = normalize(vec3<f32>(0.85, -0.25 + 0.2 * cos(t * 0.6), 0.45));
    // satin shines across its threads, not along them
    let along = normalize(vec3<f32>(0.34, 0.94, -(0.34 * n.x + 0.94 * n.y) / max(n.z, 0.05)));
    let shine = vec2<f32>(dot(along, normalize(l1 + v)), dot(along, normalize(l2 + v)));
    let s1 = pow(max(1.0 - shine.x * shine.x, 0.0), 34.0) * smoothstep(-0.05, 0.45, dot(n, l1));
    let s2 = pow(max(1.0 - shine.y * shine.y, 0.0), 26.0) * smoothstep(-0.05, 0.45, dot(n, l2));
    let deep = smoothstep(-0.05, 0.85, h);
    let tone = 0.10 * h + 0.16 * p.x + 0.10 * p.y + t * 0.10;
    let cloth = pal(tone); let turn = pal(tone + 0.33);
    let e1 = band(clamp(0.5 + 0.45 * sin(p.x * 1.4 + t), 0.0, 1.0));
    var c = cloth * (0.012 + 0.34 * max(dot(n, l1), 0.0) * deep * deep) + turn * 0.12 * max(dot(n, l2), 0.0) * deep;
    let thread = 0.90 + 0.10 * sin(dot(p0, vec2<f32>(1180.0, 420.0)) + h * 18.0);
    c += mix(cloth, vec3<f32>(1.0, 0.96, 0.92), 0.42) * s1 * deep * (0.55 + 0.75 * e1 + 0.7 * u.beat.x * u.beat.w) * thread;
    c += mix(turn, vec3<f32>(1.0), 0.18) * s2 * deep * (0.30 + 0.55 * u.now.z * u.beat.w) * thread;
    // light through the thin parts at the edge of a fold
    c += turn * pow(1.0 - n.z, 3.0) * 0.55 * deep;
    // glitter on the drop, sewn in
    let gem = p0 * 95.0; let id = floor(gem); let off = fract(gem) - 0.5 - 0.6 * (vec2<f32>(hash2(id + 3.0), hash2(id + 5.0)) - 0.5);
    let spark = step(0.982, hash2(id)) * smoothstep(0.17, 0.04, length(off)) * pow(max(0.5 + 0.5 * sin(hash2(id + 7.0) * 40.0 + u.res.w * 4.0 + h * 26.0), 0.0), 16.0);
    c += vec3<f32>(1.0, 0.97, 0.90) * spark * (0.4 + 4.5 * u.show.z + 1.5 * u.now.z * u.beat.w) * deep;
    return c;
}
