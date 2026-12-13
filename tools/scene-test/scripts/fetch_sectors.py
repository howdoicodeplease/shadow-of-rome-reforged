"""Cuts the disc sectors a scene needs out of an installed game folder.

    python3 fetch_sectors.py GAME_DIR missing-sectors.txt OUT.bin

missing-sectors.txt is what scene-test writes after a run on a partial
image. Each listed sector is widened to the whole file that holds it
(at most 16 MB from the sector on, for the big movie and stream files), so
one fetch usually covers a whole load. OUT.bin is in the format
boot/merge.py adds to a partial image: per range a 32-byte header
"LSN COUNT" then COUNT sectors.
"""
import os
import sys

SECTOR = 2048
CAP = 16 * 1024 * 1024 // SECTOR

game, listing, out = sys.argv[1], sys.argv[2], sys.argv[3]
files, sysr = [], []
for line in open(os.path.join(game, "manifest.txt"), encoding="utf-8"):
    p = line.split(None, 3)
    if p and p[0] == "file":
        lsn, size = int(p[1]), int(p[2])
        files.append((lsn, (size + SECTOR - 1) // SECTOR, p[3].strip()))
    elif p and p[0] == "sys":
        sysr.append((int(p[1]), int(p[2]), int(p[3])))

want = sorted({int(x) for x in open(listing).read().split()})
ranges = []
for lsn in want:
    hit = next(((a, n) for a, n, _ in files if a <= lsn < a + n), None)
    if hit is None:
        hit = next(((a, n) for a, n, _ in sysr if a <= lsn < a + n), (lsn, 1))
    a, n = hit
    if n > CAP:
        start = max(a, lsn - 64)
        a, n = start, min(a + n, start + CAP) - start
    ranges.append((a, n))
ranges.sort()
merged = []
for a, n in ranges:
    if merged and a <= merged[-1][0] + merged[-1][1]:
        la, ln = merged[-1]
        merged[-1] = (la, max(la + ln, a + n) - la)
    else:
        merged.append((a, n))


def read(lsn):
    for a, n, path in files:
        if a <= lsn < a + n:
            with open(os.path.join(game, path), "rb") as f:
                f.seek((lsn - a) * SECTOR)
                return f.read(SECTOR).ljust(SECTOR, b"\0")
    for a, n, o in sysr:
        if a <= lsn < a + n:
            with open(os.path.join(game, "disc", "system.bin"), "rb") as f:
                f.seek((o + lsn - a) * SECTOR)
                return f.read(SECTOR).ljust(SECTOR, b"\0")
    return b"\0" * SECTOR


total = 0
with open(out, "wb") as o:
    for a, n in merged:
        o.write(f"{a} {n}".encode().ljust(32))
        # Whole runs of one file are read in one go.
        buf = bytearray()
        lsn = a
        while lsn < a + n:
            f = next(((fa, fn, p) for fa, fn, p in files if fa <= lsn < fa + fn), None)
            if f:
                fa, fn, p = f
                end = min(a + n, fa + fn)
                with open(os.path.join(game, p), "rb") as fh:
                    fh.seek((lsn - fa) * SECTOR)
                    d = fh.read((end - lsn) * SECTOR)
                buf += d.ljust((end - lsn) * SECTOR, b"\0")
                lsn = end
            else:
                buf += read(lsn)
                lsn += 1
        o.write(buf)
        total += n
print(f"{len(merged)} ranges, {total} sectors ({total * SECTOR / 1e6:.1f} MB) from {len(want)} missing")
