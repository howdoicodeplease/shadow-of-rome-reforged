@echo off
setlocal EnableExtensions
rem Copies your latest quick save (F5) into the scene tests, so that moment
rem is checked on every run of "Run scene tests.bat".
cd /d "%~dp0"
set "SNAP=%~dp0saves\snapshots\quick.sorsnap"
if not exist "%SNAP%" goto nosnap
set "NAME="
set /p "NAME=Name for this scene (letters, digits, dashes; e.g. forest-tree): "
if "%NAME%"=="" goto end
copy /y "%SNAP%" "%~dp0tests\scenes\snapshots\%NAME%.sorsnap" >nul
if exist "%~dp0saves\snapshots\quick.png" copy /y "%~dp0saves\snapshots\quick.png" "%~dp0tests\scenes\snapshots\%NAME%.png" >nul
echo Added tests\scenes\snapshots\%NAME%.sorsnap
echo It runs 240 frames from the save; edit tests\scenes\scenes.ini to change that.
goto end
:nosnap
echo No quick save yet: press F5 in the game first.
:end
echo.
pause
