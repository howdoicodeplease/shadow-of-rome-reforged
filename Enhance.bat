@echo off
setlocal EnableExtensions
rem Optional enhance steps for Shadow of Rome: Reforged. Everything runs on
rem this PC (your GPU, through Vulkan) from your own installed game; nothing is
rem uploaded. The first run downloads Real-ESRGAN (45 MB) and FFmpeg (200 MB)
rem into enhance-tools. Both steps resume where they stopped: close the window
rem to pause, run it again to carry on.
cd /d "%~dp0"
set "EXE=%~dp0Shadow of Rome.exe"
if not exist "%EXE%" set "EXE=%~dp0reforged.exe"
if not exist "%EXE%" set "EXE=%~dp0target\release\reforged.exe"
if not exist "%EXE%" goto noexe

echo Shadow of Rome: Reforged - enhance
echo.
echo   1  Movies: AI-upscale all 70 movies to HD (best quality; a few hours on a fast GPU, about 5 GB)
echo   2  Movies, fast model (quicker, a little softer)
echo   3  Textures: upscale your texture dump 4x and make PBR maps (mods\enhanced-textures)
echo   4  Test: upscale one short movie (IMAGE1/0005) to check it works
echo   5  Textures, remastered: every texture 4x with a model trained on game textures
echo      (mods\remastered-textures; about an hour on a fast GPU; pick it in F1 ^> Display ^> World ^> Textures)
echo   Q  Quit
echo.
choice /c 12345q /n /m "Choose: "
if errorlevel 6 goto end
if errorlevel 5 goto remaster
if errorlevel 4 goto test
if errorlevel 3 goto textures
if errorlevel 2 goto moviesfast
"%EXE%" --enhance movies
goto done

:moviesfast
"%EXE%" --enhance movies --fast
goto done

:textures
"%EXE%" --enhance textures
goto done

:remaster
"%EXE%" --enhance remaster
goto done

:test
"%EXE%" --enhance movies --only IMAGE1/0005
goto done

:noexe
echo Shadow of Rome.exe not found. Build it first (run Build.bat).
goto end

:done
echo.
if errorlevel 1 echo Stopped with an error (see above).

:end
pause
