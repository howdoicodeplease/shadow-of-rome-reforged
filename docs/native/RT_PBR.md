# Ray tracing and PBR materials for the native renderer

Status: library, shaders, tests and a standalone demo are written and pass on
a software Vulkan driver. Nothing is wired into the game's frame yet. That is
the next step and it belongs to the renderer threads (see "Integration").

Everything here is render-only and optional. With ray tracing off and no PBR
maps, the native renderer draws exactly what it drew before. The Original
preset (GS packets) is not touched at all.

## What was asked for, and what each named technology really is

Checked against vendor pages in December 2026.

| Name | What it is | Use here |
|---|---|---|
| RTX Mega Geometry | Cluster BLAS and partitioned TLAS, so engines can ray trace Nanite-scale meshes (hundreds of millions of triangles) and update them cheaply. v2.0 (Sep 2026) streams clusters by level of detail. In the DirectX Agility SDK preview since Oct 2026. | Not needed for the original game (tens of thousands of triangles). Worth having for high-poly modded or enhanced models: see "High-poly models and Mega Geometry". |
| DLSS 4.5 | Streamline 2.14 / NGX 310.9. Second-generation transformer Super Resolution, transformer Ray Reconstruction (a denoiser and upscaler in one), Dynamic Multi Frame Generation up to 6x on RTX 50. | Ray Reconstruction can replace our denoiser, Super Resolution the upscaler. Reachable from Rust today through the `dlss_wgpu` crate (Vulkan, needs the DLSS SDK). Frame generation needs Streamline and a native swap chain, so it waits for rhi-vk / rhi-dx12. |
| DLSS 5, 3D-Guided Neural Rendering | Shipped 1 Sep 2026, RTX 50 only. A final-stage model that takes the finished frame and motion vectors and re-lights and re-details it. Integrated through Streamline, with intensity controls and masks. | An optional last stage after our own lighting. It is a post-process, not a renderer, so good inputs still matter. Needs Streamline (same gate as frame generation). |
| The clothing breakthrough | NeDO (Neural Deformable Optimizer), NVIDIA and Dalian University of Technology, Dec 2026. A small learned cloth solver with no self-intersections at about 65 fps on an RTX 4090. | Simulation, not rendering. The code is Python and CUDA only for now, so it cannot run inside the game. The visual-only cloth layer here uses XPBD and has a solver seam NeDO can slot into later: see "Cloth". |
| ReSTIR PT Enhanced | I3D 2026: reservoir resampling for path tracing, 2 to 3 times faster than before. | Shines with many lights or full path tracing. The game has 3 directional and 4 point lights, so direct light needs no resampling. ReSTIR GI is the natural next step for bounce light. |
| AMD FSR "Redstone" (SDK 2.4) | ML upscaling 4.1 and frame generation on Vulkan and D3D12; Ray Regeneration and Radiance Caching are D3D12 only. | Vendor-neutral upscaling fallback. |
| Intel XeSS 3 | Upscaling and multi frame generation, closed binaries. | Second fallback. |

## Design

Hybrid, not a path tracer. The forward pass keeps drawing every triangle with
the game's own blend modes (which is what keeps effects and translucency
looking right). Ray tracing adds three textures the forward pass samples:

- `visibility`: one channel per shadowed light (up to four), soft shadows from
  the light's angular size.
- `irradiance`: `rgb` bounce light arriving at the pixel, `a` ambient occlusion.
- `reflection`: `rgb` reflected radiance for smooth pixels; `a = -1` marks a
  pixel that should use `irradiance` instead (rough surface, or reflections off).

`pbr_combine` in `pbr.wgsl` puts them together with the direct light.

Why this shape:

- It runs on **wgpu 31 ray queries** (`EXPERIMENTAL_RAY_QUERY`, Vulkan and
  D3D12) in compute shaders. No rhi-vk work is needed for ray tracing itself.
- One cosine ray per pixel gives both ambient occlusion and one bounce. The hit
  point is lit by one randomly chosen light (with a shadow ray), plus the
  **baked vertex light** of prelit level geometry, plus **last frame's bounce
  light** at that point, which makes the bounces add up over frames at no cost.
- Traced at **half resolution** by default with a rotating sub-pixel, then
  joined to full resolution by depth and normal. Ultra traces at full
  resolution.
