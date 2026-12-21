#!/usr/bin/env python3
"""sorpkg: move source changes between a cloud work tree and the game folder
on the PC (E:\\shadow of rome recomp) safely, in one command each way.

  pack      (cloud)  changed files of WORK vs BASE -> one package .tgz:
                     new files, their base versions, and an md5 manifest.
  apply     (device) checks every target's md5 against the package's base:
                     unchanged -> written; changed by someone else -> 3-way
                     merged (git merge-file); a conflict stops everything
                     before anything is written. Backs up every file it
                     touches first, verifies every write, writes a receipt
                     with the new md5s (to tell other threads), then
                     git commits exactly those files ("sorpkg: apply NAME").
  commit    (device) commit files an earlier apply wrote (if its commit failed).
  snapshot  (device) the source tree as a .tgz for the cloud (no target/,
                     captures, saves or game data).
  status    (device) which package files are base / applied / changed.

Writes files in place (truncate + write), never deletes or renames, so it
works where deleting is off (the device's connected folder).

Examples
  python3 -I tools/e-install/sorpkg.py pack --base /tmp/base --work . \\
      --name census-v1 --out /mnt/project-files/tools-census/
  # on the device VM (paths with spaces quoted):
  python3 -I sorpkg.py apply census-v1.tgz --root "$HOME/mnt/shadow of rome recomp" \\
      --expect <md5 printed by pack>
"""
import argparse
import hashlib
import io
import os
import subprocess
import sys
import tarfile
import tempfile
import time

DEFAULT_PATHS = ["Cargo.toml", "Cargo.lock", "crates", "app", "tools", "docs", "tests/scenes"]
SKIP_DIRS = {"target", ".git", "__pycache__", "baseline-linux", "baseline-windows"}
SKIP_EXT = {".sorsnap", ".sorgfx", ".zst", ".gz", ".exe", ".pdb", ".tgz", ".tar"}
SNAPSHOT_EXCLUDE = ["target", "_to_delete", "captures", "saves", "game", "bugreports",
                    "backup-pre-snapshots", "*.sorgfx*", "*.sorsnap", "*.exe", "*.pdb"]


def md5(data):
    return hashlib.md5(data).hexdigest()


def md5_file(path):
    try:
        with open(path, "rb") as f:
            return md5(f.read())
    except FileNotFoundError:
        return "-"


def walk(root, paths):
    """Relative paths of source files under `paths` (files or directories)."""
    out = []
    for p in paths:
        full = os.path.join(root, p)
        if os.path.isfile(full):
            out.append(p)
            continue
        for d, dirs, files in os.walk(full):
            dirs[:] = sorted(x for x in dirs if x not in SKIP_DIRS)
            for f in sorted(files):
                if os.path.splitext(f)[1] in SKIP_EXT:
                    continue
                out.append(os.path.relpath(os.path.join(d, f), root).replace(os.sep, "/"))
    return out


def open_base(base):
    """BASE as a directory, or a .tgz unpacked into a temp directory."""
    if os.path.isdir(base):
        return base
    tmp = tempfile.mkdtemp(prefix="sorpkg-base-")
    with tarfile.open(base) as t:
        t.extractall(tmp, filter="data") if hasattr(tarfile, "data_filter") else t.extractall(tmp)
    return tmp


def cmd_pack(a):
    base = open_base(a.base)
    paths = a.paths or DEFAULT_PATHS
    files = a.files or sorted(set(walk(a.work, paths)))
    rows = []
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as t:
        def add(name, data):
            ti = tarfile.TarInfo(name)
            ti.size = len(data)
            ti.mtime = int(time.time())
            t.addfile(ti, io.BytesIO(data))
        for rel in files:
            wp = os.path.join(a.work, rel)
            bp = os.path.join(base, rel)
            if not os.path.isfile(wp):
                continue
            new = open(wp, "rb").read()
            old = open(bp, "rb").read() if os.path.isfile(bp) else None
            if old is not None and old == new:
                continue
            rows.append((rel, md5(old) if old is not None else "-", md5(new)))
            add("new/" + rel, new)
            if old is not None:
                add("base/" + rel, old)
        if not rows:
            sys.exit("pack: no file differs from the base")
        manifest = "".join(f"{r}\t{b}\t{n}\n" for r, b, n in rows)
        add("manifest.tsv", manifest.encode())
        add("NAME", (a.name + "\n").encode())
        add("sorpkg.py", open(os.path.abspath(__file__), "rb").read())
    data = buf.getvalue()
    os.makedirs(a.out, exist_ok=True)
    out = os.path.join(a.out, a.name + ".tgz")
    with open(out, "wb") as f:
        f.write(data)
    sig = md5(data)
    with open(out + ".md5", "w") as f:
        f.write(sig + "\n")
    print(f"package {out} ({len(data)} bytes) md5 {sig}")
    for r, b, n in rows:
        print(f"  {'new ' if b == '-' else 'edit'} {r}  {b[:8]} -> {n[:8]}")


