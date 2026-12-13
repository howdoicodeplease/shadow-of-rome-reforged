<#
.SYNOPSIS
  Hands-free PCSX2 GS dump capture for Shadow of Rome (renderer test frames).

.DESCRIPTION
  Starts PCSX2 (Qt build) with the disc image and, optionally, a save state,
  waits, focuses the game window and then either

    * presses the "GSDumpSingleFrame" hotkey -Count times (no -Keys/-Route), or
    * plays a scripted input sequence (-Keys or -Route) that can press pad
      buttons, wait, take window screenshots and take dumps.

  Every dump is waited on until it stops growing, then PCSX2 is closed and the
  new dumps (plus their .png previews) are moved into -Out with names carrying
  the state/route and a timestamp.

  Pad input: the script reads [Pad1] from PCSX2.ini and prints its bindings.
  Buttons that already have a Keyboard/ binding are pressed with that key.
  For buttons that are bound only to a gamepad (SDL/XInput), a keyboard
  binding is added FOR THE DURATION OF THE RUN ONLY (as an extra binding line;
  the gamepad binding keeps working) and PCSX2.ini is restored byte-for-byte
  from a copy when the run ends.

  Sequence tokens (comma or newline separated; '#' starts a comment in route files):
    wait:N         sleep N seconds (decimals allowed)
    <Button>       tap a pad button for ~100 ms: Start Select Cross Circle Square
                   Triangle Up Down Left Right L1 R1 L2 R2 L3 R3
                   (aliases: Enter/OK = Cross, Back = Circle, X = Cross, O = Circle)
    <Button>:MS    hold the button for MS milliseconds
    <Button>*N     tap the button N times (0.4 s apart)
    dump           take a single-frame GS dump (waits for the file)
    shot[:label]   save a screenshot of the PCSX2 window to <Out>\shots
    turbo          toggle PCSX2 turbo (Tab) - speeds long waits

  Output goes to captures\gs by default, which is git-ignored. Game data must
  never be copied into git-tracked paths.

.EXAMPLE
  .\capture-gs.ps1 -State 1
  .\capture-gs.ps1 -State 1 -Count 3 -WaitSeconds 12
  .\capture-gs.ps1 -WaitSeconds 40          # cold boot, dump the title screen
  .\capture-gs.ps1 -Keys "wait:30,Start,wait:2,Cross,wait:10,dump"
  .\capture-gs.ps1 -Route boot-to-newgame   # routes\boot-to-newgame.txt
#>
[CmdletBinding()]
param(
    [string]$Iso = 'C:\Users\user\Desktop\Apps\PCx2\games\Shadow of Rome (Europe, Australia) (En,Fr,De,Es,It).iso',
    [string]$State = '',                 # slot number (e.g. 1) or path to a .p2s; empty = cold boot
    [int]$Count = 1,
    [int]$WaitSeconds = 8,
    [int]$BetweenSeconds = 3,
    [string]$Keys = '',                  # scripted input sequence (see help)
    [string]$Route = '',                 # route file (path, or name in .\routes without .txt)
    [string]$Out = (Join-Path (Split-Path (Split-Path $PSScriptRoot -Parent) -Parent) 'captures\gs'),
    [string]$Pcsx2 = 'E:\pcsx2\pcsx2-qt.exe',   # PCSX2 2.9 (old 1.7: E:\pcsx2-v1.7.3255-windows-64bit-AVX2-Qt\pcsx2-qtx64-avx2.exe)
    [int]$DumpTimeoutSeconds = 60,
    [int]$HoldMs = 100
)

$ErrorActionPreference = 'Stop'

if (-not (Test-Path -LiteralPath $Pcsx2)) { throw "PCSX2 not found: $Pcsx2" }
if (-not (Test-Path -LiteralPath $Iso))   { throw "Disc image not found: $Iso" }

# ---------- sequence ----------
$seqTag = $null
if ($Route) {
    $rp = $Route
    if (-not (Test-Path -LiteralPath $rp)) { $rp = Join-Path $PSScriptRoot "routes\$Route.txt" }
    if (-not (Test-Path -LiteralPath $rp)) { throw "Route not found: $Route" }
    $Keys = ((Get-Content -LiteralPath $rp) | ForEach-Object { ($_ -replace '#.*$', '').Trim() } | Where-Object { $_ }) -join ','
    $seqTag = [IO.Path]::GetFileNameWithoutExtension($rp)
}
$steps = @($Keys -split '[,\r\n]+' | ForEach-Object { $_.Trim() } | Where-Object { $_ })
if ($steps -and -not $seqTag) { $seqTag = 'keys' }

