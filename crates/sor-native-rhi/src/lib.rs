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

use sor_fast::HashMap;

use bytemuck::{Pod, Zeroable};
use sor_native::backend::band_clip;
use sor_native::items::*;
use sor_native::reference::{depth_scale, stage_back_face, stage_lit, stage_strip, strip_indices};

pub mod fs;
pub mod packtex;
pub mod indexed;
pub mod gs;
pub mod prep_more;
pub mod prep_shadows;
pub mod pipe_memo;
mod pipe_ahead;
pub mod rt_rr;
pub mod settle;
pub mod rt_vk;
pub mod vk;
#[cfg(windows)]
pub mod dx12;
#[cfg(windows)]
pub mod rt_dx12;

/// The shaders, shared with the wgpu backend.
pub const MODEL_WGSL: &str = include_str!("../../sor-native/src/backend/model.wgsl");
pub const STAGE_WGSL: &str = include_str!("../../sor-native/src/backend/stage.wgsl");
/// How much of the game's LightMap shine is left on a part drawn with
/// material shading, whose own highlights do most of its job.
const SHINE_OVER_MATERIAL: f32 = 0.35;

/// Per-pixel material shading for models (`fs_material`): appended to
/// [`MODEL_WGSL`], see [`model_material_wgsl`].
pub const MATERIAL_WGSL: &str = include_str!("../shaders/model_material.wgsl");

/// `model.wgsl` with the material fragment entry `fs_material` added.
pub fn model_material_wgsl() -> String {
    format!("{MODEL_WGSL}\n{MATERIAL_WGSL}")
}

/// `model.wgsl` as the persistent Vulkan path draws it (`vk.rs`,
/// `SOR_RHI_PERSIST`): the joint matrices sit at a dynamic offset in one
/// frame buffer, bound with a fixed range, so their counts come in the
/// parameters (`RhiModelParams::jcount`) in place of `arrayLength`. Same
/// results otherwise.
pub fn model_wgsl_rhi(src: &str) -> String {
    let s = src.replacen(
        "    fx: vec4<f32>,\n};",
        "    fx: vec4<f32>,\n    // Joint matrices bound (x) and last frame's (y), and where this\n    // instance's start in the joint arrays (z, w): the persistent path.\n    jcount: vec4<u32>,\n    // In-between frames blended on the GPU (z = 1): the joints at x and\n    // last frame's at y of the way from the previous tick's (in the\n    // `prev_joints` array) to the newest (`joints`). w = 1: the draw is\n    // indexed.\n    jmix: vec4<f32>,\n};",
        1,
    );
    let s = s.replace("arrayLength(&joints)", "P.jcount.x").replace("arrayLength(&prev_joints)", "P.jcount.y");
    // Instanced: the draw's parameters are an array, one per instance
    // (`instance_index`), carried to the fragment stage in `VOut.inst`.
    let s = s.replacen("@group(0) @binding(0) var<uniform> P: Params;", "@group(0) @binding(0) var<storage, read> PS: array<Params>;\nvar<private> PI: u32;", 1);
    let s = replace_ident_dot(&s, "P", "PS[PI]");
    let s = s
        .replacen("    @location(4) @interpolate(linear) nq: vec3<f32>,\n};", "    @location(4) @interpolate(linear) nq: vec3<f32>,\n    @location(5) @interpolate(flat) inst: u32,\n};", 1)
        .replacen("    o.nq = nw * q;\n    return o;", "    o.nq = nw * q;\n    o.inst = PI;\n    return o;", 1)
        .replacen("fn vs(@builtin(vertex_index) vi: u32) -> VOut {", "fn vs(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VOut {\n    PI = ii;", 1)
        .replace(
            "return joints[i];",
            "if (PS[PI].jmix.z > 0.5) {\n        let a = prev_joints[PS[PI].jcount.w + i];\n        return a + (joints[PS[PI].jcount.z + i] - a) * PS[PI].jmix.x;\n    }\n    return joints[PS[PI].jcount.z + i];",
        )
        .replace(
            "return prev_joints[i];",
            "if (PS[PI].jmix.z > 0.5) {\n        let a = prev_joints[PS[PI].jcount.w + i];\n        return a + (joints[PS[PI].jcount.z + i] - a) * PS[PI].jmix.y;\n    }\n    return prev_joints[PS[PI].jcount.w + i];",
        );
    let s = s.replacen("fn indexed() -> bool {\n    return false;", "fn indexed() -> bool {\n    return PS[PI].jmix.w > 0.5;", 1);
    // Every fragment entry reads its instance first.
    let mut out = String::with_capacity(s.len() + 256);
    let mut rest = s.as_str();
    while let Some(k) = rest.find("(i: VOut) -> ") {
        let Some(b) = rest[k..].find('{') else { break };
        let end = k + b + 1;
        out.push_str(&rest[..end]);
        out.push_str("\n    PI = i.inst;");
        rest = &rest[end..];
    }
    out.push_str(rest);
    debug_assert!(out.contains("jcount: vec4<u32>") && out.contains("inst: u32") && out.contains("PI = ii;") && out.contains("o.inst = PI;") && out.contains("jmix.w > 0.5") && !out.contains("arrayLength(&joints)"));
    out
}

/// `src` with every `name.` that starts an identifier (`P.x`, not `MP.x`)
/// written `with.`.
fn replace_ident_dot(src: &str, name: &str, with: &str) -> String {
    let pat = format!("{name}.");
    let mut out = String::with_capacity(src.len() + src.len() / 8);
    let b = src.as_bytes();
    let mut i = 0;
    while i < src.len() {
        if src[i..].starts_with(&pat) && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')) {
            out.push_str(with);
            out.push('.');
            i += pat.len();
        } else {
            let c = src[i..].chars().next().expect("in range");
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// [`ModelParams`] with the joint counts the persistent path's shader reads
/// (see [`model_wgsl_rhi`]).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct RhiModelParams {
    pub p: ModelParams,
    pub jcount: [u32; 4],
    /// See `jmix` in [`model_wgsl_rhi`]: zero but for GPU-blended joints
    /// and indexed draws.
    pub jmix: [f32; 4],
}

impl RhiModelParams {
    /// `jmix` for a record: blend at `t` (and `t - 1` for last frame's)
    /// when its joints are blended on the GPU; whether it is indexed.
    pub fn jmix(jlerp: Option<f32>, indexed: bool) -> [f32; 4] {
        let w = indexed as u32 as f32;
        match jlerp {
            Some(t) => [t, t - 1.0, 1.0, w],
            None => [0.0, 0.0, 0.0, w],
        }
    }
}

/// Per-pixel material shading for level geometry (`fs_material`):
/// appended to [`STAGE_WGSL`], see [`stage_material_wgsl`].
pub const STAGE_MATERIAL_WGSL: &str = include_str!("../shaders/stage_material.wgsl");

/// `stage.wgsl` with the material fragment entry `fs_material` added.
pub fn stage_material_wgsl() -> String {
    format!("{STAGE_WGSL}\n{STAGE_MATERIAL_WGSL}")
}

/// `model_material.wgsl`'s `MatParams` (group 2, binding 0).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub struct MaterialParams {
    /// xyz: camera position in world space.
    pub eye: [f32; 4],
    /// Specular, subsurface, normal and AO strength.
    pub tune: [f32; 4],
    /// x: eye and teeth gloss (1 on), y: skin sweat (0..1), z: blood on
    /// skin (0..1, the setting times how hurt this character is), w: strand
    /// hair shading (1 on).
    pub extra: [f32; 4],
}

