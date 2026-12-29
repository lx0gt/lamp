// A gypsum box hanging under a ceiling, seen from the bed. The same picture as phone/look/ceiling.glsl.
#include <metal_stdlib>
using namespace metal;

struct Room {
    float2 size;
    float t;
    int spots;
    int strips;
    float zoom;
    float2 lift;
    float4 at[12];
    float4 lit[12];
    float4 band[24];
};
constant float HALF_ = 0.92;
constant float DEEP = 0.26;
constant float RIM = 0.10;

static float hash(float2 p) { p = fract(p * float2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
static float noise(float2 p) {
    float2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + float2(1, 0)), f.x), mix(hash(i + float2(0, 1)), hash(i + float2(1, 1)), f.x), f.y);
}
static float3 glow(float4 l) { return pow(max(l.rgb, 0.0), 2.2) * l.a * l.a; }
// where along the edge, 0..1 clockwise from the far left
static float along(float2 p) {
    float2 a = abs(p) + 1e-5;
    if (a.y > a.x) { return p.y < 0.0 ? (p.x / a.y + 1.0) / 8.0 : 0.5 + (1.0 - p.x / a.y) / 8.0; }
    return p.x > 0.0 ? 0.25 + (p.y / a.x + 1.0) / 8.0 : 0.75 + (1.0 - p.y / a.x) / 8.0;
}
static float3 tape(constant Room &r, float k) {
    if (r.strips == 0) { return 0.0; }
    float x = fract(k) * float(r.strips) - 0.5;
    float i = floor(x), f = smoothstep(0.0, 1.0, x - i);
    int n = r.strips, a = (int(i) % n + n) % n;
    return mix(glow(r.band[a]), glow(r.band[(a + 1) % n]), f);
}

