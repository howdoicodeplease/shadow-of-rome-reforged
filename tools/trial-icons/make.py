#!/usr/bin/env python3
"""Draws the Gladiator's Trial ability icons (own art, no game data).

    pip install resvg-py pillow
    python3 -I tools/trial-icons/make.py [--sheet sheet.png]

Writes app/reforged/assets/trial/icons.png: 256 x 256 medallions in one row,
in the order of `sor_machine::trial::Ability`, then the reroll icon.
"""
import io
import math
import pathlib
import sys

import resvg_py
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "app/reforged/assets/trial/icons.png"

DEFS = """
<linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff1c2"/><stop offset=".5" stop-color="#e8bd62"/><stop offset="1" stop-color="#a86a22"/></linearGradient>
<linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset=".55" stop-color="#c3ccd6"/><stop offset="1" stop-color="#76828f"/></linearGradient>
<linearGradient id="f" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffd34a"/><stop offset=".5" stop-color="#ff7a1c"/><stop offset="1" stop-color="#c42410"/></linearGradient>
<linearGradient id="r" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ff6a5a"/><stop offset="1" stop-color="#8c0f14"/></linearGradient>
<linearGradient id="l" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#b9793f"/><stop offset="1" stop-color="#5e3216"/></linearGradient>
<linearGradient id="v" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#d9ee8f"/><stop offset="1" stop-color="#5f8a2c"/></linearGradient>
<radialGradient id="d" cx=".5" cy=".36" r=".72"><stop offset="0" stop-color="COL1"/><stop offset="1" stop-color="COL2"/></radialGradient>
<linearGradient id="ring" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffe9ad"/><stop offset=".45" stop-color="#b57a2c"/><stop offset=".6" stop-color="#7a4a17"/><stop offset="1" stop-color="#e2b257"/></linearGradient>
"""
INK = 'stroke="#1b0f06" stroke-width="5" stroke-linejoin="round" stroke-linecap="round"'


def disc(c1, c2):
    dots = "".join(
        f'<circle cx="{128 + 111.5 * math.cos(a):.1f}" cy="{128 + 111.5 * math.sin(a):.1f}" r="2.6" fill="#4a2a0c"/>'
        for a in (i * math.pi / 16 for i in range(32))
    )
    return (
        '<circle cx="128" cy="128" r="123" fill="#140b05"/>'
        '<circle cx="128" cy="128" r="120" fill="url(#ring)"/>' + dots
        + '<circle cx="128" cy="128" r="104" fill="#140b05"/><circle cx="128" cy="128" r="101" fill="url(#d)"/>'
    )


def p(d, fill, extra=""):
    # `extra` may set a thinner outline of its own.
    ink = INK.replace('stroke-width="5"', "") if "stroke-width" in extra else INK
    return f'<path d="{d}" fill="{fill}" {ink} {extra}/>'


def rot(a, body, x=128, y=128):
    return f'<g transform="rotate({a} {x} {y})">{body}</g>'


def at(x, y, k, body):
    return f'<g transform="translate({x} {y}) scale({k})">{body}</g>'


# Pointing up, centred on x = 128.
SWORD = (
    p("M128 40 L143 62 L141 156 H115 L113 62 Z", "url(#s)")
    + '<path d="M128 58 V150" stroke="#5d6975" stroke-width="4" fill="none"/>'
    + p("M90 156 H166 Q170 156 170 163 Q170 170 164 170 H92 Q86 170 86 163 Q86 156 90 156 Z", "url(#g)")
    + p("M119 170 H137 V200 H119 Z", "url(#l)")
    + f'<circle cx="128" cy="207" r="11" fill="url(#g)" {INK}/>'
)
ARROW = (
    p("M124 74 H132 V196 H124 Z", "url(#l)", 'stroke-width="4"')
    + p("M128 40 L145 82 L128 73 L111 82 Z", "url(#s)")
    + p("M125 166 L108 184 V212 L125 196 Z", "url(#r)")
    + p("M131 166 L148 184 V212 L131 196 Z", "url(#r)")
)
# Base at (0, 0), 100 high.
FLAME = (
    p("M0 0 C-34 0 -44 -28 -30 -52 C-26 -42 -20 -38 -16 -40 C-22 -66 -4 -84 6 -104 C8 -82 34 -66 38 -36 C40 -14 24 0 0 0 Z", "url(#f)")
    + '<path d="M2 -6 C-16 -6 -20 -22 -10 -36 C-8 -28 -2 -28 0 -32 C-2 -44 6 -52 10 -60 C12 -46 24 -36 22 -22 C20 -10 12 -6 2 -6 Z" fill="#fff0a0"/>'
)


