# DLSS Ray Reconstruction (DLSS-RR)

NVIDIA's DLSS Ray Reconstruction is one network that **denoises and upscales**
a noisy ray-traced frame (at 1:1 it denoises and anti-aliases: "DLAA"). This
page covers the bindings in `crates/sor-upscale` (`src/rr.rs`, FFI in
`src/ngx_rr.rs`), what the path tracer must feed them, and how to test on an
RTX card.

Source: DLSS SDK 310.9.16 (`github.com/NVIDIA/DLSS`): headers
`nvsdk_ngx_helpers_dlssd_vk.h` / `_d3d.h`, `nvsdk_ngx_defs_dlssd.h`,
`nvsdk_ngx_params_dlssd.h`, and `doc/DLSS-RR Integration Guide.pdf` (with the
DLSS Programming Guide for motion vectors, jitter and depth).

## What it replaces

For ray-traced frames, DLSS-RR **replaces both**:

- our temporal accumulation + à-trous denoiser (`RT_PBR.md`, "Denoiser"), and
- TAA / DLSS Super Resolution (DLSS-RR "overrides DLSS-SR execution": they
  never run together on the same frame).

It runs at the start of post-processing, **before tone mapping**, on linear
HDR. Everything after it (bloom, tone map, UI) works at output resolution.
Depth of field must come after it. Exposure, auto-exposure and sharpening are
not supported by RR: do them in our own post chain.

Our own denoiser and TAA stay as the path for non-NVIDIA GPUs and for builds
without the `dlss` feature.

## API (all re-exported at `sor_upscale::`)

Shared types: `RrQuality` (Performance 0.5x, Balanced 0.58x, Quality 0.66x,
UltraPerformance 0.33x, Dlaa 1x), `RrPreset` (Default, D, E, F; NVIDIA
recommends Default), `RrFlags`, `RrFrame` (jitter, mv scale, reset, matrices,
frame time, pre-exposure), `RrRenderSize`, `RR_BUILT`.

Vulkan (raw ash handles):

```rust
pub fn rr_instance_extensions() -> Result<Vec<CString>, String>;
pub unsafe fn rr_requirements_vk(instance: vk::Instance, pd: vk::PhysicalDevice) -> Result<(), String>;
pub unsafe fn rr_device_extensions(instance: &ash::Instance, pd: vk::PhysicalDevice) -> Result<Vec<CString>, String>;

impl RrSdkVk { // Clone; NGX shut down when the last clone/feature drops
    pub unsafe fn new(dev: &RrVkDevice, project_id: &str, app_data: &Path) -> Result<Self, String>;
    pub fn optimal_render_size(&self, output: [u32; 2], q: RrQuality) -> Result<RrRenderSize, String>;
}
impl RayReconstructionVk {
    pub unsafe fn new(sdk: &RrSdkVk, cb: vk::CommandBuffer, render: [u32; 2], output: [u32; 2],
                      q: RrQuality, preset: RrPreset, flags: RrFlags) -> Result<Self, String>;
    pub unsafe fn evaluate(&mut self, cb: vk::CommandBuffer, i: &RrInputsVk) -> Result<(), String>;
}
```

D3D12 (`cfg(windows)`, windows 0.62 interfaces): `rr_requirements_dx12(&IDXGIAdapter)`,
`RrSdkDx12::new(&ID3D12Device, ..)`, `RayReconstructionDx12::new(&sdk,
&ID3D12GraphicsCommandList, ..)`, `evaluate(&cmd, &RrInputsDx12)`.

Without the `dlss` feature the same API exists and every constructor returns
`Err("this build has no DLSS ...")`.

### Order relative to device creation (Vulkan)

1. `rr_instance_extensions()` -> add to the instance create info.
2. Create the instance, pick the physical device.
3. (optional) `rr_requirements_vk(instance, pd)`: GPU / driver / OS check.
4. `rr_device_extensions(&instance, pd)` -> add to the device create info
   (Err means RR cannot run on this GPU: make the device without them and
   use our denoiser).
5. Create the device; `RrSdkVk::new` with its handles (`get_instance_proc_addr`
   from `ash::Entry::static_fn()`, `get_device_proc_addr` from
   `ash::Instance::fp_v1_0()`).
6. `optimal_render_size(output, quality)` -> size the path tracer's targets.
7. `RayReconstructionVk::new` with a recording command buffer; submit it
   before (or with) the first evaluate. Remake it when the render or output
   size, quality or flags change (no dynamic resolution).
8. Drop every feature and the SDK before destroying the device (they wait
   for the device to go idle themselves).

D3D12 needs no extensions: create the device, then `RrSdkDx12::new`. D3D12
cannot wait for idle by itself: let the GPU finish before dropping.

## Inputs, and how the renderer must make them

All at render resolution except the output. Vulkan: inputs with `SAMPLED`
usage in `SHADER_READ_ONLY_OPTIMAL` (or `GENERAL`), output with `STORAGE`
usage in `GENERAL`. D3D12: inputs `NON_PIXEL_SHADER_RESOURCE`, output
`UNORDERED_ACCESS`. No sRGB formats.