def read_pkg(path, expect):
    data = open(path, "rb").read()
    if expect and md5(data) != expect:
        sys.exit(f"apply: {path} md5 {md5(data)} is not {expect} (a stale copy? "
                 "copy the package again under a new name)")
    t = tarfile.open(fileobj=io.BytesIO(data))
    get = lambda n: t.extractfile(n).read() if n in t.getnames() else None
    name = get("NAME").decode().strip()
    rows = [l.split("\t") for l in get("manifest.tsv").decode().splitlines() if l]
    return name, rows, get


def merge3(cur, base, new):
    """git merge-file: (merged bytes, clean?)."""
    with tempfile.TemporaryDirectory() as d:
        paths = []
        for n, b in (("cur", cur), ("base", base), ("new", new)):
            p = os.path.join(d, n)
            open(p, "wb").write(b)
            paths.append(p)
        r = subprocess.run(["git", "merge-file", "-p", "-L", "E: now", "-L", "base", "-L", "package",
                            *paths], capture_output=True)
        return r.stdout, r.returncode == 0


def plan(a, rows, get):
    """Per file: (rel, action, bytes to write or None, note)."""
    out = []
    for rel, b, n in rows:
        target = os.path.join(a.root, rel)
        cur = md5_file(target)
        new = get("new/" + rel)
        if cur == n:
            out.append((rel, "same", None, "already applied"))
        elif cur == b:
            out.append((rel, "write", new, "new file" if b == "-" else "unchanged since base"))
        elif b == "-":
            out.append((rel, "conflict", None, "exists on target but is new in the package"))
        else:
            base = get("base/" + rel)
            now = open(target, "rb").read()
            merged, clean = merge3(now, base, new)
            if clean and merged == now:
                out.append((rel, "same", None, "already applied (merged earlier)"))
            elif clean:
                out.append((rel, "merge", merged, "changed since base, merged cleanly"))
            else:
                out.append((rel, "conflict", merged, "changed since base, merge has conflicts"))
    return out


def cmd_status(a):
    name, rows, get = read_pkg(a.package, a.expect)
    for rel, action, _, note in plan(a, rows, get):
        print(f"{action:8} {rel}  ({note})")


def cmd_apply(a):
    name, rows, get = read_pkg(a.package, a.expect)
    steps = plan(a, rows, get)
    bad = [s for s in steps if s[1] == "conflict"]
    for rel, action, _, note in steps:
        print(f"{action:8} {rel}  ({note})")
    bdir = os.path.join(a.root, a.backup_dir or f"_to_delete/claude-sorpkg/{name}")
    if bad:
        os.makedirs(bdir, exist_ok=True)
        for rel, _, merged, _ in bad:
            if merged:
                p = os.path.join(bdir, rel.replace("/", "__") + ".conflict")
                open(p, "wb").write(merged)
                print(f"  conflict markers: {p}")
        sys.exit(f"apply: {len(bad)} conflict(s); nothing written")
    todo = [s for s in steps if s[1] in ("write", "merge")]
    if not todo:
        print("apply: nothing to do")
        return
    if a.dry_run:
        print("apply: dry run, nothing written")
        return
    os.makedirs(bdir, exist_ok=True)
    stamp = time.strftime("%Y%m%d-%H%M%S", time.gmtime())
    backup = os.path.join(bdir, f"before-{name}-{stamp}.tar")
    with tarfile.open(backup, "w") as t:
        for rel, _, _, _ in todo:
            p = os.path.join(a.root, rel)
            if os.path.isfile(p):
                t.add(p, arcname=rel)
    receipt = []
    for rel, action, data, _ in todo:
        p = os.path.join(a.root, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "wb") as f:  # truncate in place: no delete needed
            f.write(data)
        got = md5_file(p)
        if got != md5(data):
            sys.exit(f"apply: {rel} reads back as {got}, expected {md5(data)} (backup: {backup})")
        receipt.append(f"{rel}\t{got}\t{action}")
    rp = os.path.join(bdir, f"applied-{name}-{stamp}.txt")
    open(rp, "w").write("\n".join(receipt) + "\n")
    print(f"apply: {len(todo)} file(s) written and verified; backup {backup}; receipt {rp}")
    for r in receipt:
        rel, m, act = r.split("\t")
        print(f"  {m[:8]} {rel} ({act})")
    if not a.no_commit:
        git_commit(a.root, name, [r.split("\t")[0] for r in receipt], "\n".join(receipt))


