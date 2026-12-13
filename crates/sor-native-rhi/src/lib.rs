//! Native scene items drawn through the native backends.
//!
//! `sor_native::backend` draws models and level geometry with wgpu. This
//! crate draws the same items, with the same shaders (`model.wgsl`,
//! `stage.wgsl`, translated by naga to SPIR-V or HLSL), through `rhi-vk`
//! (Vulkan) or `rhi-dx12` (Direct3D 12), on the device `sor-render`'s wgpu
//! opened (`SOR_VK=1` / `SOR_DX12=1`). The targets are still `sor-render`'s
//! wgpu textures: the integration hands them over at each item's place in
//! the frame (see [`vk`] and `dx12` for how each API keeps the order).
//!
//! What is shared by both APIs lives here: the GPU layouts of the shaders'
//! parameters and vertices (the same bytes the wgpu backend writes), the
//! per-item preparation (parameters, motion history, texture choice) and
//! the mesh and texture bookkeeping. Each API module only records.
//!
//! The parameter and vertex layouts below mirror `sor_native::backend`
//! field for field; `tests` checks them against the WGSL sizes.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use sor_native::items::*;
use sor_native::reference::{depth_scale, stage_back_face, stage_lit, stage_strip, strip_indices, strip_indices_continuous};

pub mod fs;
pub mod gs;
pub mod prep_more;
pub mod prep_shadows;
pub mod vk;
#[cfg(windows)]
pub mod dx12;

/// The shaders, shared with the wgpu backend.
pub const MODEL_WGSL: &str = include_str!("../../sor-native/src/backend/model.wgsl");
pub const STAGE_WGSL: &str = include_str!("../../sor-native/src/backend/stage.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ModelParams {
    pub wc: Mat4,
    pub ws: Mat4,
    pub lv: Mat4,
    pub lc: Mat4,
    pub offset_size: [f32; 4],
    pub misc: [f32; 4],
    pub flags: [u32; 4],
    pub prev_ws: Mat4,
    pub jitter: [f32; 4],
    /// Effect constants (see `ModelProgram::fx`).
    pub fx: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct StageParams {
    pub wc: Mat4,
    pub ws: Mat4,
    pub lc: Mat4,
    pub lv: Mat4,
    pub offset_size: [f32; 4],
    pub misc: [f32; 4],
    pub flags: [u32; 4],
    pub fog: [f32; 4],
    pub prev_ws: Mat4,
    pub jitter: [f32; 4],
}

/// Model vertex as `model.wgsl` reads it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GpuModelVertex {
    pub pos: [f32; 3],
    pub mat_a: u32,
    pub normal: [f32; 3],
    pub mat_b: u32,
    pub uv: u32,
    pub h: u32,
    pub _pad: [u32; 2],
}

/// Stage vertex as `stage.wgsl` reads it (32 bytes: `vec3` alignment).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct GpuStageVertex {
    pub pos: [f32; 3],
    pub uv: u32,
    pub rgbf: u32,
    pub _pad: [u32; 3],
}

/// Which shader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Model,
    Stage,
}

/// A material's blend as a pipeline key: every FIX value shares one
/// pipeline (FIX scales the colour in the shader, `misc.w`). Keyed by the
/// value, a fading effect made a new pipeline for each step, ~100 in the
/// first arena fight, each a driver compile on the render thread.
pub fn pipe_blend(b: Blend) -> Blend {
    match b {
        Blend::AddFix(_) => Blend::AddFix(0),
        b => b,
    }
}

/// One pipeline: shader, blend and depth state (`None`: no depth target).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PipeKey {
    pub kind: Kind,
    pub blend: Blend,
    pub depth: Option<(DepthTest, bool)>,
    /// Colour without alpha ([`Material::alpha_fail`]).
    pub rgb_only: bool,
}

/// The target an item draws into, as the renderer has it.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    /// Size in GS pixels (the texture is this times the internal scale).
    pub gs_size: [f32; 2],
    /// Texture size in pixels.
    pub size: [u32; 2],
    /// `ZBUF.PSM` of the depth buffer.
    pub zpsm: u8,
    pub has_depth: bool,
}

/// Sampler slots, as the wgpu backend orders them: nearest, linear; the
/// same repeating; then the smooth (trilinear, anisotropic) clamp and
/// repeat ones.
pub const SAMPLERS: usize = 6;

/// One sampler's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SamplerDesc {
    pub linear: bool,
    pub repeat: bool,
    pub mip_linear: bool,
    pub anisotropy: u16,
    /// Highest level sampled (0: level 0 only, as the GS samples).
    pub max_lod: f32,
}

