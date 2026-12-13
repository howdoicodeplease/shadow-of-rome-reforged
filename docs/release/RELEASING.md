# Making a release

Nothing here uploads anything. Publishing (pushing the repository, making
the GitHub release) is a separate, manual step.

1. Commit everything that should be in the release; run the checks in
   `docs/RELEASE_CHECKLIST.md`.
2. Bump `version` in the root `Cargo.toml` if needed, and update
   `docs/release/RELEASE-NOTES.md`.
3. Double-click **Make release.bat** (or
   `powershell -ExecutionPolicy Bypass -File tools\release\make-release.ps1`).
   It builds `target\release\reforged.exe` (`--locked`), stages an explicit
   list of files into `dist\ShadowOfRome-Reforged-v<version>-windows-x64\`,
   collects every Rust crate's licence into `licenses\RUST-CRATES.txt`,
   refuses to continue if any unexpected file (anything that looks like
   game data) is in the stage, and writes the `.zip` and a `.sha256`.
   - With `dlss-sdk\` present it builds with DLSS and bundles
     `nvngx_dlss.dll` and NVIDIA's licence (see the DLSS section of
     `THIRD-PARTY-NOTICES.md`). `-NoDlss` builds without it.
   - `-NoBuild` packages the exe already built.
4. Unzip the result into an empty folder and test it there: the launcher,
   install from the ISO, Play.
5. On GitHub: create a tag `v<version>`, a release with the notes, and
   attach the `.zip` and `.sha256`.

## What the zip holds

`Shadow of Rome.exe`, `nvngx_dlss.dll` (DLSS builds), `README.txt`, `RELEASE-NOTES.md`, `licenses\`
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
