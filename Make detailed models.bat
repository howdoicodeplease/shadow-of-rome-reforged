@echo off
setlocal EnableExtensions
rem Detailed models, drawn by the renderer in place of the games own when
rem F1, Display, Detailed models is on. The game files are not changed.
rem  1. Automatic: smoother, subdivided versions of the player and every enemy
rem     and NPC go to mods\hd-auto (made once; "Make detailed models.bat auto"
rem     makes them again, add "all" for every model, "levels 3" for finer).
rem  2. Hand-made: edited model exports in mods\MOD\hd-models (same folders
rem     and names as extracted\models, same skeleton: bones jointNN, objects
rem     partNN, materials named by texture id) become mods\MOD\hd-meshes.
cd /d "%~dp0"
cargo build --release -p sor-extract
if errorlevel 1 (
  pause
  exit /b 1
)
set AUTO=
if not exist "mods\hd-auto\hd-meshes" set AUTO=1
if /i "%~1"=="auto" set AUTO=1
set EXTRA=
if /i "%~2"=="all" set EXTRA=--all
if /i "%~2"=="levels" set EXTRA=--levels %~3
if defined AUTO (
  echo Making automatic detailed models ...
  "target\release\sor-extract.exe" --hd-auto game "mods\hd-auto\hd-meshes" %EXTRA%
)
for /d %%M in (mods\*) do if exist "%%M\hd-models" (
  echo Building detailed models of %%~nxM ...
  "target\release\sor-extract.exe" --hd game "%%M\hd-models" "%%M\hd-meshes"
)
echo.
echo Done. Turn them on in the game: F1, Display, Detailed models.
pause
