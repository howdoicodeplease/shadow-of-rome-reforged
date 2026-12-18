"""Female face paint for Octavianus' skin textures (any resolution of the
256x256 layout): thin arched brows, rose lips, a little blush, softer
skin. Coordinates are in the 256-texel layout and scaled.

  python3 face.py IN.png OUT.png [preview.png]
"""
import sys
import numpy as np
from PIL import Image, ImageFilter

src, out = sys.argv[1], sys.argv[2]
im = Image.open(src).convert('RGBA')
W, H = im.size
k = W / 256.0
a = np.asarray(im, np.float32)
rgb = a[..., :3].copy()
yy, xx = np.mgrid[0:H, 0:W].astype(np.float32) / k  # in 256 units


def g2(cx, cy, sx, sy):
    return np.exp(-(((xx - cx) / sx) ** 2 + ((yy - cy) / sy) ** 2) / 2)


def box(x0, x1, y0, y1, soft=1.5):
    fx = np.clip(np.minimum(xx - x0, x1 - xx) / soft, 0, 1)
    fy = np.clip(np.minimum(yy - y0, y1 - yy) / soft, 0, 1)
    return fx * fy


# 1. Softer skin over the face (features are painted back below).
blur = np.asarray(Image.fromarray(rgb.astype(np.uint8)).filter(ImageFilter.GaussianBlur(1.4 * k)), np.float32)
face = box(102, 196, 14, 110, 6) * (1 - 0.8 * box(106, 188, 39, 50, 2))
rgb = rgb * (1 - 0.45 * face[..., None]) + blur * (0.45 * face[..., None])

# 2. Brows: paint skin over the heavy brows (skin from the forehead above),
# then draw thin arches.
brow_band = box(106, 188, 23, 40.0, 2.5)
lum = rgb.mean(2)
fore = np.zeros_like(rgb)
for x in range(W):
    y0, y1 = int(16 * k), int(24 * k)
    fore[:, x] = rgb[y0:y1, x].mean(0)
# Fade the forehead colour into the eyelid colour going down.
lid = np.zeros_like(rgb)
for x in range(W):
    y0, y1 = int(53 * k), int(57 * k)
    lid[:, x] = rgb[y0:y1, x].mean(0)
t = np.clip((yy - 26) / 22, 0, 0.5)[..., None]
skin = fore * (1 - t) + lid * t
dark = np.clip((skin.mean(2) - lum) / 40.0, 0, 1)  # how much darker than skin
m = (brow_band * np.maximum(dark, 0.55))[..., None]
rgb = rgb * (1 - m) + skin * m

brow_col = np.array([58, 34, 22], np.float32)
for side in (-1, 1):
    inner, outer = (141.0, 114.0) if side < 0 else (153.0, 180.0)
    n = 80
    for i in range(n):
        s = i / (n - 1)
        x = inner + (outer - inner) * s
        y = 34.0 - 3.6 * np.sin(np.pi * (0.15 + 0.85 * s) * 0.9) + 1.0 * s
        w = 1.25 * (1 - 0.55 * s) + 0.35  # thick inside, thin outside
        d = g2(x, y, 1.2, w * 0.55) * (0.9 if s > 0.06 else 0.5)
        rgb = rgb * (1 - 0.11 * d[..., None]) + brow_col * (0.11 * d[..., None])

# 3. Lashes: a darker upper lid line.
for side in (-1, 1):
    cx = 122.0 if side < 0 else 170.0
    line = g2(cx, 44.6, 10.5, 0.9) * box(108, 186, 40, 48, 1)
    rgb = rgb * (1 - 0.35 * line[..., None])

# 4. Lips: rose tint, a bit fuller and glossier.
lips = g2(146, 88.5, 15.5, 3.6)
rose = rgb * np.array([1.18, 0.82, 0.86], np.float32) + np.array([16, 0, 4], np.float32)
rgb = rgb * (1 - 0.75 * lips[..., None]) + rose * (0.75 * lips[..., None])
gloss = g2(146, 90.5, 7, 1.0)
rgb = rgb + 14 * gloss[..., None]

# 5. Blush.
blush = g2(121, 70, 8, 6) + g2(171, 70, 8, 6)
rgb = rgb * (1 - 0.18 * blush[..., None]) + (rgb * np.array([1.25, 0.9, 0.92], np.float32)) * (0.18 * blush[..., None])

a[..., :3] = np.clip(rgb, 0, 255)
Image.fromarray(a.astype(np.uint8), 'RGBA').save(out)
if len(sys.argv) > 3:
    b = Image.open(src).convert('RGB').crop((int(100 * k), 0, int(230 * k), int(130 * k)))
    c = Image.open(out).convert('RGB').crop((int(100 * k), 0, int(230 * k), int(130 * k)))
    s = Image.new('RGB', (b.width * 2, b.height)); s.paste(b, (0, 0)); s.paste(c, (b.width, 0))
    s.resize((1040, 520)).save(sys.argv[3])