- **Denoiser**: temporal accumulation (reprojected by motion vectors, rejected
  by depth and normal) and a four-pass edge-stopping à-trous filter driven by
  variance. In the test scene it takes patch noise from 1.03 to 0.03.
- Static meshes get a BLAS once. Skinned or moving meshes are submitted in
  world space each frame and rebuilt (wgpu has no BLAS refit yet). The TLAS is
  rebuilt each frame.
- Cut-out textures (alpha test) cast correct shadows through a per-material
  128x128 albedo layer.

### Quality presets (`RtQuality`)

| Preset | What is traced |
|---|---|
| Off | nothing; outputs are neutral |
| Shadows | ray traced shadows only |
| Medium | shadows, ambient occlusion and bounce light, half resolution |
| High | Medium plus reflections |
| Ultra | High at full resolution |

## PBR materials

`pbr.rs` holds `PbrMaterial` (base colour, roughness, metallic, normal scale,
height scale, emissive, flags) and `MaterialTable`, keyed by the **decoded
texture's content hash**, the same key texture packs use.

Maps come from two places:

1. A texture pack. `Replacement::maps` already carries `_normal`, `_roughness`,
   `_metal`, `_ao`, `_height`. `MapKind::split` also accepts `_nrm`, `_rough`,
   `_metallic`, `_disp`, `_emissive`, `_emit`.
2. `derive_maps`, when a texture has no authored maps: height from luminance,
   normal from the height's slope, roughness from local contrast, AO from
   height cavities. Materials made this way carry the `DERIVED` flag so a pack
   always wins.

Shading is the usual metallic-roughness model (GGX, height-correlated Smith,
Schlick), with the diffuse term scaled so a surface never reflects more light
than it receives (tested). Parallax occlusion mapping with self-shadowing is
included. Tangents are MikkTSpace (`tangent.rs`), which is what normal-map
bakers assume.

`pbr.wgsl` mirrors `pbr.rs` function for function, and `tests/pbr_gpu.rs` runs
512 cases through both.

## The contract with the forward pass

The forward pass provides a thin prepass per view:

- `depth`: `Depth32Float`, the depth of the triangle itself. Do **not** apply
  a parallax pixel depth offset to it: rays start from this depth and the
  acceleration structure holds the flat triangle (found the hard way in the
  demo, where the whole floor shadowed itself).
- `normal_rough`: `Rgba16Float`, `rg` octahedral world normal, `b` roughness,
  `a` metallic.
- `motion` (optional): the existing `Rg16Float` target.

and per frame calls:

```rust
scene.clear();                                  // drop last frame's instances
scene.add_static(key, &vertices, &indices);     // once per level mesh
scene.set_dynamic(key, &vertices, &indices);    // each frame per skinned part
scene.add_instance(RtInstance::new(key, material, transform));
scene.build(&mut encoder);
view.render(&device, &queue, &mut encoder, &scene, &RtFrameInput { .. });
let out = view.outputs();                       // visibility, irradiance, reflection
```

One `RtScene` is shared by all views. VR uses one `RtView` per eye.

### The GPU interface (`RtGpu`)

No wgpu. `sor_native::rt` records everything through the trait
`sor_native::rt::gpu::RtGpu` (buffers, images, BLAS/TLAS, compute and raster
pipelines from WGSL, timers), with plain handles. The backends live in
`sor-native-rhi` (the crate allowed `unsafe`): `rt_vk::RtVk` on `rhi-vk`
(VK_KHR_acceleration_structure + VK_KHR_ray_query; rhi-vk turns them on when
the GPU has them, `ctx.info.ray_query`) and `rt_dx12` on `rhi-dx12` (DXR
1.1). The renderer (`sor-render/src/native_rt.rs`) records RT into its own
frame command buffer (`RtVk::begin` / `end` plus a timeline signal). Without
ray queries `GameRt::supported` is false and the renderer skips the RT
passes. With path tracing, `sor-native-rhi/src/rt_rr.rs` hands the path
tracer's outputs to DLSS Ray Reconstruction (`RAY_RECONSTRUCTION.md`) when it
is on and available, else the path tracer's own denoiser runs.

## Cloth (visual only)

`cloth.rs`. The game animates capes, skirts and banners as ordinary skinned
vertices. With cloth on, the renderer replaces those vertices with simulated
ones. The module reads only what is already in the frame description (skinned
positions, joint matrices) and writes only vertices the renderer draws. It
cannot reach the machine, so game logic stays bit-exact, and with the toggle
off the part is drawn exactly as the game posed it.