def leaf(a, r, side):
    x, y = 128 + r * math.cos(a), 128 + r * math.sin(a)
    deg = math.degrees(a) + (90 if side > 0 else -90)
    return "".join(
        f'<g transform="translate({x:.1f} {y:.1f}) rotate({deg + t:.1f})">' + p("M0 0 C8 -14 26 -14 36 0 C26 10 8 10 0 0 Z", "url(#v)", 'stroke-width="4"') + "</g>"
        for t in (-28, 28)
    )


def laurel():
    out = ""
    for side in (1, -1):
        # From the bottom up each side.
        for i in range(6):
            a = math.pi / 2 - side * (0.22 + i * 0.4)
            out += leaf(a, 68, -side)
    return out


HEART = "M128 206 C62 158 44 124 52 94 C60 62 104 56 128 92 C152 56 196 62 204 94 C212 124 194 158 128 206 Z"
SHIELD = "M128 44 C150 60 176 66 198 66 C202 126 180 180 128 212 C76 180 54 126 58 66 C80 66 106 60 128 44 Z"


def fist():
    b = p("M88 150 H176 L170 208 H98 Z", "url(#l)") + p("M84 146 H180 V166 H84 Z", "url(#g)")
    b += p("M74 92 Q74 78 88 78 H178 Q190 78 190 92 V128 Q190 150 168 150 H100 Q74 150 74 128 Z", "url(#g)")
    for i in range(4):
        b += p(f"M{76 + i * 29} 62 Q{76 + i * 29} 50 {88 + i * 29} 50 H{91 + i * 29} Q{103 + i * 29} 50 {103 + i * 29} 62 V104 Q{103 + i * 29} 114 {93 + i * 29} 114 H{86 + i * 29} Q{76 + i * 29} 114 {76 + i * 29} 104 Z", "url(#g)")
    b += p("M66 104 Q66 92 80 94 L136 108 Q148 112 145 124 Q142 134 130 132 L82 126 Q66 122 66 104 Z", "url(#g)")
    return b


def cuirass():
    b = p("M84 54 C92 66 104 74 128 74 C152 74 164 66 172 54 L196 66 C192 88 194 104 200 116 C188 130 184 150 188 172 C172 190 84 190 68 172 C72 150 68 130 56 116 C62 104 64 88 60 66 Z", "url(#s)")
    b += '<g fill="none" stroke="#4d5964" stroke-width="5" stroke-linecap="round"><path d="M128 82 V176"/><path d="M80 116 Q104 136 126 118"/><path d="M176 116 Q152 136 130 118"/><path d="M100 146 H156"/><path d="M102 164 H154"/></g>'
    for i in range(6):
        x = 70 + i * 20
        b += p(f"M{x} 180 H{x + 17} V206 L{x + 8.5} 214 L{x} 206 Z", "url(#l)", 'stroke-width="4"')
    b += p("M66 170 Q128 192 190 170 V184 Q128 206 66 184 Z", "url(#g)")
    return b


def anvil():
    b = p("M84 118 H196 V140 Q160 142 152 158 V176 H176 V200 H88 V176 H112 V160 Q104 146 84 146 Q58 142 48 122 Z", "url(#s)")
    b += rot(-24, p("M136 40 H186 V72 H136 Z", "url(#g)") + p("M154 72 H166 V126 H154 Z", "url(#l)"), 160, 80)
    spark = "M0 -20 L5 -5 L20 0 L5 5 L0 20 L-5 5 L-20 0 L-5 -5 Z"
    b += f'<path transform="translate(92 84)" d="{spark}" fill="#fff0a0"/><path transform="translate(66 62) scale(.6)" d="{spark}" fill="#ffd34a"/>'
    return b


def drop():
    b = p("M128 40 C146 82 184 112 184 150 C184 186 158 210 128 210 C98 210 72 186 72 150 C72 112 110 82 128 40 Z", "url(#r)")
    b += '<path d="M92 146 C92 172 104 188 120 194" fill="none" stroke="#ffb3a8" stroke-width="8" stroke-linecap="round"/>'
    # Fangs of the beast that drinks it.
    b += p("M96 128 Q128 144 160 128 L152 176 L140 142 Q128 146 116 142 L104 176 Z", "#fff6e2", 'stroke-width="4"')
    return b


def wings():
    w = ""
    for i, (a, k) in enumerate(((-6, 1.0), (22, 0.92), (50, 0.78))):
        w += f'<g transform="translate(140 150) rotate({a - 52}) scale({k})">' + p("M0 0 C22 -26 62 -28 88 -8 C66 10 26 18 0 12 Z", "url(#s)") + "</g>"
    both = w + f'<g transform="translate(256 0) scale(-1 1)">{w}</g>'
    return both + p("M128 52 L168 104 H146 V200 H110 V104 H88 Z", "url(#g)")


def star(x, y, r):
    pts = " ".join(
        f"{x + (r if i % 2 == 0 else r * 0.42) * math.sin(i * math.pi / 5):.1f},{y - (r if i % 2 == 0 else r * 0.42) * math.cos(i * math.pi / 5):.1f}"
        for i in range(10)
    )
    return f'<polygon points="{pts}" fill="url(#g)" {INK}/>'


