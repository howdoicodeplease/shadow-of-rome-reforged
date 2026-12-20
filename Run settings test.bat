@echo off
setlocal EnableExtensions
rem Automatic settings test. Plays the game in a window from a saved moment
rem (F5 snapshot) and switches every F1 setting through its values, one step
rem at a time: every row on every tab, the five Setup presets, combinations
rem that put every pair of Display/Advanced values together at least once,
rem and random mixes. After each change it loads the snapshot, plays a
rem second and checks for crashes, hangs, a game that stops, black or blank
rem pictures and Vulkan / Direct3D 12 validation errors. A crash restarts
rem the game at the next step. Your own settings are never touched (the
rem test keeps its own in settings-test-out\...\config).
rem Uses "Shadow of Rome.exe": run Build.bat first after updates.
rem Results: settings-test-out\NAME\summary.txt and report.html.
rem Takes about 40-60 minutes for everything. Extra arguments pass
rem through, for example:
rem   "Run settings test.bat"                       everything, Vulkan
rem   "Run settings test.bat" --api dx12            the same on DirectX 12
rem   "Run settings test.bat" --quick               fewer values (faster)
rem   "Run settings test.bat" --phases setups,pairs only those parts
rem   "Run settings test.bat" --only "fog,ray tracing"   only rows with those words
rem   "Run settings test.bat" --validation          with the graphics validation layers
rem   "Run settings test.bat" --resume --out settings-test-out\NAME   carry on a stopped run
rem   set SNAP=tests\scenes\snapshots\cell.sorsnap  another saved moment
cd /d "%~dp0"
set "EXE=%~dp0Shadow of Rome.exe"
if not exist "%EXE%" goto noexe
findstr /m /c:"--settings-test" "%EXE%" >nul 2>&1 || goto oldexe
if "%SNAP%"=="" set "SNAP=tests\scenes\snapshots\arena-fight.sorsnap"
if not exist "%SNAP%" goto nosnap
for /f %%t in ('powershell -NoProfile -Command "Get-Date -Format yyyy-MM-dd_HH-mm"') do set "STAMP=%%t"
set "OUT=settings-test-out\%STAMP%"
echo Settings test from %SNAP%, results in %OUT%
"%EXE%" --settings-test "%SNAP%" --out "%OUT%" --game "%~dp0game" %*
echo.
echo Summary: %~dp0%OUT%\summary.txt
echo Report:  %~dp0%OUT%\report.html
goto end

:noexe
echo "Shadow of Rome.exe" is missing: run Build.bat first.
goto end

:oldexe
echo "Shadow of Rome.exe" is older than the settings test: run Build.bat first.
goto end

:nosnap
echo No snapshot %SNAP%: press F5 in the game where you want the test to play,
echo then copy saves\snapshots\quick.sorsnap there (or set SNAP to it).
goto end

:end
echo.
pause