struct Out { float4 at [[position]]; };
vertex Out ceiling_v(uint i [[vertex_id]]) {
    float2 p[3] = { float2(-1, -1), float2(3, -1), float2(-1, 3) };
    return { float4(p[i], 0, 1) };
}
fragment float4 ceiling_f(Out in [[stage_in]], constant Room &r [[buffer(0)]]) {
    float2 px = in.at.xy;
    float2 q = (px - 0.5 * r.size) / min(r.size.x, r.size.y) - r.lift;
    float3 eye = float3(0.0, 1.05, -2.55);
    float3 to = normalize(float3(0.0, -0.02, 0.0) - eye), side = float3(1, 0, 0);
    float3 up = cross(to, side);
    if (up.y < 0.0) { up = -up; }
    float3 d = normalize(to * r.zoom + side * q.x + up * q.y);
    float3 all = 0.0, belt = 0.0;
    for (int i = 0; i < r.spots; i++) { all += glow(r.lit[i]); }
    for (int i = 0; i < r.strips; i++) { belt += glow(r.band[i]) / float(max(r.strips, 1)); }
    // light that came back from the floor and the walls
    float3 room = all * 0.020 + belt * 0.05 + float3(0.0016, 0.0015, 0.0020);
    float3 c = 0.0;
    float2 f = eye.xy + d.xy * ((-DEEP - eye.z) / d.z);
    float grainy = noise(px * 0.9) * 0.06 + noise(px * 0.23) * 0.05;
    if (max(abs(f.x), abs(f.y)) < HALF_) {
        c = room * (0.95 + grainy);
        float edge = HALF_ - max(abs(f.x), abs(f.y));
        c *= 0.86 + 0.14 * smoothstep(0.0, 0.05, edge);
        // a shadow gap a hand's width from the edge, like plasterers do it
        c *= 1.0 - 0.45 * (1.0 - smoothstep(0.003, 0.009, abs(edge - 0.11)));
        for (int i = 0; i < r.spots; i++) {
            float2 o = f - r.at[i].xy * 0.56;
            float far = length(o), R = 0.085;
            float3 g = glow(r.lit[i]);
            c += g * 0.16 * exp(-max(far - R, 0.0) * 15.0);
            float ring = smoothstep(R + 0.024, R + 0.020, far) * smoothstep(R - 0.004, R, far);
            float a = atan2(o.y, o.x);
            c = mix(c, (room * 1.6 + g * 0.35) * (0.55 + 0.45 * sin(a * 2.0 + 0.8)) + 0.0012, ring);
            // inside: the reflector, and the bulb at its end
            float in_ = smoothstep(R, R - 0.004, far), wall = smoothstep(0.045, R, far), rays = 0.88 + 0.12 * cos(a * 24.0);
            float3 cup = g * (0.55 + 1.6 * (1.0 - wall)) * rays + room * 0.4 * wall;
            float3 bulb = g * 7.0 + r.lit[i].a * r.lit[i].a * 0.8 * mix(float3(1.0), r.lit[i].rgb, 0.35);
            c = mix(c, mix(cup, bulb, smoothstep(0.052, 0.040, far)), in_);
        }
    } else {
        // its sides, then the ceiling behind it
        bool side_ = false;
        float3 w = 0.0;
        for (int i = 0; i < 2; i++) {
            float e = i == 0 ? (sign(d.x) * HALF_ - eye.x) / d.x : (HALF_ - eye.y) / d.y;
            if (e <= 0.0) { continue; }
            float3 h = eye + d * e;
            if (h.z > -DEEP && h.z < -RIM && abs(i == 0 ? h.y : h.x) < HALF_) { side_ = true; w = h; }
        }
        if (side_) {
            c = room * 0.42 * (0.9 + grainy) + tape(r, along(w.xy)) * 0.05 * smoothstep(-DEEP, -RIM, w.z);
        } else {
            float2 p = eye.xy + d.xy * (-eye.z / d.z);
            float2 b = abs(p) - HALF_;
            float out_ = length(max(b, 0.0)) + min(max(b.x, b.y), 0.0);
            // the strip sits behind the edge: brightest right beside the box, gone an arm's length away
            float3 near_ = 0.0;
            float sum = 0.0;
            for (int i = -4; i <= 4; i++) {
                float x = float(i) * 0.022 * (1.0 + max(out_, 0.0) * 2.5), g = exp(-float(i * i) * 0.12);
                near_ += tape(r, along(p) + x) * g;
                sum += g;
            }
            float h = max(out_ + 0.03, 0.0) * 5.2;
            float fall = 0.95 / (1.0 + h * h) + 0.16 * exp(-max(out_, 0.0) * 1.6);
            c = (near_ / sum * fall * smoothstep(-0.10, 0.015, out_) * 1.9 + room * 0.75) * (0.93 + grainy);
            // the room ends somewhere
            c *= 1.0 - 0.75 * smoothstep(1.5, 2.7, max(abs(p.x) * 0.95, abs(p.y)));
        }
    }
    // beams, in air that isn't quite clean
    float jit = hash(px + fract(r.t) * 91.7);
    float3 air = 0.0;
    for (int j = 0; j < 12; j++) {
        float z = -DEEP - (float(j) + jit) / 12.0 * 1.9, e = (z - eye.z) / d.z;
        if (e <= 0.0) { break; }
        float3 h = eye + d * e;
        float R = 0.06 + (-DEEP - z) * 0.30, dust = 0.55 + 0.9 * noise(h.xy * 3.0 + float2(r.t * 0.05, h.z * 4.0 - r.t * 0.07));
        for (int i = 0; i < r.spots; i++) {
            float2 o = (h.xy - r.at[i].xy * 0.56) / R;
            float n = dot(o, o);
            if (n < 2.56) { air += glow(r.lit[i]) * exp(-n * 2.6) / (R * R * 55.0 + 0.55) * dust; }
        }
    }
    c += air * 0.13;
    // what the eye does with a bright lamp
    for (int i = 0; i < r.spots; i++) {
        float3 v = float3(r.at[i].xy * 0.56, -DEEP) - eye;
        float far = length(d.xy / d.z - v.xy / v.z);
        c += glow(r.lit[i]) * (0.0165 / (0.02 + far * far * 26.0) + 0.020 * exp(-far * 3.2));
    }
    // like film: bright colours turn pale before they turn white
    float l = max3(c.r, c.g, c.b);
    c = mix(c, float3(dot(c, float3(0.33))), smoothstep(1.2, 6.0, l) * 0.55);
    c = pow(1.0 - exp(-c * 1.75), 1.0 / 2.2);
    c += (hash(px + fract(r.t * 7.3) * 53.0) - 0.5) * 0.016;
    return float4(c, 1.0);
}
