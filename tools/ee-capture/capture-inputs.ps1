<#
.SYNOPSIS
  Captures real function inputs from Shadow of Rome running in PCSX2, for
  port-check. Hands-free: it sends no keys, moves no windows and never
  touches the mouse.

.DESCRIPTION
  -Mode play      Record while you play. Opens PCSX2 normally; you play
                  (load your own saves, use menus as usual) and it records
                  quietly in the background until you close PCSX2. It keeps
                  up to -PerFunction (default 5) different cases per
                  function, at most one short pause (under a second) every
                  -GapSeconds (default 4), and unhooks each function once it
                  has its cases. Full speed by default; -Interpreter uses
                  PCSX2's slow EE interpreter instead.
                  Targets default to captures\targets.txt.
  -Mode snapshot  (no emulator) Builds cases from your existing save states
                  for every call site whose arguments are constants
                  (methods on global singletons and the like).
  -Mode capture   Starts PCSX2 from a save state, hooks the target functions
                  over PINE, saves a state at each hit and turns it into a
                  case. The game runs on its own from the state; no input
                  is sent, so pick a state where the functions you want run
                  without input (in a fight, a cutscene, a menu...).
  -Mode frames    Starts PCSX2 from a save state and saves N consecutive
                  frame snapshots at the top of main_loop (replay groundwork).

  For capture/frames the script turns on PINE and (unless -Recompiler) the
  EE interpreter in PCSX2.ini FOR THIS RUN ONLY, and restores PCSX2.ini
  byte-for-byte when it ends. The interpreter is slower but guarantees the
  hooks written into game RAM are executed (the recompiler caches code).
  States go to slot 77 (-Slot), never to your slots.

  Everything written (cases, kept states, frames) goes under captures\,
  which git ignores. Never commit it: it is game data.

.EXAMPLE
  .\capture-inputs.ps1 -Mode play
  .\capture-inputs.ps1 -Mode snapshot -FromTsv status.tsv
  .\capture-inputs.ps1 -Mode capture -State 2 -FromTsv status.tsv -PerFunction 8
  .\capture-inputs.ps1 -Mode capture -State 3 -Only 0x269450,0x1d5a40 -BatchSeconds 120
  .\capture-inputs.ps1 -Mode frames -State 2 -Count 30
#>
[CmdletBinding()]
param(
    [ValidateSet('play', 'snapshot', 'capture', 'frames')][string]$Mode = 'capture',
    [string]$State = '',                 # slot number to start PCSX2 from (capture/frames)
    [string]$FromTsv = '',               # port-check --tsv output: its inconclusive rows are the targets
    [string]$Targets = '',               # file with one function address per line
    [string]$Only = '',                  # comma-separated addresses
    [int]$PerFunction = 0,               # default: 5 for play, 8 for capture
    [double]$GapSeconds = 4,             # play: least time between two capture pauses
    [switch]$Interpreter,                # play: use the slow EE interpreter
    [int]$Seconds = 0,                   # play: stop after this long and close PCSX2 (for testing)
    [int]$BatchSeconds = 60,
    [int]$Count = 30,                    # frames
    [int]$Slot = 77,
    [int]$Reload = -1,                   # reload this slot before each batch (default: -State)
    [switch]$KeepStates,
    [switch]$Recompiler,
    [string]$Iso = 'C:\Users\user\Desktop\Apps\PCx2\games\Shadow of Rome (Europe, Australia) (En,Fr,De,Es,It).iso',
    [string]$Pcsx2 = 'E:\pcsx2\pcsx2-qt.exe',
    [string]$Decomp = 'E:\shadow of rome decomp',
    [string]$Exe = '',                   # default: <repo>\target\ee-capture\ee-capture.exe
    [string]$Out = ''                    # default: <repo>\captures
)

$ErrorActionPreference = 'Stop'
# Windows PowerShell 5.1 has no $PSScriptRoot in param() defaults.
$here = if ($PSScriptRoot) { $PSScriptRoot } else { Split-Path -Parent $MyInvocation.MyCommand.Path }
$repo = Split-Path (Split-Path $here -Parent) -Parent
if (-not $Exe) { $Exe = Join-Path $repo 'target\ee-capture\ee-capture.exe' }
if (-not $Out) { $Out = Join-Path $repo 'captures' }
if ($PerFunction -le 0) { $PerFunction = if ($Mode -eq 'play') { 5 } else { 8 } }
$elf = Join-Path $Decomp 'SLES_529.50'
$functions = Join-Path $Decomp 'decomp\config\retail-functions.json'
foreach ($p in @($Exe, $elf, $functions)) { if (-not (Test-Path -LiteralPath $p)) { throw "Not found: $p" } }

