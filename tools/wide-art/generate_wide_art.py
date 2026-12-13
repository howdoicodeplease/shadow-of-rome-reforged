"""Generate 16:9 versions of Shadow of Rome's full-screen 4:3 pictures on this PC.

  python generate_wide_art.py TEXTURES_DIR MOD_DIR [--keep keep.csv] [--previews] [--only ID,ID]

TEXTURES_DIR is the texture export of the player's own installed game (extracted\\textures,
made by "Export textures and models" or by `Shadow of Rome.exe --wide-art`). MOD_DIR is the mod
folder that gets the pictures (mods\\widescreen-pictures): MOD_DIR\\wide-art\\<id>.png, plus
mod.toml and README.txt. Nothing here contains game data: keep.csv only lists texture ids, picture
types and which rows are visible. Already finished pictures are skipped, so a stopped run resumes.

Picture types (from keep.csv):
  scene   photo/painted scenes: mirrored narrow edge strip, SDXL inpaint at strength 0.6
  framed  a framed picture on a background: background-only continuation, strength 0.45,
          prompt and negative prompt that forbid new objects
  plain   edges are a flat colour: the edge colour is extended, no AI at all
Only the visible rows are worked on (most textures are 512x448 with 64 transparent rows
at the bottom); those rows stay transparent. Alpha is kept. The original texels are
pasted back unchanged in the middle.
Each <id>.png is w + 2*round(w/6) wide. With --previews, MOD_DIR\\previews\\<id>.jpg and
compare\\<id>.jpg (top: the original pillarboxed on a 16:9 screen; bottom: the wide one).
Stops if the output drive has less than --min-free-gb free.
"""
import argparse
import csv
import os
import shutil
import subprocess
import sys
import time

from PIL import Image, ImageDraw, ImageFilter, ImageOps

MODEL = "diffusers/stable-diffusion-xl-1.0-inpainting-0.1"
H, CW = 768, 1024
W = 1368
OX = (W - CW) // 2  # 172
FEATHER = 24

SCENE_TAIL = ("seamless continuation of the same scene to the left and right, same art style, "
              "same colours and lighting, high detail")
SCENE_NEG = ("text, letters, words, numbers, digits, signature, autograph, handwriting, logo, watermark, "
             "border, frame, black bars, blurry, seam, mirrored, symmetric, duplicate, cartoon, "
             "bright saturated colours, white streaks, glare")
FRAMED_NEG = ("object, pillar, column, picture, painting, frame, person, face, statue, furniture, "
              "text, letters, logo, border, seam, duplicate, mirrored, cartoon, bright colours")
SUBJECTS = [
    ("briefing", "empty dark stone brick wall, dim lighting, plain background"),
    ("story", "empty dark aged wall background, dim sepia tone, plain background"),
    ("omake_top", "empty dark stone wall background, plain background"),
    ("art_gallery", "empty dark stone wall background, plain background"),
    ("save", "empty dark stone wall background, plain background"),
    ("svld", "empty dark stone wall background, plain background"),
    ("mission", "sepia toned cinematic scene in ancient Rome, dark shadows, warm lamplight"),
    ("chapter", "sepia toned cinematic scene in ancient Rome, dark shadows"),
    ("picture_", "painted concept art of ancient Rome"),
    ("omake_title", "ancient Roman arena scene, painted game art"),
    ("battle_result", "ancient Roman arena, cinematic game screenshot"),
    ("demo01", "ancient Roman arena, cinematic game screenshot"),
    ("title", "ancient Roman arena, dramatic sky, painted game art"),
    ("", "ancient Rome, cinematic game screenshot"),
]


def subject(folder):
    for key, text in SUBJECTS:
        if key in folder:
            return text


def free_gb(path):
    return shutil.disk_usage(os.path.abspath(path)).free / 2**30


def wait_for_gpu(free_mb, minutes=60):
    end = time.time() + minutes * 60
    while True:
        out = subprocess.run(["nvidia-smi", "--query-gpu=memory.used,memory.total",
                              "--format=csv,noheader,nounits"], capture_output=True, text=True).stdout
        used, total = (int(x) for x in out.split(",")[:2])
        if total - used >= free_mb:
            return True
        if time.time() > end:
            print(f"gave up waiting: only {total - used} MB GPU memory free", flush=True)
            return False
        print(f"waiting for GPU: {total - used} MB free", flush=True)
        time.sleep(120)


