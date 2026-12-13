@echo off
setlocal EnableExtensions
rem Runs Shadow of Rome (recomp): from the installed game data in the "game"
rem folder when there is one, otherwise from the disc image below.
rem
rem One exe for everything. What draws the game is a setting, not a
rem separate build: F1 > Game Options > Renderer (or display.ini):
rem   Renderer      Native (the new PC renderer) or PS2 path
rem   Graphics API  Automatic, Vulkan or DirectX 12
rem   Debug tools   On: F2 panel, F3 pause, F4 step, F10 views, F12 draw list
rem They apply from the next start. Options given to this file override
rem them for one run, for example:
rem   "Play Shadow of Rome.bat" --native --vulkan
rem   "Play Shadow of Rome.bat" --ps2 --debug
rem   "Play Shadow of Rome.bat" --native-systems model:native,stage:native --dx12
rem For crashes, "Play Shadow of Rome (debug build).bat" runs the same game
rem built with full debug symbols and checks.
rem (target\release\reforged.exe on its own is the launcher: it installs from
rem your disc image on first run, then plays.)
rem Note: no parenthesized blocks below; the ISO name contains ")" which breaks them.
cd /d "%~dp0"
set "ISO=C:\Users\user\Desktop\Apps\PCx2\games\Shadow of Rome (Europe, Australia) (En,Fr,De,Es,It).iso"
set "LOG=%~dp0play-log.txt"
rem The ` key (under Esc) saves a bug report into bugreports\; these two
rem lines tell it which launcher and log this run used.
set "SOR_LAUNCHER=%~nx0"
set "SOR_LOG=%LOG%"
set "CARGO=cargo"
where cargo >nul 2>&1 || set "CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"

set "PLAY=%~dp0game"
if exist "%~dp0game\manifest.txt" goto build
set "PLAY=%ISO%"
if not exist "%ISO%" goto noiso

:build

echo Building (first run can take several minutes)...
"%CARGO%" build --release -p reforged > "%LOG%" 2>&1
if errorlevel 1 goto buildfail

echo Starting game... (log: play-log.txt; F1 > Game Options > Renderer picks native, Vulkan, DX12, debug tools)
"%~dp0target\release\reforged.exe" --play "%PLAY%" --lenient %* >> "%LOG%" 2>&1
if errorlevel 1 goto gamefail
echo Game closed normally.
goto end

:noiso
echo No game data in the game folder, and the disc image was not found:
echo "%ISO%"
echo Run target\release\reforged.exe to install from your disc image.
goto end

:buildfail
echo.
echo BUILD FAILED. Last lines of play-log.txt:
powershell -NoProfile -Command "Get-Content -LiteralPath '%LOG%' -Tail 40"
goto end

:gamefail
echo.
echo The game exited with an error. Last lines of play-log.txt:
powershell -NoProfile -Command "Get-Content -LiteralPath '%LOG%' -Tail 40"
goto end

:end
echo.
pause
