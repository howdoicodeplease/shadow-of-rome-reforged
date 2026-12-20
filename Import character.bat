@echo off
setlocal EnableExtensions
rem Imports any rigged human model (.glb, .gltf or .vrm, e.g. from Sketchfab,
rem VRoid Hub, Mixamo, Ready Player Me) as Agrippa or Octavianus. Drag the
rem model file onto this file, or: "Import character.bat" MODEL agrippa|octavianus
rem It is fitted to the game's skeleton (bones matched by name, or by the
rem skeleton's shape), keeps its own textures, and goes to mods\<file name>.
rem Pick it in the game: F1, Display, Agrippa (or Octavianus). Only the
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
  choice /c AO /m "Import as Agrippa (A) or Octavianus (O)"
  if errorlevel 2 (set WHO=octavianus) else (set WHO=agrippa)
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
echo Done. In the game: F1, Display, %WHO% = %NAME%.
pause
