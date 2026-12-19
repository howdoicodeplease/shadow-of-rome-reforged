#!/usr/bin/env python3
"""Paints the loading-screen pictures (16:9, 1920x1080 PNG) from code.

Every picture here is drawn by this script: skies, silhouettes of Roman
buildings, standards, ships and arms. Nothing is copied from elsewhere, so
the pictures are free to ship with the game.

    python3 paint.py OUT_DIR [name ...]

Needs numpy, Pillow, scipy.
"""
import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont
from scipy.ndimage import gaussian_filter

W, H = 1920, 1080
S = 2  # supersampling
SW, SH = W * S, H * S
HERE = os.path.dirname(os.path.abspath(__file__))
FONT = os.path.join(HERE, "..", "..", "crates", "sor-render", "assets", "fonts", "Cinzel-Bold.ttf")


def rng(seed):
    return np.random.default_rng(seed)


def hexc(h):
    return np.array([(h >> 16) & 255, (h >> 8) & 255, h & 255], np.float32) / 255.0


def lerp(a, b, t):
    return a + (b - a) * t


# ---------------------------------------------------------------- sky

def gradient(stops):
    """Vertical gradient; stops = [(y share, hex)]."""
    ys = np.linspace(0, 1, SH, dtype=np.float32)
    out = np.zeros((SH, 3), np.float32)
    for i in range(3):
        out[:, i] = np.interp(ys, [s[0] for s in stops], [hexc(s[1])[i] for s in stops])
    return np.repeat(out[:, None, :], SW, axis=1)


def glow(img, cx, cy, r, color, strength=1.0, core=0.0):
    yy, xx = np.mgrid[0:SH, 0:SW].astype(np.float32)
    d = np.sqrt((xx - cx * SW) ** 2 + ((yy - cy * SH)) ** 2) / (r * SH)
    g = np.exp(-d * d) * strength
    img += g[..., None] * hexc(color)
    if core > 0:
        disc = np.clip((core * SH - d * r * SH) / 2.0 + 0.5, 0, 1)
        img[:] = img * (1 - disc[..., None]) + disc[..., None] * np.minimum(hexc(color) * 1.6, 1.0)
    return img


def noise(seed, scale, aspect=1.0, octaves=5):
    r = rng(seed)
    acc = np.zeros((SH, SW), np.float32)
    amp, tot = 1.0, 0.0
    for o in range(octaves):
        gw = max(2, int(SW / scale * (2 ** o) / aspect))
        gh = max(2, int(SH / scale * (2 ** o)))
        small = r.random((gh, gw)).astype(np.float32)
        big = np.asarray(Image.fromarray(small).resize((SW, SH), Image.BICUBIC), np.float32)
        acc += big * amp
        tot += amp
        amp *= 0.5
    return acc / tot


def clouds(img, seed, color, y0, y1, density=0.55, amount=0.6, scale=900, aspect=4.0):
    n = noise(seed, scale, aspect)
    ys = np.linspace(0, 1, SH, dtype=np.float32)[:, None]
    band = np.clip((ys - y0) / 0.08, 0, 1) * np.clip((y1 - ys) / 0.08, 0, 1)
    c = np.clip((n - density) / (1 - density) * 2.2, 0, 1) * band * amount
    img[:] = img * (1 - c[..., None]) + hexc(color) * c[..., None]
    return img


def stars(img, seed, count, ymax):
    r = rng(seed)
    for _ in range(count):
        x, y = int(r.random() * SW), int(r.random() ** 1.6 * ymax * SH)
        b = r.random() ** 3 * 0.9 + 0.1
        rad = 1 + int(r.random() * 2)
        img[max(0, y - rad):y + rad, max(0, x - rad):x + rad] += b * 0.8
    return img


# ---------------------------------------------------------------- shapes

class Mask:
    def __init__(self):
        self.im = Image.new("L", (SW, SH), 0)
        self.d = ImageDraw.Draw(self.im)

    def p(self, x, y):
        return (x * SW, y * SH)

    def poly(self, pts, v=255):
        self.d.polygon([self.p(x, y) for x, y in pts], fill=v)

    def rect(self, x0, y0, x1, y1, v=255):
        self.d.rectangle([self.p(x0, y0), self.p(x1, y1)], fill=v)

    def ellipse(self, x0, y0, x1, y1, v=255):
        self.d.ellipse([self.p(x0, y0), self.p(x1, y1)], fill=v)

    def arch(self, x, y_spring, w, h_below, v=0):
        """An arched opening: round top springing at y_spring, opening
        down h_below (shares of width/height)."""
        r = w / 2
        rh = r * SW / SH
        self.ellipse(x - r, y_spring - rh, x + r, y_spring + rh, v)
        self.rect(x - r, y_spring, x + r, y_spring + h_below, v)

    def line(self, a, b, width, v=255):
        self.d.line([self.p(*a), self.p(*b)], fill=v, width=max(1, int(width * SH)))

    def arr(self, blur=0.0):
        a = np.asarray(self.im, np.float32) / 255.0
        if blur > 0:
            a = gaussian_filter(a, blur * S)
        return a


def put(img, m, color, alpha=1.0):
    a = m * alpha
    img[:] = img * (1 - a[..., None]) + np.asarray(color, np.float32) * a[..., None]


def rim(img, m, dx, dy, color, strength=1.0, width=3):
    """Lit edge on the side facing the light (dx, dy in pixels toward it)."""
    sh = np.roll(np.roll(m, int(dy * S), axis=0), int(dx * S), axis=1)
    e = np.clip(m - sh, 0, 1)
    e = gaussian_filter(e, width * 0.5)
    img += e[..., None] * hexc(color) * strength


