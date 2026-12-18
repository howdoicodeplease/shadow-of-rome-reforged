# Publishing the first GitHub release (for the owner)

Nothing here is done by agents without the owner asking. Pushing and
uploading make the code public.

## 1. Check that no game data is in git

In the project folder (`E:\shadow of rome recomp`), open a terminal:

    git status
    git ls-files | findstr /i "\.iso \.bin \.elf SLES game/ extracted/ wide-art/ \.sorsnap \.png"

The second command must print nothing except our own art or docs pictures
that you made. `.gitignore` already leaves out `game/`, `extracted/`,
`wide-art/`, `bugreports/`, saves, snapshots, exes and test baselines. If
anything from the disc shows up, stop and remove it from git first
(`git rm --cached FILE`).

## 1b. Put your name on every commit (once, before the first push)

Most commits so far say `sorpkg@shadow-of-rome.local` or a private address.
Copy your no-reply address from github.com > Settings > Emails ("Keep my
email addresses private"), then:

    powershell -ExecutionPolicy Bypass -File tools\release\set-authors.ps1 -Name "your name" -Email "12345+you@users.noreply.github.com"

It rewrites every commit (the old history stays in the tag
`backup/before-authors`; delete that tag before pushing so it is not
uploaded: `git tag -d backup/before-authors`) and makes later commits use
the same name. It refuses to run once the history is on GitHub.

## 2. Create the repository

1. On github.com: New repository, name e.g. `shadow-of-rome-reforged`.
   Choose Public or Private. Do NOT add a README, licence or .gitignore there
   (the folder has them).
2. In the terminal:

        git remote add origin https://github.com/YOUR-NAME/shadow-of-rome-reforged.git
        git branch -M main
        git push -u origin main

   Git asks you to sign in to GitHub in the browser the first time.

After the push, GitHub Actions (`.github/workflows/ci.yml`) builds and
tests every push on Windows and Linux; see the Actions tab. Tests that need
the disc skip themselves there.

## 3. Build the release zip

1. Run `Build.bat` once and test the game.
2. Double-click `Make release.bat` (or `"Make release.bat" -NoDlss`).
   It builds `dist\ShadowOfRome-Reforged-v0.1.0-windows-x64.zip` and a
   `.sha256` file. It packs only a fixed list of files and stops if anything
   that looks like game data gets in. Nothing is uploaded.

Or let GitHub build it: pushing a tag (`git tag v0.1.0`, `git push origin
v0.1.0`) runs `.github/workflows/release.yml`, which builds the no-DLSS zip
and attaches it to a DRAFT release. Nothing is public until you press
Publish. A DLSS build still has to come from your PC (the DLSS SDK is not in
the repository).

## 4. Make the GitHub release

1. On the repository page: Releases > Draft a new release.
2. Tag: `v0.1.0` (create new tag on `main`). Title: `v0.1.0`.
3. Paste the release notes draft (in `docs/release/`).
4. Upload the zip and the `.sha256` file. Publish.

## 5. DLSS licence and credit

The zip ships `nvngx_dlss.dll`. Keep NVIDIA's licence file next to it (the
release script does) and keep the "uses NVIDIA DLSS" credit in the README and
launcher. Do not put the DLSS SDK itself (`dlss-sdk\`) or Streamline SDK in
git or the zip; both folders are git-ignored.

## 6. Mods for Nexus

`"Pack mod.bat" NAME` packs `mods\NAME` into `dist\mods\NAME.zip` with
install steps. Do not upload packs made from the game's own textures or the
16:9 pictures generated from the disc: those are game content. Players
generate them on their own PC (launcher > Optional extras).

Texture packs are named by texture id, and those ids are frozen (scheme 1,
see docs/MODDING.md "Texture ids are frozen"), so a pack keeps working with
later game versions.

## 7. Later releases

Bump the version, commit, `git push`, run `Make release.bat`, new tag
(`v0.1.1`), new GitHub release.