def git_commit(root, name, rels, note=""):
    """Commit exactly these files (the package's) in the E: git repo.
    Other threads' uncommitted edits are left alone. Returns True on success."""
    if not os.path.isdir(os.path.join(root, ".git")):
        print("commit: no .git in root, skipped")
        return True
    locks = [os.path.join(dp, f) for dp, _, fs in os.walk(os.path.join(root, ".git"))
             for f in fs if f.endswith(".lock")]
    if locks:
        print("commit: git lock file(s) present, not committing:\n  " + "\n  ".join(locks) +
              "\n  If no git is running, a crashed git (or a device VM without delete permission) left them."
              f"\n  Clear them, then run: sorpkg.py commit --root ROOT --name {name} --files ...")
        return False
    def git(*args, check=True):
        r = subprocess.run(["git", "-C", root] + list(args), capture_output=True, text=True)
        if check and r.returncode != 0:
            raise RuntimeError(f"git {' '.join(args[:2])}: {r.stderr.strip() or r.stdout.strip()}")
        return r
    ident = []
    if git("config", "user.email", check=False).returncode != 0:
        ident = ["-c", "user.name=howdoicodeplease", "-c", "user.email=105949717+howdoicodeplease@users.noreply.github.com"]
    keep = [r for r in rels if git("check-ignore", "-q", "--", r, check=False).returncode != 0]
    if not keep:
        print("commit: every file is git-ignored, nothing to commit")
        return True
    try:
        git("add", "--", *keep)
        if not git("diff", "--cached", "--quiet", "--", *keep, check=False).returncode:
            print("commit: files already match HEAD, nothing to commit")
            return True
        msg = f"sorpkg: apply {name}\n\n{note}".rstrip() + "\n"
        git(*ident, "commit", "-q", "-m", msg, "--", *keep)
    except RuntimeError as e:
        print(f"commit: FAILED ({e}).\n  Files are written; commit them later with: "
              f"sorpkg.py commit --root ROOT --name {name} --files <the files above>\n"
              "  On the device VM, git needs delete permission for the folder (it removes its own .lock files).")
        return False
    head = git("rev-parse", "--short", "HEAD").stdout.strip()
    print(f"commit: {head} sorpkg: apply {name} ({len(keep)} file(s))")
    return True


def cmd_commit(a):
    ok = git_commit(a.root, a.name, a.files, a.note or "")
    sys.exit(0 if ok else 1)


def cmd_snapshot(a):
    paths = [p for p in DEFAULT_PATHS + ["rust-toolchain.toml"] if os.path.exists(os.path.join(a.root, p))]
    with tarfile.open(a.out, "w:gz") as t:
        for rel in walk(a.root, paths):
            if any(part in SKIP_DIRS for part in rel.split("/")):
                continue
            t.add(os.path.join(a.root, rel), arcname=rel)
    print(f"snapshot {a.out} md5 {md5(open(a.out, 'rb').read())}")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("pack")
    p.add_argument("--base", required=True, help="base tree (directory or .tgz) the work started from")
    p.add_argument("--work", required=True, help="changed tree")
    p.add_argument("--name", required=True)
    p.add_argument("--out", required=True, help="directory for NAME.tgz and NAME.tgz.md5")
    p.add_argument("--paths", nargs="*", help=f"what to compare (default {' '.join(DEFAULT_PATHS)})")
    p.add_argument("--files", nargs="*", help="exact files instead of comparing --paths")
    for n in ("apply", "status"):
        p = sub.add_parser(n)
        p.add_argument("package")
        p.add_argument("--root", required=True, help="the game source folder")
        p.add_argument("--expect", help="package md5 (from pack): refuse a stale copy")
        if n == "apply":
            p.add_argument("--dry-run", action="store_true")
            p.add_argument("--backup-dir", help="relative to --root (default _to_delete/claude-sorpkg/NAME)")
            p.add_argument("--no-commit", action="store_true", help="do not git commit the written files")
    p = sub.add_parser("commit", help="git commit files an earlier apply wrote")
    p.add_argument("--root", required=True)
    p.add_argument("--name", required=True)
    p.add_argument("--files", nargs="+", required=True)
    p.add_argument("--note")
    p = sub.add_parser("snapshot")
    p.add_argument("--root", required=True)
    p.add_argument("--out", required=True)
    a = ap.parse_args()
    {"pack": cmd_pack, "apply": cmd_apply, "status": cmd_status, "snapshot": cmd_snapshot,
     "commit": cmd_commit}[a.cmd](a)


if __name__ == "__main__":
    main()
