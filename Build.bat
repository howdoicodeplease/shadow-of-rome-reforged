@echo off
setlocal EnableExtensions
rem Builds Shadow of Rome: Reforged and puts two exes in this folder:
rem   Shadow of Rome.exe          the game: double-click to play
rem   Shadow of Rome (debug).exe  the debug build: full debug symbols, the
rem                               code's own checks on, debug tools on (F2)
rem Run it again after any change to the source. Only what changed is
rem rebuilt, so later builds take seconds to a few minutes.
rem   Build.bat          both
rem   Build.bat game     only the game
rem   Build.bat debug    only the debug build
rem Log: build-log.txt. See docs\BUILDING.md (Visual Studio, VS Code).
cd /d "%~dp0"
set "LOG=%~dp0build-log.txt"
set "CARGO=cargo"
where cargo >nul 2>&1 || set "CARGO=%USERPROFILE%\.cargo\bin\cargo.exe"
set "WHAT=%~1"
if "%WHAT%"=="" set "WHAT=both"
type nul > "%LOG%"
rem DLSS: with NVIDIA's DLSS SDK in dlss-sdk\ (lib\Windows_x86_64\x64 and
rem \rel, from github.com/NVIDIA/DLSS) the game is built with DLSS and
rem nvngx_dlss.dll (Super Resolution) and nvngx_dlssd.dll (Ray
rem Reconstruction) are copied next to the exes. Without it: TAA only.
set "FEAT="
if exist "%~dp0dlss-sdk\lib\Windows_x86_64\x64\nvsdk_ngx_d.lib" set "FEAT=--features dlss"
if defined FEAT set "DLSS_SDK=%~dp0dlss-sdk"
if defined FEAT echo DLSS SDK found: building with DLSS.
if defined FEAT copy /y "%~dp0dlss-sdk\lib\Windows_x86_64\rel\nvngx_dlss.dll" "%~dp0nvngx_dlss.dll" >nul
if defined FEAT if exist "%~dp0dlss-sdk\lib\Windows_x86_64\rel\nvngx_dlssd.dll" copy /y "%~dp0dlss-sdk\lib\Windows_x86_64\rel\nvngx_dlssd.dll" "%~dp0nvngx_dlssd.dll" >nul

if /i "%WHAT%"=="debug" goto debug
echo Building the game (first build can take several minutes)...
"%CARGO%" build --release -p reforged %FEAT% >> "%LOG%" 2>&1
if errorlevel 1 goto buildfail
copy /y "%~dp0target\release\reforged.exe" "%~dp0Shadow of Rome.exe" >nul
if errorlevel 1 goto copyfail
echo   Shadow of Rome.exe is ready.
if /i "%WHAT%"=="game" goto done

:debug
echo Building the debug build (first build can take several minutes)...
"%CARGO%" build --profile debugging -p reforged %FEAT% >> "%LOG%" 2>&1
if errorlevel 1 goto buildfail
copy /y "%~dp0target\debugging\reforged.exe" "%~dp0Shadow of Rome (debug).exe" >nul
if errorlevel 1 goto copyfail
echo   Shadow of Rome (debug).exe is ready.

:done
echo.
echo Done. Double-click "Shadow of Rome.exe" to play. Renderer, Vulkan/DX12
echo and debug tools are in the game: F1 > Game Options > Renderer.
echo A crash writes what happened into crash-log.txt here.
goto end

:buildfail
echo.
echo BUILD FAILED. Last lines of build-log.txt:
powershell -NoProfile -Command "Get-Content -LiteralPath '%LOG%' -Tail 40"
goto end

:copyfail
echo.
echo Built, but could not replace the exe in this folder: close the game and run Build.bat again.
goto end

:end
echo.
if not "%SOR_NO_PAUSE%"=="1" pause
