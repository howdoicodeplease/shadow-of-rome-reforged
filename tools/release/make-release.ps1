# Builds the Windows release zip of Shadow of Rome: Reforged.
#
#   powershell -ExecutionPolicy Bypass -File tools\release\make-release.ps1 [-NoDlss] [-NoBuild]
#   (or double-click "Make release.bat" in the repository root)
#
# Output: dist\ShadowOfRome-Reforged-v<version>-windows-x64.zip and a .sha256
# beside it. The zip is built from an explicit list of files: the exe, the
# player docs, the licences and the 16:9 menu art generator scripts. NOTHING
# from the disc, the game folder, mods, saves, extracted assets or generated
# pictures goes in; a final check refuses the zip if anything else slipped in.
#
# DLSS: built with DLSS and nvngx_dlss.dll bundled (with NVIDIA's licence)
#        when dlss-sdk\ is present (docs\BUILDING.md); see the DLSS section of
#        docs\release\THIRD-PARTY-NOTICES.md. -NoDlss builds without it.
# -NoBuild  package the exe already in target\release.
param([switch]$NoDlss, [switch]$NoBuild)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Set-Location $root

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$lib = Join-Path $root 'dlss-sdk\lib\Windows_x86_64\x64\nvsdk_ngx_d.lib'
$Dlss = (-not $NoDlss) -and (Test-Path $lib)
if (-not $NoDlss -and -not $Dlss) { Write-Warning "dlss-sdk not found: building WITHOUT DLSS ($lib)" }
# DLSS frame generation (Streamline) and the FSR / XeSS / OpenXR runtime
# libraries are bundled when their SDK folders are present.
$slBin = Join-Path $root 'streamline-sdk\bin\x64'
$Streamline = $Dlss -and (Test-Path (Join-Path $slBin 'sl.interposer.dll'))
$name = "ShadowOfRome-Reforged-v$version-windows-x64"
if (-not $Dlss) { $name += '-nodlss' }
$dist = Join-Path $root 'dist'
$stage = Join-Path $dist $name
$zip = "$stage.zip"
Write-Host "Shadow of Rome: Reforged release $version -> $zip"

# 1. Build.
$cargo = 'cargo'
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
if (-not $NoBuild) {
    $cargoArgs = @('build', '--release', '-p', 'reforged', '--locked')
    # Online co-op through Steam's relay (steam_api64.dll is loaded only when
    # going online; it is NOT in the zip: Valve's SDK terms).
    $features = @('steam')
    if ($Dlss) {
        $env:DLSS_SDK = Join-Path $root 'dlss-sdk'
        $features += 'dlss'
    }
    if ($Dlss -and $Streamline) { $features += 'dlssg' }
    $cargoArgs += @('--features', ($features -join ','))
    Write-Host "cargo $($cargoArgs -join ' ')"
    & $cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw 'build failed' }
}
$exe = Join-Path $root 'target\release\reforged.exe'
if (-not (Test-Path $exe)) { throw "$exe not found: build first" }