$pcsx2Dir = Split-Path $Pcsx2 -Parent
$portable = (Test-Path (Join-Path $pcsx2Dir 'portable.ini')) -or (Test-Path (Join-Path $pcsx2Dir 'portable.txt'))
$dataDir  = if ($portable) { $pcsx2Dir } else { Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'PCSX2' }
$ini      = Join-Path $dataDir 'inis\PCSX2.ini'
$sstates  = Join-Path $dataDir 'sstates'

# A run that was cut off (window closed) leaves its backup: put it back first.
$backup = "$ini.bak-ee-capture"
if ((Test-Path -LiteralPath $backup) -and -not (Get-Process -Name 'pcsx2*' -ErrorAction SilentlyContinue)) {
    Copy-Item -LiteralPath $backup -Destination $ini -Force
    Remove-Item -LiteralPath $backup
    Write-Host 'Restored PCSX2.ini left over from an earlier run.'
}

if ($Mode -eq 'play' -and -not ($FromTsv -or $Targets -or $Only)) { $Targets = Join-Path $Out 'targets.txt' }
$targetArgs = @()
if ($FromTsv) { $targetArgs += @('--from-tsv', $FromTsv) }
if ($Targets) { $targetArgs += @('--targets', $Targets) }
foreach ($a in ($Only -split ',' | Where-Object { $_.Trim() })) { $targetArgs += @('--only', $a.Trim()) }

if ($Mode -eq 'snapshot') {
    $states = Get-ChildItem -LiteralPath $sstates -Filter 'SLES-52950*.p2s' | Where-Object { $_.Name -notmatch "\.$Slot\.p2s$" }
    if (-not $states) { throw "No Shadow of Rome save states in $sstates" }
    $stateArgs = @(); foreach ($s in $states) { $stateArgs += @('--state', $s.FullName) }
    if (-not $targetArgs) { $targetArgs = @('--all-ports') }
    & $Exe snapshot $elf $functions @targetArgs @stateArgs --out (Join-Path $Out 'inputs') --per-function $PerFunction
    exit $LASTEXITCODE
}

if (-not $State -and $Mode -ne 'play') { throw "-State <slot> is required for -Mode $Mode" }
foreach ($p in @($Pcsx2, $Iso, $ini)) { if (-not (Test-Path -LiteralPath $p)) { throw "Not found: $p" } }
if (Get-Process -Name 'pcsx2*' -ErrorAction SilentlyContinue) { throw 'PCSX2 is already running; close it first (its settings are changed for this run).' }

# ---------- PCSX2.ini for this run only ----------
function Set-IniValue([System.Collections.Generic.List[string]]$lines, [string]$section, [string]$key, [string]$value) {
    $sec = -1; $end = $lines.Count
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match '^\s*\[(.+)\]\s*$') {
            if ($sec -ge 0) { $end = $i; break }
            if ($Matches[1] -eq $section) { $sec = $i }
        }
    }
    if ($sec -lt 0) { $lines.Add(''); $lines.Add("[$section]"); $lines.Add("$key = $value"); return }
    for ($i = $sec + 1; $i -lt $end; $i++) {
        if ($lines[$i] -match "^\s*$([regex]::Escape($key))\s*=") { $lines[$i] = "$key = $value"; return }
    }
    $lines.Insert($sec + 1, "$key = $value")
}

$iniBytes = [IO.File]::ReadAllBytes($ini)
[IO.File]::WriteAllBytes($backup, $iniBytes)
$port = 28011
$lines = [System.Collections.Generic.List[string]]::new([string[]](Get-Content -LiteralPath $ini))
foreach ($l in $lines) { if ($l -match '^\s*PINESlot\s*=\s*(\d+)') { $port = [int]$Matches[1] } }
function Get-IniValue($lines, [string]$section, [string]$key, [string]$default) {
    $in = $false
    foreach ($l in $lines) {
        if ($l -match '^\s*\[(.+)\]\s*$') { $in = ($Matches[1] -eq $section); continue }
        if ($in -and $l -match "^\s*$([regex]::Escape($key))\s*=\s*(.*)$") { return $Matches[1].Trim() }
    }
    return $default
}
$origPine = Get-IniValue $lines 'EmuCore' 'EnablePINE' 'false'
$origEE = Get-IniValue $lines 'EmuCore/CPU/Recompiler' 'EnableEE' 'true'
Set-IniValue $lines 'EmuCore' 'EnablePINE' 'true'
$slowCpu = if ($Mode -eq 'play') { [bool]$Interpreter } else { -not $Recompiler }
if ($slowCpu) { Set-IniValue $lines 'EmuCore/CPU/Recompiler' 'EnableEE' 'false' }
[IO.File]::WriteAllLines($ini, [string[]]$lines, [Text.UTF8Encoding]::new($false))

