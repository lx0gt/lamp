// Smoke and sand: soft puffs that face the phone.
struct Puff { @builtin(position) at: vec4<f32>, @location(0) q: vec2<f32>, @location(1) k: vec4<f32>, @location(2) z: f32, @location(3) lit: vec3<f32> };
@vertex
fn vs(@builtin(vertex_index) i: u32, @location(0) a: vec4<f32>, @location(1) b: vec4<f32>) -> Puff {
    // a: where, how big. b: how thick, sand or smoke, which one, how old
    var o: Puff; let q = vec2<f32>(f32(i & 1u) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0); let e = eye(d.cam.xyz); let c = a.xyz - vec3<f32>(0.0, 0.0, d.mood.w); let z = dot(c, e.ahead);
    let p = vec2<f32>(dot(c, e.right), dot(c, e.up)) + q * a.w; o.at = vec4<f32>(p.x / d.cam.w / d.pan.w, p.y / d.cam.w, z * 0.5, max(z, 0.01)); if (z < 0.4) { o.at = vec4<f32>(9.0, 9.0, 0.5, 1.0); } o.q = q; o.k = b; o.z = a.z + q.y * a.w;
    // at night: a little from this side, more through it from the other, and the truck's own
    o.lit = mix(vec3<f32>(1.0), vec3<f32>(0.012, 0.013, 0.017) + LAMP * (0.17 * near_(a.xy) + 0.13) + beams(a.xyz + (e.right * q.x + e.up * q.y) * a.w * 0.8) * 0.42, d.tune.z); return o;
}
@fragment
fn fs(i: Puff) -> @location(0) vec4<f32> {
    let r = length(i.q); if (r > 1.0) { discard; }
    let s = i.k.z * 37.0; let n = fbm(i.q * 1.7 + vec2<f32>(s, i.k.w * 0.35)) * 1.15 + 0.35 * noise(i.q * 6.0 + vec2<f32>(s * 1.7, -i.k.w)) ; let body = smoothstep(1.0, 0.15, r + (0.62 - n) * 0.75);
    let a = clamp(body * i.k.x * smoothstep(-0.10, 0.35, i.z), 0.0, 1.0);
    let lit = 0.62 + 0.50 * clamp(0.5 + 0.45 * i.q.y + 0.40 * i.q.x + (n - 0.55) * 0.9, 0.0, 1.0); let c = mix(vec3<f32>(0.74, 0.70, 0.65), vec3<f32>(0.68, 0.545, 0.41), i.k.y * (1.0 - 0.45 * d.tune.z)) * lit * vec3<f32>(1.03, 0.98, 0.92) * i.lit;
    return vec4<f32>(c * a, a);
}