$pcsx2Dir = Split-Path $Pcsx2 -Parent
$portable = (Test-Path (Join-Path $pcsx2Dir 'portable.ini')) -or (Test-Path (Join-Path $pcsx2Dir 'portable.txt'))
$dataDir  = if ($portable) { $pcsx2Dir } else { Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'PCSX2' }
$ini      = Join-Path $dataDir 'inis\PCSX2.ini'
if (-not (Test-Path -LiteralPath $ini)) { throw "PCSX2.ini not found: $ini" }

# ---------- ini helpers ----------
function Get-IniSection([string[]]$lines, [string]$section) {
    $in = $false; $r = [ordered]@{}
    foreach ($l in $lines) {
        if ($l -match '^\s*\[(.+)\]\s*$') { $in = ($Matches[1] -eq $section); continue }
        if ($in -and $l -match '^\s*([^=;#]+?)\s*=\s*(.*)$') {
            $k = $Matches[1]; $v = $Matches[2].Trim()
            if ($r.Contains($k)) { $r[$k] = @($r[$k]) + $v } else { $r[$k] = $v }
        }
    }
    return $r
}
function Get-IniValue([string[]]$lines, [string]$section, [string]$key) {
    $s = Get-IniSection $lines $section
    if ($s.Contains($key)) { return @($s[$key])[0] } else { return $null }
}

$iniLines = Get-Content -LiteralPath $ini
$snapsRel = Get-IniValue $iniLines 'Folders' 'Snapshots'; if (-not $snapsRel) { $snapsRel = 'snaps' }
$snaps    = if ([IO.Path]::IsPathRooted($snapsRel)) { $snapsRel } else { Join-Path $dataDir $snapsRel }
$binding  = Get-IniValue $iniLines 'Hotkeys' 'GSDumpSingleFrame'

if (-not $binding) {
    Copy-Item -LiteralPath $ini -Destination "$ini.bak-claude" -Force
    $newLines = [System.Collections.Generic.List[string]]::new()
    $added = $false
    foreach ($l in $iniLines) {
        $newLines.Add($l)
        if (-not $added -and $l -match '^\s*\[Hotkeys\]\s*$') {
            $newLines.Add('GSDumpSingleFrame = Keyboard/Shift & Keyboard/F8'); $added = $true
        }
    }
    if (-not $added) { $newLines.Add(''); $newLines.Add('[Hotkeys]'); $newLines.Add('GSDumpSingleFrame = Keyboard/Shift & Keyboard/F8') }
    Set-Content -LiteralPath $ini -Value $newLines -Encoding utf8
    $binding = 'Keyboard/Shift & Keyboard/F8'
    $iniLines = Get-Content -LiteralPath $ini
    Write-Host "No GS dump hotkey was bound; added Shift+F8 to $ini (backup: $ini.bak-claude)"
}

# ---------- key names -> virtual-key codes ----------
$vkMap = @{ Shift = 0x10; Control = 0x11; Alt = 0x12; Return = 0x0D; Escape = 0x1B; Space = 0x20; Tab = 0x09;
            Backspace = 0x08; Insert = 0x2D; Delete = 0x2E; Home = 0x24; End = 0x23; PageUp = 0x21; PageDown = 0x22;
            Left = 0x25; Up = 0x26; Right = 0x27; Down = 0x28; Period = 0xBE; Comma = 0xBC; Minus = 0xBD; Plus = 0xBB;
            Semicolon = 0xBA; Slash = 0xBF }
1..24 | ForEach-Object { $vkMap["F$_"] = 0x6F + $_ }
$extendedVks = @(0x25, 0x26, 0x27, 0x28, 0x2D, 0x2E, 0x24, 0x23, 0x21, 0x22)

function ConvertTo-Vks([string]$bind) {
    foreach ($part in ($bind -split '&')) {
        $name = ($part.Trim() -replace '^Keyboard/', '')
        if ($vkMap.ContainsKey($name)) { [byte]$vkMap[$name] }
        elseif ($name.Length -eq 1) { [byte][char]$name.ToUpper() }
        else { throw "Can't translate key '$part' from binding '$bind'" }
    }
}
$dumpVks  = [byte[]]@(ConvertTo-Vks $binding)
$turboBind = Get-IniValue $iniLines 'Hotkeys' 'ToggleTurbo'
$shotBind = Get-IniValue $iniLines 'Hotkeys' 'Screenshot'
$shotVks  = if ($shotBind -and $shotBind -like 'Keyboard/*') { [byte[]]@(ConvertTo-Vks $shotBind) } else { $null }
$turboVks = if ($turboBind -and $turboBind -like 'Keyboard/*') { [byte[]]@(ConvertTo-Vks $turboBind) } else { $null }

