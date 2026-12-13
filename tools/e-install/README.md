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

## Every install is a git commit (since Dec 13)

E:\shadow of rome recomp is a git repository (branch `main`, local only, no remote).
`apply` now ends by committing exactly the files it wrote, as `sorpkg: apply NAME`
with the receipt in the message. Other threads' uncommitted edits are not swept in.
`--no-commit` skips it. If the commit fails (a stale `.git/*.lock`, or git can't run),
the files stay written and it prints how to finish: `sorpkg.py commit --root . --name NAME
--files ...`.

Use this copy of sorpkg.py (`tools/e-install/sorpkg.py` on E:) or a newer one; older
copies in `_to_delete\claude-*\` do not commit.

Device VM note: git deletes its own `.lock` files, and deleting in the connected folder
is off until the user allows it. Before running apply (or any git) from the device VM,
call device_request_delete_permission for the folder once per session. Without it, git
leaves `.git/index.lock` behind and every later git command (the user's own too) fails.
If that happened: `mv .git/index.lock .git/stale-index-lock` (only when no git is running).