/// The six samplers' settings, in slot order.
pub fn sampler_descs() -> [SamplerDesc; SAMPLERS] {
    let plain = |linear, repeat| SamplerDesc { linear, repeat, mip_linear: false, anisotropy: 1, max_lod: 0.0 };
    let smooth = |repeat| SamplerDesc { linear: true, repeat, mip_linear: true, anisotropy: 16, max_lod: 32.0 };
    [plain(false, false), plain(true, false), plain(false, true), plain(true, true), smooth(false), smooth(true)]
}

/// What a draw samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tex {
    /// The 1x1 grey placeholder (untextured draws).
    Dummy,
    Native(u64),
}

/// One recorded draw, ready for an API module.
pub enum Rec {
    Model {
        pipe: PipeKey,
        params: ModelParams,
        mesh: MeshKey,
        joints: Vec<Mat4>,
        /// Last frame's joints (the current ones when there is no history).
        prev_joints: Option<Vec<Mat4>>,
        tex: Tex,
        sampler: usize,
        /// The clipping programs read the continuous strip.
        continuous: bool,
        vertices: u32,
    },
    Stage {
        pipe: PipeKey,
        params: StageParams,
        mesh: MeshKey,
        /// Range in the mesh's padded triangle buffer (one u32 per
        /// triangle: its closing vertex).
        first: u32,
        count: u32,
        /// Shader invocations per triangle (3, or 9 for the clipping
        /// programs: up to three fan triangles per clipped piece).
        per: u32,
        tex: Tex,
        sampler: usize,
    },
}

/// Draw counts, as `sor_native::backend::Stats`.
#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub items: u64,
    pub triangles: u64,
    pub skipped: std::collections::BTreeMap<&'static str, u64>,
    /// Hand-overs between wgpu and the native backend (each one a break in
    /// the command stream).
    pub segments: u64,
    /// Frames counted since the stats were last taken.
    pub frames: u64,
    /// GS draw path: draws and passes recorded natively.
    pub gs_draws: u64,
    pub gs_passes: u64,
    /// Full-screen passes (post chain, present) recorded natively.
    pub fs_passes: u64,
}

fn skip(stats: &mut Stats, why: &'static str) {
    *stats.skipped.entry(why).or_default() += 1;
}

/// A model mesh's data in the layout the shaders read.
pub struct ModelMeshData {
    pub verts: Vec<u8>,
    pub tris: Vec<u8>,
    pub tri_count: u32,
    /// The strip carried across batches, for the clipping programs
    /// (`strip_indices_continuous`).
    pub tris_cont: Vec<u8>,
    pub tri_count_cont: u32,
}

/// A level mesh's data. `tris` holds one u32 per triangle (its closing
/// vertex, `stage.wgsl`). Each group starts at a multiple of four triangles
/// (16 bytes), so a D3D12 raw view can start at any group; padding entries
/// are never drawn.
pub struct StageMeshData {
    pub verts: Vec<u8>,
    pub tris: Vec<u8>,
    /// Per group: first triangle and triangle count.
    pub ranges: Vec<(u32, u32)>,
}

pub fn model_mesh_data(mesh: &ModelMesh) -> ModelMeshData {
    let verts: Vec<GpuModelVertex> = mesh
        .vertices
        .iter()
        .map(|v| GpuModelVertex {
            pos: v.pos,
            mat_a: v.mat_a,
            normal: v.normal,
            mat_b: v.mat_b,
            uv: v.uv[0] as u32 | ((v.uv[1] as u32) << 16),
            h: v.h,
            _pad: [0; 2],
        })
        .collect();
    let tris: Vec<u32> = strip_indices(mesh).into_iter().flatten().collect();
    let tri_count = tris.len() as u32 / 3;
    let tris_cont: Vec<u32> = strip_indices_continuous(mesh).into_iter().flatten().collect();
    let tri_count_cont = tris_cont.len() as u32 / 3;
    ModelMeshData {
        verts: nonempty(bytemuck::cast_slice(&verts), 16),
        tris: nonempty(bytemuck::cast_slice(&tris), 16),
        tri_count,
        tris_cont: nonempty(bytemuck::cast_slice(&tris_cont), 16),
        tri_count_cont,
    }
}