# ---------- pad bindings ----------
$buttons  = 'Up','Down','Left','Right','Cross','Circle','Square','Triangle','Start','Select','L1','R1','L2','R2','L3','R3'
# Keys used only when a button has no keyboard binding; chosen to avoid every PCSX2 default hotkey.
$fallback = @{ Up = 'Keyboard/Up'; Down = 'Keyboard/Down'; Left = 'Keyboard/Left'; Right = 'Keyboard/Right';
               Cross = 'Keyboard/K'; Circle = 'Keyboard/L'; Square = 'Keyboard/J'; Triangle = 'Keyboard/I';
               Start = 'Keyboard/V'; Select = 'Keyboard/C'; L1 = 'Keyboard/Q'; R1 = 'Keyboard/E';
               L2 = 'Keyboard/1'; R2 = 'Keyboard/3'; L3 = 'Keyboard/Z'; R3 = 'Keyboard/N' }
$aliases  = @{ Enter = 'Cross'; OK = 'Cross'; X = 'Cross'; Back = 'Circle'; O = 'Circle' }

$pad = Get-IniSection $iniLines 'Pad1'
$padKeys = @{}; $inject = [ordered]@{}
$usedKeys = @{}
foreach ($v in (Get-IniSection $iniLines 'Hotkeys').Values) { foreach ($b in @($v)) { $usedKeys[$b] = $true } }
Write-Host "PCSX2.ini [Pad1] bindings (type: $(@($pad['Type'])[0])):"
foreach ($b in $buttons) {
    $binds = if ($pad.Contains($b)) { @($pad[$b]) } else { @() }
    $kb = $binds | Where-Object { $_ -like 'Keyboard/*' -and $_ -notmatch '&' } | Select-Object -First 1
    if ($kb) { $padKeys[$b] = $kb; $note = '' }
    else {
        $fb = $fallback[$b]
        if ($usedKeys.ContainsKey($fb)) { throw "Fallback key $fb for $b collides with a PCSX2 hotkey" }
        $padKeys[$b] = $fb; $inject[$b] = $fb; $note = "  -> no keyboard key; $fb added for this run"
    }
    Write-Host ('  {0,-8} = {1}{2}' -f $b, ($(if ($binds) { $binds -join ' | ' } else { '(unbound)' })), $note)
}

# Validate the sequence before starting anything.
function Resolve-Button([string]$n) {
    foreach ($b in $buttons) { if ($b -ieq $n) { return $b } }
    foreach ($a in $aliases.Keys) { if ($a -ieq $n) { return $aliases[$a] } }
    return $null
}
foreach ($s in $steps) {
    if ($s -match '^(wait:[\d.]+|dump|turbo|shot(:[\w\-]+)?)$') { continue }
    if ($s -match '^(\w+)(:\d+|\*\d+)?$' -and (Resolve-Button $Matches[1])) { continue }
    throw "Unknown sequence step '$s'"
}
$neededInject = $inject
if (-not $steps) { $neededInject = @{} }

