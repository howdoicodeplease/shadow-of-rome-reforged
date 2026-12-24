# Fetches the redistributable runtime libraries that make-release.ps1 puts in
# the zip, from their makers' own public releases, pinned by version and
# SHA-256. Used by .github/workflows/release.yml; safe to run again (files
# already there with the right hash are kept).
#
#   powershell -ExecutionPolicy Bypass -File tools\release\fetch-sdks.ps1 [-Root FOLDER]
#
#   dxc-sdk\   Microsoft DirectX Shader Compiler: DirectX 12 ray tracing needs
#              it, and a player's PC does not have it (only the Windows SDK does)
#   fsr-sdk\   AMD FSR 4 / 3.1
#   xess-sdk\  Intel XeSS
#
# A folder is only filled when everything in it was fetched and checked; if
# one can't be, the script says so and goes on, and exits with 1 at the end.
param([string]$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Add-Type -AssemblyName System.IO.Compression.FileSystem

$ffx = 'https://raw.githubusercontent.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/v2.4.0/Kits/FidelityFX'
$xess = 'https://raw.githubusercontent.com/intel/xess/v3.0.0'
$dxc = 'https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.dxc/1.8.2505.32/microsoft.direct3d.dxc.1.8.2505.32.nupkg'

function Get-Checked($url, $to, $sha) {
    if ((Test-Path $to) -and (Get-FileHash -Algorithm SHA256 $to).Hash -eq $sha) { return }
    Write-Host "  $url"
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $to
    $got = (Get-FileHash -Algorithm SHA256 $to).Hash
    if ($got -ne $sha) { Remove-Item -Force $to; throw "$url has SHA-256 $got, expected $sha" }
}

$failed = @()
function Fill($name, [scriptblock]$body) {
    $dir = Join-Path $Root $name
    $tmp = Join-Path $Root "$name.part"
    Write-Host $name
    try {
        New-Item -ItemType Directory -Force $tmp | Out-Null
        & $body $tmp
        New-Item -ItemType Directory -Force $dir | Out-Null
        Get-ChildItem -LiteralPath $tmp -File | Move-Item -Force -Destination $dir
        Remove-Item -Recurse -Force $tmp
    } catch {
        Write-Warning "$name not fetched: $_"
        $script:failed += $name
    }
}

Fill 'dxc-sdk' {
    param($d)
    $pkg = Join-Path $d 'dxc.nupkg'
    Get-Checked $dxc $pkg 'c6e82b70c14552f1dd58e4a79c93eeab1567eeb0a9ee63a51564c410429bce3e'
    $want = @{
        'build/native/bin/x64/dxcompiler.dll' = 'dxcompiler.dll'
        'build/native/bin/x64/dxil.dll'       = 'dxil.dll'
        'LICENSE-MS.txt'                      = 'LICENSE-MS.txt'
        'LICENSE-LLVM.txt'                    = 'LICENSE-LLVM.txt'
        'LICENCE-MIT.txt'                     = 'LICENSE-MIT.txt'
    }
    $zip = [IO.Compression.ZipFile]::OpenRead($pkg)
    try {
        foreach ($k in $want.Keys) {
            $e = $zip.GetEntry($k)
            if (-not $e) { throw "$k is not in the package" }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($e, (Join-Path $d $want[$k]), $true)
        }
    } finally { $zip.Dispose() }
    Remove-Item -Force $pkg
}

Fill 'fsr-sdk' {
    param($d)
    Get-Checked "$ffx/signedbin/amd_fidelityfx_loader_vk.dll" (Join-Path $d 'amd_fidelityfx_loader_vk.dll') '38a56a01fb3565c0757d9f5c1e4e69de4b65e5f2e5769b323b200dc1f142bab9'
    Get-Checked "$ffx/signedbin/amd_fidelityfx_loader_dx12.dll" (Join-Path $d 'amd_fidelityfx_loader_dx12.dll') 'e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb'
    Get-Checked "$ffx/signedbin/amd_fidelityfx_upscaler_vk.dll" (Join-Path $d 'amd_fidelityfx_upscaler_vk.dll') '4a7e895af6e0b615d40a84d59eb8c2b1054ad91cdd0c739567940270d51bdab7'
    Get-Checked "$ffx/signedbin/amd_fidelityfx_upscaler_dx12.dll" (Join-Path $d 'amd_fidelityfx_upscaler_dx12.dll') 'aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace'
    Get-Checked "$ffx/docs/license.md" (Join-Path $d 'LICENSE.md') '32357259b965d6a8001e9e508ba60eda6034027c5923a7d226ffbaff813c2bfb'
}

Fill 'xess-sdk' {
    param($d)
    Get-Checked "$xess/bin/libxess.dll" (Join-Path $d 'libxess.dll') '251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7'
    Get-Checked "$xess/LICENSE.txt" (Join-Path $d 'LICENSE.txt') '784be42c39a4a4d03cf85d88e15e59d75828fca773ce45b8dbfffbd7eaf208df'
    Get-Checked "$xess/third-party-programs.txt" (Join-Path $d 'third-party-programs.txt') 'e8d8899dbfc4de0e8ca25560be9358e03c1405d7c956d20a1838c3c709b9b51c'
}

if ($failed.Count) { Write-Warning "not fetched: $($failed -join ', ')"; exit 1 }
Write-Host 'All runtime libraries are in place.'