/// Material shading settings (`SOR_MATERIALS`, see [`Materials::from_env`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Materials {
    pub on: bool,
    pub specular: f32,
    pub subsurface: f32,
    pub normal: f32,
    pub ao: f32,
    /// Eye and teeth gloss (F1 > Display > Eye and teeth gloss).
    pub eyes: bool,
    /// Skin sweat, 0..1 (F1 > Display > Skin sweat).
    pub sweat: f32,
    /// Blood on skin, 0..1 (F1 > Display > Blood on skin); per draw it is
    /// scaled by how hurt the character is (`Prep::blood`).
    pub blood: f32,
    /// Strand hair shading (F1 > Display > Strand hair): fine strands and
    /// two hair highlights along the strand direction sor-matgen stores in
    /// the normal map's alpha on hair texels.
    pub hair: bool,
}

impl Default for Materials {
    fn default() -> Self {
        Materials { on: false, specular: 1.0, subsurface: 1.0, normal: 1.0, ao: 1.0, eyes: false, sweat: 0.0, blood: 0.0, hair: false }
    }
}

impl Materials {
    /// `MaterialParams::extra` for these settings.
    pub fn extra(&self) -> [f32; 4] {
        [self.eyes as u32 as f32, self.sweat.clamp(0.0, 1.0), 0.0, self.hair as u32 as f32]
    }

    /// `SOR_MATERIALS=1` turns it on; `SOR_MATERIALS=spec,sss,normal,ao`
    /// (numbers, e.g. `1,1.5,1,1`) turns it on with those strengths;
    /// unset or `0` is off.
    pub fn from_env() -> Materials {
        Self::parse(sor_fast::env::var("SOR_MATERIALS").ok().as_deref())
    }

    pub fn parse(v: Option<&str>) -> Materials {
        let mut m = Materials::default();
        let Some(v) = v.map(str::trim).filter(|v| !v.is_empty() && *v != "0" && !v.eq_ignore_ascii_case("off")) else {
            return m;
        };
        m.on = true;
        let nums: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if nums.len() == 4 {
            [m.specular, m.subsurface, m.normal, m.ao] = [nums[0], nums[1], nums[2], nums[3]];
        }
        m
    }
}

/// A texture's material maps for `model_material.wgsl`: RGBA8 `normal`
/// (rgb; alpha: hair strand direction, 255 elsewhere) and `rmas` (roughness, metal, AO, subsurface), both at the normal
/// map's size. `maps` are (kind, width, height, RGBA8 texels as the pack
/// loader stores them: r in the low byte). `None` without a normal map.
pub fn material_layers(maps: &[(&str, u32, u32, &[u32])]) -> Option<(u32, u32, Vec<u8>, Vec<u8>)> {
    let &(_, w, h, nt) = maps.iter().find(|m| m.0 == "normal" && m.1 > 0 && m.2 > 0 && m.3.len() >= (m.1 * m.2) as usize)?;
    let n = (w * h) as usize;
    let normal: Vec<u8> = nt[..n].iter().flat_map(|&t| [t as u8, (t >> 8) as u8, (t >> 16) as u8, (t >> 24) as u8]).collect();
    // Each grey map resampled (nearest) to the normal map's size.
    let grey = |kind: &str, default: u8| -> Vec<u8> {
        match maps.iter().find(|m| m.0 == kind && m.1 > 0 && m.2 > 0 && m.3.len() >= (m.1 * m.2) as usize) {
            Some(&(_, mw, mh, mt)) => (0..n)
                .map(|i| {
                    let (x, y) = ((i as u32 % w) * mw / w, (i as u32 / w) * mh / h);
                    mt[(y * mw + x) as usize] as u8
                })
                .collect(),
            None => vec![default; n],
        }
    };
    let (r, m, a, s) = (grey("roughness", 160), grey("metal", 0), grey("ao", 255), grey("sss", 0));
    let rmas: Vec<u8> = (0..n).flat_map(|i| [r[i], m[i], a[i], rmas_sss(m[i], s[i])]).collect();
    Some((w, h, normal, rmas))
}

/// Subsurface byte above which, with metal byte 1 or 2, `model_material.wgsl`
/// reads an eye or teeth mark (its `m.a > 0.97`).
const MARK_SSS: u8 = 248;
/// Plain subsurface is kept at most this, well under the mark threshold:
/// texture compression moves a few bytes per 4x4 block, and full skin
/// (255) whose metal 0 came back as 1 or 2 drew as glossy eye blocks,
/// the dark specks on Octavianus' legs. `SOR_SSS_MARK_GAP=0` = old.
const PLAIN_SSS_MAX: u8 = 232;

/// The rmas layer's subsurface byte for a texel of metal byte `m`, subsurface `s`.
pub fn rmas_sss(m: u8, s: u8) -> u8 {
    static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let old = *OLD.get_or_init(|| std::env::var("SOR_SSS_MARK_GAP").is_ok_and(|v| v.trim() == "0"));
    if old || (s >= MARK_SSS && (1..=2).contains(&m)) {
        s
    } else {
        s.min(PLAIN_SSS_MAX)
    }
}