def tree_cypress(mk, x, base, h, w, seed=0):
    r = rng(seed)
    pts = []
    n = 14
    for i in range(n + 1):
        t = i / n
        y = base - h * t
        wob = (r.random() - 0.5) * 0.25
        ww = w * (math.sin(math.pi * min(1, t * 1.15)) ** 0.7) * (1 + wob) * (1 - t * 0.5)
        pts.append((x - ww / 2, y))
    for i in range(n, -1, -1):
        t = i / n
        y = base - h * t
        wob = (r.random() - 0.5) * 0.25
        ww = w * (math.sin(math.pi * min(1, t * 1.15)) ** 0.7) * (1 + wob) * (1 - t * 0.5)
        pts.append((x + ww / 2, y))
    mk.poly(pts)


def tree_pine(mk, x, base, h, w, seed=0):
    """Umbrella (stone) pine: thin bent trunk, flat wide crown."""
    r = rng(seed)
    lean = (r.random() - 0.5) * w * 0.4
    top = base - h
    mk.poly([(x - 0.002, base), (x + 0.002, base), (x + lean + 0.0015, top + 0.02), (x + lean - 0.0015, top + 0.02)])
    cx = x + lean
    for i in range(16):
        ox = (r.random() - 0.5) * w
        oy = (r.random() - 0.3) * h * 0.12
        rx = w * (0.18 + r.random() * 0.2)
        ry = h * (0.05 + r.random() * 0.05)
        mk.ellipse(cx + ox - rx, top + oy - ry, cx + ox + rx, top + oy + ry)
    mk.ellipse(cx - w * 0.45, top - h * 0.06, cx + w * 0.45, top + h * 0.05)


def hills(mk, seed, y, amp, freq=3.0):
    r = rng(seed)
    ph = r.random(4) * 6.28
    pts = [(0, 1.0)]
    for i in range(201):
        x = i / 200
        v = sum(math.sin(x * freq * (k + 1) * 3.1 + ph[k]) / (k + 1) for k in range(4))
        pts.append((x, y - amp * (0.5 + 0.35 * v)))
    pts.append((1, 1.0))
    mk.poly(pts)


# ---------------------------------------------------------------- finish

def finish(img, name, out, seed=7, vignette=0.55, grain=0.035):
    yy, xx = np.mgrid[0:SH, 0:SW].astype(np.float32)
    d = np.sqrt(((xx / SW - 0.5) * 1.3) ** 2 + (yy / SH - 0.5) ** 2)
    v = 1 - vignette * np.clip(d - 0.25, 0, 1) ** 1.5 * 2.2
    img *= np.clip(v, 0, 1)[..., None]
    # Soft filmic shoulder.
    img = 1 - np.exp(-np.clip(img, 0, None) * 1.25)
    img = img / (1 - math.exp(-1.25))
    small = Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8)).resize((W, H), Image.LANCZOS)
    a = np.asarray(small, np.float32) / 255.0
    g = rng(seed).normal(0, grain, (H, W, 1)).astype(np.float32)
    a = np.clip(a + g * (0.4 + a * 0.6), 0, 1)
    Image.fromarray((a * 255 + 0.5).astype(np.uint8)).save(os.path.join(out, name + ".png"), optimize=True)
    print("painted", name)


# ---------------------------------------------------------------- scenes

def colosseum(out):
    img = gradient([(0, 0x1c2140), (0.35, 0x6a4a62), (0.6, 0xe08a4e), (0.72, 0xf4c27a), (1, 0x3a2418)])
    glow(img, 0.78, 0.6, 0.35, 0xffb060, 0.8, core=0.03)
    clouds(img, 3, 0x8a5a6a, 0.15, 0.5, 0.58, 0.55)
    clouds(img, 4, 0xf0a070, 0.45, 0.62, 0.62, 0.45, scale=600)
    far = Mask()
    hills(far, 1, 0.74, 0.05, 2.0)
    put(img, far.arr(0.8), hexc(0x7a4a48), 0.8)
    # The amphitheatre: a curved wall of four storeys.
    col = Mask()
    x0, x1, base, top = 0.12, 0.74, 0.8, 0.3
    n = 2001
    pts = []
    for i in range(n):
        t = i / (n - 1)
        x = lerp(x0, x1, t)
        bulge = math.sin(t * math.pi) * 0.035
        pts.append((x, top - bulge))
    # broken top on the right side, like the ruin's two heights
    pts2 = []
    for x, y in pts:
        if x > 0.55:
            k = min(1, (x - 0.55) / 0.04)
            y = lerp(y, y + 0.085, k)
        pts2.append((x, y))
    col.poly([(x0, base)] + pts2 + [(x1, base)])
    # arches, three tiers, squeezed toward the edges (it is round)
    tiers = [(0.735, 0.085), (0.6, 0.075), (0.47, 0.07)]
    for ti, (ys, hh) in enumerate(tiers):
        count = 15
        for j in range(count):
            u = (j + 0.5) / count
            ang = (u - 0.5) * math.pi * 0.86
            x = (x0 + x1) / 2 + math.sin(ang) * (x1 - x0) / 2 / math.sin(math.pi * 0.43)
            w = 0.034 * math.cos(ang) ** 0.9
            if x > 0.55 and ti == 2 and False:
                continue
            col.arch(x, ys - hh * 0.55, w, hh * 0.55)
    # attic windows
    for j in range(22):
        u = (j + 0.5) / 22
        ang = (u - 0.5) * math.pi * 0.86
        x = (x0 + x1) / 2 + math.sin(ang) * (x1 - x0) / 2 / math.sin(math.pi * 0.43)
        if x > 0.55:
            continue
        w = 0.012 * math.cos(ang)
        col.rect(x - w / 2, 0.355, x + w / 2, 0.38, 0)
    m = col.arr(0.4)
    put(img, m, hexc(0x2a1712))
    # warm light through the arches on the far side: inside darker but lit
    rim(img, m, 14, 0, 0xffa050, 0.7, 4)
    rim(img, m, 0, -6, 0xffc080, 0.35, 3)
    fg = Mask()
    hills(fg, 9, 0.9, 0.03, 1.5)
    tree_pine(fg, 0.86, 0.9, 0.28, 0.16, 2)
    tree_pine(fg, 0.07, 0.92, 0.22, 0.12, 5)
    tree_cypress(fg, 0.95, 0.92, 0.36, 0.03, 3)
    tree_cypress(fg, 0.78, 0.9, 0.25, 0.022, 4)
    tree_cypress(fg, 0.03, 0.92, 0.3, 0.026, 6)
    put(img, fg.arr(0.3), hexc(0x120a08))
    finish(img, "colosseum", out)


