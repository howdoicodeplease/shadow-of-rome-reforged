# Packs one mod folder into a drop-in zip (for Nexus Mods or anywhere else).
#
#   powershell -ExecutionPolicy Bypass -File tools\release\pack-mod.ps1 <mod folder name> [-Include previews]
#   (or: "Pack mod.bat" widescreen-pictures)
#
# Output: dist\mods\<id>-<version>.zip holding mods\<name>\... (so it unzips
# straight into the game folder) and INSTALL.txt. Folders starting with _ and
# preview/compare folders are left out. Nothing is uploaded.
#
# Check what you share: a mod made from the game's own files (texture packs,
# the 16:9 pictures, whose middles are the original art) carries the game's
# copyrighted artwork. Sites such as Nexus host such mods, but that is your
# call, and keep them out of the main GitHub release.
param([Parameter(Mandatory = $true)][string]$Mod, [string[]]$Include = @())
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$src = Join-Path $root "mods\$Mod"
if (-not (Test-Path (Join-Path $src 'mod.toml'))) { throw "mods\$Mod\mod.toml not found" }
$toml = Get-Content -LiteralPath (Join-Path $src 'mod.toml') -Raw
function TomlValue($key, $default) {
    $m = [regex]::Match($toml, "(?m)^\s*$key\s*=\s*""([^""]*)""")
    if ($m.Success) { $m.Groups[1].Value } else { $default }
}
$id = TomlValue 'id' $Mod
$version = TomlValue 'version' '1.0.0'
$title = TomlValue 'name' $Mod
$descr = TomlValue 'description' ''
$outDir = Join-Path $root 'dist\mods'
$stage = Join-Path $outDir "$id-$version"
$zip = "$stage.zip"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
if (Test-Path $zip) { Remove-Item -Force $zip }
$skip = @('previews', 'compare') | Where-Object { $Include -notcontains $_ }
$dest = Join-Path $stage "mods\$Mod"
New-Item -ItemType Directory -Force $dest | Out-Null
$n = 0
foreach ($f in Get-ChildItem -LiteralPath $src -Recurse -File) {
    $rel = $f.FullName.Substring($src.Length + 1)
    $parts = $rel -split '\\'
    if ($parts | Where-Object { $_.StartsWith('_') -or $skip -contains $_ }) { continue }
    $to = Join-Path $dest $rel
    New-Item -ItemType Directory -Force (Split-Path $to) | Out-Null
    Copy-Item -LiteralPath $f.FullName -Destination $to
    $n++
}
@"
$title  (version $version)
$('=' * ($title.Length + 12 + $version.Length))

$descr

A mod for Shadow of Rome: Reforged (the PC recompilation). It needs the
game installed from your own disc through the Reforged launcher.

Install
1. Unzip this into the folder that holds "Shadow of Rome.exe", so the files
   end up in mods\$Mod\ (say Yes if Windows asks to merge folders).
2. Start the game. New mods are switched on and added to
   mods\load-order.txt; later lines win over earlier ones.

Uninstall: delete mods\$Mod\, or put a - in front of its line in
mods\load-order.txt to switch it off.
"@ | Set-Content -Encoding utf8 (Join-Path $stage 'INSTALL.txt')
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
"$hash  $(Split-Path -Leaf $zip)" | Set-Content -Encoding ascii "$zip.sha256"
Write-Host "Done: $zip ($n files, $([math]::Round((Get-Item $zip).Length / 1MB, 1)) MB)"
Write-Host "Nothing was uploaded."