/// The camera position in world space: the point `Wc` maps to x = y = w =
/// 0 (rows 0, 1 and 3 of the world-to-clip matrix). `None` for an
/// orthographic camera.
pub fn eye_of(wc: &Mat4) -> Option<[f32; 3]> {
    // k_r = sum_c wc[c][r] * p_c + wc[3][r], for r in {0, 1, 3}.
    let row = |r: usize| [wc[0][r] as f64, wc[1][r] as f64, wc[2][r] as f64, wc[3][r] as f64];
    let (a, b, c) = (row(0), row(1), row(3));
    let det3 = |x: [f64; 3], y: [f64; 3], z: [f64; 3]| x[0] * (y[1] * z[2] - y[2] * z[1]) - x[1] * (y[0] * z[2] - y[2] * z[0]) + x[2] * (y[0] * z[1] - y[1] * z[0]);
    let m = [[a[0], a[1], a[2]], [b[0], b[1], b[2]], [c[0], c[1], c[2]]];
    let rhs = [-a[3], -b[3], -c[3]];
    let d = det3(m[0], m[1], m[2]);
    if d.abs() < 1e-12 {
        return None;
    }
    let col = |k: usize| -> f64 {
        let mut mm = m;
        for (r, row) in mm.iter_mut().enumerate() {
            row[k] = rhs[r];
        }
        det3(mm[0], mm[1], mm[2]) / d
    };
    Some([col(0) as f32, col(1) as f32, col(2) as f32])
}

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
        Blend::AlphaFix(_) => Blend::AlphaFix(0),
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
    /// Models only: per-pixel material shading (`fs_material`, a third
    /// descriptor set with the texture's maps).
    pub material: bool,
    /// Models and levels: a second colour target gets the motion vectors
    /// (`fs_mv`), for TAA, DLSS/FSR/XeSS and motion blur.
    pub motion: bool,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
        /// Shared with the motion history (one copy per part and frame).
        joints: Joints,
        /// Last frame's joints (the current ones when there is no history).
        prev_joints: Option<Joints>,
        /// An in-between frame blended on the GPU: `joints` are the newest
        /// tick's, `prev_joints` the tick before's, drawn this far between
        /// them (see [`Prep::set_motion_from`]).
        jlerp: Option<f32>,
        tex: Tex,
        sampler: usize,
        /// The clipping programs read the continuous strip.
        continuous: bool,
        vertices: u32,
        /// Drawn through the triangle list as an index buffer, `vertices`
        /// its indices ([`indexed`]).
        indexed: bool,
        /// With `pipe.material`: the texture whose maps to bind, and the
        /// material constants.
        material: Option<(u64, MaterialParams)>,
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
        /// With `pipe.material`: the texture whose maps to bind, and the
        /// material constants.
        material: Option<(u64, MaterialParams)>,
        /// Drawn through [`StageMeshData::indices`] ([`indexed`]; `per` 3).
        indexed: bool,
    },
}

/// Draw counts, as `sor_native::backend::Stats`.
#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub items: u64,
    pub triangles: u64,
    /// Of them, drawn through an index buffer ([`indexed`]).
    pub indexed: u64,
    /// Vertex shader runs of the draws that are not (models and levels).
    pub corners: u64,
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
    /// (`strip_indices_continuous`). `None`: the same list as `tris` (the
    /// two strips are built the same way now), so no second buffer.
    pub tris_cont: Option<Vec<u8>>,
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
    /// Meshlet bounds: per [`MESHLET_TRIS`] triangle slots, a bounding
    /// sphere (centre, radius; radius -1 for a cluster of padding only).
    pub clusters: Vec<u8>,
    /// The same spheres, for the CPU ([`indexed`]).
    pub spheres: Vec<[f32; 4]>,
    /// Three vertex numbers per triangle slot: the index buffer.
    pub indices: Vec<u8>,
}

/// [`model_mesh_data`] for the mesh sent under `key`, with each different
/// corner once (`sor_native::weld`) unless the mesh is made anew all the
/// time.
pub fn model_mesh_data_for(key: MeshKey, mesh: &ModelMesh) -> ModelMeshData {
    mesh_data(mesh, sor_native::weld::on() && !sor_native::weld::remade(key))
}

pub fn model_mesh_data(mesh: &ModelMesh) -> ModelMeshData {
    mesh_data(mesh, false)
}

fn mesh_data(mesh: &ModelMesh, weld: bool) -> ModelMeshData {
    // What `model.wgsl` reads of `h`: the weights and which way the corner
    // turns. The bit above says where a strip breaks, which `tris` holds.
    const H_BITS: u32 = 0x7ff;
    let mut tris: Vec<u32> = strip_indices(mesh).into_iter().flatten().collect();
    let welded;
    let mut vertices = &mesh.vertices;
    if weld {
        (welded, tris) = sor_native::weld::weld(&mesh.vertices, &tris, H_BITS);
        vertices = &welded;
    }
    let verts: Vec<GpuModelVertex> = vertices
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
    let tri_count = tris.len() as u32 / 3;
    ModelMeshData {
        verts: nonempty(bytemuck::cast_slice(&verts), 16),
        tris: nonempty(bytemuck::cast_slice(&tris), 16),
        tri_count,
        tris_cont: None,
        tri_count_cont: tri_count,
    }
}

/// A model mesh with the processor's part of its upload done, on any
/// thread ([`make_mesh`]): the backends' `upload_made_mesh` only copies it.
pub struct MadeMesh {
    data: ModelMeshData,
    boxes: indexed::JointBoxes,
}

/// For a detailed model's mesh read from a file (never cloth).
pub fn make_mesh(mesh: &ModelMesh) -> MadeMesh {
    MadeMesh { data: mesh_data(mesh, sor_native::weld::on()), boxes: indexed::JointBoxes::of(mesh) }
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
    let clusters = meshlet_spheres(&mesh.vertices.iter().map(|v| v.pos).collect::<Vec<_>>(), &tris);
    StageMeshData {
        verts: nonempty(bytemuck::cast_slice(&verts), 32),
        tris: nonempty(bytemuck::cast_slice(&tris), 32),
        ranges,
        clusters: nonempty(bytemuck::cast_slice(&clusters), 16),
        spheres: clusters,
        indices: nonempty(bytemuck::cast_slice(&indexed::stage_indices(&tris)), 16),
    }
}

/// Triangles per meshlet cluster (`shaders/meshlet_cull.wgsl`).
pub const MESHLET_TRIS: u32 = sor_native::items::MESHLET_TRIS;

/// The meshlet culling compute shader.
pub const MESHLET_CULL_WGSL: &str = include_str!("../shaders/meshlet_cull.wgsl");

