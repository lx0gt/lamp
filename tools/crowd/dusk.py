"""The drift's place after dark: pano.jpg lit again, by the headlamps of the cars that stand there, by others on this
side of the road, and by phones. `python3 dusk.py pano.jpg out.jpg`. Half the size: there's little to see at night.
What is brighter than white (the lamps) is written close to 255, the shader knows (night_ in world.wgsl)."""
import sys, numpy as np, cv2
src, out = sys.argv[1:3]
im = cv2.imread(src)[:, :, ::-1].astype(np.float32) / 255
h, w = im.shape[:2]
day = im ** 2.2
Y, X = np.mgrid[0:h, 0:w].astype(np.float32)
# where the sky is: as bright and as smooth as it is above, from the top down to the dunes
top = cv2.blur(im[300:420].mean(0, keepdims=True), (301, 1))
row = np.concatenate([np.repeat(im[:, k*992:(k+1)*992].copy()[..., None], 1, -1)[..., 0] for k in range(8)], 1)
smooth = cv2.GaussianBlur(im, (0, 0), 2)
rough = np.abs(im - cv2.GaussianBlur(im, (0, 0), 9)).max(2)
warm = smooth[:, :, 0] - smooth[:, :, 2]          # sand is far more orange than the air
ground = np.maximum(np.clip((warm - 0.20) / 0.10, 0, 1), np.clip((rough - 0.05) / 0.06, 0, 1))
ground[:560] = np.maximum(0, np.clip((rough[:560] - 0.10) / 0.06, 0, 1)) * (Y[:560] > 400)
# below the first dune all of it is ground
first = np.full(w, 700.)
soft = cv2.blur(np.clip((warm - 0.20) / 0.10, 0, 1), (41, 5))
for x in range(w):
    k = np.nonzero(soft[540:760, x] > 0.6)[0]
    first[x] = 540 + k[0] if len(k) else 700
first = cv2.GaussianBlur(cv2.medianBlur(first.astype(np.float32).reshape(1, -1), 5), (0, 0), 14).reshape(-1)
low = np.clip((Y - first[None] + 3) / 5, 0, 1)
ground = np.maximum(ground, low)[..., None]
el = 8.4467 - Y / 75
rng = np.random.default_rng(5)
def line(n, s):
    a = rng.random(n + 3); x = np.linspace(0, n, w); i = x.astype(int); f = x - i; f = f * f * (3 - 2 * f)
    return ((a[i] * (1 - f) + a[i + 1] * f) * s).astype(np.float32)
# the air: nearly black, a little light over the horizon from a town a long way off
sky = np.array([0.0040, 0.0052, 0.0085]) + np.exp(-np.maximum(el, 0) / 1.6)[..., None] * np.array([0.020, 0.0145, 0.010]) * (0.55 + 0.9 * line(7, 1.))[None, :, None]
# what stands there: a trace of the sky, and headlamps from this side, lower than people's heads
near = np.clip((-el + 0.55) / 0.95, 0, 1) ** 1.3
patch = 0.30 + 0.95 * line(46, 1.) * line(13, 1.) + 0.30 * line(90, 1.) ** 3
ends = np.clip((X - 500) / 900, 0.25, 1) * np.clip((w - 1100 - X) / 700, 0.25, 1)
light = 0.010 * np.array([0.75, 0.9, 1.3]) + (0.125 * near * patch[None] * ends + 0.006)[..., None] * np.array([1.05, 1.0, 0.88])
FRONT = [(1753, 746, 1807, 745), (1891, 750, 1946, 750), (2044, 749, 2090, 749), (2189, 766, 2228, 765), (2604, 751, 2651, 751), (3252, 754, 3285, 753), (3433, 741, 3433, 741), (3525, 742, 3557, 743), (3700, 741, 3740, 741), (4336, 753, 4370, 753), (4626, 762, 4662, 763), (4765, 748, 4804, 748), (4907, 749, 4958, 749), (5046, 744, 5094, 745), (6306, 751, 6350, 754)]
OFF = {3, 10}                                       # somebody has his off
BACK = [(1471, 739), (1542, 733), (2456, 716), (2745, 736), (2888, 736), (3049, 744), (3099, 744), (3541, 714), (3830, 739), (3972, 742), (4131, 747), (5312, 743), (5383, 740), (5859, 744), (5909, 744), (6072, 738), (6213, 737), (6502, 717)]
PHONES = [(1237, 728), (1283, 728), (1525, 671), (2038, 739), (2590, 729), (3152, 745), (3672, 722), (4816, 739), (5326, 668), (5354, 669), (5568, 727), (6369, 725)]
def spot(a, x, y, sx, sy, c):
    r = 4
    x0, x1, y0, y1 = int(max(x - r * sx, 0)), int(min(x + r * sx + 1, w)), int(max(y - r * sy, 0)), int(min(y + r * sy + 1, h))
    if x1 <= x0 or y1 <= y0: return
    g = np.exp(-0.5 * (((X[y0:y1, x0:x1] - x) / sx) ** 2 + ((Y[y0:y1, x0:x1] - y) / sy) ** 2))
    a[y0:y1, x0:x1] += g[..., None] * np.array(c, np.float32)