# ---------- Win32 input / capture ----------
Add-Type -AssemblyName System.Drawing
Add-Type -Namespace CaptureGs -Name Win32 -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
[DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool attach);
[DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
[DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint mapType);
[StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
[DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
'@
[void][CaptureGs.Win32]::SetProcessDPIAware()

function Set-Foreground([IntPtr]$h) {
    if ([CaptureGs.Win32]::GetForegroundWindow() -eq $h) { return $true }
    $fg = [CaptureGs.Win32]::GetForegroundWindow()
    $p = 0
    $fgThread = [CaptureGs.Win32]::GetWindowThreadProcessId($fg, [ref]$p)
    $me = [CaptureGs.Win32]::GetCurrentThreadId()
    [void][CaptureGs.Win32]::AttachThreadInput($me, $fgThread, $true)
    [void][CaptureGs.Win32]::ShowWindow($h, 9)   # SW_RESTORE
    $ok = [CaptureGs.Win32]::SetForegroundWindow($h)
    [void][CaptureGs.Win32]::AttachThreadInput($me, $fgThread, $false)
    if (-not $ok -or [CaptureGs.Win32]::GetForegroundWindow() -ne $h) {
        # Windows refuses focus changes unless this process "had input" last; a bare Alt tap
        # satisfies that (it also dismisses an open Start menu / search popup).
        [CaptureGs.Win32]::keybd_event(0x12, 0, 0, [UIntPtr]::Zero); [CaptureGs.Win32]::keybd_event(0x12, 0, 2, [UIntPtr]::Zero)
        Start-Sleep -Milliseconds 100
        [void][CaptureGs.Win32]::BringWindowToTop($h)
        $ok = [CaptureGs.Win32]::SetForegroundWindow($h)
        Start-Sleep -Milliseconds 100
        $ok = ([CaptureGs.Win32]::GetForegroundWindow() -eq $h)
    }
    return $ok
}

function Send-Chord([byte[]]$vks, [int]$holdMs = 120) {
    $vks = [byte[]]$vks.Clone()
    foreach ($vk in $vks) {
        $sc = [byte][CaptureGs.Win32]::MapVirtualKey($vk, 0)
        $fl = if ($extendedVks -contains $vk) { 1 } else { 0 }
        [CaptureGs.Win32]::keybd_event($vk, $sc, $fl, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30
    }
    Start-Sleep -Milliseconds $holdMs
    [array]::Reverse($vks)
    foreach ($vk in $vks) {
        $sc = [byte][CaptureGs.Win32]::MapVirtualKey($vk, 0)
        $fl = if ($extendedVks -contains $vk) { 3 } else { 2 }
        [CaptureGs.Win32]::keybd_event($vk, $sc, $fl, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30
    }
}

function Wait-Stable([string]$path, [int]$timeout) {
    $deadline = (Get-Date).AddSeconds($timeout); $last = -1; $same = 0
    while ((Get-Date) -lt $deadline) {
        $len = (Get-Item -LiteralPath $path -ErrorAction SilentlyContinue).Length
        if ($len -gt 0 -and $len -eq $last) { if (++$same -ge 3) { return $true } } else { $same = 0 }
        $last = $len; Start-Sleep -Milliseconds 700
    }
    return $false
}

function Get-GameWindow {
    $proc.Refresh()
    if ($proc.HasExited) { throw "PCSX2 exited early (code $($proc.ExitCode)). If a state was given it probably failed to load (states from older PCSX2 builds are refused, e.g. slot 01 saved in 2022); try another state or a cold boot." }
    $h = $proc.MainWindowHandle
    if ($h -eq [IntPtr]::Zero) { throw 'PCSX2 has no visible window to send input to.' }
    return $h
}

function Focus-Game {
    $h = Get-GameWindow
    if (-not (Set-Foreground $h)) { Write-Warning 'SetForegroundWindow refused; sending input anyway.'; }
    else { Start-Sleep -Milliseconds 150 }
    return $h
}

$script:dumpNo = 0
function Invoke-Dump {
    $script:dumpNo++
    [void](Focus-Game)
    Start-Sleep -Milliseconds 250
    Send-Chord $dumpVks
    Write-Host "  dump $($script:dumpNo) requested ($binding)"
    $deadline = (Get-Date).AddSeconds($DumpTimeoutSeconds); $new = $null
    while (-not $new -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500
        $new = Get-ChildItem -LiteralPath $snaps -File |
               Where-Object { -not $before.ContainsKey($_.Name) -and $_.Name -match '\.gs(\.(xz|zst))?$' } |
               Select-Object -First 1
    }
    if (-not $new) { throw "No new GS dump appeared in $snaps within $DumpTimeoutSeconds s." }
    if (-not (Wait-Stable $new.FullName $DumpTimeoutSeconds)) { Write-Warning "$($new.Name) was still growing at timeout." }
    Start-Sleep -Seconds 1
    # PCSX2 2.x writes the matching .png screenshot asynchronously and it can take >10 s
    # ("Saved screenshot" in emulog). Wait until it exists and decodes, or it gets truncated
    # when PCSX2 is closed.
    $png = Join-Path $snaps ([IO.Path]::GetFileName($new.FullName) -replace '\.gs(\.(xz|zst))?$', '.png')
    $deadline = (Get-Date).AddSeconds($DumpTimeoutSeconds); $pngOk = $false
    while (-not $pngOk -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 700
        if (-not (Test-Path -LiteralPath $png)) { continue }
        try {
            $fs = [IO.File]::Open($png, 'Open', 'Read', 'None')
            try { $img = [System.Drawing.Image]::FromStream($fs, $false, $true); $img.Dispose(); $pngOk = $true } finally { $fs.Dispose() }
        } catch { }
    }
    if (-not $pngOk) { Write-Warning "Screenshot $png did not finish within $DumpTimeoutSeconds s." }
    Get-ChildItem -LiteralPath $snaps -File | Where-Object { -not $before.ContainsKey($_.Name) } | ForEach-Object {
        [void](Wait-Stable $_.FullName 10)
        $before[$_.Name] = $script:dumpNo      # remember which shot this file belongs to
    }
    Write-Host ("    wrote {0} ({1:N0} bytes)" -f $new.Name, (Get-Item -LiteralPath $new.FullName).Length)
}

$script:shotNo = 0
function Save-Shot([string]$label) {
    $script:shotNo++
    $h = Focus-Game
    $dir = Join-Path $Out 'shots'; New-Item -ItemType Directory -Force -Path $dir | Out-Null
    $name = '{0}_{1}_{2:D2}{3}.png' -f $seqTag, $runStamp, $script:shotNo, $(if ($label) { "_$label" } else { '' })

    # Prefer PCSX2's own screenshot hotkey: it grabs the real GS output, also in fullscreen
    # (where window capture returns a stale frame).
    if ($shotVks) {
        Send-Chord $shotVks
        $deadline = (Get-Date).AddSeconds(8); $new = $null
        while (-not $new -and (Get-Date) -lt $deadline) {
            Start-Sleep -Milliseconds 300
            $new = Get-ChildItem -LiteralPath $snaps -File -Filter *.png |
                   Where-Object { -not $before.ContainsKey($_.Name) } | Select-Object -First 1
        }
        if ($new) {
            [void](Wait-Stable $new.FullName 10)
            Move-Item -LiteralPath $new.FullName -Destination (Join-Path $dir $name)
            Write-Host "  shot -> shots\$name"
            return
        }
        Write-Warning 'PCSX2 screenshot hotkey produced no file; capturing the window instead.'
    }

    $r = New-Object CaptureGs.Win32+RECT
    [void][CaptureGs.Win32]::GetWindowRect($h, [ref]$r)
    $w = $r.R - $r.L; $hh = $r.B - $r.T
    $bmp = New-Object System.Drawing.Bitmap $w, $hh
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $g.GetHdc()
    $okPw = [CaptureGs.Win32]::PrintWindow($h, $hdc, 2)   # PW_RENDERFULLCONTENT: works even if covered
    $g.ReleaseHdc($hdc)
    if (-not $okPw) { $g.CopyFromScreen($r.L, $r.T, 0, 0, $bmp.Size) }
    $bmp.Save((Join-Path $dir $name), [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    Write-Host "  shot -> shots\$name"
}

# ---------- run ----------
New-Item -ItemType Directory -Force -Path $Out | Out-Null
New-Item -ItemType Directory -Force -Path $snaps | Out-Null
if (Get-Process -Name ([IO.Path]::GetFileNameWithoutExtension($Pcsx2)) -ErrorAction SilentlyContinue) {
    throw 'PCSX2 is already running; close it first.'
}
$runStamp = Get-Date -Format 'yyyyMMdd-HHmmss'

# Temporary keyboard bindings for gamepad-only buttons (restored in finally).
$iniBackup = $null
if ($neededInject.Count) {
    $iniBackup = "$ini.capture-gs-$runStamp.bak"
    Copy-Item -LiteralPath $ini -Destination $iniBackup
    $newLines = [System.Collections.Generic.List[string]]::new(); $inPad = $false; $done = $false
    foreach ($l in $iniLines) {
        if ($l -match '^\s*\[(.+)\]\s*$') {
            if ($inPad -and -not $done) { foreach ($k in $neededInject.Keys) { $newLines.Add("$k = $($neededInject[$k])") }; $done = $true }
            $inPad = ($Matches[1] -eq 'Pad1')
        }
        $newLines.Add($l)
    }
    if ($inPad -and -not $done) { foreach ($k in $neededInject.Keys) { $newLines.Add("$k = $($neededInject[$k])") }; $done = $true }
    if (-not $done) { throw 'No [Pad1] section to add keyboard bindings to.' }
    [IO.File]::WriteAllLines($ini, $newLines)
    Write-Host "Added $($neededInject.Count) temporary keyboard bindings to [Pad1] (original saved as $iniBackup)"
}

$before = @{}; Get-ChildItem -LiteralPath $snaps -File | ForEach-Object { $before[$_.Name] = $true }

$argList = @('-batch', '-nofullscreen')
$stateTag = 'boot'
if ($State) {
    if ($State -match '^\d+$') { $argList += @('-state', $State); $stateTag = 'slot{0:D2}' -f [int]$State }
    else {
        $sf = (Resolve-Path -LiteralPath $State).Path
        $argList += @('-statefile', "`"$sf`""); $stateTag = [IO.Path]::GetFileNameWithoutExtension($sf) -replace '[^\w\-]+', '_'
    }
}
if ($seqTag) { $stateTag = "${stateTag}_$seqTag" }
$argList += @('--', "`"$Iso`"")

$proc = $null
try {
    Write-Host "Starting PCSX2: $($argList -join ' ')"
    $proc = Start-Process -FilePath $Pcsx2 -ArgumentList $argList -WorkingDirectory $pcsx2Dir -PassThru
    Start-Sleep -Seconds $WaitSeconds

    if ($steps) {
        $t0 = Get-Date
        foreach ($s in $steps) {
            $el = '{0,6:N1}s' -f ((Get-Date) - $t0).TotalSeconds
            if ($s -match '^wait:([\d.]+)$') { Write-Host "$el wait $($Matches[1])s"; Start-Sleep -Milliseconds ([int]([double]$Matches[1] * 1000)); continue }
            if ($s -eq 'dump')  { Write-Host "$el dump"; Invoke-Dump; continue }
            if ($s -match '^shot(?::([\w\-]+))?$') { Write-Host "$el shot"; Save-Shot $Matches[1]; continue }
            if ($s -eq 'turbo') {
                if (-not $turboVks) { Write-Warning 'No keyboard ToggleTurbo hotkey; skipping.'; continue }
                Write-Host "$el turbo toggle"; [void](Focus-Game); Send-Chord $turboVks; continue
            }
            [void]($s -match '^(\w+)(?::(\d+)|\*(\d+))?$')
            $btn = Resolve-Button $Matches[1]
            $hold = if ($Matches[2]) { [int]$Matches[2] } else { $HoldMs }
            $times = if ($Matches[3]) { [int]$Matches[3] } else { 1 }
            $vks = [byte[]]@(ConvertTo-Vks $padKeys[$btn])
            Write-Host "$el $btn$(if ($times -gt 1) { " x$times" })$(if ($hold -ne $HoldMs) { " (${hold}ms)" })"
            for ($n = 0; $n -lt $times; $n++) {
                [void](Focus-Game)
                Send-Chord $vks $hold
                if ($n -lt $times - 1) { Start-Sleep -Milliseconds 400 }
            }
        }
    }
    else {
        for ($i = 1; $i -le $Count; $i++) {
            Invoke-Dump
            if ($i -lt $Count) { Start-Sleep -Seconds $BetweenSeconds }
        }
    }
}
finally {
    if ($proc) {
        $proc.Refresh()
        if (-not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force
            $proc.WaitForExit(15000) | Out-Null
        }
    }
    if ($iniBackup) {
        Copy-Item -LiteralPath $iniBackup -Destination $ini -Force
        Remove-Item -LiteralPath $iniBackup
        Write-Host 'Restored PCSX2.ini (temporary pad bindings removed).'
    }
}

# Move every file this run produced (dump + png preview) into $Out.
$moved = @()
Get-ChildItem -LiteralPath $snaps -File | Where-Object { $before[$_.Name] -is [int] } | ForEach-Object {
    $ext  = if ($_.Name -match '(\.gs(\.(xz|zst))?|\.png)$') { $Matches[1] } else { $_.Extension }
    $dest = Join-Path $Out ('SoR_{0}_{1}_{2:D2}{3}' -f $stateTag, $runStamp, $before[$_.Name], $ext)
    Move-Item -LiteralPath $_.FullName -Destination $dest
    $moved += $dest
}

if (-not $moved) {
    if ($steps) { Write-Host 'No dumps in this sequence.'; return }
    throw 'No dump files were produced.'
}
Write-Host 'Captured:'
$moved | ForEach-Object { '{0}  ({1:N0} bytes)' -f $_, (Get-Item -LiteralPath $_).Length }