/// A bounding sphere per [`MESHLET_TRIS`] entries of a strip triangle list
/// (each entry: the index of the triangle's last vertex; padding entries
/// below 2 are skipped). Centre: the middle of the box; radius: the
/// farthest vertex from it.
pub fn meshlet_spheres(pos: &[[f32; 3]], tris: &[u32]) -> Vec<[f32; 4]> {
    tris.chunks(MESHLET_TRIS as usize)
        .map(|c| {
            let corners = || c.iter().filter(|&&i| i >= 2 && (i as usize) < pos.len()).flat_map(|&i| (i - 2..=i).map(|j| pos[j as usize]));
            let mut lo = [f32::MAX; 3];
            let mut hi = [f32::MIN; 3];
            let mut any = false;
            for p in corners() {
                any = true;
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            if !any {
                return [0.0, 0.0, 0.0, -1.0];
            }
            let m = [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5);
            let r = corners().map(|p| ((p[0] - m[0]).powi(2) + (p[1] - m[1]).powi(2) + (p[2] - m[2]).powi(2)).sqrt()).fold(0.0f32, f32::max);
            // A little more, for rounding in the shader's test.
            [m[0], m[1], m[2], r * 1.001 + 1e-3]
        })
        .collect()
}

/// Storage bindings may not be empty.
fn nonempty(data: &[u8], min: usize) -> Vec<u8> {
    if data.is_empty() {
        vec![0; min]
    } else {
        data.to_vec()
    }
}

/// A pack texture or material layer with its CPU work done beforehand, on
/// any thread ([`prepare_rgba`]): its mip levels and texture-cache key.
/// The backends' `*_prepared` uploads then only copy it out.
pub struct PreparedRgba {
    pub width: u32,
    pub height: u32,
    pub mips: bool,
    pub layer: sor_texcomp::Layer,
    /// `sor_texcomp::key` when the texture can be compressed.
    pub key: Option<u64>,
    /// [`texture_levels`] of the texels.
    pub levels: Vec<(u32, u32, Vec<u8>)>,
}

/// Builds `rgba`'s levels (`mips`: the full chain) and cache key.
pub fn prepare_rgba(layer: sor_texcomp::Layer, width: u32, height: u32, rgba: &[u8], mips: bool) -> PreparedRgba {
    // Same key and levels as the plain uploads make (whole slice).
    let key = (sor_texcomp::eligible(width, height) && rgba.len() >= (width * height * 4) as usize).then(|| sor_texcomp::key(layer, width, height, rgba, mips));
    PreparedRgba { width, height, mips, layer, key, levels: texture_levels(width, height, rgba, mips) }
}

/// RGBA8 levels for a texture: level 0, then (with mips) the 2x2 box
/// filtered chain the wgpu backend builds.
pub fn texture_levels(width: u32, height: u32, rgba: &[u8], mips: bool) -> Vec<(u32, u32, Vec<u8>)> {
    let levels = if mips { 32 - width.max(height).max(1).leading_zeros() } else { 1 };
    let mut out = vec![(width, height, rgba.to_vec())];
    for _ in 1..levels {
        let (w, h, l) = out.last().unwrap();
        out.push(sor_native::mean4::down(*w, *h, l));
    }
    out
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

fn new_part_motion() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !matches!(std::env::var("SOR_NEW_PART_MOTION").as_deref(), Ok("0") | Ok("off")))
}

/// `inverse(ws) * prev` of a part that stands still: any other such part's
/// matrix times it is that part's last matrix, whatever space each is in.
/// In 64 bits: the matrices hold the depth scale, and the product must stay
/// exact to a fraction of a pixel.
fn back_step(ws: &Mat4, prev: &Mat4) -> Option<[[f64; 4]; 4]> {
    let mut a: [[f64; 8]; 4] = std::array::from_fn(|r| std::array::from_fn(|c| f64::from(if c < 4 { ws[r][c] } else { prev[r][c - 4] })));
    for c in 0..4 {
        let k = (c..4).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        a.swap(c, k);
        let p = a[c][c];
        if !p.is_finite() || p.abs() < 1e-12 {
            return None;
        }
        for v in &mut a[c] {
            *v /= p;
        }
        for r in 0..4 {
            if r != c {
                let f = a[r][c];
                let row = a[c];
                for (v, w) in a[r].iter_mut().zip(row) {
                    *v -= f * w;
                }
            }
        }
    }
    Some(std::array::from_fn(|r| std::array::from_fn(|c| a[r][c + 4])))
}

fn mul_wide(m: &Mat4, b: &[[f64; 4]; 4]) -> Mat4 {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| f64::from(m[r][k]) * b[k][c]).sum::<f64>() as f32))
}

/// What the API modules share: options, motion history, which meshes and
/// textures exist (the modules hold the GPU objects).
#[derive(Default)]
pub struct Prep {
    pub smooth_textures: bool,
    pub pixel_shift: [f32; 2],
    pub jitter: [f32; 2],
    history: HashMap<PartKey, (Joints, Mat4)>,
    current: HashMap<PartKey, (Joints, Mat4)>,
    /// Motion history as `sor_native::backend::Backend` keeps it: the
    /// history the last real frame drew against, the real frame's own
    /// matrices while an in-between frame is drawn, and the poses one tick
    /// back from the in-between frame's (`set_motion_prev`).
    before: HashMap<PartKey, (Joints, Mat4)>,
    replay_kept: Option<HashMap<PartKey, (Joints, Mat4)>>,
    replay_prev: Option<HashMap<PartKey, (Joints, Mat4)>>,
    /// Parts of the in-between frame being drawn whose joints the GPU
    /// blends, and how far ([`Self::set_motion_from`]).
    replay_lerp: HashMap<PartKey, f32>,
    /// The camera's step back to last frame, for parts with no last frame of
    /// their own ([`Self::prev_or_camera`]): `ws * back` is last frame's
    /// matrix of a part that stands still. Outer `None`: not looked for yet.
    camera_back: Option<Option<[[f64; 4]; 4]>>,
    /// The API module's shader can blend joints (the persistent Vulkan
    /// path; see [`Self::gpu_joint_lerp`]).
    pub joint_lerp: bool,
    /// The encode being prepared writes motion vectors (its target has a
    /// motion attachment).
    pub motion: bool,
    /// Whether the level is lit by the ray tracer's real lights, as it was
    /// when this encode was handed to another thread (`None`: ask now).
    pub relit: Option<bool>,
    /// Stage meshes' group ranges (for checking draws against them).
    pub stage_ranges: HashMap<MeshKey, Vec<(u32, u32)>>,
    /// Model meshes' triangle counts: separate batches, continuous strip.
    pub model_tris: HashMap<MeshKey, (u32, u32)>,
    /// The API module draws indexed records (the persistent path), and what
    /// it takes to know which draws can be ([`indexed`]).
    pub indexed: bool,
    pub model_boxes: HashMap<MeshKey, indexed::JointBoxes>,
    /// This picture's poses, by [`Joints::id`].
    pub pose_bounds: HashMap<usize, indexed::PoseBounds>,
    pub stage_spheres: HashMap<MeshKey, Vec<[f32; 4]>>,
    pub textures: HashMap<u64, [u32; 2]>,
    /// Parallax relief depth of native textures that carry a height in
    /// alpha (`sor_native::parallax`), by key; as the wgpu backend's.
    pub parallax: HashMap<u64, f32>,
    /// Textures that are natural ground (`sor_native::seams::GROUNDS` row),
    /// by the key they are drawn with; empty while its joins are left alone.
    pub grounds: HashMap<u64, u8>,
    /// The modern sky's clouds by texture key, with what its shader takes as
    /// `lc` and `lv` ([`sor_native::sky::params`]).
    pub skies: HashMap<u64, (Mat4, Mat4)>,
    /// Painted skies whose land is laid over the modern sky, by the key
    /// they are drawn with: only that part of them shows
    /// ([`sor_native::sky::land`]).
    pub lands: HashMap<u64, Mat4>,
    /// Material shading (off: every draw exactly as before).
    pub materials: Materials,
    /// The draws the path tracer will draw its own light over: they take the
    /// plain texture (their depth and motion still count), no material
    /// shading or parallax search. Empty without path tracing.
    pub covered: sor_native::rt::game::Covered,
    /// Nobody sees what the next `encode` draws (a game frame kept only for
    /// the pictures between): what it uploads and remembers for the frames
    /// to come is done as always, the draws themselves are left out.
    pub unseen: bool,
    /// Textures (native keys) whose material maps the backend holds.
    pub material_maps: sor_fast::HashSet<u64>,
    /// How hurt each character is, by model instance (`NativeFrame::blood`),
    /// for blood on skin.
    pub blood: HashMap<u32, f32>,
    /// The part last drawn with material shading (instance, part, mesh):
    /// its LightMap shine pass follows it (`SHINE_OVER_MATERIAL`).
    shone: Option<(u32, u32, sor_native::items::MeshKey)>,
    /// Blood splats on the ground (F1 > Display > World > Blood look):
    /// realistic draws them as projected wet-to-dry decals
    /// (`prep_more::BloodDecals`), else the game's way.
    pub blood_decals: crate::prep_more::BloodDecals,
    pub stats: Stats,
}