# 2. Stage the files (an explicit list; nothing else).
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
if (Test-Path $zip) { Remove-Item -Force $zip }
New-Item -ItemType Directory -Force $stage | Out-Null
function Put($from, $to) {
    $dest = Join-Path $stage $to
    New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
    Copy-Item -LiteralPath (Join-Path $root $from) -Destination $dest
}
Copy-Item -LiteralPath $exe -Destination (Join-Path $stage 'Shadow of Rome.exe')
Put 'docs\release\README.txt' 'README.txt'
Put 'docs\release\RELEASE-NOTES.md' 'RELEASE-NOTES.md'
Put 'LICENSE-MIT' 'licenses\LICENSE-MIT.txt'
Put 'LICENSE-APACHE' 'licenses\LICENSE-APACHE.txt'
Put 'docs\release\THIRD-PARTY-NOTICES.md' 'licenses\THIRD-PARTY-NOTICES.md'
Put 'crates\sor-render\assets\fonts\OFL.txt' 'licenses\fonts-Belleza-OFL.txt'
Put 'crates\sor-render\assets\fonts\Cinzel-OFL.txt' 'licenses\fonts-Cinzel-OFL.txt'
Put 'crates\sor-render\assets\fonts\CrimsonText-OFL.txt' 'licenses\fonts-CrimsonText-OFL.txt'
Put 'crates\sor-render\assets\fonts\Grot-OFL.txt' 'licenses\fonts-Grot-OFL.txt'
Put 'app\reforged\assets\controllers\CREDITS.txt' 'licenses\controller-art-CREDITS.txt'
Put 'app\reforged\assets\controllers\LICENSE-dualsense-tester.txt' 'licenses\controller-art-LICENSE-dualsense-tester.txt'
Put 'app\reforged\assets\controllers\LICENSE-open-joystick-display.txt' 'licenses\controller-art-LICENSE-open-joystick-display.txt'
foreach ($f in 'generate.bat', 'generate_wide_art.py', 'keep.csv', 'requirements.txt') {
    Put "tools\wide-art\$f" "tools\wide-art\$f"
}
if ($Dlss) {
    Put 'dlss-sdk\lib\Windows_x86_64\rel\nvngx_dlss.dll' 'nvngx_dlss.dll'
    Put 'dlss-sdk\LICENSE.txt' 'licenses\NVIDIA-DLSS-SDK-LICENSE.txt'
    # Ray Reconstruction (path tracing denoiser).
    if (Test-Path 'dlss-sdk\lib\Windows_x86_64\rel\nvngx_dlssd.dll') { Put 'dlss-sdk\lib\Windows_x86_64\rel\nvngx_dlssd.dll' 'nvngx_dlssd.dll' }
}
if ($Streamline) {
    foreach ($d in 'sl.interposer.dll', 'sl.common.dll', 'sl.dlss_g.dll', 'sl.reflex.dll', 'sl.pcl.dll', 'nvngx_dlssg.dll', 'NvLowLatencyVk.dll') {
        if (Test-Path (Join-Path $slBin $d)) { Put "streamline-sdk\bin\x64\$d" $d }
    }
    Put 'streamline-sdk\license.txt' 'licenses\NVIDIA-Streamline-LICENSE.txt'
}
# AMD FSR 4 / 3.1 (MIT-style binary licence).
if (Test-Path 'fsr-sdk\amd_fidelityfx_loader_vk.dll') {
    foreach ($d in 'amd_fidelityfx_loader_vk.dll', 'amd_fidelityfx_loader_dx12.dll', 'amd_fidelityfx_upscaler_vk.dll', 'amd_fidelityfx_upscaler_dx12.dll') {
        if (Test-Path "fsr-sdk\$d") { Put "fsr-sdk\$d" $d }
    }
    Put 'fsr-sdk\LICENSE.md' 'licenses\AMD-FidelityFX-LICENSE.md'
}
# Microsoft DirectX Shader Compiler: DirectX 12 ray tracing compiles its
# shaders with it on the player's PC, and Windows does not come with it.
if ((Test-Path 'dxc-sdk\dxcompiler.dll') -and (Test-Path 'dxc-sdk\dxil.dll')) {
    Put 'dxc-sdk\dxcompiler.dll' 'dxcompiler.dll'
    Put 'dxc-sdk\dxil.dll' 'dxil.dll'
    Put 'dxc-sdk\LICENSE-MS.txt' 'licenses\Microsoft-DXC-LICENSE-MS.txt'
    Put 'dxc-sdk\LICENSE-LLVM.txt' 'licenses\Microsoft-DXC-LICENSE-LLVM.txt'
    Put 'dxc-sdk\LICENSE-MIT.txt' 'licenses\Microsoft-DXC-LICENSE-MIT.txt'
} else { Write-Warning 'dxc-sdk not found: DirectX 12 ray tracing will not work for players without the Windows SDK (run tools\release\fetch-sdks.ps1)' }
# Intel XeSS (Intel Simplified Software License).
if (Test-Path 'xess-sdk\libxess.dll') {
    Put 'xess-sdk\libxess.dll' 'libxess.dll'
    Put 'xess-sdk\LICENSE.txt' 'licenses\Intel-XeSS-LICENSE.txt'
    if (Test-Path 'xess-sdk\third-party-programs.txt') { Put 'xess-sdk\third-party-programs.txt' 'licenses\Intel-XeSS-third-party-programs.txt' }
}
# OpenXR loader for VR (Apache-2.0).
if (Test-Path 'vr\openxr_loader.dll') {
    Put 'vr\openxr_loader.dll' 'openxr_loader.dll'
    Put 'vr\LICENSE-openxr-loader.txt' 'licenses\OpenXR-loader-LICENSE.txt'
}

