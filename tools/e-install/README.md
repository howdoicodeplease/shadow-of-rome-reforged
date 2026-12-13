# sorpkg: cloud work tree <-> E: in one command each way

`tools/e-install/sorpkg.py` (Python 3, stdlib + git for merges).

- `pack --base BASE --work WORK --name NAME --out DIR`: every file that differs from
  BASE (dir or .tgz) -> `DIR/NAME.tgz` (new + base versions + md5 manifest) and
  `NAME.tgz.md5`.
- `apply NAME.tgz --root "E: folder" --expect MD5 [--dry-run]` (device VM): per file,
  target unchanged since base -> written; already the new version -> skipped; changed by
  another thread -> 3-way merged with `git merge-file`. Any conflict: nothing is written,
  the conflict-marked file goes to `_to_delete/claude-sorpkg/NAME/`. Otherwise it backs up
  every file it touches (`before-NAME-TIME.tar`), writes in place (no deletes, works with
  deleting off), reads each back and checks md5, and writes `applied-NAME-TIME.txt` with
  the new md5s to send to other threads. `--expect` refuses a stale copy of the package.
- `status NAME.tgz --root ...`: what apply would do.
- `snapshot --root "E: folder" --out src.tgz`: the source tree for a cloud copy (no
  target/, game data, captures, saves).

Device recipe: put the package and sorpkg.py under `_to_delete\claude-<thread>\` with
device_commit_files, then in device_bash:
`cd "$HOME/mnt/shadow of rome recomp" && python3 -I _to_delete/claude-x/sorpkg.py apply _to_delete/claude-x/NAME.tgz --root . --expect MD5`
