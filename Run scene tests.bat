@echo off
setlocal EnableExtensions
rem Scene regression tests. Runs every saved moment in tests\scenes\scenes.ini
rem headless (no game window): once on the PS2 graphics path and once with the
rem native renderer, then compares the pictures and the game's memory.
rem Results: scene-test-out\summary.txt, report.html, contact-sheet.png.
rem Extra arguments pass through, for example:
rem   "Run scene tests.bat" --only arena-fight,cell
rem   "Run scene tests.bat" --native model:native,stage:native
rem   "Run scene tests.bat" --bless      (accept this run as the new baseline)
rem The first run stores a baseline (tests\scenes\baseline-windows); later
rem runs also report what CHANGED since it.
rem Builds into its own folder, so it never locks the game's exe.
cd /d "%~dp0"
set "LOG=%~dp0scene-test-log.txt"
set "CARGO=cargo"
where cargo >nul 2>&1 || set "CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"
if not exist "%~dp0game\manifest.txt" goto nogame

echo Building scene-test (first run can take several minutes)...
"%CARGO%" build --release -p scene-test --target-dir "%~dp0_to_delete\claude-target-scenetest" > "%LOG%" 2>&1
if errorlevel 1 goto buildfail

set "BLESS="
if not exist "%~dp0tests\scenes\baseline-windows" set "BLESS=--bless"
"%~dp0_to_delete\claude-target-scenetest\release\scene-test.exe" tests\scenes\scenes.ini --game "%~dp0game" --out scene-test-out %BLESS% %*
echo.
echo Report: %~dp0scene-test-out\report.html
echo Contact sheet: %~dp0scene-test-out\contact-sheet.png
goto end

:nogame
echo The game folder has no installed data. Run "Play Shadow of Rome.bat" once first.
goto end

:buildfail
echo.
echo BUILD FAILED. Last lines of scene-test-log.txt:
powershell -NoProfile -Command "Get-Content -LiteralPath '%LOG%' -Tail 40"
goto end

:end
echo.
pause
