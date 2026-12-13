@echo off
rem Record while you play: opens PCSX2, records function inputs in the
rem background, and puts PCSX2's settings back when you close PCSX2.
rem Close PCSX2 when you are done, not this window.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0capture-inputs.ps1" -Mode play %*
echo.
pause
