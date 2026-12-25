"""lamp's mark, made the way couch's is: a quick drawing with one fat pen, its insides filled and the lines left open.
python3 tools/icon/make.py [sheet.png [other.png ...]]"""
import io, os, struct, sys
import cairocffi as cairo, cv2, numpy as np
from math import sin, cos, pi
from PIL import Image

OUT = os.path.join(os.path.dirname(__file__), "..", "..", "crates", "lamp-app", "assets", "icon")
# 256 across. For every lamp: shapes that are filled (and how round their corners are), and lines that are left open.
# The same pen goes round and through all of them.
PEN = 11.5
M0=[(50,150),(66,119),(81,91),(87,94),(91,112),(97,125),(105,115),(117,94),(128,79),(126,96),(122,119),(122,137),(130,140),(148,121),(166,103),(190,89)]
def m(cx,cy,w,h=None,rot=0):
    h=h or w*0.55; p=[((x-120)/140*w,(y-114.5)/71*h) for x,y in M0]; c,s=cos(rot),sin(rot)
    return [(cx+x*c-y*s,cy+x*s+y*c) for x,y in p]
def ell(cx,cy,rx,ry,a0=0,a1=360,n=14,rot=0):
    o=[]
    for i in range(n+(a1-a0<360)):
        t=(a0+(a1-a0)*i/n)*pi/180; x,y=rx*cos(t),ry*sin(t); o.append((cx+x*cos(rot)-y*sin(rot),cy+x*sin(rot)+y*cos(rot)))
    return o
# each: closed shapes that are filled, lines that are cut, both with the one pen. s = smooth
D={}
# 1 the bulb: the m is what glows in it
bulb=[(128,10),(168,17),(199,43),(212,82),(203,120),(181,148),(170,172),(166,190),(90,191),(86,172),(74,149),(51,121),(42,84),(55,44),(87,18)]
D['1']=([(bulb,.16),([(92,194),(130,191),(168,190),(170,203),(166,213),(128,217),(93,217),(88,206)],.08),([(94,219),(130,218),(164,215),(159,233),(142,247),(116,248),(100,236)],.12)],[(m(124,92,92,62),.166),([(150,196),(166,194)],0)])
# 2 seventies mushroom: a dome on a fat foot
dome=[(16,128),(20,88),(44,48),(84,24),(130,18),(176,26),(214,52),(236,92),(240,128),(232,140),(180,146),(128,148),(76,147),(24,142)]
D['2']=([(dome,.13),([(92,150),(164,149),(166,172),(178,202),(196,226),(200,244),(150,250),(104,250),(56,246),(62,226),(80,202),(90,174)],.13)],[(m(106,90,112,62),.166),([(150,16),(178,40),(194,76),(200,112),(198,150)],.166),([(60,226),(100,232),(150,232),(198,224)],.16),([(146,148),(150,172),(160,202),(172,230),(172,250)],.16)])
# 3 granny's: a leaning drum shade with a fringe
sh=[(64,26),(110,14),(168,8),(188,58),(214,124),(150,142),(84,152),(30,154),(44,92)]
fr=[(30,156),(84,154),(150,144),(214,126),(218,146),(152,164),(86,174),(28,176)]
D['3']=([(sh,.06),(fr,.06),([(112,170),(146,165),(150,196),(114,198)],.05),([(66,214),(90,202),(132,197),(176,200),(196,212),(196,230),(168,244),(130,249),(92,246),(66,234)],.15)],[(m(106,90,96,60,-.13),.166),([(146,8),(160,54),(178,100),(188,140)],.12)]+[([(x,y),(x+1,y+22)],0) for x,y in ((58,158),(88,155),(118,152),(148,146),(180,138))])
# 4 the reading lamp that bends over the couch
arm=[(196,250),(200,180),(196,110),(178,62),(142,38),(104,40)]
head=[(98,18),(120,26),(132,58),(150,110),(158,138),(110,152),(58,150),(12,140),(26,98),(54,54),(76,24)]
D['4']=([(head,.08),([(136,28),(176,34),(208,66),(222,120),(224,176),(224,226),(200,228),(200,176),(196,124),(184,82),(160,60),(138,56)],.14),([(158,230),(200,226),(246,228),(250,244),(204,250),(154,248)],.1)],[(m(84,104,92,54),.166)])
# 5 bedside: small shade, big round belly with the m on it
D['5']=([([(84,16),(128,10),(172,14),(186,46),(204,80),(130,88),(52,84),(70,46)],.06),([(108,90),(148,90),(150,106),(106,106)],.05),([(106,108),(150,108),(190,128),(212,164),(202,200),(172,220),(128,226),(84,221),(52,200),(42,166),(64,128)],.15),([(78,226),(128,238),(180,224),(188,250),(128,254),(70,251)],.08)],[(m(112,168,96,60),.166),([(166,108),(182,140),(186,176),(172,214),(160,240)],.166),([(152,8),(160,46),(168,90)],.1)])
# 6 round shade in the couch's view, from a bit above: you look into it
D['6']=([(ell(128,38,56,17),.166),([(68,46),(98,58),(128,60),(160,57),(188,46),(208,92),(236,142),(186,158),(128,163),(70,160),(18,146),(48,92)],.09),([(108,166),(148,165),(150,196),(108,198)],.05),([(58,216),(76,203),(104,199),(152,197),(182,202),(200,214),(198,232),(168,245),(128,249),(88,247),(60,234)],.15)],[(m(106,114,104,58),.166),([(164,54),(182,92),(200,130),(206,160)],.12),([(158,196),(160,222),(158,250)],.12)])
def fringe(a,b,n,drop,lean=0,jag=2):
    """blocks hanging in a row between two points, each a bit different"""
    r=np.random.default_rng(3); o=[]
    for i in range(n):
        t0,t1=i/n,(i+1)/n; p=lambda t:(a[0]+(b[0]-a[0])*t,a[1]+(b[1]-a[1])*t); (x0,y0),(x1,y1)=p(t0),p(t1); d=drop+r.uniform(-jag,jag)
        o.append(([(x0,y0),(x1,y1),(x1+lean,y1+d),((x0+x1)/2+lean,(y0+y1)/2+d+2),(x0+lean,y0+d)],.05))
    return o