def quiver():
    b = ""
    for dx, a in ((-20, -8), (2, 0), (24, 9)):
        b += f'<g transform="translate({dx} 0) rotate({a} 128 180)">' + p("M124 60 H132 V130 H124 Z", "url(#l)", 'stroke-width="4"') + p("M125 38 L108 54 V84 L125 72 Z", "url(#r)") + p("M131 38 L148 54 V84 L131 72 Z", "url(#r)") + "</g>"
    b += p("M84 108 H172 L160 206 Q128 220 96 206 Z", "url(#l)") + p("M80 100 H176 V122 H80 Z", "url(#g)") + p("M92 178 H164 L162 194 H94 Z", "url(#g)")
    return rot(14, b)


def bond():
    def ring(x, g):
        return f'<circle cx="{x}" cy="128" r="42" fill="none" stroke="#1b0f06" stroke-width="28"/><circle cx="{x}" cy="128" r="42" fill="none" stroke="url(#{g})" stroke-width="18"/>'
    over = '<clipPath id="c"><rect x="100" y="60" width="56" height="66"/></clipPath>'
    return ring(98, "g") + ring(158, "s") + over + f'<g clip-path="url(#c)">{ring(98, "g")}</g>'


def reroll():
    def arrow():
        return ('<path d="M66 132 A62 62 0 0 1 172 84" fill="none" stroke="#1b0f06" stroke-width="30"/>'
                '<path d="M66 132 A62 62 0 0 1 172 84" fill="none" stroke="url(#g)" stroke-width="20"/>' + p("M194 108 L146 100 L188 58 Z", "url(#g)"))
    return arrow() + rot(180, arrow())


WARM, RED, BLUE, GREEN, GREY, PURPLE = ("#6e3516", "#26100a"), ("#6b1f1c", "#250a0b"), ("#2f4964", "#0e1824"), ("#3f5428", "#141d0c"), ("#4d4a46", "#191715"), ("#51366e", "#190f26")

ICONS = [
    ("flaming-blade", WARM, at(92, 176, 0.95, FLAME) + at(166, 176, 0.95, FLAME) + SWORD),
    ("triple-shot", BLUE, at(18, 14, 0.86, rot(-32, ARROW, 128, 200) + rot(32, ARROW, 128, 200) + ARROW)),
    ("quiver", GREEN, at(14, 18, 0.88, quiver())),
    ("heavy-hand", RED, fist()),
    ("iron-skin", BLUE, cuirass()),
    ("unbreakable", GREY, anvil()),
    ("bloodthirst", GREY, drop()),
    ("vitality", GREEN, p(HEART, "url(#r)") + p("M116 98 H140 V120 H162 V144 H140 V166 H116 V144 H94 V120 H116 Z", "#fff6e2")),
    ("second-wind", BLUE, wings()),
    ("parry-master", RED, p(SHIELD, "url(#g)") + p("M128 66 C146 76 162 82 180 83 C180 126 164 164 128 190 C92 164 76 126 76 83 C94 82 110 76 128 66 Z", "url(#r)") + rot(48, SWORD)),
    ("crowd-favourite", PURPLE, laurel() + star(128, 122, 44)),
    ("armoury", GREY, rot(-42, SWORD) + rot(42, SWORD)),
    ("wildfire", WARM, at(82, 190, 0.85, FLAME) + at(176, 190, 0.85, FLAME) + at(126, 204, 1.4, FLAME)),
    ("bond", PURPLE, bond()),
    ("reroll", GREY, reroll()),
]


def render(col, body):
    defs = DEFS.replace("COL1", col[0]).replace("COL2", col[1])
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256"><defs>{defs}</defs>{disc(*col)}{body}</svg>'
    return Image.open(io.BytesIO(bytes(resvg_py.svg_to_bytes(svg_string=svg)))).convert("RGBA")


def main():
    row = Image.new("RGBA", (256 * len(ICONS), 256))
    for i, (_, col, body) in enumerate(ICONS):
        row.paste(render(col, body), (i * 256, 0))
    OUT.parent.mkdir(parents=True, exist_ok=True)
    row.save(OUT)
    if "--sheet" in sys.argv:
        s = Image.new("RGB", (5 * 270, 3 * 270 + 80), (40, 36, 32))
        for i in range(len(ICONS)):
            im = row.crop((i * 256, 0, i * 256 + 256, 256))
            s.paste(im, (7 + i % 5 * 270, 7 + i // 5 * 270), im)
            t = im.resize((56, 56), Image.LANCZOS)
            s.paste(t, (10 + i * 88, 820), t)
        s.save(sys.argv[sys.argv.index("--sheet") + 1])


main()
