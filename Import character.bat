@echo off
setlocal EnableExtensions
rem Imports any rigged human model (.glb, .gltf or .vrm, e.g. from Sketchfab,
rem VRoid Hub, Mixamo, Ready Player Me) as Agrippa, Octavianus or any enemy or
rem NPC (by its folder name in extracted\models\enemies-and-npcs, e.g. ch05).
rem Drag the model file onto this file, or:
rem   "Import character.bat" MODEL agrippa^|octavianus^|ch05
rem It is fitted to the game's skeleton (bones matched by name, or by the
rem skeleton's shape), keeps its own textures, and goes to mods\<file name>.
rem Pick it in the game: F1, Display, Agrippa / Octavianus / Character ch05.
rem Only the
rem picture changes: animations, hits and gameplay stay the game's.
rem Check the model's licence before you share the mod.
cd /d "%~dp0"
set "MODEL=%~1"
if "%MODEL%"=="" set /p "MODEL=Model file (.glb .gltf .vrm): "
if not exist "%MODEL%" (
  echo Not found: %MODEL%
  pause
  exit /b 1
)
set "WHO=%~2"
if "%WHO%"=="" (
  choice /c AOE /m "Import as Agrippa (A), Octavianus (O) or an enemy/NPC (E)"
  if errorlevel 3 (
    set /p "WHO=Enemy/NPC folder name (see extracted\models\enemies-and-npcs, e.g. ch05): "
  ) else if errorlevel 2 (set WHO=octavianus) else (set WHO=agrippa)
)
for %%F in ("%MODEL%") do set "NAME=%%~nF"
set "ID=%NAME: =-%"
cargo build --release -p sor-extract
if errorlevel 1 (
  pause
  exit /b 1
)
echo Importing %NAME% as %WHO% into mods\%ID% ...
"target\release\sor-extract.exe" --character game "%MODEL%" %WHO% "mods\%ID%" --name "%NAME%"
if errorlevel 1 (
  echo.
  echo The import failed: see the message above.
  pause
  exit /b 1
)
echo.
echo Done. In the game: F1, Display: pick %NAME% on the %WHO% row.
pause
