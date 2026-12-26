// The loops from the wall at the rave, all the way up. Each one leaves a bit of itself behind for the next.
fn draw(uv: vec2<f32>, p: vec2<f32>) -> vec3<f32> {
    let n = floor(u.show.y + 0.5); let e = u.rave.x; let hard = smoothstep(0.35, 0.75, e);
    let len = select(32.0, 8.0, hard > 0.5); let cut = floor(n / len); let k = push(hard);
    let strip = floor(uv.y * 14.0 + 9.0 * hash2(vec2<f32>(n, 1.0))); let torn = step(0.78, hash2(vec2<f32>(strip, n))) * hard;
    var q = p * 2.0; q.x += torn * (hash2(vec2<f32>(strip, n + 9.0)) - 0.5) * 0.5 * u.beat.x;
    let which = i32(rest(cut * 4.0, 9.0)); let seed = step(0.5, hash2(vec2<f32>(cut, 8.0)));
    var c = loop_(q, which, u.run.x * (0.55 + 0.35 * hard), k, seed);
    // what was there a moment ago, pulled toward you
    let back = before((uv - 0.5) * (0.985 - 0.02 * k) + 0.5);
    c = mix(c, max(c, back * 0.93), 0.55 * u.beat.w);
    // blocks of the last picture that didn't get the message
    let block = floor(uv * u.res.xy / (u.res.y / 24.0)); let stuck = step(1.0 - 0.30 * hard * smoothstep(0.5, 0.0, u.rave.y) * u.beat.w, hash2(block + n * 3.7));
    c = mix(c, before(uv - (vec2<f32>(hash2(vec2<f32>(n, 5.0)), hash2(vec2<f32>(n, 6.0))) - 0.5) * 0.03), stuck * 0.9);
    c = c * (1.0 + (hash2(uv * u.res.xy + fract(u.res.w) * 71.0) - 0.5) * 0.08);
    return min(c, vec3<f32>(6.0));
}