def aqueduct(out):
    img = gradient([(0, 0x2b4a72), (0.45, 0x9bb0c4), (0.66, 0xf2d6a8), (1, 0x5a4a32)])
    glow(img, 0.2, 0.64, 0.3, 0xffe0a0, 0.9, core=0.025)
    clouds(img, 11, 0xf8eadc, 0.1, 0.45, 0.6, 0.5, scale=700)
    for k, (y, a, c, bl) in enumerate([(0.7, 0.06, 0xa49a90, 1.5), (0.76, 0.05, 0x7a7262, 0.8)]):
        m = Mask()
        hills(m, 20 + k, y, a, 2.5 + k)
        put(img, m.arr(bl), hexc(c))
    # Two-tier arcade receding toward the left.
    aq = Mask()
    vx, vy = 0.02, 0.62  # vanishing point
    def proj(t):
        # t=0 near (right edge), t=1 far
        s = 1 / (1 + t * 7)
        return s
    near_x, near_base, near_h = 1.05, 0.98, 0.62
    def at(t):
        s = proj(t)
        x = vx + (near_x - vx) * s
        base = vy + (near_base - vy) * s
        h = near_h * s
        return x, base, h
    # body
    N = 400
    topl = [at(i / N) for i in range(N + 1)]
    aq.poly([(x, b - h) for x, b, h in topl] + [(x, b) for x, b, h in reversed(topl)])
    # piers: openings between consecutive pier positions (evenly spaced in depth)
    piers = 26
    for i in range(piers):
        t0, t1 = (i / piers) ** 1.0 * 1.0, ((i + 1) / piers)
        xa, ba, ha = at(t0 * 1.0)
        xb, bb, hb = at(t1)
        pw = (xa - xb)
        if pw < 0.002:
            continue
        cx = (xa + xb) / 2
        w = pw * 0.72
        hh = (ha + hb) / 2
        bs = (ba + bb) / 2
        # lower tier tall arches
        aq.arch(cx, bs - hh * 0.58, w, hh * 0.58)
        # upper tier
        aq.arch(cx, bs - hh * 0.86, w * 0.8, hh * 0.13)
    m = aq.arr(0.35)
    put(img, m, hexc(0x5e4a3a))
    rim(img, m, -10, -4, 0xffe4b0, 0.55, 3)
    fg = Mask()
    hills(fg, 33, 0.97, 0.04, 1.2)
    for i, x in enumerate([0.08, 0.13, 0.36, 0.42, 0.6]):
        tree_cypress(fg, x, 0.96, 0.2 + (i % 3) * 0.05, 0.022, 40 + i)
    put(img, fg.arr(0.3), hexc(0x1d1a14))
    finish(img, "aqueduct", out)


def pantheon(out):
    img = gradient([(0, 0x050814), (0.5, 0x15203c), (0.8, 0x2c3654), (1, 0x101018)])
    stars(img, 5, 900, 0.7)
    glow(img, 0.82, 0.18, 0.18, 0xcfd8ff, 0.5, core=0.035)
    clouds(img, 6, 0x3a4668, 0.1, 0.45, 0.62, 0.35, scale=800)
    pm = Mask()
    cx = 0.45
    # dome and drum
    pm.ellipse(cx - 0.24, 0.24, cx + 0.24, 0.62)
    pm.rect(cx - 0.25, 0.42, cx + 0.25, 0.9)
    # portico: pediment + 8 columns
    px0, px1 = cx - 0.23, cx + 0.23
    pm.poly([(px0 - 0.01, 0.47), (cx, 0.36), (px1 + 0.01, 0.47)])
    pm.rect(px0 - 0.01, 0.47, px1 + 0.01, 0.53)
    pm.rect(px0 - 0.03, 0.86, px1 + 0.03, 0.92)
    m_body = pm.arr(0.3)
    put(img, m_body, hexc(0x1a1d28))
    # interior darkness between columns (shade) then columns lit by moon
    sh = Mask()
    sh.rect(px0, 0.53, px1, 0.86)
    put(img, sh.arr(0.2), hexc(0x0a0b12))
    colm = Mask()
    for i in range(8):
        x = lerp(px0 + 0.012, px1 - 0.012, i / 7)
        colm.rect(x - 0.011, 0.545, x + 0.011, 0.86)
        colm.rect(x - 0.015, 0.53, x + 0.015, 0.548)  # capital
        colm.rect(x - 0.015, 0.85, x + 0.015, 0.865)  # base
    cm = colm.arr(0.25)
    put(img, cm, hexc(0x4a5068))
    # moonlit right edges of columns
    rim(img, cm, 8, 0, 0xb0c0ff, 0.6, 2)
    rim(img, m_body, 10, -10, 0xb8c4ff, 0.6, 3)
    # inscription band
    tx = Image.new("L", (SW, SH), 0)
    f = ImageFont.truetype(FONT, int(0.03 * SH))
    t = "M·AGRIPPA·L·F·COS·TERTIVM·FECIT"
    dr = ImageDraw.Draw(tx)
    bb = dr.textbbox((0, 0), t, font=f)
    dr.text((cx * SW - (bb[2] - bb[0]) / 2, 0.487 * SH), t, font=f, fill=255)
    put(img, np.asarray(tx, np.float32) / 255.0, hexc(0x8a90a8), 0.85)
    # torches by the door
    for x in (px0 + 0.07, px1 - 0.07):
        glow(img, x, 0.75, 0.05, 0xff8a30, 0.8)
    fg = Mask()
    fg.rect(0, 0.92, 1, 1)
    tree_cypress(fg, 0.07, 0.95, 0.45, 0.04, 2)
    tree_cypress(fg, 0.92, 0.95, 0.38, 0.035, 3)
    put(img, fg.arr(0.3), hexc(0x07080c))
    finish(img, "pantheon", out)


