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

## Anti-aliasing: TAA and DLSS

F1 > Display > Anti-aliasing (`display.ini`: `anti_aliasing =
off|taa|dlss|fsr`) smooths the 3D; the HUD and text are drawn after it. TAA
and FSR 1 (EASU + sharpening, after TAA) are in every build. DLSS needs a
build with the `dlss` feature, an RTX GPU and the Vulkan API; anywhere else
the game logs `anti-aliasing: DLSS off (...)` and uses FSR (or TAA at
Native).

F1 > Display > Upscaling (`upscaling = native|quality|balanced|performance|ultra`,
67/58/50/33%) is the resolution DLSS and FSR draw the 3D at
(`crates/sor-render/src/upscale.rs`). Native with DLSS is DLAA. Menus and
movies always draw at the screen's resolution (after half a second with no
3D); the HUD is drawn at the 3D's resolution and scaled up bicubically.

To build with DLSS, put NVIDIA's DLSS SDK (https://github.com/NVIDIA/DLSS,
tag v310.9.1; only these files are needed) in `dlss-sdk\` here:

    dlss-sdk\lib\Windows_x86_64\x64\nvsdk_ngx_d.lib
    dlss-sdk\lib\Windows_x86_64\rel\nvngx_dlss.dll
    dlss-sdk\LICENSE.txt

Build.bat then builds with `--features dlss` and copies `nvngx_dlss.dll`
(Super Resolution) and, when the SDK has it, `nvngx_dlssd.dll` (Ray
Reconstruction, the path tracer's denoiser) next to the exes (the game needs
them there). By hand:

    set DLSS_SDK=%CD%\dlss-sdk
    cargo build --release -p reforged --features dlss

All the NVIDIA calls are in `crates/sor-upscale` (with `sor-native-rhi`'s
`rt_rr.rs` handing it the path tracer's Vulkan images); the default build has
none of it. Ray tracing needs no extra crate: it runs on our own Vulkan
(`rhi-vk`) / D3D12 (`rhi-dx12`) through `sor_native::rt::gpu::RtGpu`.
`dlss-sdk\` and the `nvngx_*.dll` files are git-ignored: they are NVIDIA's.

DLSS frame generation (F1 > Display > "Frame generation", off by default)
uses NVIDIA Streamline. Download the newest release zip from
https://github.com/NVIDIA-RTX/Streamline/releases (the big `streamline-sdk-*.zip`,
not "Source code") and unzip it into `streamline-sdk\` here, so that this
file exists:

    streamline-sdk\bin\x64\sl.interposer.dll

Build.bat then builds with `--features dlssg` and copies `sl.interposer.dll`,
`sl.common.dll`, `sl.dlss_g.dll`, `sl.reflex.dll`, `sl.pcl.dll` and
`nvngx_dlssg.dll` next to the exes. Nothing is linked: `crates/sor-framegen`
loads them at run time, and the game opens Vulkan through `sl.interposer.dll`
when frame generation is on (Vulkan: 2x to 4x; Reflex low latency is turned
on with it). `streamline-sdk\` and the `sl.*.dll` files are git-ignored.

Test switches: `SOR_AA=off|taa|dlss|fsr` and
`SOR_UPSCALE=native|quality|...` override the settings;
`SOR_TAA_SHARPEN` (default 0.5), `SOR_TAA_WEIGHT` (new-frame share, 0.1),
`SOR_TAA_NOMV=1` (no motion vectors); with `SOR_RENDER_STATS=1` a line every
60 frames shows resolves, history resets and camera cuts.