| Input | Format (our plan) | Contents |
|---|---|---|
| `color` | Rgba16Float | Noisy linear HDR radiance from the path tracer, before any denoise, albedo **not** divided out. |
| `diffuse_albedo` | Rgba8Unorm | Diffuse reflectance of the primary hit: base colour x (1 - metallic). Sky: 0.5 grey. |
| `specular_albedo` | Rgba8Unorm / Rgba16Float | **Pre-integrated** specular reflectance for this view: `EnvBRDFApprox2(F0, roughness², N·V)` (appendix of the RR guide; F0 = lerp(0.04, base, metallic)). Not F0. Sky: 0. |
| `normals` | Rgba16Float | World-space shading normal of the primary hit, normalised; roughness in alpha (`RrFlags::roughness_in_normals_alpha`, the default). Sky: 0. |
| `roughness` | R8/R16 (only if not packed) | Linear (perceptual) roughness. Sky: 0. |
| `depth` | Depth32Float (HW) or R32Float (linear view depth) | Same depth the motion vectors came from. `RrFlags::hw_depth` / `depth_inverted` say which. |
| `motion` | Rg16Float | Render pixels, **previous minus current** (current + mv = last frame's position), jitter excluded unless `mv_jittered`. `mv_scale` converts other units (UV: pass the render size; current-minus-previous: negate). |
| `specular_hit_distance` (opt.) | R16F/R32F | World distance from the primary hit to the specular bounce's hit; 65504 for sky. Lets RR track reflections in motion. Needs the matrices. |
| `specular_motion` (opt.) | Rg16Float | Motion vectors of reflected objects (alternative to hit distance). |
| `output` | Rgba16Float, `STORAGE` | Denoised, upscaled HDR at output resolution. |

Frame scalars (`RrFrame`): `jitter` in render pixels in [-0.5, 0.5] (the
offset added to the projection this frame, same axes as the motion
vectors); `reset` on cuts and loads; `world_to_view` / `view_to_clip`
("row major, left multiplication": a column-vector matrix stored
column-major, i.e. glam `to_cols_array()`; view-to-clip **without** jitter);
`frame_time_ms`; `pre_exposure` (1).

Rules from the guide the path tracer must follow:

- **Guide buffers must be noise-free.** Write albedos, normals, roughness and
  depth from the primary hit only, with no random choices. Noisy guides give
  grainy or ghosting output. For noisy cases (rough refraction) use constant
  guide values.
- **Independent samples.** Good hashes (xxhash32, PCG) / white noise per
  pixel per frame; no checkerboarding, no shared screen-space dither, no
  shared sampling patterns. ReSTIR is recommended but randomise its reuse.
- **Jitter**: Halton(2,3) with many phases: at least 32 for RR, and
  8 x (output/render)² minimum (Performance mode: 32, Ultra Performance: 72).
- **Mip bias** for textures while upscaling: log2(render/output) - 1
  (about -2 in Performance mode).
- Clear sky pixels to the defaults above; un-cleared sky is "a common
  integration error".
- For glass / water: blend albedo, normal and roughness towards the
  transparent surface where its reflection dominates, or give specular motion
  for the surface.

## Runtime files to ship

- `nvngx_dlssd.dll` (Windows) / `libnvidia-ngx-dlssd.so.310.9.16` (Linux)
  from the SDK's `lib/<platform>/rel/`, next to the exe. The `dev/` build adds
  a watermark and the debug overlay; never ship it. (The guide says a
  distributable library is obtained from NVIDIA; the GitHub SDK's `rel`
  library is what we test with.)
- `nvngx_dlss.dll` too if DLSS Super Resolution stays as an option for
  non-RT frames.
- NVIDIA driver 580.00 or newer (RR "DLSS 4.5+"); the SDK reports the exact
  minimum, and `RrSdkVk::new` puts it in the error.
- A writable folder for NGX logs (`app_data`; set `SOR_NGX_LOG=1` or `2` to
  turn NGX logging on).

Building with `--features dlss` needs `DLSS_SDK` pointing at the SDK clone
with `lib/Windows_x86_64/x64` (static `nvsdk_ngx_d.lib`) or
`lib/Linux_x86_64/libnvsdk_ngx.a`.

## Test checklist (RTX 5080)

1. Build with `--features dlss`, `DLSS_SDK` set; copy
   `lib/Windows_x86_64/dev/nvngx_dlssd.dll` next to the exe for the first runs
   (dev build: overlay).
2. Driver 580+ installed. Start the game: `RrSdkVk::new` must succeed; log
   `optimal_render_size` for each quality at 2560x1440 and 3840x2160 (expect
   about 0.66 / 0.58 / 0.5 / 0.33 / 1.0 per axis).
3. Ctrl+Alt+F12 cycles the overlay through colour, motion vectors, depth,
   jitter, normals, specular hit distance, roughness, diffuse and specular
   albedo. Check each:
   - motion vectors: static camera = black; panning = uniform colour;
   - depth: near black, far white (or the inverse matching `depth_inverted`);
   - jitter plot: points inside [-0.5, 0.5], many phases (no yellow);
   - normals / albedos / roughness: clean, no noise, sky cleared.
4. Static scene, DLAA: output converges, no shimmer on thin geometry.
5. Fast camera pan and turn: no smearing behind characters (bad motion
   vectors show here first); arena crowd and weapons.
6. Camera cut / cutscene start: one frame with `reset`, no ghost of the old
   view.
7. Reflections on wet / metal surfaces while moving: with
   `specular_hit_distance` they should stay attached to the reflected object.
8. Quality / Balanced / Performance / Ultra Performance at 4K: compare
   sharpness and the frame time (guide figure for an RTX 5080 in Performance
   mode at 4K: about 3.2-3.6 ms for RR itself).
9. Presets: Default vs F (dev DLL only) on the same scene.
10. Resize the window and switch quality: feature remade, no crash, no
    validation errors (run with the Vulkan validation layer once).
11. Swap in the `rel` DLL: no watermark, same image.
12. Turn the feature off (non-NVIDIA path / no `dlss` build): our denoiser +
    TAA still run.
