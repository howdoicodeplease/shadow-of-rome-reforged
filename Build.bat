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
set "HERE=%~dp0"
set "RC=0"
set "UPDATED="
set "NOTUPDATED="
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
rem DLSS frame generation: with NVIDIA's Streamline SDK unzipped into
rem streamline-sdk\ (bin\x64\sl.interposer.dll, from
rem github.com/NVIDIA-RTX/Streamline/releases) the game is built with frame
rem generation (F1 > Display > Frame generation) and Streamline's DLLs are
rem copied next to the exes. Nothing is linked: they load at run time.
set "SLBIN=%~dp0streamline-sdk\bin\x64"
if exist "%SLBIN%\sl.interposer.dll" set "FEAT=%FEAT% --features dlssg"
if exist "%SLBIN%\sl.interposer.dll" echo Streamline SDK found: building with DLSS frame generation.
if exist "%SLBIN%\sl.interposer.dll" for %%D in (sl.interposer.dll sl.common.dll sl.dlss_g.dll sl.reflex.dll sl.pcl.dll nvngx_dlssg.dll NvLowLatencyVk.dll) do if exist "%SLBIN%\%%D" copy /y "%SLBIN%\%%D" "%~dp0%%D" >nul

rem Steam relay for online co-op (Steam's free test app 480): the game
rem loads steam_api64.dll only when going online, so it starts without it.
set "FEAT=%FEAT% --features steam"

if /i "%WHAT%"=="debug" goto debug
echo Building the game (first build can take several minutes)...
"%CARGO%" build --release -p reforged %FEAT% >> "%LOG%" 2>&1
if errorlevel 1 goto buildfail
call :copyexe "target\release\reforged.exe" "Shadow of Rome.exe" game
call :steamdll release
if /i "%WHAT%"=="game" goto done

:debug
echo Building the debug build (first build can take several minutes)...
"%CARGO%" build --profile debugging -p reforged %FEAT% >> "%LOG%" 2>&1
if errorlevel 1 goto buildfail
call :copyexe "target\debugging\reforged.exe" "Shadow of Rome (debug).exe" debug
call :steamdll debugging

:done
echo.
if defined UPDATED echo Updated:%UPDATED%
if defined NOTUPDATED echo NOT updated:%NOTUPDATED%
if "%RC%"=="1" goto end
echo Done. Double-click "Shadow of Rome.exe" to play. Renderer, Vulkan/DX12
echo and debug tools are in the game: F1 ^> Game Options ^> Renderer.
echo A crash writes what happened into crash-log.txt here.
goto end

:buildfail
echo.
echo BUILD FAILED. Last lines of build-log.txt:
powershell -NoProfile -Command "Get-Content -LiteralPath '%LOG%' -Tail 40"
set "RC=1"
goto end

rem Copies a built exe over the one in this folder: %1 built exe, %2 name
rem here, %3 the Build.bat argument that rebuilds only it. A running game
rem locks its exe, so try 5 times, 2 s apart, before giving up.
:copyexe
rem No ( ) blocks here: "(debug)" in a name would close them.
if exist "%HERE%%~1" goto copyexe_start
echo   %~2 was not updated: %~1 is missing.
set "NOTUPDATED=%NOTUPDATED% [%~2]"
set "RC=1"
exit /b 1
:copyexe_start
set "TRY=0"
:copyexe_try
set /a TRY+=1
copy /y "%HERE%%~1" "%HERE%%~2" >nul 2>&1
if not errorlevel 1 goto copyexe_ok
if %TRY% geq 5 goto copyexe_fail
if %TRY%==1 echo   %~2 is in use; trying again for a few seconds...
ping -n 3 127.0.0.1 >nul
goto copyexe_try
:copyexe_ok
echo   %~2 is ready.
set "UPDATED=%UPDATED% [%~2]"
exit /b 0
:copyexe_fail
echo.
echo   Could not update %~2 because the game is still running.
echo   Close it and run: Build.bat %~3
echo.
set "NOTUPDATED=%NOTUPDATED% [%~2]"
set "RC=1"
exit /b 1

:end
echo.
if not "%SOR_NO_PAUSE%"=="1" pause
exit /b %RC%

:steamdll
rem steam_api64.dll (from the steamworks crate's build) next to the exes.
for /d %%B in ("%~dp0target\%~1\build\steamworks-sys-*") do if exist "%%B\out\steam_api64.dll" copy /y "%%B\out\steam_api64.dll" "%~dp0steam_api64.dll" >nul
rem Newer cargo: build\steamworks-sys\<hash>\out
if exist "%~dp0target\%~1\build\steamworks-sys\" for /d %%B in ("%~dp0target\%~1\build\steamworks-sys\*") do if exist "%%B\out\steam_api64.dll" copy /y "%%B\out\steam_api64.dll" "%~dp0steam_api64.dll" >nul
exit /b 0