def eagle_shape(mk, cx, cy, s):
    """A Roman standard eagle: spread wings, head turned, on a bar."""
    pts = []
    # wings as a fan of feathers
    for side in (-1, 1):
        for k in range(7):
            a = math.radians(20 + k * 11)
            L = s * (1.0 - k * 0.06)
            bx, by = cx + side * s * 0.12, cy
            tip = (bx + side * math.cos(a) * L, by - math.sin(a) * L * 0.95)
            w = s * 0.07
            nx, ny = -math.sin(a) * side, -math.cos(a)
            mk.poly([(bx, by + s * 0.05), (tip[0] + nx * w * 0.3, tip[1] + ny * w * 0.3), (tip[0] - nx * w, tip[1] - ny * w), (bx + side * s * 0.05, by + s * 0.12)])
    # body
    mk.ellipse(cx - s * 0.13, cy - s * 0.2, cx + s * 0.13, cy + s * 0.3)
    # head and beak (turned right)
    mk.ellipse(cx - s * 0.06, cy - s * 0.34, cx + s * 0.1, cy - s * 0.18)
    mk.poly([(cx + s * 0.08, cy - s * 0.3), (cx + s * 0.19, cy - s * 0.27), (cx + s * 0.09, cy - s * 0.22)])
    # tail
    mk.poly([(cx - s * 0.1, cy + s * 0.25), (cx + s * 0.1, cy + s * 0.25), (cx + s * 0.16, cy + s * 0.45), (cx - s * 0.16, cy + s * 0.45)])
    # bar / thunderbolt
    mk.rect(cx - s * 0.3, cy + s * 0.45, cx + s * 0.3, cy + s * 0.5)


def legion(out):
    img = gradient([(0, 0x2a0f10), (0.4, 0x8a2e1a), (0.7, 0xe8783a), (0.82, 0xffc070), (1, 0x2a140c)])
    glow(img, 0.5, 0.82, 0.3, 0xffd090, 1.0, core=0.04)
    clouds(img, 21, 0x4a1a18, 0.05, 0.55, 0.5, 0.6, scale=600, aspect=3)
    smoke = Mask()
    hills(smoke, 22, 0.8, 0.06, 3)
    put(img, smoke.arr(6), hexc(0x6a2a1a), 0.5)
    mk = Mask()
    # ground
    hills(mk, 23, 0.93, 0.02, 1)
    # the aquila in the centre
    mk.rect(0.497, 0.26, 0.503, 1)
    eagle_shape(mk, 0.5, 0.2, 0.085)
    # signa with discs on both sides
    for x, top in [(0.33, 0.3), (0.67, 0.32), (0.2, 0.4), (0.8, 0.42)]:
        mk.rect(x - 0.003, top, x + 0.003, 1)
        mk.poly([(x - 0.006, top), (x, top - 0.04), (x + 0.006, top)])  # spear tip
        mk.rect(x - 0.025, top + 0.02, x + 0.025, top + 0.028)  # crossbar
        for i in range(5):
            y = top + 0.07 + i * 0.065
            mk.ellipse(x - 0.022, y - 0.022 * 16 / 9, x + 0.022, y + 0.022 * 16 / 9)
    # vexillum
    for x, top in [(0.1, 0.36), (0.9, 0.38)]:
        mk.rect(x - 0.0025, top, x + 0.0025, 1)
        mk.rect(x - 0.035, top + 0.02, x + 0.035, top + 0.026)
        pts = [(x - 0.032, top + 0.026), (x + 0.032, top + 0.026)]
        for i in range(7, -1, -1):
            pts.append((x - 0.032 + i * 0.064 / 7, top + 0.16 + (0.012 if i % 2 else 0)))
        mk.poly(pts)
    # rows of spears and crested helmets
    r = rng(5)
    for row, (yb, sc) in enumerate([(0.86, 0.7), (0.92, 0.85), (1.0, 1.0)]):
        n = 30 + row * 4
        for i in range(n):
            x = (i + r.random() * 0.6) / n
            if abs(x - 0.5) < 0.03:
                continue
            hy = yb - 0.06 * sc
            mk.ellipse(x - 0.012 * sc, hy - 0.025 * sc, x + 0.012 * sc, hy + 0.02 * sc)
            mk.poly([(x - 0.004 * sc, hy - 0.022 * sc), (x + 0.004 * sc, hy - 0.022 * sc), (x + 0.001 * sc, hy - 0.05 * sc), (x - 0.001 * sc, hy - 0.05 * sc)])
            mk.rect(x - 0.02 * sc, hy + 0.01 * sc, x + 0.02 * sc, 1)
            if r.random() < 0.6:
                sx = x + 0.014 * sc
                mk.line((sx, yb), (sx + 0.01 * sc, hy - 0.2 * sc), 0.002 * sc)
                tip_y = hy - 0.2 * sc
                mk.poly([(sx + 0.01 * sc - 0.003, tip_y), (sx + 0.0105 * sc, tip_y - 0.02 * sc), (sx + 0.01 * sc + 0.003, tip_y)])
    m = mk.arr(0.3)
    put(img, m, hexc(0x140808))
    rim(img, m, 0, 10, 0xffb060, 0.5, 3)
    # gold on the eagle
    em = Mask()
    eagle_shape(em, 0.5, 0.2, 0.085)
    e = em.arr(0.3)
    put(img, e, hexc(0x6a4a18), 0.9)
    rim(img, e, 0, 10, 0xffe090, 0.9, 3)
    rim(img, e, -6, -6, 0xffd070, 0.5, 2)
    finish(img, "legion", out)