# 3. Licences of every Rust crate compiled into the exe (from their own
#    LICENSE/COPYING/NOTICE files in the cargo registry).
Write-Host 'Collecting the licences of the Rust crates in the exe...'
$meta = & $cargo metadata --format-version 1 --locked --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
$byId = @{}; foreach ($p in $meta.packages) { $byId[$p.id] = $p }
$nodes = @{}; foreach ($n in $meta.resolve.nodes) { $nodes[$n.id] = $n }
$start = ($meta.packages | Where-Object { $_.name -eq 'reforged' }).id
$seen = @{}; $queue = New-Object System.Collections.Queue; $queue.Enqueue($start)
while ($queue.Count) {
    $id = $queue.Dequeue(); if ($seen[$id]) { continue }; $seen[$id] = $true
    foreach ($d in $nodes[$id].deps) {
        $normal = $d.dep_kinds | Where-Object { $_.kind -eq $null -or $_.kind -eq 'build' }
        if ($normal) { $queue.Enqueue($d.pkg) }
    }
}
$out = New-Object System.Text.StringBuilder
[void]$out.AppendLine('Rust crates compiled into Shadow of Rome.exe, with their licence texts.')
[void]$out.AppendLine('Crates from this repository (sor-*, rhi-*, reforged) are under MIT OR Apache-2.0: see LICENSE-MIT.txt and LICENSE-APACHE.txt.')
[void]$out.AppendLine('')
# (ggrs is a third-party crate with one fix, kept in crates\ggrs.)
$pkgs = $seen.Keys | ForEach-Object { $byId[$_] } | Where-Object { $_.source -or $_.name -eq 'ggrs' } | Sort-Object name, version
foreach ($p in $pkgs) {
    [void]$out.AppendLine(('=' * 78))
    [void]$out.AppendLine("$($p.name) $($p.version)  ($($p.license))")
    if ($p.repository) { [void]$out.AppendLine($p.repository) }
    $dir = Split-Path $p.manifest_path
    $files = Get-ChildItem -LiteralPath $dir -File | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|COPYRIGHT|UNLICENSE)' }
    foreach ($f in $files) {
        [void]$out.AppendLine("--- $($f.Name)")
        [void]$out.AppendLine((Get-Content -LiteralPath $f.FullName -Raw))
    }
    if (-not $files) { [void]$out.AppendLine("(no licence file in the crate; licence: $($p.license))") }
}
[IO.File]::WriteAllText((Join-Path $stage 'licenses\RUST-CRATES.txt'), $out.ToString())
Write-Host "  $($pkgs.Count) crates"

# 4. Safety check: only the files above, nothing that looks like game data.
$allowed = '^(Shadow of Rome\.exe|nvngx_dlss\.dll|nvngx_dlssd\.dll|nvngx_dlssg\.dll|NvLowLatencyVk\.dll|sl\.(interposer|common|dlss_g|reflex|pcl)\.dll|amd_fidelityfx_(loader|upscaler)_(vk|dx12)\.dll|libxess\.dll|dxcompiler\.dll|dxil\.dll|openxr_loader\.dll|README\.txt|RELEASE-NOTES\.md|licenses\\[^\\]+\.(txt|md)|tools\\wide-art\\(generate\.bat|generate_wide_art\.py|keep\.csv|requirements\.txt))$'
$bad = '(?i)(SLES_|\.iso$|\.img$|\.bin$|\.pss$|\.elf$|\.png$|\.jpg$|\.wav$|\.m2v$|game\\|mods\\|saves\\|extracted\\|wide-art\\[0-9a-f]{16})'
foreach ($f in Get-ChildItem -LiteralPath $stage -Recurse -File) {
    $rel = $f.FullName.Substring($stage.Length + 1)
    if ($rel -notmatch $allowed -or $rel -match $bad) { throw "release check: unexpected file $rel" }
}

# 5. Zip and hash.
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
$hash = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
"$hash  $(Split-Path -Leaf $zip)" | Set-Content -Encoding ascii "$zip.sha256"
$mb = [math]::Round((Get-Item $zip).Length / 1MB, 1)
Write-Host ""
Write-Host "Done: $zip ($mb MB)"
Write-Host "SHA-256 $hash"
Write-Host "Nothing was uploaded. Attach the zip to a GitHub release by hand when ready."
