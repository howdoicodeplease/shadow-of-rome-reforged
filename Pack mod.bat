@echo off
rem Packs mods\NAME into a drop-in zip in dist\mods\ (see tools\release\pack-mod.ps1).
rem   "Pack mod.bat" widescreen-pictures
rem Nothing is uploaded.
if "%~1"=="" (
  echo Usage: "Pack mod.bat" MOD_FOLDER_NAME   e.g. widescreen-pictures
  pause
  exit /b 2
)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\release\pack-mod.ps1" -Mod "%~1"
pause