/// `SOR_RHI_COVERED=2`, for timing only: covered draws are not drawn at all,
/// to see what their depth and motion cost (both are then missing where the
/// path tracer paints: fog, particles and the upscaler go wrong).
fn covered_left_out() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RHI_COVERED").is_ok_and(|v| v.trim() == "2"))
}

impl Prep {
    /// Whether nothing of this draw's colour is seen (`covered`).
    fn covers(&self, part: PartKey, mesh: MeshKey, group: u32, m: &Material) -> bool {
        m.blend == Blend::Opaque && !m.alpha_fail && self.covered.contains(&(part, mesh, group))
    }

    fn relit_now(&self) -> bool {
        self.relit.unwrap_or_else(sor_native::rt::relight::active)
    }

    /// The renderer's rendered pixels per GS pixel (see
    /// `sor_native::backend::Backend::set_pixel_shift`).
    pub fn set_pixel_shift(&mut self, scale: [f32; 2]) {
        self.pixel_shift = scale.map(|s| if s > 0.0 { 0.5 / s } else { 0.0 });
    }

    /// A model mesh was uploaded under `key`.
    pub fn note_model(&mut self, key: MeshKey, mesh: &ModelMesh, d: &ModelMeshData) {
        self.model_tris.insert(key, (d.tri_count, d.tri_count_cont));
        if self.indexed && indexed::on() {
            self.model_boxes.insert(key, indexed::JointBoxes::of(mesh));
        }
    }

    /// As [`Self::note_model`], for a mesh made ready beforehand.
    pub fn note_made(&mut self, key: MeshKey, m: &MadeMesh) {
        self.model_tris.insert(key, (m.data.tri_count, m.data.tri_count_cont));
        if self.indexed && indexed::on() {
            self.model_boxes.insert(key, m.boxes.clone());
        }
    }

    /// A level mesh was uploaded under `key`.
    pub fn note_stage(&mut self, key: MeshKey, d: StageMeshData) {
        self.stage_ranges.insert(key, d.ranges);
        self.stage_spheres.insert(key, d.spheres);
    }

    /// The mesh under `key` is gone.
    pub fn forget_mesh(&mut self, key: &MeshKey) {
        self.model_tris.remove(key);
        self.model_boxes.remove(key);
        self.stage_ranges.remove(key);
        self.stage_spheres.remove(key);
    }

    /// Starts a frame: the scene jitter (GS pixels) and whether the camera
    /// cut, which drops motion history (as the wgpu backend's).
    pub fn begin_frame(&mut self, jitter: [f32; 2], camera_cut: bool) {
        self.jitter = jitter;
        self.camera_back = None;
        self.pose_bounds.clear();
        if camera_cut {
            self.history.clear();
        }
    }

    /// The pose `part` had one tick before the in-between frame being
    /// drawn (see [`Self::replay_begin`]).
    pub fn set_motion_prev(&mut self, part: PartKey, joints: impl Into<Joints>, ws: Mat4) {
        if let Some(m) = self.replay_prev.as_mut() {
            m.insert(part, (joints.into(), ws));
        }
    }

    pub fn end_frame(&mut self) {
        if self.replay_kept.is_some() {
            // An in-between frame: the history stays the real frame's.
            self.current.clear();
        } else {
            self.before = std::mem::replace(&mut self.history, std::mem::take(&mut self.current));
        }
    }

    /// An in-between frame starts: its motion vectors point one tick back
    /// from the pose drawn (`set_motion_prev`), as the wgpu backend's.
    pub fn replay_begin(&mut self) {
        self.replay_prev = Some(HashMap::new());
        self.replay_lerp.clear();
        self.camera_back = None;
        if self.replay_kept.is_none() {
            self.replay_kept = Some(std::mem::replace(&mut self.history, self.before.clone()));
        }
    }

    /// The in-between frame ended: the real frame's matrices are the
    /// history again.
    pub fn replay_end(&mut self) {
        self.replay_prev = None;
        self.replay_lerp.clear();
        self.camera_back = None;
        if let Some(h) = self.replay_kept.take() {
            self.history = h;
            self.current.clear();
        }
    }