def road(out):
    img = gradient([(0, 0x3a6aa0), (0.4, 0x9ec0d8), (0.55, 0xf0e0b8), (1, 0x6a5a3a)])
    glow(img, 0.62, 0.46, 0.25, 0xfff0c0, 0.6)
    clouds(img, 31, 0xffffff, 0.05, 0.4, 0.6, 0.5, scale=700, aspect=3)
    m = Mask()
    hills(m, 32, 0.56, 0.03, 2)
    put(img, m.arr(1.2), hexc(0x9aa088))
    vx, vy = 0.52, 0.55
    # fields
    f = Mask()
    f.rect(0, vy, 1, 1)
    fa = f.arr()
    ys = np.linspace(0, 1, SH, dtype=np.float32)[:, None]
    shade = np.clip((ys - vy) / (1 - vy), 0, 1)
    fieldc = lerp(hexc(0xa8a070)[None, None], hexc(0x4a5020)[None, None], shade[..., None])
    img[:] = img * (1 - fa[..., None]) + fieldc * fa[..., None]
    # road paving: polygonal stones in perspective
    paving = np.zeros((SH, SW), np.float32)
    road_m = Mask()
    road_m.poly([(vx - 0.003, vy), (vx + 0.003, vy), (0.95, 1.0), (0.12, 1.0)])
    ra = road_m.arr(0.2)
    stone = noise(35, 40, 1.0, 3)
    yy, xx = np.mgrid[0:SH, 0:SW].astype(np.float32)
    depth = np.clip((yy / SH - vy) / (1 - vy), 1e-3, 1)
    u = (xx / SW - vx) / depth
    v = 1 / depth
    cell = (np.sin(u * 60) * np.sin(v * 12 + np.sin(u * 30))) 
    cracks = np.clip(1 - np.abs(cell) * 6, 0, 1) * 0.5
    stonec = hexc(0x8a8478) * (0.75 + stone[..., None] * 0.4) * (1 - cracks[..., None])
    stonec *= (0.6 + 0.4 * depth[..., None])
    img[:] = img * (1 - ra[..., None]) + stonec * ra[..., None]
    # tombs and pines along the road, shrinking with distance
    tm = Mask()
    for k, t in enumerate([0.05, 0.2, 0.42, 0.62, 0.78]):
        s = 1 - t
        side = -1 if k % 2 == 0 else 1
        base = vy + (1 - vy) * s * 0.92
        x = vx + side * (0.12 + 0.45 * s) * s * 1.2
        if k == 0:
            # big round tomb (drum on a square base)
            tm.rect(x - 0.13 * s, base - 0.13 * s, x + 0.13 * s, base)
            tm.rect(x - 0.11 * s, base - 0.42 * s, x + 0.11 * s, base - 0.12 * s)
            tm.rect(x - 0.115 * s, base - 0.45 * s, x + 0.115 * s, base - 0.41 * s)
        else:
            tm.rect(x - 0.04 * s, base - 0.25 * s, x + 0.04 * s, base)
            tm.poly([(x - 0.05 * s, base - 0.25 * s), (x, base - 0.31 * s), (x + 0.05 * s, base - 0.25 * s)])
    for k, t in enumerate([0.1, 0.3, 0.5, 0.7, 0.85]):
        s = 1 - t
        side = 1 if k % 2 == 0 else -1
        base = vy + (1 - vy) * s * 0.92
        x = vx + side * (0.2 + 0.5 * s) * s * 1.1
        tree_pine(tm, x, base, 0.5 * s, 0.3 * s, 70 + k)
        tree_cypress(tm, x + side * 0.08 * s, base, 0.45 * s, 0.035 * s, 80 + k)
    t = tm.arr(0.3)
    put(img, t, hexc(0x3a3426))
    rim(img, t, 10, -10, 0xfff0c0, 0.5, 2)
    finish(img, "road", out)