- Solver: small-step XPBD, 8 substeps, one pass each. Stretch, bend (across
  shared edges), air drag and wind per triangle, sphere / capsule / plane
  colliders with friction.
- **Pins** follow the animation exactly. **Long range attachments** stop the
  sheet stretching under its own weight. **Tethers** keep every vertex within
  `freedom * max_distance` of where the animation puts it, so a cape can
  swing but can never leave the character. A **teleport** (cut, respawn)
  moves the cloth with the character and clears its velocity.
- Character binding: `ClothRule { pin_joints, full_at, params }` names the
  joints a part hangs from (shoulders, belt). `ClothSet::step(part, mesh,
  targets, rule, colliders, wind, dt)` keeps one piece per `PartKey`, with
  `skinned_positions(draw, mesh)` for the targets and `bone_capsules(joints,
  bones)` for the body. Pieces not drawn for 30 frames are dropped.
- `ClothSolver` is the seam for another solver (NeDO once it runs outside
  Python, or a GPU XPBD if a scene ever has enough cloth to need it; a
  character's cape is a few hundred vertices and costs microseconds on the
  CPU).
- Not done: self-collision, and choosing which parts of which characters are
  cloth. That is data (a rule per model part), and belongs with the mod
  system so packs can ship it.

Tests (8): hangs from its pins with under 5% stretch and comes to rest; never
enters a sphere, capsule or floor; never strays past its tether in a gale
while the animation swings it; leans downwind; survives a teleport without a
whip; stays finite under a violent animation with uneven frame times; seam
vertices stay welded; binds to a model part by joint and follows it.

## Hair (visual only)

`hair.rs`. Same rules as cloth: it reads the animated vertex positions and
writes drawn vertices, nothing else. Off means the hair is drawn exactly as
the game posed it.

A game's hair is a mesh (caps, cards, a ponytail tube), not strands, so the
simulation runs on a few guide strands and the mesh follows them.

- `Hair::new(rest, indices, pinned, params)` welds seam vertices, measures
  every vertex's distance from the scalp along the mesh (loose cards hang
  from their nearest scalp vertex), picks up to `guides` tips that are far
  from the scalp and from each other, and traces each back to the scalp as a
  chain of `segments` particles.
- Each step: the root is fixed to the animation; the rest get gravity (well
  under 9.81 by default, since the modelled hairstyle already hangs), wind
  drag, a pull that keeps each joint's bend, and a pull back to the animated
  hairstyle that is strong at the scalp and weak at the tips. Segments never
  stretch (follow the leader). Head and shoulder colliders, a tether and a
  teleport reset as for cloth.
- Every mesh vertex takes the displacement of its two nearest guides at its
  own distance from the scalp and turns with them. With the guides on the
  animation the output is exactly the game's mesh, so there is no seam at
  the scalp.
- `HairRule` picks the scalp either by joint (`pin_joints`) or, for hair
  skinned wholly to the head joint, as the `root_fraction` of vertices
  nearest `root_point`. `HairSet::step` keeps one piece per `PartKey`.
- Not done: strand-level rendering (new geometry; this moves the game's own
  hair mesh), hair-hair collision, and the rules per character.

Tests (7): with no forces the output is the game's mesh to 1e-5; roots never
move and segments keep their length to 1e-4 through a hard head shake; the
tip lags a jerk and settles back within 4 mm; never inside the head sphere
under a gale and a nod; a teleport carries it along; a loose card is carried
by a guide; a model part binds by rule.

## High-poly models and Mega Geometry

`cluster.rs` and `rt/lod.rs`. The game's own meshes never need this. A modded
model with a million triangles does.

- `ClusterMesh::build` cuts a mesh into clusters of at most 64 triangles and
  64 vertices and builds coarser clusters on top (groups of four simplified
  together with their shared outline locked, quadric error, borders kept).
  `select(eye, tolerance)` returns a crack-free mix of fine and coarse
  clusters for a viewpoint. This is the scheme Nanite made well known, and it
  is the input RTX Mega Geometry is designed around.
- **Any GPU**: `rt::ClusterLod::submit` hands the ray tracer the cut for the
  current eye as an ordinary acceleration structure.
