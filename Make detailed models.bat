@echo off
setlocal EnableExtensions
rem Builds the detailed (high-detail) models of every mod: edited model exports
rem in mods\MOD\hd-models (same folders and names as extracted\models, the
rem same skeleton: bones jointNN, objects partNN, materials named by texture
rem id) become mods\MOD\hd-meshes. The game draws them in place of its own
rem models when F1, Display, Detailed models is on. The game files are not
rem changed, so there is no memory limit. No game window.
cd /d "%~dp0"
cargo build --release -p sor-extract
if errorlevel 1 (
  pause
  exit /b 1
)
set FOUND=
for /d %%M in (mods\*) do if exist "%%M\hd-models" (
  set FOUND=1
  echo Building detailed models of %%~nxM ...
  "target\release\sor-extract.exe" --hd game "%%M\hd-models" "%%M\hd-meshes"
)
if not defined FOUND echo No mod has an hd-models folder yet. Put edited exports in mods\^<mod^>\hd-models\^<folder^>\^<name^>.glb
echo.
pause