def forum(out):
    img = gradient([(0, 0x1e1830), (0.45, 0x6a3850), (0.7, 0xd06a4a), (1, 0x2a1810)])
    glow(img, 0.15, 0.68, 0.25, 0xff9a50, 0.9, core=0.02)
    clouds(img, 41, 0x3a2038, 0.05, 0.6, 0.52, 0.6, scale=650)
    mk = Mask()
    # temple on a high podium, columns
    tx0, tx1 = 0.4, 0.86
    mk.rect(tx0 - 0.03, 0.72, tx1 + 0.03, 1)  # podium
    for i in range(10):  # steps
        y = 0.72 + i * 0.03
        mk.rect(0.52 - i * 0.012, y, 0.74 + i * 0.012, y + 0.03)
    mk.poly([(tx0 - 0.02, 0.26), ((tx0 + tx1) / 2, 0.14), (tx1 + 0.02, 0.26)])
    mk.rect(tx0 - 0.02, 0.26, tx1 + 0.02, 0.33)
    m = mk.arr(0.3)
    put(img, m, hexc(0x24141a))
    rim(img, m, -10, -6, 0xff9a60, 0.6, 3)
    cm = Mask()
    for i in range(8):
        x = lerp(tx0 + 0.015, tx1 - 0.015, i / 7)
        cm.rect(x - 0.012, 0.335, x + 0.012, 0.72)
        cm.rect(x - 0.018, 0.33, x + 0.018, 0.35)
    c = cm.arr(0.3)
    put(img, c, hexc(0x3a2228))
    rim(img, c, -8, 0, 0xffa060, 0.8, 2)
    # an honorific column and statue on the left
    sm = Mask()
    sm.rect(0.2, 0.32, 0.225, 0.95)
    sm.rect(0.19, 0.93, 0.235, 1)
    sm.ellipse(0.205, 0.22, 0.22, 0.245)
    sm.poly([(0.2, 0.25), (0.225, 0.25), (0.232, 0.32), (0.193, 0.32)])
    sm.poly([(0.222, 0.26), (0.25, 0.2), (0.253, 0.205), (0.226, 0.272)])  # raised arm
    s = sm.arr(0.3)
    put(img, s, hexc(0x1a0e10))
    rim(img, s, -8, -4, 0xffa060, 0.6, 2)
    fg = Mask()
    fg.rect(0, 0.95, 1, 1)
    tree_cypress(fg, 0.05, 0.97, 0.4, 0.035, 12)
    put(img, fg.arr(0.3), hexc(0x0c0608))
    finish(img, "forum", out)


def circus(out):
    img = gradient([(0, 0x3a5a8a), (0.5, 0xd0b890), (0.65, 0xe8c898), (1, 0x5a4026)])
    glow(img, 0.85, 0.5, 0.3, 0xfff0c8, 0.6)
    clouds(img, 51, 0xfff4e0, 0.05, 0.4, 0.62, 0.4)
    # long stands on both sides converging to the far end
    vx, vy = 0.5, 0.48
    st = Mask()
    st.poly([(-0.1, 0.2), (vx - 0.12, vy - 0.08), (vx - 0.12, vy + 0.02), (-0.1, 0.78)])
    st.poly([(1.1, 0.2), (vx + 0.12, vy - 0.08), (vx + 0.12, vy + 0.02), (1.1, 0.78)])
    st.rect(vx - 0.12, vy - 0.09, vx + 0.12, vy + 0.02)  # far curved end
    s = st.arr(0.4)
    put(img, s, hexc(0x8a6a4a))
    # tiers: horizontal bands
    yy, xx = np.mgrid[0:SH, 0:SW].astype(np.float32)
    band = (np.sin((yy / SH - vy) / (np.abs(xx / SW - vx) + 0.12) * 120) > 0.6).astype(np.float32)
    put(img, s * band * 0.5, hexc(0x5a4430))
    # the crowd as speckle
    sp = (noise(52, 6, 1, 2) > 0.62).astype(np.float32) * s
    put(img, sp, hexc(0xc0a080), 0.35)
    # sand track
    tr = Mask()
    tr.poly([(-0.1, 0.78), (vx - 0.12, vy + 0.02), (vx + 0.12, vy + 0.02), (1.1, 0.78), (1.1, 1), (-0.1, 1)])
    t = tr.arr(0.4)
    put(img, t, hexc(0xc89a5a))
    dust = noise(53, 300, 3, 4)
    put(img, t * np.clip(dust - 0.4, 0, 1), hexc(0xf0d0a0), 0.8)
    # spina: low wall down the middle with an obelisk and the turning posts
    sp = Mask()
    sp.poly([(vx - 0.01, vy + 0.025), (vx + 0.01, vy + 0.025), (vx + 0.06, 0.9), (vx - 0.06, 0.9)])
    sp.poly([(vx + 0.03, 0.42), (vx + 0.035, 0.39), (vx + 0.04, 0.42), (vx + 0.046, 0.72), (vx + 0.024, 0.72)])  # obelisk
    for (x, y, sc) in [(vx - 0.005, vy + 0.03, 0.3), (vx - 0.05, 0.86, 1.0)]:  # metae: three cones
        for k in (-1, 0, 1):
            cx = x + k * 0.012 * sc
            sp.poly([(cx - 0.006 * sc, y), (cx, y - 0.09 * sc), (cx + 0.006 * sc, y)])
    m = sp.arr(0.3)
    put(img, m, hexc(0x4a3420))
    rim(img, m, 8, -6, 0xfff0c0, 0.6, 2)
    # dust plume of a passing chariot team
    plume = Mask()
    plume.ellipse(0.12, 0.7, 0.42, 0.9)
    put(img, plume.arr(30), hexc(0xe8c898), 0.6)
    finish(img, "circus", out)