- **NVIDIA Mega Geometry**: clusters already respect the limits of
  `VK_NV_cluster_acceleration_structure`, and `Cluster::local()` returns
  exactly what that API takes (a vertex list and 8-bit indices).
  **The NVIDIA build call itself is not wired** yet: it needs rhi-vk to turn
  that extension on and `RtVk` to build cluster BLASes into its own TLAS. What it would add over the
  path above is build cost: clusters are built once and only re-linked when
  the cut changes, instead of rebuilding the cut's BLAS.

Tests (5 + 1 on the GPU): full detail is the original mesh triangle for
triangle; every cluster fits the limits; ten tolerances from one eye give
cuts with no open edge, fewer triangles each time, down to under 5%; the
reported error bounds the measured one; an open sheet keeps its outline and
area; a 33,000-triangle ring traced at 7,760 triangles casts the same shadow
on 4482 of 4484 pixels.

## Tests

All run against a brute-force CPU ray caster (`rt/reference.rs`).

| Test | Result on software Vulkan |
|---|---|
| Shadows vs CPU reference | 3950 of 3950 pixels match |
| Bounce light picks up wall colour and the denoiser keeps the mean | pass |
| Reflections show the lamp and the sky; rough pixels fall back | pass |
| A moving mesh's shadow moves; an unsubmitted mesh disappears | pass |
| Cut-out texture casts a cut-out shadow | pass |
| Baked level light bounces | pass |
| Half resolution agrees with full | 3817 of 3818 pixels |
| PBR shader vs CPU | 512 of 512 cases |
| PBR, tangent, scene, cloth, hair and cluster unit tests | 55 pass |

Run them with:

```
cargo test -p sor-native --features rt
cargo test -p sor-native-rhi --test rt_scene --test rt_vk
cargo run --release -p sor-native-rhi --example rt_demo -- --out DIR --size 1920x1080
cargo run --release -p sor-native-rhi --example rt_demo -- --out DIR --bench --stress
cargo run --release -p sor-native-rhi --example rt_demo -- --out DIR --lod
```

The demo is a small Roman courtyard with procedural textures (the PC has no
texture dump yet). It writes each preset, each raw buffer, and a side-by-side
`compare.png`.

## Integration (not done yet)

1. **Main renderer thread**: add the three device lines above; add the prepass
   normal target to the scene pass; sample `RtOutputs` and call `pbr_combine`
   in the scene shader; expose `RtQuality` in display settings.
2. **Characters and levels thread**: put the texture content hash on each
   `ModelDraw`; skin `ModelMesh` to world space for `set_dynamic` (or reuse the
   GPU-skinned buffer once one exists); submit level `StageDraw` geometry with
   `add_static` and the `PRELIT` flag with its vertex colours.
3. Tangents: `tangent::vertex_tangents` per uploaded mesh, cached by mesh key.
4. Hair: the same with `HairRule` and `HairSet::step`.
5. Cloth: for parts with a `ClothRule`, call `ClothSet::step` and draw (and `set_dynamic`) the returned positions and normals instead of the skinned ones. Each of cloth, cluster detail and ray tracing needs its own toggle in display settings.

## Roadmap

1. Wire into the frame (above) and measure in a real room.
2. DLSS Ray Reconstruction and Super Resolution through `dlss_wgpu` as an
   option next to the built-in denoiser; FSR 4 upscaling as the neutral path.
3. ReSTIR GI on the bounce ray for cleaner indirect light at one ray per pixel.
4. With rhi-vk / Streamline: frame generation and DLSS 5 as an optional final
   stage.
5. Cloth rules per model part through the mod system; NeDO as a second `ClothSolver` when it can run in-process.
6. With rhi-vk: build cluster acceleration structures from `Cluster::local()` (Mega Geometry proper).

## Sources

- NVIDIA DLSS 5 announcement and developer page; Streamline SDK 2.14 notes.
- NVIDIA RTX Kit pages (Mega Geometry 2.0, RTXDI, RTXGI, NRD).
- DirectX Agility SDK 1.722.0-preview notes.
- Lin, Kettunen, Wyman: ReSTIR PT Enhanced, I3D 2026.
- NeDO paper and code (github.com/zhojyu/nedo).
- AMD FSR SDK 2.4 release notes; Intel XeSS 3 SDK.
- wgpu 31 documentation; `dlss_wgpu` 4.0.0.
