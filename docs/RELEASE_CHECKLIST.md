# Release checklist

## Before any upload/commit

The engine ships without game data: players supply their own disc image.
**No ELF, ISO, disc file, decomp source or extracted asset may ever be
committed, uploaded or published**, including in archives, test fixtures or
transfer folders.

Folders and files that hold game-derived data and must never leave this PC
(all are in `.gitignore`, which is a safety net, not a guarantee):

| Path | What it holds |
| --- | --- |
| `.leaf4-tmp/`, any `.*-tmp/` | transfer copies of `SLES_529.50`, decomp sources and `signatures.tsv` |
| `target/transfer/`, `transfer/` | transfer scratch |
| `captures/` | probe ELFs and captures |
| `game/`, `extracted/` | disc image contents and extracted assets |
| `SLES_*`, `*.elf`, `*.iso`, `*.img`, `*.bin`, `*.cue` | retail executable and disc files |
| `*.tgz`, `*.tar.gz`, `*.zip` | archives (may contain any of the above) |
| `decomp/` | copies of the decomp |

Quick check before pushing (Git Bash or WSL, from the repository root):

```sh
# Anything staged or tracked that looks like game data?
git ls-files | grep -iE '\.(elf|iso|img|bin|cue|tgz|zip)$|SLES_|decomp/|-tmp/'
# Large files (over 2 MB) anywhere outside target/:
find . -path ./target -prune -o -type f -size +2M -print
```

PowerShell equivalent of the size check:

```powershell
Get-ChildItem -Recurse -File | Where-Object { $_.Length -gt 2MB -and $_.FullName -notmatch '\\target\\' } | Select-Object FullName, Length
```

Both commands must print nothing for files you intend to commit. Source code
may contain addresses, offsets, constants and names from the game (needed to
port it), but never copied data tables, assets or machine code.