def mirror_fill(base, strip):
    """Fill the side areas by mirroring only the outer `strip` px of the picture, repeated."""
    canvas = Image.new("RGB", (W, H))
    L = ImageOps.mirror(base.crop((0, 0, strip, H)))
    R = ImageOps.mirror(base.crop((CW - strip, 0, CW, H)))
    tile_l = Image.new("RGB", (strip * 2, H)); tile_l.paste(base.crop((0, 0, strip, H)), (0, 0)); tile_l.paste(L, (strip, 0))
    tile_r = Image.new("RGB", (strip * 2, H)); tile_r.paste(R, (0, 0)); tile_r.paste(base.crop((CW - strip, 0, CW, H)), (strip, 0))
    # left side: ... orig, mirror | picture  (mirror is adjacent to the picture)
    x = OX
    flip = True
    while x > 0:
        piece = L if flip else base.crop((0, 0, strip, H))
        x -= strip
        canvas.paste(piece, (x, 0))
        flip = not flip
    x = OX + CW
    flip = True
    while x < W:
        piece = R if flip else base.crop((CW - strip, 0, CW, H))
        canvas.paste(piece, (x, 0))
        x += strip
        flip = not flip
    canvas.paste(base, (OX, 0))
    return canvas


def edge_fill(base):
    """Extend each row's edge colour outwards (for flat-coloured edges)."""
    canvas = Image.new("RGB", (W, H))
    canvas.paste(base.crop((0, 0, 3, H)).resize((1, H), Image.BOX).resize((OX, H)), (0, 0))
    canvas.paste(base.crop((CW - 3, 0, CW, H)).resize((1, H), Image.BOX).resize((W - OX - CW, H)), (OX + CW, 0))
    canvas = canvas.filter(ImageFilter.GaussianBlur(3))
    canvas.paste(base, (OX, 0))
    return canvas


def black_letterbox(img, base, thr=10):
    """Rows that are black at both edges of the original (letterbox bars) stay plain black at the sides."""
    g = base.convert("L")
    left = g.crop((0, 0, 6, H)).resize((1, H), Image.BOX)
    right = g.crop((CW - 6, 0, CW, H)).resize((1, H), Image.BOX)
    m = Image.new("L", (W, H), 0)
    d = ImageDraw.Draw(m)
    for y in range(H):
        if left.getpixel((0, y)) < thr and right.getpixel((0, y)) < thr:
            d.line([(0, y), (OX - 1, y)], fill=255)
            d.line([(OX + CW, y), (W - 1, y)], fill=255)
    m = m.filter(ImageFilter.GaussianBlur(2))
    return Image.composite(Image.new("RGB", (W, H)), img, m)


