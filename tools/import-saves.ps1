# Picks a PCSX2 memory card (or .psu) and copies its Shadow of Rome saves
# into Reforged's save folder. Run from "Import PCSX2 saves.bat".
# A path can also be given: import-saves.ps1 C:\path\Mcd001.ps2
param([string]$Card)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$exe = Join-Path $root 'target\release\reforged.exe'
if (-not (Test-Path $exe)) {
    Write-Host 'Building the game first (this can take several minutes)...'
    $cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
    if (-not $cargo) { $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe' }
    & $cargo build --release -p reforged
    if ($LASTEXITCODE -ne 0) { Write-Host 'Build failed.'; exit 1 }
}
if (-not $Card) {
    Add-Type -AssemblyName System.Windows.Forms
    $d = New-Object System.Windows.Forms.OpenFileDialog
    $d.Title = 'Pick your PCSX2 memory card (for example memcards\Mcd001.ps2) or a .psu save'
    $d.Filter = 'PS2 memory cards and saves (*.ps2;*.mcd;*.bin;*.psu)|*.ps2;*.mcd;*.bin;*.psu|All files (*.*)|*.*'
    if ($d.ShowDialog() -ne [System.Windows.Forms.DialogResult]::OK) {
        Write-Host 'Nothing picked; nothing changed.'
        exit 0
    }
    $Card = $d.FileName
}
& $exe --import-saves $Card
Write-Host ''
Write-Host 'Your saves are in:'
& $exe --save-folder
