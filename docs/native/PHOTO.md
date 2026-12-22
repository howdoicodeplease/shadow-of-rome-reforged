# Photoreal lighting and colour (tone mapping, HDR, fog)

Opt-in, F1 > Display > "Light and colour". Off (default) draws nothing and
leaves pictures pixel-identical. Code: `crates/sor-render/src/photo.rs`,
shaders `tonemap.wgsl`, `atmos.wgsl`; HDR encode in `present.wgsl`.
Every pass is a `sor_native_rhi::fs::FsPass` (FsShader::Tonemap / Atmos),
recorded by `vk/fs.rs` and `dx12/fs.rs`; no wgpu pipeline. Without native
full-screen passes (`SOR_NATIVE_RHI_POST=0`) they stay off and say so once.
Scratch images are made in `photo::image` only (wgpu textures as hand-over
currency until the wgpu removal moves them).

| display.ini | values | env override |
| --- | --- | --- |
| tone_mapping | off, filmic (AgX), aces | SOR_TONEMAP |
| auto_exposure | on, off | SOR_AUTO_EXPOSURE=0/1 |
| volumetric_fog | off, light, medium, heavy | SOR_FOG, SOR_FOG_TUNE=density=,base=,falloff=,sky=,scatter=,shafts= |
| hdr | off, hdr10, scrgb | SOR_HDR (headless) |
| hdr_paper_white | 80..500 nits (200) | |
| hdr_peak | auto or nits | |

## Tone mapping
At present, on the scene picture before the HUD layer is laid over (tone
mapping turns the HUD layer on, like anti-aliasing). Display values ->
linear (gamma 2.2) -> highlight expansion y/(1-0.5y^2) -> exposure ->
AgX (+1.25 saturation, 1.12 contrast) or ACES (Hill fit), both pre-scaled
so 18% grey stays 18%. Auto exposure: 64x32 centre-weighted log-luminance
map -> 1x1 -> eased (about 1 s) towards log2(0.08) (the game's own average,
measured on arena shots), half strength, within +-1 EV. Only while native
3D was drawn in the last 30 frames (menus and movies untouched).

