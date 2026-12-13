@echo off
setlocal EnableExtensions
rem Copies Shadow of Rome saves from a PCSX2 memory card into Reforged.
rem Your current saves are backed up first. See tools\import-saves.ps1.
cd /d "%~dp0"
powershell -NoProfile -STA -ExecutionPolicy Bypass -File "%~dp0tools\import-saves.ps1" %*
echo.
pause