def galley(mk, x, y, s, seed):
    r = rng(seed)
    L = 0.3 * s
    # hull with raised curved stern and ram at the bow
    pts = [(x - L / 2, y - 0.03 * s)]
    pts += [(x - L / 2 - 0.04 * s, y - 0.12 * s), (x - L / 2 - 0.02 * s, y - 0.13 * s), (x - L / 2 + 0.01 * s, y - 0.035 * s)]
    pts += [(x + L / 2, y - 0.035 * s), (x + L / 2 + 0.01 * s, y - 0.05 * s), (x + L / 2 + 0.02 * s, y - 0.035 * s)]
    pts += [(x + L / 2 + 0.05 * s, y + 0.005 * s), (x + L / 2, y + 0.01 * s), (x - L / 2 + 0.02 * s, y + 0.012 * s)]
    mk.poly(pts)
    # oars
    for i in range(18):
        ox = x - L / 2 + 0.03 * s + i * (L - 0.05 * s) / 18
        mk.line((ox, y - 0.005 * s), (ox - 0.02 * s, y + 0.05 * s), 0.0016 * s)
    # mast and square sail
    mk.rect(x - 0.002 * s, y - 0.3 * s, x + 0.002 * s, y - 0.03 * s)
    bow = 0.015 * s
    mk.poly([(x - 0.08 * s, y - 0.27 * s), (x + 0.08 * s, y - 0.27 * s), (x + 0.08 * s + bow, y - 0.17 * s), (x + 0.075 * s, y - 0.09 * s), (x - 0.075 * s, y - 0.09 * s), (x - 0.08 * s + bow, y - 0.17 * s)])


def sea(out):
    img = gradient([(0, 0x1a1a3a), (0.35, 0x7a3a4a), (0.55, 0xf08a40), (0.6, 0xffd080), (0.62, 0x6a3a3a), (1, 0x0a0a18)])
    glow(img, 0.38, 0.59, 0.25, 0xffc070, 1.0, core=0.035)
    clouds(img, 61, 0x5a2a3a, 0.05, 0.5, 0.55, 0.65, scale=600, aspect=5)
    # sun path on the water
    yy, xx = np.mgrid[0:SH, 0:SW].astype(np.float32)
    water = (yy / SH > 0.605).astype(np.float32)
    wav = noise(62, 30, 8, 3)
    path = np.exp(-((xx / SW - 0.38) / (0.04 + (yy / SH - 0.6) * 0.5)) ** 2) * water
    img += (path * np.clip(wav - 0.45, 0, 1) * 3)[..., None] * hexc(0xffc070)
    img += (water * np.clip(wav - 0.6, 0, 1) * 0.6)[..., None] * hexc(0x7a4a5a)
    sh = Mask()
    hills(sh, 63, 0.6, 0.03, 1.5)
    sh.rect(0, 0.6, 1, 0.605, 0)
    shore = sh.arr(1.0) * (yy / SH < 0.605)
    put(img, shore, hexc(0x4a2a3a), 0.9)
    mk = Mask()
    galley(mk, 0.7, 0.74, 1.0, 1)
    galley(mk, 0.2, 0.7, 0.55, 2)
    galley(mk, 0.5, 0.65, 0.3, 3)
    galley(mk, 0.9, 0.66, 0.35, 4)
    m = mk.arr(0.3)
    put(img, m, hexc(0x100810))
    rim(img, m, -10, -4, 0xffb060, 0.6, 2)
    # reflections
    ref = np.flipud(m)
    off = int((2 * 0.72 - 1.0) * SH)
    ref = np.roll(ref, off, axis=0) * water
    ref = gaussian_filter(ref, (2 * S, 6 * S))
    put(img, ref * np.clip(wav * 1.3, 0, 1), hexc(0x100810), 0.5)
    finish(img, "sea", out)


def helmet(mk, cx, cy, s):
    """A gladiator's helmet (murmillo style) in profile, facing left."""
    # dome
    mk.ellipse(cx - 0.18 * s, cy - 0.22 * s, cx + 0.16 * s, cy + 0.12 * s)
    # wide brim
    mk.poly([(cx - 0.3 * s, cy + 0.06 * s), (cx + 0.26 * s, cy + 0.02 * s), (cx + 0.3 * s, cy + 0.07 * s), (cx + 0.2 * s, cy + 0.1 * s), (cx - 0.26 * s, cy + 0.12 * s)])
    # face guard
    mk.poly([(cx - 0.2 * s, cy + 0.05 * s), (cx + 0.05 * s, cy + 0.05 * s), (cx + 0.06 * s, cy + 0.3 * s), (cx - 0.1 * s, cy + 0.33 * s), (cx - 0.22 * s, cy + 0.25 * s)])
    # neck guard
    mk.poly([(cx + 0.1 * s, cy + 0.05 * s), (cx + 0.2 * s, cy + 0.08 * s), (cx + 0.24 * s, cy + 0.26 * s), (cx + 0.08 * s, cy + 0.24 * s)])
    # crest
    mk.poly([(cx - 0.16 * s, cy - 0.16 * s), (cx - 0.14 * s, cy - 0.34 * s), (cx + 0.02 * s, cy - 0.42 * s), (cx + 0.2 * s, cy - 0.38 * s), (cx + 0.24 * s, cy - 0.28 * s), (cx + 0.14 * s, cy - 0.12 * s)])