def masks():
    m = Image.new("L", (W, H), 255)
    ImageDraw.Draw(m).rectangle([OX + FEATHER, 0, OX + CW - FEATHER - 1, H], fill=0)
    keep = Image.new("L", (W, H), 0)
    ImageDraw.Draw(keep).rectangle([OX + FEATHER // 2, 0, OX + CW - FEATHER // 2 - 1, H], fill=255)
    return m, keep.filter(ImageFilter.GaussianBlur(FEATHER / 4))


def to_screen(tex_rgba, fw):
    """How a texture of width fw looks on a 16:9 screen: 4:3 content area of the 16:9 frame."""
    rgb = Image.new("RGB", tex_rgba.size)
    rgb.paste(tex_rgba, mask=tex_rgba.getchannel("A"))
    return rgb


MOD_TOML = """# 16:9 versions of the game's full-screen 4:3 pictures, read from wide-art\\.
# Made on this PC by the launcher's "Generate 16:9 menu art" (tools\\wide-art).
[mod]
id = "widescreen-pictures"
name = "16:9 menu and briefing pictures"
version = "1.0.0"
author = "Generated on this PC (AI outpainting)"
description = "16:9 versions of the full-screen 4:3 pictures (title, menus, briefings, chapter cards). Turn off in load-order.txt or with Display > Menu screens. A mod later in the load order can replace any of them."
gameplay = false
api = 1
"""

README = """16:9 menu and briefing pictures
===============================

wide-art\\ holds 16:9 versions of the game's full-screen 4:3 pictures (title,
menus, briefings, chapter cards), one <id>.png per picture, made on this PC
from your own copy of the game by the launcher's "Generate 16:9 menu art".
The middle of each picture is the original, unchanged; the sides are
AI-extended. When the game shows one of those pictures, the wide version is
drawn instead.

Turning them off
- In game: F1 > Display > Menu screens (display.ini: pictures = 16:9/original).
- This mod only: put a - in front of "widescreen-pictures" in mods\\load-order.txt.

Swapping a picture: make your own mod with a wide-art\\<id>.png of the same
shape and put it after widescreen-pictures in mods\\load-order.txt.
Run the generator again to make any picture that is missing (finished ones are kept).
"""


def write_mod_files(mod):
    os.makedirs(mod, exist_ok=True)
    for name, text in (("mod.toml", MOD_TOML), ("README.txt", README)):
        p = os.path.join(mod, name)
        if not os.path.exists(p):
            with open(p, "w", encoding="utf-8") as f:
                f.write(text)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("src")
    ap.add_argument("mod")
    ap.add_argument("--keep", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "keep.csv"))
    ap.add_argument("--previews", action="store_true")
    ap.add_argument("--only", default="")
    ap.add_argument("--types", default="scene,framed,plain")
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--steps", type=int, default=40)
    ap.add_argument("--guidance", type=float, default=7.0)
    ap.add_argument("--scene-strength", type=float, default=0.6)
    ap.add_argument("--framed-strength", type=float, default=0.45)
    ap.add_argument("--framed-init", default="auto", choices=["auto", "mirror", "edge"])
    ap.add_argument("--seed", type=int, default=1234)
    ap.add_argument("--scene-init", default="mirror", choices=["mirror", "smear"])
    ap.add_argument("--force-type", default="", help="override the type from KEEP_CSV (e.g. plain)")
    ap.add_argument("--wait-free-mb", type=int, default=0)
    ap.add_argument("--min-free-gb", type=float, default=1.0)
    a = ap.parse_args()
    a.out = os.path.join(a.mod, "wide-art")
    os.makedirs(a.out, exist_ok=True)
    write_mod_files(a.mod)
    if a.previews:
        for d in ("previews", "compare"):
            os.makedirs(os.path.join(a.mod, d), exist_ok=True)
    # The export sorts textures into folders; find each by its id.
    found = {}
    for root, _dirs, files in os.walk(a.src):
        for f in files:
            if f.lower().endswith(".png"):
                found.setdefault(f[:-4].lower(), os.path.join(root, f))
    rows = {r["id"]: r for r in csv.DictReader(open(a.keep, newline=""))}
    types = set(a.types.split(","))
    ids = [i for i, r in rows.items() if r["keep"] == "yes" and r["type"] in types]
    missing = [i for i in ids if i not in found]
    if missing:
        print(f"{len(missing)} pictures are not in {a.src} (skipped): {', '.join(missing[:5])}...", flush=True)
    ids = [i for i in ids if i in found]
    if a.only:
        want = a.only.split(",")
        ids = [i for i in want if i in set(ids)]
    todo = [i for i in ids if not os.path.exists(os.path.join(a.out, i + ".png"))]
    if a.limit:
        todo = todo[: a.limit]
    print(f"{len(ids)} pictures, {len(todo)} to do", flush=True)
    pipe = None
    if any(rows[i]["type"] != "plain" for i in todo):
        if a.wait_free_mb and not wait_for_gpu(a.wait_free_mb):
            return 2
        import torch  # only the AI pictures need it
        if not torch.cuda.is_available():
            print("No CUDA GPU found: the AI pictures need an NVIDIA GPU (about 10 GB of video memory or more).\n"
                  "Only the flat-edged pictures can be made without one: run again with --types plain.", flush=True)
            return 4
        from diffusers import AutoPipelineForInpainting
        pipe = AutoPipelineForInpainting.from_pretrained(MODEL, torch_dtype=torch.float16, variant="fp16").to("cuda")
        pipe.set_progress_bar_config(disable=True)
    mask, keep = masks()
    for n, i in enumerate(todo):
        if free_gb(a.out) < a.min_free_gb:
            print(f"STOP: only {free_gb(a.out):.2f} GB free on the output drive", flush=True)
            return 3
        t0 = time.time()
        r = rows[i]
        kind = a.force_type or r["type"]
        src = Image.open(found[i]).convert("RGBA")
        tw, th = src.size
        y0, y1 = (int(v) for v in r["visible_rows"].split("-"))
        vis = src.crop((0, y0, tw, y1))
        vh = y1 - y0
        rgb = Image.new("RGB", vis.size)
        rgb.paste(vis, mask=vis.getchannel("A"))
        base = rgb.resize((CW, H), Image.LANCZOS)
        if kind == "plain":
            img = edge_fill(base)
        else:
            if kind == "scene":
                init = mirror_fill(base, 64) if a.scene_init == "mirror" else edge_fill(base).filter(ImageFilter.GaussianBlur(10))
                prompt = subject(r["folder"]) + ", " + SCENE_TAIL
                neg, strength = SCENE_NEG, a.scene_strength
            else:
                how = a.framed_init
                if how == "auto":   # mirroring copies picture frames into poles/sticks for these
                    f = r["folder"]
                    edge = ("omake_top" in f or "art_gallery" in f or
                            ("/story/" in f and not f.endswith(("story20", "story21"))))
                    how = "edge" if edge else "mirror"
                init = mirror_fill(base, 48) if how == "mirror" else edge_fill(base)
                prompt = subject(r["folder"]) + ", seamless, no objects, nothing new"
                neg, strength = FRAMED_NEG, a.framed_strength
            g = torch.Generator("cuda").manual_seed(a.seed)
            img = pipe(prompt=prompt, negative_prompt=neg, image=init, mask_image=mask,
                       width=W, height=H, strength=strength, guidance_scale=a.guidance,
                       num_inference_steps=a.steps, generator=g).images[0]
            full = Image.new("RGB", (W, H))
            full.paste(base, (OX, 0))
            img = Image.composite(full, img, keep)
        img = black_letterbox(img, base)
        side = round(tw / 6)
        fw = tw + 2 * side
        wide_vis = img.resize((fw, vh), Image.LANCZOS).convert("RGBA")
        wide_vis.paste(vis, (side, 0))           # exact original texels (with their alpha) in the middle
        tex = Image.new("RGBA", (fw, th), (0, 0, 0, 0))
        tex.paste(src.crop((0, 0, tw, y0)), (side, 0))
        tex.paste(wide_vis, (0, y0))
        tex.paste(src.crop((0, y1, tw, th)), (side, y1))
        tex.save(os.path.join(a.out, i + ".png"))
        if not a.previews:
            print(f"[{n + 1}/{len(todo)}] {i} {kind:6} {r['folder']} -> {fw}x{th} in {time.time() - t0:.1f}s", flush=True)
            continue
        # previews: the visible area as it would show on a 16:9 screen
        v2 = img.resize((960, 540), Image.LANCZOS)
        v2.save(os.path.join(a.mod, "previews", i + ".jpg"), quality=88)
        orig = Image.new("RGB", (960, 540))
        orig.paste(base.resize((720, 540), Image.LANCZOS), (120, 0))
        c = Image.new("RGB", (960, 540 * 2 + 8), (255, 255, 255))
        c.paste(orig, (0, 0))
        c.paste(v2, (0, 548))
        c.save(os.path.join(a.mod, "compare", i + ".jpg"), quality=88)
        print(f"[{n + 1}/{len(todo)}] {i} {kind:6} {r['folder']} {tw}x{th} (rows {y0}-{y1}) -> {fw}x{th} "
              f"in {time.time() - t0:.1f}s", flush=True)


if __name__ == "__main__":
    sys.exit(main())
