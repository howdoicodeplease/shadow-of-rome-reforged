@echo off
setlocal EnableExtensions
rem Developer tool: the play test. Starts the real game by itself and plays
rem a script of routes through it: title, New Game with its movie, town,
rem cell and arena (from saved moments), the same areas again through the
rem real loading screen, camera turns, ray tracing off and on, Endless
rem Arena to wave 3 and back to the title. It watches the pictures for
rem black or flat frames, flashes, flicker, surfaces that are black after a
rem load and light up later (a bug report is saved right then), lighting
rem that changes when the camera turns, colour differences between ray
rem tracing off and on, progress that stops and overlays left on screen,
rem and times frames per second and 1% lows in each area.
rem Your own settings are copied into the test's folder (never changed),
rem no memory card saves are used. A crash or hang restarts the game at the
rem next route. Uses "Shadow of Rome.exe": run Build.bat first.
rem Results: play-test-out\STAMP\report.html and summary.txt.
rem Examples:
rem   "Run play test.bat"                       Vulkan, every route
rem   "Run play test.bat" --api both            Vulkan, then DirectX 12
rem   "Run play test.bat" --api dx12 --only town,cell
rem   "Run play test.bat" --validation          with graphics validation layers
rem   "Run play test.bat" --windowed            in a window (default: your display mode)
rem   "Run play test.bat" --script my.txt       another script
rem   "Run play test.bat" --write-script my.txt write the default script to edit
cd /d "%~dp0"
set "EXE=%~dp0Shadow of Rome.exe"
if not exist "%EXE%" goto noexe
findstr /m /c:"play test: report in" "%EXE%" >nul 2>&1 || goto oldexe
for /f %%t in ('powershell -NoProfile -Command "Get-Date -Format yyyy-MM-dd_HH-mm"') do set "STAMP=%%t"
set "OUT=play-test-out\%STAMP%"
echo Play test, results in %OUT%
"%EXE%" --play-test --out "%OUT%" --game "%~dp0game" %*
echo.
echo Summary: %~dp0%OUT%\summary.txt
echo Report:  %~dp0%OUT%\report.html
goto end

:noexe
echo "Shadow of Rome.exe" is missing: run Build.bat first.
goto end

:oldexe
echo "Shadow of Rome.exe" is older than the play test: run Build.bat first.
goto end

:end
echo.
pause