def gladiator(out):
    img = gradient([(0, 0x2a1a10), (0.5, 0x8a5a30), (1, 0xd8a868)])
    glow(img, 0.3, 0.25, 0.35, 0xfff0c0, 0.7)
    # blurred crowd tiers behind
    yy, xx = np.mgrid[0:SH, 0:SW].astype(np.float32)
    tiers = (np.sin(yy / SH * 60) > 0.2).astype(np.float32) * (yy / SH < 0.55)
    crowd = (noise(71, 5, 1, 2) > 0.55).astype(np.float32) * tiers
    crowd = gaussian_filter(crowd, 4 * S)
    put(img, crowd, hexc(0x3a2416), 0.7)
    put(img, gaussian_filter(tiers, 6 * S), hexc(0x5a3a20), 0.3)
    # sand floor and dust
    put(img, (yy / SH > 0.62).astype(np.float32), hexc(0xb88850), 0.9)
    dust = noise(72, 250, 2, 4)
    put(img, np.clip(dust - 0.35, 0, 1) * 1.4, hexc(0xe8c090), 0.6)
    # the helmet on the sand, big; a shield and a sword beside it
    mk = Mask()
    helmet(mk, 0.6, 0.48, 1.0)
    h = mk.arr(0.3)
    sd = gaussian_filter(np.roll(h, int(0.03 * SH), axis=0), 8 * S) * (yy / SH > 0.6)
    put(img, sd, hexc(0x3a2210), 0.6)
    put(img, h, hexc(0x5a3a1e))
    # metal shading: lit from upper left
    lit = gaussian_filter(np.clip(h - np.roll(np.roll(h, 30 * S, 0), 30 * S, 1), 0, 1), 10 * S)
    img += (lit * h)[..., None] * hexc(0xd8a860) * 0.6
    rim(img, h, -6, -8, 0xfff0c0, 0.9, 2)
    # visor grille holes
    gm = Mask()
    for i in range(6):
        for j in range(5):
            gm.ellipse(0.6 - 0.18 + i * 0.03, 0.48 + 0.1 + j * 0.035, 0.6 - 0.18 + i * 0.03 + 0.012, 0.48 + 0.1 + j * 0.035 + 0.02)
    put(img, gm.arr(0.2) * h, hexc(0x140a04), 0.9)
    # sword (gladius) on the sand at an angle
    sw = Mask()
    sw.poly([(0.16, 0.8), (0.44, 0.73), (0.47, 0.735), (0.44, 0.745), (0.165, 0.815)])
    sw.poly([(0.12, 0.82), (0.16, 0.795), (0.168, 0.82), (0.13, 0.835)])  # grip
    sw.ellipse(0.1, 0.815, 0.125, 0.845)  # pommel
    sw.poly([(0.155, 0.775), (0.17, 0.775), (0.18, 0.835), (0.165, 0.835)])  # guard
    s = sw.arr(0.2)
    put(img, s, hexc(0x6a6a70))
    rim(img, s, 0, -4, 0xffffff, 0.9, 1.5)
    finish(img, "gladiator", out)


def spqr(out):
    img = gradient([(0, 0x3a0c0c), (0.5, 0x6a1414), (1, 0x2a0808)])
    glow(img, 0.5, 0.45, 0.45, 0xa03020, 0.6)
    # wreath
    mk = Mask()
    cx, cy, R = 0.5, 0.5, 0.33
    for side in (-1, 1):
        for k in range(16):
            a = math.radians(105 + k * 9.5)
            x = cx + side * math.cos(a) * -R * 9 / 16 * 1.0
            y = cy + math.sin(a) * -R * -1
            # leaf pointing along the ring
            ta = a + math.radians(70)
            lx, ly = math.cos(ta) * 0.035 * side * 9 / 16, math.sin(ta) * 0.035
            for off in (-0.022, 0.022):
                ox = x + off * math.cos(a) * side * 9 / 16
                oy = y - off * math.sin(a)
                mk.poly([(ox, oy), (ox + lx * 0.5 + 0.004, oy + ly * 0.5 - 0.004), (ox + lx * 1.4, oy + ly * 1.4), (ox + lx * 0.5 - 0.004, oy + ly * 0.5 + 0.004)])
        # stem
        pts = []
        for k in range(40):
            a = math.radians(105 + k * 3.9)
            pts.append((cx + side * math.cos(a) * -R * 9 / 16, cy + math.sin(a) * R))
        for i in range(len(pts) - 1):
            mk.line(pts[i], pts[i + 1], 0.005)
    w = mk.arr(0.2)
    # text
    tx = Image.new("L", (SW, SH), 0)
    f = ImageFont.truetype(FONT, int(0.2 * SH))
    dr = ImageDraw.Draw(tx)
    t = "SPQR"
    bb = dr.textbbox((0, 0), t, font=f)
    dr.text((cx * SW - (bb[2] + bb[0]) / 2, cy * SH - (bb[3] + bb[1]) / 2), t, font=f, fill=255)
    t_a = gaussian_filter(np.asarray(tx, np.float32) / 255.0, 0.5)
    m = np.clip(w + t_a, 0, 1)
    # shadow
    put(img, gaussian_filter(np.roll(np.roll(m, 12 * S, 0), 8 * S, 1), 6 * S), hexc(0x100000), 0.7)
    # bronze gold with bevel light
    put(img, m, hexc(0x9a6a24))
    hgt = gaussian_filter(m, 4 * S)
    gy, gx = np.gradient(hgt)
    light = np.clip(-(gx + gy) * 40 * S, -1, 1)
    img += (m * np.clip(light, 0, 1))[..., None] * hexc(0xffe8a0) * 0.9
    img -= (m * np.clip(-light, 0, 1))[..., None] * 0.35
    rim(img, m, -4, -4, 0xffe8b0, 0.5, 1)
    finish(img, "spqr", out, vignette=0.7)


SCENES = {
    "colosseum": colosseum,
    "aqueduct": aqueduct,
    "pantheon": pantheon,
    "legion": legion,
    "road": road,
    "forum": forum,
    "circus": circus,
    "sea": sea,
    "gladiator": gladiator,
    "spqr": spqr,
}

if __name__ == "__main__":
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    names = sys.argv[2:] or list(SCENES)
    for n in names:
        SCENES[n](out)