# a: two big masses, one pen line between them: shade, tassels, a fat pot
sh=[(66,24),(112,17),(160,9),(170,46),(184,88),(196,122),(140,131),(80,136),(14,140),(34,98),(52,58)]; sd=[(160,9),(186,16),(206,46),(228,80),(246,106),(222,115),(196,122),(184,88),(170,46)]
D['3a']=([(sh,.06),(sd,.06)]+fringe((14,140),(196,122),5,33)+fringe((196,122),(246,106),2,31)+[([(62,174),(118,169),(184,160),(208,188),(210,216),(190,242),(130,249),(76,246),(50,226),(46,198)],.13)],[(m(100,82,100,62,-.10),.166),([(160,162),(178,188),(180,216),(164,248)],.14)])
# b: the couch's own backrest for a shade, its seat for a foot
D['3b']=([([(52,22),(110,16),(176,8),(184,60),(196,130),(120,138),(22,142),(38,84)],.05),([(176,8),(200,14),(222,60),(240,112),(196,130),(184,60)],.05),([(84,142),(146,137),(148,176),(86,180)],.05),([(30,180),(86,178),(166,172),(170,206),(172,240),(100,244),(36,246),(32,214)],.05),([(166,172),(196,158),(224,144),(226,176),(228,200),(200,220),(172,240),(170,206)],.05)],[(m(108,78,122,66,-.06),.166)])
# c: scallops cut into its edge, leaning hard, a thick foot
sc=[(82,20),(128,12),(172,6),(188,50),(206,92),(222,122),(212,142),(196,146),(180,134),(172,152),(152,158),(136,144),(126,162),(106,166),(90,152),(78,168),(58,170),(44,156),(30,164),(14,156),(30,118),(54,68)]
D['3c']=([(sc,.12),([(100,166),(146,158),(152,206),(108,210)],.05),([(58,214),(104,206),(164,200),(200,204),(212,220),(202,238),(160,246),(108,250),(66,246),(50,232)],.14)],[(m(104,92,98,60,-.16),.166),([(148,4),(162,50),(176,96),(184,136),(186,160)],.12),([(160,196),(168,222),(164,250)],.13)])
# the same with a plain edge
plain = [(82, 20), (128, 12), (172, 6), (188, 50), (206, 92), (223, 129), (172, 148), (118, 160), (64, 165), (13, 160), (31, 118), (54, 68)]
D["lamp"] = ([(plain, .09)] + D["3c"][0][1:], D["3c"][1])
LOGO = "lamp"


def path(c, pts, closed, k):
    n = len(pts); at = lambda i: pts[i % n] if closed else pts[max(0, min(n - 1, i))]
    c.move_to(*at(0))
    for i in range(n if closed else n - 1):
        a, b, p, q = at(i), at(i + 1), at(i - 1), at(i + 2)
        c.curve_to(a[0] + (b[0] - p[0]) * k, a[1] + (b[1] - p[1]) * k, b[0] - (q[0] - a[0]) * k, b[1] - (q[1] - a[1]) * k, *b)
    if closed: c.close_path()