## Fog and light shafts
At the ray-tracing point (after each frame's last native Models/Stage
item, before the game's screen effects and HUD): world position from the
depth buffer (copied to R32Float) and the camera of the characters (else
level); eye solved from Ws (x = y = w = 0); up = sign of world y on screen.
Analytic exponential height fog (base 300 below the eye, falloff 2500,
extinction 1/35000 per unit at medium), lit by the mean sky colour (32x16
map of far texels -> 1x1) plus the sun (characters' brightest light) with
a Henyey-Greenstein phase. Shafts: half-size bright-sky mask, 48-tap radial
blur towards the sun on screen, faded as it leaves the screen. Debug:
SOR_FOG_VIEW=dist|haze, SOR_FOG_LOG=1.

## HDR
`Renderer::set_hdr_output(HdrDisplay)` is for the presenter: call it with
the mode its swap chain really runs. The presented picture is then
Rgba16Float holding PQ code values in BT.2020 (HDR10) or linear scRGB
(1.0 = 80 nits); copy it into the swap chain's back buffer. HUD and menus
sit at paper white. Swap chains: `rhi_vk::swapchain::Swapchain::set_hdr`
(needs VK_EXT_swapchain_colorspace, metadata VK_EXT_hdr_metadata) and
`rhi_dx12::swapchain::Swapchain::set_hdr` / `set_hdr_metadata` /
`display()` (IDXGIOutput6 peak). DLSS frame generation takes HDR10 only.
Not wired yet: the app still presents through wgpu; the wgpu-removal
thread hooks it into the native present.

## Checks (cloud, arena-fight, Vulkan, Dec 17)
Off vs the code before: 4/4 shots md5-identical, RAM hashes identical.
Tone + fog on: RAM hashes identical. Windows type-check (gnu target) of
sor-render, reforged and rhi-dx12 clean.

## Camera look (v2): motion blur, lens glare, chromatic aberration, vignette
F1 > Display > "Camera" rows, each Off/Low/High, off by default, the
Original preset turns them off. display.ini: `camera_motion_blur`,
`lens_glare`, `chromatic_aberration`, `vignette` (the game's own effect
switches already use the names motion_blur and lens_flare). Env:
SOR_MOTION_BLUR=off|low|high, SOR_LENS=glare,ca,vignette (each 0-2),
SOR_LENS_TUNE=threshold=0.55. Film grain already exists as the Modern
film grain effect (Effects rows), so no new row.

Motion blur (blur.wgsl, v3 "per-pixel", Dec 18) runs in place on the
frame buffer at the fog point (photo.rs `Atmos::motion_blur`):
- Velocity: with blur on, native models/levels go through the backend
  that writes motion vectors (`taa_wgpu()` = TAA or blur; no jitter with
  blur alone). Skinned joints included, so swinging arms/swords blur.
  Texels no native 3D drew hold MOTION_NONE (60000) when TAA is off (zero
  when TAA is on: exact zero then counts as none) and use the camera:
  depth reprojected with one tick back (last real frame's camera; for an
  in-between frame `replay.cam_move` mback * mws^-1).
- Motion is always one game tick long (also in in-betweens), so blur
  length does not change with frame rate. Shutter 0.4 (low) / 0.75
  (high) of a tick; radius at most 1.5% / 2.5% of the width.
- McGuire 2012 reconstruction: fs_vel (radius + distance) -> fs_tile_x /
  fs_tile_y (tile max, tile = max radius, 8..96 texels) -> fs_neighbor
  (3x3) -> fs_blur (11/15 jittered taps, soft depth compare: moving
  things smear over the background, not the other way round).
- Camera cuts (`taa_frame_parts` cut -> `Atmos::cut_at`) skip the blur.
- Motion texture is cleared per (frame, replay count): each in-between
  of a tick gets a fresh one (was per frame: stale between in-betweens).
- Env: SOR_MOTION_BLUR=off|low|high, SOR_BLUR_TUNE=shutter=..,radius=..
- PC frame path (renderer_3d = pc) stays on with blur (only TAA/DLSS make
  it fall back).

Lens look (lens.wgsl) runs at present on the shown picture, after tone
mapping: glare = half-size bright-pass (linear luminance above 0.55) +
13-tap soft blur, 4 tinted ghosts mirrored through the middle + a halo
ring, added in linear light; chromatic aberration = red out / blue in,
growing with the cube of the distance from the middle; vignette =
r^2 / r^4 fall-off. It must NOT be written into the game's frame buffer:
the game reads its buffer back, so an added glare built up to white in a
few frames (tried, seen in the arena test).

Known limit (not this code): with the native post/frame items the UI
layer split (ui_layer.rs) marks no HUD draws (boundary needs a GS
full-screen draw), so the HUD is part of the picture that tone mapping,
TAA and the lens look see.

Checks (cloud, arena-swing, Vulkan lavapipe): all off = 5/5 shots and RAM
hashes identical to the tree before; blur/lens on = RAM hashes identical.

## Depth of field, focus blur, mist (Dec 22)
Modern versions of the game's screen effects 3, 4 and 19, separate from them.
- Where and how much: the game's own per-area values (`sor-native/src/areafx.rs`,
  noted in `sor-machine` even when the PS2 effect is off). An area without a
  depth of field gets `PLAIN` (slight, far away). Focus blur and mist show only
  where the game has them (mist: areas 030-035, 0f3, 102).
- `sor-render/src/depth_fx.rs`, `dof.wgsl` (half-size lens blur, linear light),
  `mist.wgsl` (quarter-size march through world noise). Order: fog, mist, blur,
  motion blur, HUD. Not drawn in VR eyes.
- With anti-aliasing on, the lens blur is drawn after it (`lens_late`, at the
  output size, with the render-size depth): blurred before DLSS, the background
  goes into its history. Mist stays before. Flames, smoke and
  sparks have no depth: where the picture changed after `atmos_run`, nothing is
  blurred. `SOR_DOF_LATE=0`: the old order.
- F1: Depth of field (off/low/high) and Focus blur under Camera, Drifting mist
  under Atmosphere. display.ini: camera_depth_of_field, camera_focus_blur,
  drifting_mist. Off in every preset
  until their GPU cost is measured in the real game.
- Env: SOR_DOF=off|low|high, SOR_FOCUS_BLUR=0|1, SOR_MIST=0|1,
  SOR_DEPTH_FX_FORCE=1 (focus and mist everywhere), SOR_DEPTH_FX_AB=SECONDS (off/on by
  the clock, for timing; "depth fx" lines in SOR_GPU_PROF), SOR_DEPTH_FX_LOG=1, SOR_DEPTH_FX_TUNE=radius=..,near=..,mist=..
- Modern film grain: same grain size on every screen, 30 changes a second.
