// A gypsum box hanging under a ceiling, seen from the bed: spots in its face, a strip hidden behind its edge that lights
// the ceiling around it, a little haze in the air. The same picture as phone/Lamp/Look/Ceiling.metal.
precision highp float;
uniform vec2 size; uniform float t; uniform int spots; uniform int strips;
uniform vec4 at[12];   // x, y, -, - of each spot, -1..1
uniform vec4 lit[12];  // its colour and how bright
uniform vec4 band[24]; // the strip, clockwise from the far left corner
const float HALF = 0.92; const float DEEP = 0.26; const float RIM = 0.10;
float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f); return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y); }
vec3 glow(vec4 l) { return pow(l.rgb, vec3(2.2)) * l.a * l.a; }
// where along the edge, 0..1 clockwise from the far left
float along(vec2 p) { vec2 a = abs(p); if (a.y > a.x) { return p.y < 0.0 ? (p.x / a.y + 1.0) / 8.0 : 0.5 + (1.0 - p.x / a.y) / 8.0; } return p.x > 0.0 ? 0.25 + (p.y / a.x + 1.0) / 8.0 : 0.75 + (1.0 - p.y / a.x) / 8.0; }
vec3 tape(float k) { if (strips == 0) return vec3(0.0); float x = fract(k) * float(strips) - 0.5; float i = floor(x), f = smoothstep(0.0, 1.0, x - i); vec3 a = vec3(0.0), b = vec3(0.0); int p = int(mod(i, float(strips))), q = int(mod(i + 1.0, float(strips))); for (int n = 0; n < 24; n++) { if (n == p) a = glow(band[n]); if (n == q) b = glow(band[n]); } return mix(a, b, f); }
void main() {
  vec2 px = gl_FragCoord.xy; px.y = size.y - px.y;
  float k = min(size.x, size.y);
  vec2 q = (px - 0.5 * size) / k;
  // lying under it, a little towards the foot end
  vec3 eye = vec3(0.0, 1.05, -2.55); vec3 to = normalize(vec3(0.0, -0.02, 0.0) - eye); vec3 side = vec3(1.0, 0.0, 0.0); vec3 up = cross(to, side);
  vec3 d = normalize(to * 0.98 + side * q.x + up * -q.y * sign(up.y) * -1.0);
  if (dot(up, vec3(0, 1, 0)) < 0.0) up = -up;
  d = normalize(to * 0.98 + side * q.x + up * q.y);
  vec3 all = vec3(0.0); for (int i = 0; i < 12; i++) { if (i >= spots) break; all += glow(lit[i]); }
  vec3 belt = vec3(0.0); for (int i = 0; i < 24; i++) { if (i >= strips) break; belt += glow(band[i]) / max(float(strips), 1.0); }
  // light that came back from the floor and the walls
  vec3 room = all * 0.020 + belt * 0.05 + vec3(0.0016, 0.0015, 0.0020);
  vec3 c = vec3(0.0); float far = 9.0;
  // the face of the box
  float s = (-DEEP - eye.z) / d.z; vec2 f = eye.xy + d.xy * s;
  float grainy = noise(px * 0.9) * 0.06 + noise(px * 0.23) * 0.05;
  if (max(abs(f.x), abs(f.y)) < HALF) {
    far = s;
    c = room * (0.95 + grainy);
    float edge = HALF - max(abs(f.x), abs(f.y));
    c *= 0.86 + 0.14 * smoothstep(0.0, 0.05, edge);
    // a shadow gap a hand's width from the edge, like plasterers do it
    c *= 1.0 - 0.45 * (1.0 - smoothstep(0.003, 0.009, abs(edge - 0.11)));
    for (int i = 0; i < 12; i++) { if (i >= spots) break;
      vec2 o = f - at[i].xy * 0.56; float r = length(o); vec3 g = glow(lit[i]);
      float R = 0.085;
      c += g * 0.16 * exp(-max(r - R, 0.0) * 15.0);
      // the ring around it
      float ring = smoothstep(R + 0.024, R + 0.020, r) * smoothstep(R - 0.004, R, r);
      float a = atan(o.y, o.x);
      c = mix(c, (room * 1.6 + g * 0.35) * (0.55 + 0.45 * sin(a * 2.0 + 0.8)) + 0.0012, ring);
      // inside: the reflector, and the bulb at its end
      float in_ = smoothstep(R, R - 0.004, r);
      float wall = smoothstep(0.045, R, r); float rays = 0.88 + 0.12 * cos(a * 24.0);
      vec3 cup = g * (0.55 + 1.6 * (1.0 - wall)) * rays + room * 0.4 * wall;
      vec3 bulb = g * 7.0 + pow(lit[i].a, 2.0) * 0.8 * mix(vec3(1.0), lit[i].rgb, 0.35);
      c = mix(c, mix(cup, bulb, smoothstep(0.052, 0.040, r)), in_);
    }
  } else {
    // its sides, then the ceiling behind it
    bool wall_ = false; vec3 w = vec3(0.0);
    for (int i = 0; i < 2; i++) {
      float e = i == 0 ? (sign(eye.x + 0.0001) * HALF - eye.x) / d.x : (HALF - eye.y) / d.y;
      if (e <= 0.0) continue; vec3 h = eye + d * e;
      if (h.z > -DEEP && h.z < -RIM && abs(i == 0 ? h.y : h.x) < HALF) { wall_ = true; w = h; far = e; }
    }
    float z = -eye.z / d.z; vec2 p = eye.xy + d.xy * z;
    if (wall_) {
      c = room * 0.42 * (0.9 + grainy) + tape(along(w.xy)) * 0.05 * smoothstep(-DEEP, -RIM, w.z);
    } else {
      far = z;
      float out_ = length(max(abs(p) - HALF, 0.0)) + min(max(abs(p.x) - HALF, abs(p.y) - HALF), 0.0);
      // the strip sits behind the edge: brightest right beside the box, gone an arm's length away
      vec3 near_ = vec3(0.0); float sum = 0.0;
      for (int i = -4; i <= 4; i++) { float x = float(i) * 0.022 * (1.0 + max(out_, 0.0) * 2.5); float g_ = exp(-float(i * i) * 0.12); near_ += tape(along(p) + x) * g_; sum += g_; }
      near_ /= sum;
      float fall = 0.95 / (1.0 + pow(max(out_ + 0.03, 0.0) * 5.2, 2.0)) + 0.16 * exp(-max(out_, 0.0) * 1.6);
      float under = smoothstep(-0.10, 0.015, out_);
      c = (near_ * fall * under * 1.9 + room * 0.75) * (0.93 + grainy);
      // the room ends somewhere
      c *= 1.0 - 0.75 * smoothstep(1.5, 2.7, max(abs(p.x) * 0.95, abs(p.y)));
    }
  }
  // beams, in air that isn't quite clean
  float jit = hash(px + fract(t) * 91.7);
  vec3 air = vec3(0.0);
  for (int j = 0; j < 14; j++) {
    float z = -DEEP - (float(j) + jit) / 14.0 * 1.9;
    float e = (z - eye.z) / d.z; if (e <= 0.0) break;
    vec3 h = eye + d * e; float down = -DEEP - z;
    float dust = 0.55 + 0.9 * noise(h.xy * 3.0 + vec2(t * 0.05, h.z * 4.0 - t * 0.07));
    for (int i = 0; i < 12; i++) { if (i >= spots) break;
      float R = 0.06 + down * 0.30; float r = length(h.xy - at[i].xy * 0.56) / R;
      if (r < 1.6) air += glow(lit[i]) * exp(-r * r * 2.6) / (R * R * 55.0 + 0.55) * dust;
    }
  }
  c += air * 0.11;
  // what the eye does with a bright lamp
  for (int i = 0; i < 12; i++) { if (i >= spots) break;
    vec3 v = vec3(at[i].xy * 0.56, -DEEP) - eye; vec2 o = d.xy / d.z - v.xy / v.z; float r = length(o); vec3 g = glow(lit[i]);
    c += g * (0.030 / (0.02 + r * r * 26.0) * 0.55 + 0.020 * exp(-r * 3.2));
  }
  // like film: bright colours turn pale before they turn white
  float l = max(c.r, max(c.g, c.b)); c = mix(c, vec3(dot(c, vec3(0.33))), smoothstep(1.2, 6.0, l) * 0.55);
  c = 1.0 - exp(-c * 1.75);
  c = pow(c, vec3(1.0 / 2.2));
  c += (hash(px + fract(t * 7.3) * 53.0) - 0.5) * 0.016;
  gl_FragColor = vec4(c, 1.0);
}