    /// Whether in-between frames may hand over the two ticks' joints for
    /// the GPU to blend ([`Self::set_motion_from`]) instead of blended
    /// ones: the persistent Vulkan path, unless `SOR_GPU_JOINT_LERP=0`.
    pub fn gpu_joint_lerp(&self) -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        // Off by default until checked with TAA and on the PC: SOR_GPU_JOINT_LERP=1.
        self.joint_lerp && *ON.get_or_init(|| matches!(std::env::var("SOR_GPU_JOINT_LERP").as_deref(), Ok("1") | Ok("on")))
    }

    /// In-between frame, GPU blending: `part` comes with the newest tick's
    /// joints; `prev` are the tick before's (same count), drawn `t` of
    /// the way between them, and `ws` is its matrix one tick before the
    /// moment drawn (as [`Self::set_motion_prev`] takes it).
    pub fn set_motion_from(&mut self, part: PartKey, prev: Joints, ws: Mat4, t: f32) {
        if let Some(m) = self.replay_prev.as_mut() {
            m.insert(part, (prev, ws));
            self.replay_lerp.insert(part, t);
        }
    }

    fn prev_of(&self, part: &PartKey) -> Option<&(Joints, Mat4)> {
        self.replay_prev.as_ref().unwrap_or(&self.history).get(part)
    }

    /// Last frame's joints and matrix of a part, for its motion vectors. A
    /// part that was not drawn last frame (it just came into view) is taken
    /// to have stood still while the camera moved: with no motion at all it
    /// smeared for a frame, and a ray traced picture looked its light up in
    /// the wrong place. SOR_NEW_PART_MOTION=0 = that.
    fn prev_or_camera(&self, part: &PartKey, joints: &Joints, ws: &Mat4) -> Option<(Joints, Mat4)> {
        if let Some((j, w)) = self.prev_of(part) {
            return Some((j.clone(), *w));
        }
        let back = self.camera_back.flatten()?;
        Some((joints.clone(), mul_wide(ws, &back)))
    }

    /// Finds [`Self::camera_back`] from the first part of `items` that was
    /// drawn last frame too, once a frame.
    fn find_camera_back(&mut self, items: &[&Item]) {
        // In-between frames are given every part's last place (`replay`).
        if !self.motion || self.replay_prev.is_some() || self.camera_back.is_some() || !new_part_motion() {
            return;
        }
        let known = |part: &PartKey, ws: &Mat4| self.prev_of(part).map(|p| (*ws, p.1));
        // Levels first: they never move. People's matrices are the camera's
        // alone too, their own move is in their joints.
        let stage = items.iter().filter_map(|i| if let Item::Stage(s) = i { Some(&s.draws) } else { None }).flatten().find_map(|d| known(&d.part, &d.camera.ws));
        let found = stage.or_else(|| {
            items.iter().find_map(|i| match i {
                Item::Model(d) => known(&d.part, &d.camera.ws),
                Item::Models(s) => s.draws.iter().find_map(|d| known(&d.part, &d.camera.ws)),
                _ => None,
            })
        });
        if let Some((ws, prev)) = found {
            self.camera_back = Some(back_step(&ws, &prev));
        }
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
        self.find_camera_back(items);
        for item in items {
            self.stats.items += 1;
            match item {
                Item::Model(d) => self.scene_model(d, t, &mut out),
                Item::Models(set) => {
                    for d in &set.draws {
                        self.scene_model(d, t, &mut out);
                    }
                }
                Item::Stage(set) => {
                    for d in &set.draws {
                        let at = out.len();
                        self.stage(d, t, &mut out);
                        self.index_stage(&mut out, at);
                    }
                }
                _ => skip(&mut self.stats, "item kind not drawn on the native backend yet"),
            }
        }
        for r in &out {
            self.stats.corners += match r {
                Rec::Model { vertices, indexed: false, .. } => u64::from(*vertices),
                Rec::Stage { count, per, indexed: false, .. } => u64::from(count * per),
                _ => 0,
            };
        }
        out
    }

    /// [`Self::model`] for the picture (shadow maps draw theirs per corner).
    fn scene_model(&mut self, d: &ModelDraw, t: &Target, out: &mut Vec<Rec>) {
        let at = out.len();
        self.model(d, t, out);
        if let Some(r) = out.get_mut(at) {
            self.index_model(r);
        }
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
        // Only for motion vectors (and the poses blended on the GPU): a
        // target without them has every vertex worked out once, not twice.
        let blend = self.replay_lerp.get(&d.part).copied();
        let prev = if self.motion || blend.is_some() { self.prev_or_camera(&d.part, &d.joints, &d.camera.ws) } else { None };
        let mut params = ModelParams {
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
                    Blend::AddFix(fix) | Blend::AlphaFix(fix) => fix as f32 / 128.0,
                    _ => 1.0,
                },
            ],
            flags: [program, textured as u32, m.tfx as u32, m.tcc as u32],
            prev_ws: prev.as_ref().map_or(d.camera.ws, |p| p.1),
            jitter: [
                self.jitter[0] + self.pixel_shift[0],
                self.jitter[1] + self.pixel_shift[1],
                prev.is_some() as u32 as f32,
                0.0,
            ],
            fx: d.program.fx(),
        };
        let prev_joints = prev.map(|p| p.0);
        // Material shading: lit programs, MODULATE with a texture that has
        // maps, a perspective camera.
        let material = match tex {
            Tex::Native(k)
                if self.materials.on
                    && !self.covers(d.part, d.mesh, 0, m)
                    && matches!(program, 0 | 1 | 2 | 5 | 6)
                    && m.tfx == TexFunc::Modulate
                    && self.material_maps.contains(&k) =>
            {
                eye_of(&d.camera.wc).map(|e| {
                    let mt = &self.materials;
                    let mut extra = mt.extra();
                    if mt.blood > 0.0 {
                        extra[2] = mt.blood.min(1.0) * self.blood.get(&d.part.instance).copied().unwrap_or(0.0);
                    }
                    (k, MaterialParams { eye: [e[0], e[1], e[2], 1.0], tune: [mt.specular, mt.subsurface, mt.normal, mt.ao], extra })
                })
            }
            _ => None,
        };
        // The LightMap pass (the PS2's metal shine, bit 7 of the part) over
        // a part whose material already has highlights of its own: whole
        // plates went flat white on top of them.
        if material.is_some() {
            self.shone = Some((d.part.instance, d.part.part & !0xc0, d.mesh));
        } else if matches!(program, 7 | 8) && self.shone == Some((d.part.instance, d.part.part & !0xc0, d.mesh)) {
            if let Some(e) = eye_of(&d.camera.wc) {
                params.misc[3] *= SHINE_OVER_MATERIAL;
                params.fx = [e[0], e[1], e[2], 1.0];
            }
        }
        if material.is_some() {
            *self.stats.skipped.entry("material shading (drawn)").or_default() += 1;
        }
        self.stats.triangles += tri_count as u64;
        let jlerp = blend.filter(|_| prev_joints.as_ref().is_some_and(|p| p.len() == d.joints.len()));
        let joints = d.joints.clone();
        self.current.insert(d.part, (joints.clone(), d.camera.ws));
        if covered_left_out() && self.covers(d.part, d.mesh, 0, m) {
            return;
        }
        out.push(Rec::Model {
            pipe: PipeKey {
                kind: Kind::Model,
                blend: pipe_blend(m.blend),
                depth: Self::depth_key(m, t.has_depth),
                rgb_only: m.alpha_fail,
                material: material.is_some(),
                motion: self.motion,
            },
            params,
            mesh: d.mesh,
            joints,
            prev_joints,
            jlerp,
            tex,
            sampler: self.sampler(m, true),
            continuous,
            // As `model.wgsl` counts: only the clipping programs take nine
            // runs a triangle.
            vertices: tri_count * if matches!(program, 5 | 6 | 8) { 9 } else { 3 },
            indexed: false,
            material,
        });
    }

    /// `flags.x` of a natural ground texture (`sor_native::seams`).
    fn ground_flags(&self, m: &Material, overlay: bool) -> u32 {
        let Some(TexRef::Native(k)) = m.texture else { return 0 };
        let Some(&g) = self.grounds.get(&k).filter(|_| m.repeat && m.tfx == TexFunc::Modulate) else { return 0 };
        sor_native::seams::GROUNDS[g as usize].packed() | if overlay { sor_native::seams::OVERLAY } else { 0 }
    }

    fn stage(&mut self, d: &StageDraw, t: &Target, out: &mut Vec<Rec>) {
        let overlay = sor_native::seams::is_overlay(d.mesh);
        // Relief pieces and ground overlays some way off are all small triangles: nothing to
        // cut at the screen's border, a sixth of the vertex work.
        let band = band_clip(t.gs_size) && !((sor_native::relief::is_relief(d.mesh) || overlay) && !d.clip);
        let Some(ranges) = self.stage_ranges.get(&d.mesh) else {
            return skip(&mut self.stats, "stage mesh not uploaded");
        };
        if ranges.len() != d.groups.len() {
            return skip(&mut self.stats, "stage mesh groups differ from the draw's");
        }
        let prev = if self.motion { self.prev_or_camera(&d.part, &Joints::none(), &d.camera.ws).map(|p| p.1) } else { None };
        // All groups or none, as the wgpu backend does.
        let mut recs = Vec::new();
        for (g, (m, &(first, count))) in d.groups.iter().zip(ranges).enumerate() {
            if count == 0 {
                continue;
            }
            let covers = self.covers(d.part, d.mesh, g as u32, m);
            if covers && covered_left_out() {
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
            let sky = if let Tex::Native(k) = tex { self.skies.get(&k) } else { None };
            let land = if let Tex::Native(k) = tex { self.lands.get(&k).filter(|_| m.blend == Blend::Alpha) } else { None };
            let params = StageParams {
                wc: d.camera.wc,
                ws: d.camera.ws,
                lc: sky.map(|s| s.0).or(land.copied()).unwrap_or(d.lights.lc),
                lv: sky.map_or(d.lights.lv, |s| s.1),
                offset_size: [d.camera.offset[0], d.camera.offset[1], t.gs_size[0], t.gs_size[1]],
                misc: [d.alpha as f32, depth_scale(t.zpsm), m.alpha_param(), d.camera.fog_scale],
                flags: [
                    stage_back_face(d.program) as u32 | ((stage_lit(d.program) && sky.is_none() && land.is_none()) as u32) << 1 | (sky.is_some() as u32) << 12 | (land.is_some() as u32) << 13 | (d.clip as u32) << 2 | sor_native::items::stage_light_tag_bit() | (band as u32) << 4 | (sor_native::reference::stage_mirror(d.program) as u32) << 5 | (self.relit_now() as u32) << 6 | self.ground_flags(m, overlay),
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
                        // Below 0: opaque all the same, no relief searched.
                        Some(TexRef::Native(k)) => self.parallax.get(&k).map_or(0.0, |&d| if covers { -d } else { d }),
                        _ => 0.0,
                    },
                ],
            };
            // Material shading: textured MODULATE groups whose texture has
            // maps (the eye comes from the clip matrix in the shader).
            let material = match tex {
                Tex::Native(k) if self.materials.on && !covers && textured && m.tfx == TexFunc::Modulate && self.material_maps.contains(&k) => {
                    let mt = &self.materials;
                    // Lit by real lights: the maps are shaded by those (the
                    // guessed key light follows the camera).
                    let tune = if self.relit_now() { [0.0; 4] } else { [mt.specular, mt.subsurface, mt.normal, mt.ao] };
                    Some((k, MaterialParams { eye: [0.0; 4], tune, extra: mt.extra() }))
                }
                _ => None,
            };
            if material.is_some() {
                *self.stats.skipped.entry("level material shading (drawn)").or_default() += 1;
            }
            recs.push(Rec::Stage {
                pipe: PipeKey {
                    kind: Kind::Stage,
                    blend: pipe_blend(m.blend),
                    depth: Self::depth_key(m, t.has_depth),
                    rgb_only: m.alpha_fail,
                    material: material.is_some(),
                    motion: self.motion,
                },
                params,
                mesh: d.mesh,
                first,
                count,
                per: if d.clip || band { sor_native::backend::CLIP_PER } else { 3 },
                tex,
                sampler: self.sampler(m, true),
                material,
                indexed: false,
            });
        }
        for r in &recs {
            if let Rec::Stage { count, .. } = r {
                self.stats.triangles += *count as u64;
            }
        }
        self.current.insert(d.part, (Joints::none(), d.camera.ws));
        out.extend(recs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_part_looks_back_with_the_camera() {
        use sor_native::interp::{apply, look_at, mul};
        let view = |x: f32| look_at(&sor_native::interp::View { pos: [x, 150.0, -400.0], target: [40.0, 100.0, 0.0], up: [0.0, 1.0, 0.0] }).unwrap();
        // The game's screen matrix: 512x448 about 2048, a large depth scale.
        let p: Mat4 = [[600.0, 0.0, 0.0, 0.0], [0.0, 500.0, 0.0, 0.0], [2048.0, 2048.0, -1.6e7, 1.0], [0.0, 0.0, 3.3e8, 0.0]];
        let (cur, prev) = (mul(&view(0.0), &p), mul(&view(25.0), &p));
        let back = back_step(&cur, &prev).unwrap();
        // Another part, with a place and turn of its own.
        let own: Mat4 = [[0.0, 0.0, 2.0, 0.0], [0.0, 2.0, 0.0, 0.0], [-2.0, 0.0, 0.0, 0.0], [90.0, 10.0, 300.0, 1.0]];
        let (got, want) = (mul_wide(&mul(&own, &cur), &back), mul(&own, &prev));
        for q in [[0.0, 0.0, 0.0], [30.0, 80.0, -20.0]] {
            let (a, b) = (apply(q, &got), apply(q, &want));
            for k in 0..2 {
                assert!((a[k] / a[3] - b[k] / b[3]).abs() < 0.02, "{a:?} {b:?}");
            }
        }
        assert!(back_step(&[[0.0; 4]; 4], &prev).is_none());
    }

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
    fn eye_is_the_projection_centre() {
        // A camera at (10, 20, 30) looking down -z: clip = P * (p - eye).
        let e = [10.0f32, 20.0, 30.0];
        // Column-major: x' = x - ex, y' = y - ey, w' = -(z - ez).
        let wc: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.5, -1.0], [-e[0], -e[1], 1.0, e[2]]];
        let got = eye_of(&wc).unwrap();
        for i in 0..3 {
            assert!((got[i] - e[i]).abs() < 1e-4, "{got:?}");
        }
        // Orthographic: no eye.
        let ortho: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        assert!(eye_of(&ortho).is_none());
    }

    #[test]
    fn material_layers_pack_and_resample() {
        // 2x2; the last texel is hair (strand direction in alpha).
        let normal = [0xffff_8080u32, 0xffff_8080, 0xffff_8080, 0x40ff_8080];
        let rough = [0x40u32]; // 1x1
        let sss = [0x10u32, 0x20, 0x30, 0x40];
        let maps: Vec<(&str, u32, u32, &[u32])> = vec![("normal", 2, 2, &normal), ("roughness", 1, 1, &rough), ("sss", 2, 2, &sss)];
        let (w, h, n, rmas) = material_layers(&maps).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(&n[..4], &[0x80, 0x80, 0xff, 255]);
        assert_eq!(&n[12..], &[0x80, 0x80, 0xff, 0x40]);
        // roughness everywhere 0x40, metal 0, AO 255, sss per texel.
        assert_eq!(&rmas[..8], &[0x40, 0, 255, 0x10, 0x40, 0, 255, 0x20]);
        assert!(material_layers(&[("roughness", 1, 1, &rough)]).is_none());
    }

    #[test]
    fn plain_skin_stays_clear_of_eye_marks() {
        // Full skin with metal 0, 1 (a mark) and 3: only the mark keeps 255.
        let normal = [0xffff_8080u32; 3];
        let metal = [0u32, 1, 3];
        let sss = [255u32, 255, 255];
        let maps: Vec<(&str, u32, u32, &[u32])> = vec![("normal", 3, 1, &normal), ("metal", 3, 1, &metal), ("sss", 3, 1, &sss)];
        let (_, _, _, rmas) = material_layers(&maps).unwrap();
        assert_eq!([rmas[3], rmas[7], rmas[11]], [PLAIN_SSS_MAX, 255, PLAIN_SSS_MAX]);
        assert!(PLAIN_SSS_MAX + 12 < MARK_SSS);
    }

    #[test]
    fn materials_env() {
        assert!(!Materials::parse(None).on);
        assert!(!Materials::parse(Some("0")).on);
        assert!(Materials::parse(Some("1")).on);
        let m = Materials::parse(Some("2,1.5,1,0.5"));
        assert!(m.on && m.specular == 2.0 && m.subsurface == 1.5 && m.ao == 0.5);
    }

    #[test]
    fn material_shader_parses() {
        let src = model_material_wgsl();
        let module = naga::front::wgsl::parse_str(&src).expect("model + material WGSL");
        assert!(module.entry_points.iter().any(|e| e.name == "fs_material"));
        let src = stage_material_wgsl();
        let module = naga::front::wgsl::parse_str(&src).expect("stage + material WGSL");
        assert!(module.entry_points.iter().any(|e| e.name == "fs_material"));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&module).expect("stage material validates");
        assert!(module.entry_points.iter().any(|e| e.name == "fs"));
        let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
            .validate(&module)
            .expect("valid");
        let _ = info;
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