$proc = $null
$code = 1
try {
    if ($Mode -eq 'play') {
        $launch = @()
        if ($State) { $launch += @('-state', $State) }
        $launch += @('--', "`"$Iso`"")
        Write-Host ''
        Write-Host 'Starting PCSX2. Play as normal; recording runs in this window.'
        Write-Host 'When you are done, close PCSX2 (not this window): the settings are put back then.'
        if ($slowCpu) { Write-Host 'Note: slow EE interpreter is on (-Interpreter); the game will run slower than usual.' }
        Write-Host ''
        $proc = Start-Process -FilePath $Pcsx2 -ArgumentList $launch -PassThru
        $ErrorActionPreference = 'Continue'
        $extra = @()
        if ($Seconds -gt 0) { $extra += @('--seconds', $Seconds) }
        & $Exe play $elf $functions @targetArgs --sstates $sstates --out (Join-Path $Out 'inputs') `
            --per-function $PerFunction --gap-seconds $GapSeconds --slot $Slot --port $port @extra
        $code = $LASTEXITCODE
        $ErrorActionPreference = 'Stop'
        if ($Seconds -gt 0 -and $proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id; $proc.WaitForExit(20000) | Out-Null }
        if ($proc -and -not $proc.HasExited) {
            Write-Host 'Recording has stopped. Waiting for PCSX2 to close...'
            $proc.WaitForExit()
        }
        $proc = $null
    } else {
        Write-Host "Starting PCSX2 from slot $State (PINE on port $port$(if (-not $Recompiler) { ', EE interpreter' }))..."
        $proc = Start-Process -FilePath $Pcsx2 -ArgumentList @('-batch', '-state', $State, '--', "`"$Iso`"") -PassThru
        $deadline = (Get-Date).AddSeconds(90); $up = $false
        while ((Get-Date) -lt $deadline -and -not $up) {
            Start-Sleep -Milliseconds 500
            try { $c = [Net.Sockets.TcpClient]::new('127.0.0.1', $port); $c.Close(); $up = $true } catch { }
        }
        if (-not $up) { throw "PINE did not come up on port $port" }
        Start-Sleep -Seconds 5   # let the state load and the game run a few frames

        if ($Mode -eq 'capture') {
            $reloadSlot = if ($Reload -ge 0) { $Reload } else { [int]$State }
            $extra = @('--reload', $reloadSlot)
            if ($KeepStates) { $extra += @('--keep-states', (Join-Path $Out 'states')) }
            & $Exe capture $elf $functions @targetArgs --sstates $sstates --out (Join-Path $Out 'inputs') `
                --per-function $PerFunction --batch-seconds $BatchSeconds --slot $Slot --port $port @extra
        } else {
            & $Exe frames $elf $functions --sstates $sstates --count $Count --out (Join-Path $Out 'frames') --slot $Slot --port $port
        }
        $code = $LASTEXITCODE
    }
} finally {
    if ($proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id -Force; $proc.WaitForExit(10000) | Out-Null }
    if ($Mode -eq 'play') { Start-Sleep -Seconds 1 }
    Get-ChildItem -LiteralPath $sstates -Filter "SLES-52950*.$Slot.p2s*" -ErrorAction SilentlyContinue | Remove-Item -ErrorAction SilentlyContinue
    if ($Mode -eq 'play') {
        # Keep any settings changed while playing; put back only what this
        # script changed.
        $now = [System.Collections.Generic.List[string]]::new([string[]](Get-Content -LiteralPath $ini))
        Set-IniValue $now 'EmuCore' 'EnablePINE' $origPine
        Set-IniValue $now 'EmuCore/CPU/Recompiler' 'EnableEE' $origEE
        [IO.File]::WriteAllLines($ini, [string[]]$now, [Text.UTF8Encoding]::new($false))
    } else {
        [IO.File]::WriteAllBytes($ini, $iniBytes)
    }
    Remove-Item -LiteralPath $backup -ErrorAction SilentlyContinue
    Write-Host 'PCSX2.ini restored.'
}
exit $code
