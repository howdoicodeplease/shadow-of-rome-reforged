@echo off
rem Builds the release zip into dist\ (see tools\release\make-release.ps1).
rem   "Make release.bat"           with DLSS when dlss-sdk\ is here
rem   "Make release.bat" -NoDlss   without DLSS
rem Nothing is uploaded.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\release\make-release.ps1" %*
pause