#[cfg(test)]
mod made_mesh_tests {
    use super::*;
    use sor_native::items::ModelVertex;

    /// [`ModelMeshData::tris_cont`] is `None`, and `upload_made_mesh` leaves the second index buffer out: only right
    /// while both strips are the same list.
    #[test]
    fn both_strips_are_one_list() {
        for n in [0usize, 1, 2, 3, 24, 100] {
            let vertices = (0..n).map(|i| ModelVertex { h: if i % 7 == 3 { 1 << 11 } else { 0 }, ..Default::default() }).collect();
            let m = ModelMesh { vertices, batches: vec![n as u32], ..Default::default() };
            assert_eq!(strip_indices(&m), sor_native::reference::strip_indices_continuous(&m), "{n} vertices");
        }
    }
}

#[cfg(test)]
mod meshlet_tests {
    use super::*;

    #[test]
    fn spheres_hold_every_corner_and_skip_padding() {
        let pos: Vec<[f32; 3]> = (0..200).map(|i| [i as f32, (i * 7 % 13) as f32, -(i as f32) * 0.5]).collect();
        let mut tris: Vec<u32> = (2..150).collect();
        tris.extend([0, 0, 0, 0]);
        let sp = meshlet_spheres(&pos, &tris);
        assert_eq!(sp.len(), tris.len().div_ceil(MESHLET_TRIS as usize));
        for (ci, c) in tris.chunks(MESHLET_TRIS as usize).enumerate() {
            let s = sp[ci];
            for &i in c.iter().filter(|&&i| i >= 2) {
                for j in i - 2..=i {
                    let p = pos[j as usize];
                    let d = ((p[0] - s[0]).powi(2) + (p[1] - s[1]).powi(2) + (p[2] - s[2]).powi(2)).sqrt();
                    assert!(d <= s[3], "cluster {ci} vertex {j}");
                }
            }
        }
        // A cluster of padding only draws nothing.
        assert_eq!(meshlet_spheres(&pos, &[0, 0, 1])[0][3], -1.0);
    }
}