pub fn stage_mesh_data(mesh: &StageMesh) -> StageMeshData {
    let verts: Vec<GpuStageVertex> = mesh
        .vertices
        .iter()
        .map(|v| GpuStageVertex {
            pos: v.pos,
            uv: v.uv[0] as u32 | ((v.uv[1] as u32) << 16),
            rgbf: u32::from_le_bytes(v.rgbf),
            _pad: [0; 3],
        })
        .collect();
    let strip = stage_strip(mesh);
    let mut per_group: Vec<Vec<u32>> = vec![Vec::new(); mesh.groups.len()];
    for &(g, i) in &strip {
        per_group[g as usize].push(i);
    }
    let mut tris: Vec<u32> = Vec::with_capacity(strip.len() * 3 + 4 * per_group.len());
    let mut ranges = Vec::with_capacity(per_group.len());
    for g in &per_group {
        while tris.len() % 4 != 0 {
            tris.push(0);
        }
        ranges.push((tris.len() as u32, g.len() as u32));
        tris.extend_from_slice(g);
    }
    StageMeshData { verts: nonempty(bytemuck::cast_slice(&verts), 32), tris: nonempty(bytemuck::cast_slice(&tris), 32), ranges }
}

/// Storage bindings may not be empty.
fn nonempty(data: &[u8], min: usize) -> Vec<u8> {
    if data.is_empty() {
        vec![0; min]
    } else {
        data.to_vec()
    }
}

/// RGBA8 levels for a texture: level 0, then (with mips) the 2x2 box
/// filtered chain the wgpu backend builds.
pub fn texture_levels(width: u32, height: u32, rgba: &[u8], mips: bool) -> Vec<(u32, u32, Vec<u8>)> {
    let levels = if mips { 32 - width.max(height).max(1).leading_zeros() } else { 1 };
    let mut out = vec![(width, height, rgba.to_vec())];
    for _ in 1..levels {
        let (w, h, l) = out.last().unwrap();
        out.push(downsample(*w, *h, l));
    }
    out
}

/// One mip level down: 2x2 box filter on RGBA8 texels (edges repeat), as
/// the wgpu backend and the GS path build smooth-texture mips.
fn downsample(w: u32, h: u32, src: &[u8]) -> (u32, u32, Vec<u8>) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        for x in 0..nw {
            let mut acc = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let sx = (x * 2 + dx).min(w - 1);
                let sy = (y * 2 + dy).min(h - 1);
                let at = ((sy * w + sx) * 4) as usize;
                for (c, a) in acc.iter_mut().enumerate() {
                    *a += src[at + c] as u32;
                }
            }
            out.extend(acc.map(|a| ((a + 2) / 4) as u8));
        }
    }
    (nw, nh, out)
}

/// Whether every draw of `item` is one this crate draws exactly as the
/// wgpu backend does. Anything else (a program added to the wgpu backend
/// since: effect passes, ...) the renderer draws with wgpu, so a native
/// backend never drops what wgpu would draw.
pub fn supports(item: &Item) -> bool {
    match item {
        Item::Model(d) => supports_model(d),
        Item::Models(set) => set.draws.iter().all(supports_model),
        Item::Stage(_) => true,
        // Particles, decals, water (`prep_more`) and planar shadows
        // (`prep_shadows`): both recorders.
        Item::Fx(_) | Item::Shadows(_) => true,
        _ => false,
    }
}

/// Whether a model draw's program is one this crate draws.
pub fn supports_model(d: &ModelDraw) -> bool {
    !matches!(d.program, ModelProgram::Effect(_))
}

/// What the API modules share: options, motion history, which meshes and
/// textures exist (the modules hold the GPU objects).
#[derive(Default)]
pub struct Prep {
    pub smooth_textures: bool,
    pub pixel_shift: [f32; 2],
    pub jitter: [f32; 2],
    history: HashMap<PartKey, (Vec<Mat4>, Mat4)>,
    current: HashMap<PartKey, (Vec<Mat4>, Mat4)>,
    /// Stage meshes' group ranges (for checking draws against them).
    pub stage_ranges: HashMap<MeshKey, Vec<(u32, u32)>>,
    /// Model meshes' triangle counts: separate batches, continuous strip.
    pub model_tris: HashMap<MeshKey, (u32, u32)>,
    pub textures: HashMap<u64, [u32; 2]>,
    /// Parallax relief depth of native textures that carry a height in
    /// alpha (`sor_native::parallax`), by key; as the wgpu backend's.
    pub parallax: HashMap<u64, f32>,
    pub stats: Stats,
}

impl Prep {
    /// The renderer's rendered pixels per GS pixel (see
    /// `sor_native::backend::Backend::set_pixel_shift`).
    pub fn set_pixel_shift(&mut self, scale: [f32; 2]) {
        self.pixel_shift = scale.map(|s| if s > 0.0 { 0.5 / s } else { 0.0 });
    }

