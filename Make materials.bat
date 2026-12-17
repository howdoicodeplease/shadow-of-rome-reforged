@echo off
setlocal EnableExtensions
rem Builds full PBR material sets (albedo, normal, roughness, metal, AO,
rem height, subsurface) for every game texture into mods\pbr-materials.
rem Runs on the CPU only, no game window. Needs extracted\textures (F1 >
rem Game > Modding > Export textures and models). Uses the upscaled colour
rem from mods\enhanced-textures when the enhance step made it.
rem   Make materials.bat                  all textures (resumes)
rem   Make materials.bat --only player    one folder or texture id
rem   Make materials.bat --force --preview  redo, with preview pictures
cd /d "%~dp0"
if not exist "extracted\textures\index.csv" (
  echo extracted\textures is missing: in the game press F1 ^> Game ^> Modding ^> Export textures and models first.
  pause
  exit /b 1
)
cargo build --release -p sor-matgen
if errorlevel 1 (
  pause
  exit /b 1
)
"target\release\sor-matgen.exe" --game . %*
echo.
echo Done. The mod is mods\pbr-materials (after enhanced-textures in mods\load-order.txt).
echo Fix a wrong material in mods\pbr-materials\materials.txt and run again with --only ^<id^> --force.
pause