light = light.astype(np.float32); glow = np.zeros_like(day); core = np.zeros_like(day)
W = np.array([1.0, 0.95, 0.84]); LED = np.array([0.90, 0.97, 1.0])
for k, (xa, ya, xb, yb) in enumerate(FRONT):
    if k in OFF: continue
    c = LED if k % 3 == 1 else W; s = 0.8 + 0.5 * rng.random()
    for x, y in {(xa, ya), (xb, yb)}:
        spot(core, x, y, 3.6, 3.2, c * 9 * s); spot(glow, x, y, 10, 9, c * 0.80 * s); spot(glow, x, y, 34, 26, c * 0.11 * s); spot(glow, x, y, 130, 80, c * 0.022 * s)
        spot(light, x, y + 42, 60, 24, c * 0.30 * s); spot(light, x, y + 62, 120, 16, c * 0.16 * s)
for k, (x, y) in enumerate(BACK):
    s = 0.35 + 1.0 * (k % 4 == 1)
    spot(core, x, y, 3.0, 5.0, np.array([1.6, 0.05, 0.02]) * s); spot(glow, x, y, 14, 14, np.array([0.13, 0.008, 0.004]) * s); spot(light, x, y + 30, 40, 22, np.array([0.16, 0.012, 0.006]) * s)
for k, (x, y) in enumerate(PHONES):
    if k % 5 == 3: continue
    spot(core, x, y, 1.9, 1.9, LED * 3.2); spot(glow, x, y, 9, 9, LED * 0.10); spot(light, x + 4, y + 6, 26, 26, LED * 0.07)
# far away: a farm, a road, a mast
for x, y, c in [(905, 636, (0.7, 0.42, 0.12)), (931, 637, (0.5, 0.3, 0.1)), (2360, 640, (0.6, 0.4, 0.14)), (2383, 641, (0.6, 0.4, 0.14)), (2420, 640, (0.4, 0.27, 0.1)), (3290, 641, (0.5, 0.5, 0.45)), (4420, 640, (0.6, 0.38, 0.12)), (5560, 634, (0.6, 0.4, 0.14)), (5590, 634, (0.6, 0.4, 0.14)), (6900, 615, (0.6, 0.38, 0.12)), (7210, 560, (0.5, 0.03, 0.02))]:
    spot(core, x, y, 1.8, 1.6, np.array(c) * 1.2); spot(glow, x, y, 12, 9, np.array(c) * 0.035)
flat = day.copy()
g = flat.mean(2, keepdims=True); flat = g + (flat - g) * 0.85
night = sky * (1 - ground) + (flat * light * 1.55) * ground
night = night + glow * (0.5 + 0.5 * ground) + core
# over white: 1..12 goes into the last bit
m = night.max(2, keepdims=True); k = np.where(m > 0.80, (0.80 + 0.20 * (1 - np.exp(-(m - 0.80) / 3.2))) / np.maximum(m, 1e-6), 1)
v = np.clip(night * k, 0, 1) ** (1 / 2.2)
v = cv2.resize(v, (w // 2, h // 2), interpolation=cv2.INTER_AREA)
v = np.clip(v * 255 + rng.random(v.shape) - 0.5, 0, 255).astype(np.uint8)
cv2.imwrite(out, v[:, :, ::-1], [cv2.IMWRITE_JPEG_QUALITY, 88]); cv2.imwrite('/tmp/np/g.png', (ground[::4, ::4, 0] * 255).astype(np.uint8))