/// (ns, count) spent making the native renderer's own DX12 pipelines.
pub fn dx12_pipelines_made() -> (u64, u64) {
    #[cfg(windows)]
    return rhi_dx12::pso_cache::made();
    #[cfg(not(windows))]
    (0, 0)
}

#[cfg(test)]
mod weld_tests {
    use super::*;
    use sor_native::items::ModelVertex;

    #[test]
    fn a_welded_mesh_draws_the_same_corners() {
        // Three corners per triangle, as the detailed models have them.
        let vertices: Vec<ModelVertex> = (0..300u32)
            .map(|i| ModelVertex { pos: [(i * 7 % 40) as f32, 0.0, 1.0], uv: [(i * 7 % 40) as u16, 3], h: 31 | (i & 1) << 10 | if i % 3 < 2 { 0x800 } else { 0 }, ..Default::default() })
            .collect();
        let m = ModelMesh { vertices, batches: vec![300] };
        let (a, b) = (mesh_data(&m, false), mesh_data(&m, true));
        assert_eq!((a.tri_count, a.tri_count_cont), (b.tri_count, b.tri_count_cont));
        assert!(b.verts.len() * 3 < a.verts.len());
        let corners = |d: &ModelMeshData| -> Vec<Vec<u32>> {
            let v: &[[u32; 12]] = bytemuck::cast_slice(&d.verts);
            let t: &[u32] = bytemuck::cast_slice(&d.tris);
            t[..d.tri_count as usize * 3].iter().map(|&i| v[i as usize].iter().enumerate().map(|(k, w)| if k == 9 { w & 0x7ff } else { *w }).collect()).collect()
        };
        assert_eq!(corners(&a), corners(&b));
    }

    /// `cargo test --release -p sor-native-rhi weld_bench -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn weld_bench() {
        // A wave of fighters: 43 meshes, 367,000 corners, one in four new.
        let meshes: Vec<ModelMesh> = (0..43u32)
            .map(|k| {
                let vertices = (0..8535u32)
                    .map(|i| ModelVertex { pos: [((i / 3 / 2 + i % 3 * 17) % 2100) as f32, k as f32, 0.5], h: if i % 3 < 2 { 0x800 } else { 0 }, ..Default::default() })
                    .collect();
                ModelMesh { vertices, batches: vec![] }
            })
            .collect();
        for _ in 0..4 {
            for w in [false, true] {
                let t = std::time::Instant::now();
                let b: usize = meshes.iter().map(|m| mesh_data(m, w).verts.len()).sum();
                println!("weld {w}: {:?}, {} KB", t.elapsed(), b / 1024);
            }
        }
    }
}
