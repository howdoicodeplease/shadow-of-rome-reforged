@echo off
REM Headless census of what still goes through the PS2 graphics path (VU1/GS). No game window.
REM Usage: "Run PS2 census.bat" [scene] [more ps2-census options]   (default scene: arena-fight)
cd /d "%~dp0"
set CARGO_TARGET_DIR=_to_delete\claude-target-census
cargo build --release -p ps2-census
if errorlevel 1 goto :end
set SCENE=%1
if "%SCENE%"=="" set SCENE=arena-fight
if "%SOR_NATIVE_POST%"=="" set SOR_NATIVE_POST=all
"%CARGO_TARGET_DIR%\release\ps2-census.exe" tests\scenes\scenes.ini --scene %SCENE% --game game --out census-out\%SCENE% %2 %3 %4 %5 %6 %7 %8 %9
echo.
echo Report: census-out\%SCENE%\census.txt
:end
pause
