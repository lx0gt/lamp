# Draws lamp's icon (the marker-doodle lamp on a dark tile) and saves it as PNG and ICO for the Windows build.
import os
from PIL import Image, ImageDraw, ImageFilter

S = 1024
im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ImageDraw.Draw(im).rounded_rectangle([0, 0, S - 1, S - 1], radius=224, fill=(12, 10, 18, 255))
glow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ImageDraw.Draw(glow).ellipse([212, 60, 812, 660], fill=(255, 95, 184, 150))
glow = glow.filter(ImageFilter.GaussianBlur(120))
mask = Image.new("L", (S, S), 0)
ImageDraw.Draw(mask).rounded_rectangle([0, 0, S - 1, S - 1], radius=224, fill=255)
im = Image.composite(Image.alpha_composite(im, glow), im, mask)
d = ImageDraw.Draw(im)
K, OX, OY, INK = 12, 128, 120, (246, 243, 234, 255)


def line(points, width):
    pts = [(OX + x * K, OY + y * K) for x, y in points]
    d.line(pts, fill=INK, width=width, joint="curve")
    for x, y in pts:
        d.ellipse([x - width / 2, y - width / 2, x + width / 2, y + width / 2], fill=INK)


line([(22, 9), (32, 8), (42, 9), (53, 33), (32, 35.5), (11, 33), (22, 9)], 50)
line([(21, 27), (26, 17), (30, 25), (35, 16), (38, 25), (42, 23), (45, 19)], 38)
line([(32, 36), (32, 52)], 50)
line([(20, 56), (32, 52.5), (44, 56), (32, 58), (20, 56)], 46)

out = os.path.join(os.path.dirname(__file__), "..", "src-tauri", "icons")
os.makedirs(out, exist_ok=True)
im.resize((512, 512), Image.LANCZOS).save(os.path.join(out, "icon.png"))
im.resize((256, 256), Image.LANCZOS).save(os.path.join(out, "icon.ico"), sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
try:  # the Mac build wants its own icon format
    im.save(os.path.join(out, "icon.icns"), sizes=[(16, 16), (32, 32), (64, 64), (128, 128), (256, 256), (512, 512), (1024, 1024)])
except Exception as e:
    print("no Mac icon:", e)
print("icons written to", os.path.abspath(out))
