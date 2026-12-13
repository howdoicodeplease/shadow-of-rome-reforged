@echo off
setlocal EnableExtensions
rem Shadow of Rome: Reforged - 16:9 menu art, made on this PC.
rem Usage (the launcher runs this for you):
rem   generate.bat TEXTURES_DIR MOD_DIR
rem Widens the game's full-screen 4:3 pictures to 16:9 with SDXL inpainting.
rem The middle of each picture stays the original; only the sides are new.
rem Needs: Python 3.10-3.12 (python.org) and an NVIDIA GPU with about 10 GB
rem of video memory. The first run sets up its own Python environment and
rem downloads PyTorch and the SDXL inpainting model (about 10 GB in all) into
rem wide-art-tools\ next to the game. Takes from about half an hour to a few
rem hours; close the window to stop, run it again to carry on.
set "HERE=%~dp0"
for %%I in ("%HERE%..\..") do set "ROOT=%%~fI"
set "TOOLS=%ROOT%\wide-art-tools"
set "VENV=%TOOLS%\venv"
set "HF_HOME=%TOOLS%\hf"
if "%~2"=="" (
  echo Usage: generate.bat TEXTURES_DIR MOD_DIR
  exit /b 2
)

if exist "%VENV%\Scripts\python.exe" goto ready
set "PY="
for %%V in (3.12 3.11 3.10) do (
  if not defined PY ( py -%%V -c "import sys" >nul 2>&1 && set "PY=py -%%V" )
)
if not defined PY ( python -c "import sys; sys.exit(0 if (3,10) <= sys.version_info[:2] <= (3,12) else 1)" >nul 2>&1 && set "PY=python" )
if not defined PY (
  echo Python 3.10, 3.11 or 3.12 was not found.
  echo Install it from https://www.python.org/downloads/ ^(tick "Add python.exe to PATH"^)
  echo and run "Generate 16:9 menu art" again.
  exit /b 3
)
where nvidia-smi >nul 2>&1 || (
  echo No NVIDIA GPU driver found. The AI pictures need an NVIDIA GPU.
  echo Without them the game fills the sides of 4:3 screens with a soft edge blend.
  exit /b 4
)
echo Setting up the Python environment in %VENV% (first run only)...
if not exist "%TOOLS%" mkdir "%TOOLS%"
%PY% -m venv "%VENV%" || exit /b 5
"%VENV%\Scripts\python.exe" -m pip install --upgrade pip || exit /b 5
"%VENV%\Scripts\python.exe" -m pip install torch --index-url https://download.pytorch.org/whl/cu128 || exit /b 5
"%VENV%\Scripts\python.exe" -m pip install -r "%HERE%requirements.txt" || exit /b 5

:ready
"%VENV%\Scripts\python.exe" -I "%HERE%generate_wide_art.py" "%~1" "%~2" --keep "%HERE%keep.csv" %3 %4 %5 %6
exit /b %errorlevel%