def shape(pen=PEN, m=True, which=None):
    """how much ink there is, 1024 across: drawn, shaken a little, and run at the corners like a felt pen's"""
    d = D[which or LOGO]; W = 1024; s = cairo.ImageSurface(cairo.FORMAT_A8, W, W); c = cairo.Context(s); c.scale(4, 4)
    c.set_line_join(cairo.LINE_JOIN_ROUND); c.set_line_cap(cairo.LINE_CAP_ROUND); c.set_source_rgba(1, 1, 1, 1)
    for p, k in d[0]: path(c, p, True, k); c.fill()
    c.set_operator(cairo.OPERATOR_CLEAR); c.set_line_width(pen)
    for p, k in d[0]: path(c, p, True, k); c.stroke()
    for p, k in d[1] if m else d[1][1:]: path(c, p, False, k); c.stroke()
    a = np.frombuffer(bytes(s.get_data()), np.uint8).reshape(W, s.get_stride())[:, :W].copy(); r = np.random.default_rng(5)
    a = cv2.warpAffine(a, cv2.getRotationMatrix2D((512, 512), 3.2, 0.93), (W, W))
    shake = lambda n, q: cv2.resize(r.standard_normal((n, n)).astype(np.float32), (W, W), interpolation=cv2.INTER_CUBIC) * q
    y, x = np.mgrid[0:W, 0:W].astype(np.float32); a = cv2.remap(a, x + shake(8, 6.0) + shake(28, 2.1), y + shake(8, 6.0) + shake(28, 2.1), cv2.INTER_LINEAR)
    a = cv2.GaussianBlur(a, (0, 0), 6.5); return np.clip((a.astype(np.float32) - 127) * 5 + 127, 0, 255).astype(np.uint8)


def fit(a):
    """as big as it goes, in the middle"""
    ys, xs = np.where(a > 20); b = a[ys.min():ys.max() + 1, xs.min():xs.max() + 1]; n = max(b.shape); o = np.zeros((n, n), np.uint8)
    y, x = (n - b.shape[0]) // 2, (n - b.shape[1]) // 2; o[y:y + b.shape[0], x:x + b.shape[1]] = b; return o


def icon(w, edge=True, room=0.0):
    pen = PEN * (1.5 if w <= 16 else 1.35 if w <= 24 else 1.2 if w <= 32 else 1.0)
    a = fit(shape(pen)); n = a.shape[0]; pad = int(n * (0.03 + room)); a = np.pad(a, pad); n = a.shape[0]
    out = np.zeros((n, n, 4), np.uint8); out[..., :3] = 17, 16, 20
    if edge:
        # dark behind it, so it's there on a white window too
        whole = np.pad(fit(shape(pen, False)), pad); k = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (85, 85)); far = np.pad(whole, 100); solid = cv2.erode(cv2.dilate(far, k), k)[100:-100, 100:-100]
        cv2.drawContours(solid := solid.copy(), cv2.findContours((solid > 127).astype(np.uint8), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)[0], -1, 255, cv2.FILLED)
        g = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (int(n * 0.03) | 1,) * 2); out[..., 3] = cv2.dilate(solid, g)
    f = a[..., None].astype(np.float32) / 255; ink = np.array([255, 255, 255, 255], np.float32)
    if edge: out = (out * (1 - f) + ink * f)
    else: out = np.dstack([np.full_like(a, 255)] * 3 + [a])
    out = out.astype(np.float32); al = out[..., 3:] / 255; p = cv2.resize(np.dstack([out[..., :3] * al, out[..., 3:]]), (w, w), interpolation=cv2.INTER_AREA)
    p[..., :3] = p[..., :3] / np.maximum(p[..., 3:] / 255, 1e-3); return Image.fromarray(np.clip(p, 0, 255).astype(np.uint8), "RGBA")


def ico(path_, sizes):
    pics = []
    for w in sizes: b = io.BytesIO(); icon(w).save(b, "PNG"); pics.append(b.getvalue())
    at, head = 6 + 16 * len(sizes), b""
    for w, p in zip(sizes, pics): head += struct.pack("<BBBBHHII", w % 256, w % 256, 0, 0, 1, 32, len(p), at); at += len(p)
    open(path_, "wb").write(struct.pack("<HHH", 0, 1, len(sizes)) + head + b"".join(pics))


def outline(a, size=64.0, near=1.1):
    """the ink as one path, for lamp itself: the m and the lines are really open"""
    a = fit(a); k = size / a.shape[0]; cs, _ = cv2.findContours((a > 127).astype(np.uint8), cv2.RETR_CCOMP, cv2.CHAIN_APPROX_NONE); d = ""
    for c in cs:
        if cv2.contourArea(c) < 60: continue
        p = cv2.approxPolyDP(c, near, True)[:, 0, :] * k; d += "M" + "L".join("%.2f %.2f" % (x, y) for x, y in p) + "Z"
    return d


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    ico(os.path.join(OUT, "lamp.ico"), [16, 20, 24, 32, 40, 48, 64, 128, 256]); icon(512).save(os.path.join(OUT, "lamp.png"))
    # the start menu of Windows 10 puts its own colour behind these
    icon(300, False, 0.48).save(os.path.join(OUT, "tile-150.png")); icon(140, False, 0.28).save(os.path.join(OUT, "tile-70.png"))
    if len(sys.argv) > 1:
        sheet = Image.new("RGBA", (1500, 620), (24, 24, 28, 255)); sheet.paste((245, 245, 247, 255), (0, 330, 1500, 620)); x = 14
        for w in (256, 128, 64, 48, 32, 24, 16):
            for y in (14, 344): sheet.alpha_composite(icon(w), (x, y))
            x += w + 16
        for a in sys.argv[2:]: i = Image.open(a).convert("RGBA"); sheet.alpha_composite(i, (x + 60, 14)); x += i.width + 20
        sheet.save(sys.argv[1])
