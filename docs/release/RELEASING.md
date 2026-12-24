# Making a release

Nothing here uploads anything. Publishing (pushing the repository, making
the GitHub release) is a separate, manual step.

Used for v0.1.1 and later: GitHub builds the zip. Pushing the `release`
branch **publishes** (as a pre-release), so do not push it without the owner's
yes to that version.

1. The build to release is on `main`, has been played on a real PC, and
   `docs/RELEASE_CHECKLIST.md` passes.
2. Set `version` in the root `Cargo.toml` (always above the last public one;
   `Cargo.lock` follows with `cargo update --workspace --offline`), put the
   date in `CHANGELOG.md` and update `RELEASE-NOTES.md` here: it becomes the
   text of the GitHub release.
3. If settings rows changed, write the README's settings list again:
   `cargo test -p reforged settings_reference -- --ignored`.
4. If `release` has commits that `main` lacks (v0.1.1 has one, whose fix is
   already in `main`), join them: `git merge -s ours origin/release`. Check
   first that `main` really holds those changes.
5. Push `main` and wait for CI to pass on Windows and Linux.
6. After the owner's yes: push the same commit to `release`.
   `.github/workflows/release.yml` fetches the DLSS SDK and, with
   `tools\release\fetch-sdks.ps1`, the DirectX shader compiler, FSR and XeSS
   (pinned by hash; the release stops if one can't be fetched), builds the zip
   with `make-release.ps1` and publishes `v<version>`.
7. Download the zip from the release page, check it against the `.sha256`, and
   open it in an empty folder on a Windows PC: launcher, install from the ISO,
   Play, ray tracing on DirectX 12.

To build the same zip on a PC instead: run `tools\release\fetch-sdks.ps1`,
then **Make release.bat**. It stages an explicit list of files into `dist\`,
collects every Rust crate's licence, refuses any file that looks like game
data, and writes the `.zip` and a `.sha256`. `-NoDlss` builds without DLSS,
`-NoBuild` packages the exe already built.

## What the zip holds

`Shadow of Rome.exe`, the runtime libraries (DLSS and Ray Reconstruction,
DirectX shader compiler, FSR, XeSS, OpenXR), `README.txt`, `RELEASE-NOTES.md`, `licenses\`
(MIT, Apache-2.0, third-party notices, fonts, controller art, Rust crates),
`tools\wide-art\` (the 16:9 menu art generator: `generate.bat`,
`generate_wide_art.py`, `keep.csv`, `requirements.txt`). Nothing else.

## Separate mod zips (e.g. for Nexus Mods)

`Pack mod.bat <mod folder>` (tools\release\pack-mod.ps1) packs
`mods\<name>\` into `dist\mods\<id>-<version>.zip` with an `INSTALL.txt`;
it unzips straight into the game folder. Folders starting with `_` and
preview folders are left out. A mod made from the game's own files (texture
packs, the 16:9 pictures) carries the game's artwork: keep such zips out of
the GitHub release, and decide for yourself where to share them.
