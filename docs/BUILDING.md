# Building Shadow of Rome: Reforged

You need Rust (rustup, the `stable-x86_64-pc-windows-msvc` toolchain) and the
Visual Studio C++ build tools, which are already set up on this PC.

## The easy way: Build.bat

Double-click `Build.bat` after any change. It builds and puts two exes in the
project folder:

- `Shadow of Rome.exe`: the game. Double-click to play. With no game data yet
  it installs from your disc image first.
- `Shadow of Rome (debug).exe`: the debug build (cargo profile `debugging`:
  release speed, full debug symbols, debug assertions on). Debug tools (F2)
  are on, and a crash gives a full backtrace.

`Build.bat game` or `Build.bat debug` builds only one. Only what changed is
rebuilt. The log is `build-log.txt`. If the game is open, the build works but
the exe can't be replaced: close the game and run it again.

Renderer (native or PS2 path), graphics API (Vulkan, DirectX 12) and debug
tools are settings, not builds: F1 > Game Options > Renderer, or
`display.ini`, or options such as `--native --vulkan --debug` (see
docs/LAUNCHER.md).

When either exe crashes, it appends the message, the place and a backtrace to
`crash-log.txt` in the project folder. Send that file with the bug report.

## Visual Studio Code (recommended editor for Rust)

Open the project folder in VS Code and install the recommended extensions it
offers (rust-analyzer, C/C++). Then:

- Ctrl+Shift+B builds both exes (runs Build.bat).
- F5 builds the debug exe and starts it under the Visual Studio debugger:
  breakpoints, stepping, variables and the call stack at a crash all work.

## Visual Studio

Visual Studio has no Rust project type, but its debugger works on the debug
exe: File > Open > Project/Solution, pick `target\debugging\reforged.exe`
(or `Shadow of Rome (debug).exe`), set the working directory to the project
folder in its properties, and press F5. Build with Build.bat first.

## The plain commands

    cargo build --release -p reforged            -> target\release\reforged.exe
    cargo build --profile debugging -p reforged  -> target\debugging\reforged.exe

An exe in `target\<anything>\` or in the project folder itself finds the same
`game` folder, settings and saves.