    pub fn end_frame(&mut self) {
        self.history = std::mem::take(&mut self.current);
    }

    fn sampler(&self, m: &Material, scene: bool) -> usize {
        if scene && self.smooth_textures && matches!(m.texture, Some(TexRef::Native(_))) {
            4 + m.repeat as usize
        } else {
            (m.filter == Filter::Linear) as usize + 2 * m.repeat as usize
        }
    }

    fn tex(&self, m: &Material) -> Result<(Tex, bool), &'static str> {
        match m.texture {
            None => Ok((Tex::Dummy, false)),
            Some(TexRef::Native(k)) if self.textures.contains_key(&k) => Ok((Tex::Native(k), true)),
            // GS-memory textures are resolved to native ones by the
            // renderer before items get here.
            _ => Err("texture not available"),
        }
    }

    fn depth_key(m: &Material, has_depth: bool) -> Option<(DepthTest, bool)> {
        has_depth.then_some((m.depth_test, m.depth_write))
    }

    /// The draws for `items`, in order, with what could not be drawn
    /// counted in `stats.skipped`.
    pub fn prepare(&mut self, t: &Target, items: &[&Item]) -> Vec<Rec> {
        let mut out = Vec::new();
        for item in items {
            self.stats.items += 1;
            match item {
                Item::Model(d) => self.model(d, t, &mut out),
                Item::Models(set) => {
                    for d in &set.draws {
                        self.model(d, t, &mut out);
                    }
                }
                Item::Stage(set) => {
                    for d in &set.draws {
                        self.stage(d, t, &mut out);
                    }
                }
                _ => skip(&mut self.stats, "item kind not drawn on the native backend yet"),
            }
        }
        out
    }

    fn model(&mut self, d: &ModelDraw, t: &Target, out: &mut Vec<Rec>) {
        let program = match d.program {
            ModelProgram::Base => 0,
            ModelProgram::NoReject => 1,
            ModelProgram::BackFace => 2,
            // model[3]/[4]: clipped per triangle, nine invocations each.
            ModelProgram::Clipped { back_face: false } => 5,
            ModelProgram::Clipped { back_face: true } => 6,
            ModelProgram::Unlit => 3,
            ModelProgram::World => 4,
            ModelProgram::LightMap => 7,
            ModelProgram::LightMapClipped => 8,
            ModelProgram::ScreenUv { lit: true, .. } => 9,
            ModelProgram::ScreenUv { lit: false, .. } => 10,
            ModelProgram::Mask { .. } => 11,
            ModelProgram::LightMapCull => 12,
            ModelProgram::Effect(_) => return skip(&mut self.stats, "model effect program (not native yet)"),
        };
        let Some(&(plain, cont)) = self.model_tris.get(&d.mesh) else {
            return skip(&mut self.stats, "mesh not uploaded");
        };
        let continuous = program >= 5;
        let tri_count = if continuous { cont } else { plain };
        let m = &d.material;
        let (tex, textured) = match self.tex(m) {
            Ok(x) => x,
            Err(why) => return skip(&mut self.stats, why),
        };
        let prev = self.history.get(&d.part);
        let params = ModelParams {
            wc: d.camera.wc,
            ws: d.camera.ws,
            lv: d.lights.lv,
            lc: d.lights.lc,
            offset_size: [d.camera.offset[0], d.camera.offset[1], t.gs_size[0], t.gs_size[1]],
            misc: [
                d.alpha as f32,
                depth_scale(t.zpsm),
                m.alpha_param(),
                // Colour scale of the FIX blend (the GS's Cs * FIX >> 7).
                match m.blend {
                    Blend::AddFix(fix) => fix as f32 / 128.0,
                    _ => 1.0,
                },
            ],
            flags: [program, textured as u32, m.tfx as u32, m.tcc as u32],
            prev_ws: prev.map_or(d.camera.ws, |p| p.1),
            jitter: [
                self.jitter[0] + self.pixel_shift[0],
                self.jitter[1] + self.pixel_shift[1],
                prev.is_some() as u32 as f32,
                0.0,
            ],
            fx: d.program.fx(),
        };
        let prev_joints = prev.map(|p| p.0.clone());
        self.stats.triangles += tri_count as u64;
        self.current.insert(d.part, (d.joints.clone(), d.camera.ws));
        out.push(Rec::Model {
            pipe: PipeKey { kind: Kind::Model, blend: pipe_blend(m.blend), depth: Self::depth_key(m, t.has_depth), rgb_only: m.alpha_fail },
            params,
            mesh: d.mesh,
            joints: d.joints.clone(),
            prev_joints,
            tex,
            sampler: self.sampler(m, true),
            continuous,
            vertices: tri_count * if continuous { 9 } else { 3 },
        });
    }

    fn stage(&mut self, d: &StageDraw, t: &Target, out: &mut Vec<Rec>) {
        let Some(ranges) = self.stage_ranges.get(&d.mesh) else {
            return skip(&mut self.stats, "stage mesh not uploaded");
        };
        if ranges.len() != d.groups.len() {
            return skip(&mut self.stats, "stage mesh groups differ from the draw's");
        }
        let prev = self.history.get(&d.part).map(|p| p.1);
        // All groups or none, as the wgpu backend does.
        let mut recs = Vec::new();
        for (m, &(first, count)) in d.groups.iter().zip(ranges) {
            if count == 0 {
                continue;
            }
            // A GS texture the renderer could not resolve: the GS drew
            // nothing with it this frame, so neither does the group.
            if matches!(m.texture, Some(TexRef::Gs { .. })) {
                skip(&mut self.stats, "stage group texture unused by the GS");
                continue;
            }
            let (tex, textured) = match self.tex(m) {
                Ok(x) => x,
                Err(why) => return skip(&mut self.stats, why),
            };
            let params = StageParams {
                wc: d.camera.wc,
                ws: d.camera.ws,
                lc: d.lights.lc,
                lv: d.lights.lv,
                offset_size: [d.camera.offset[0], d.camera.offset[1], t.gs_size[0], t.gs_size[1]],
                misc: [d.alpha as f32, depth_scale(t.zpsm), m.alpha_param(), d.camera.fog_scale],
                flags: [
                    stage_back_face(d.program) as u32 | (stage_lit(d.program) as u32) << 1 | (d.clip as u32) << 2,
                    textured as u32,
                    m.tfx as u32,
                    m.tcc as u32,
                ],
                fog: m.fog.map_or([0.0; 4], |c| [c[0] as f32, c[1] as f32, c[2] as f32, 1.0]),
                prev_ws: prev.unwrap_or(d.camera.ws),
                jitter: [
                    self.jitter[0] + self.pixel_shift[0],
                    self.jitter[1] + self.pixel_shift[1],
                    prev.is_some() as u32 as f32,
                    match m.texture {
                        Some(TexRef::Native(k)) => self.parallax.get(&k).copied().unwrap_or(0.0),
                        _ => 0.0,
                    },
                ],
            };
            recs.push(Rec::Stage {
                pipe: PipeKey { kind: Kind::Stage, blend: pipe_blend(m.blend), depth: Self::depth_key(m, t.has_depth), rgb_only: m.alpha_fail },
                params,
                mesh: d.mesh,
                first,
                count,
                per: if d.clip { 9 } else { 3 },
                tex,
                sampler: self.sampler(m, true),
            });
        }
        for r in &recs {
            if let Rec::Stage { count, .. } = r {
                self.stats.triangles += *count as u64;
            }
        }
        self.current.insert(d.part, (Vec::new(), d.camera.ws));
        out.extend(recs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_match_the_wgsl() {
        // Sizes the WGSL structs have (std140/430 layouts: all fields are
        // 16-byte vectors or matrices).
        assert_eq!(std::mem::size_of::<ModelParams>(), 4 * 64 + 3 * 16 + 64 + 16 + 16);
        assert_eq!(std::mem::size_of::<StageParams>(), 4 * 64 + 4 * 16 + 64 + 16);
        assert_eq!(std::mem::size_of::<GpuModelVertex>(), 48);
        assert_eq!(std::mem::size_of::<GpuStageVertex>(), 32);
    }

    #[test]
    fn stage_groups_start_on_16_bytes() {
        let mut mesh = StageMesh::default();
        for i in 0..12u16 {
            mesh.vertices.push(StageVertex { pos: [i as f32, 0.0, 0.0], uv: [0, 0], rgbf: [0; 4] });
        }
        mesh.groups = vec![5, 7];
        let d = stage_mesh_data(&mesh);
        // Group 0 closes triangles at 2, 3, 4; group 1 at 5..=11.
        assert_eq!(d.ranges, vec![(0, 3), (4, 7)]);
        let tris: &[u32] = bytemuck::cast_slice(&d.tris);
        assert_eq!(&tris[..3], &[2, 3, 4]);
        assert_eq!(&tris[4..11], &[5, 6, 7, 8, 9, 10, 11]);
    }
}
