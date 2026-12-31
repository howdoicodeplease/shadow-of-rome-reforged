//! Direct3D 12: native scene items recorded with `rhi-dx12` and executed
//! on the queue wgpu shares with us.
//!
//! wgpu-hal gives no access to its D3D12 command list, so a hand-over is a
//! queue boundary: the integration submits wgpu's work so far, then
//! [`Dx12Native::encode`] executes its own list on the same queue
//! (`ExecuteCommandLists` runs lists in submission order). wgpu leaves the
//! colour target in `RENDER_TARGET` and depth in a state with
//! `DEPTH_WRITE` after the integration's empty pass; this module draws in
//! those states and changes neither.

use sor_fast::HashMap;
use std::sync::Arc;

use rhi_dx12::cmd::{Frames, Targets, Use};
use rhi_dx12::pipeline::{Binding, DescriptorPool, DescriptorSet, Kind as BindKind, Pipeline, SetLayout};
use rhi_dx12::resource::{Buffer, BufferUsage, Extent, Image, ImageUsage, MemoryLocation, Sampler};
use rhi_dx12::shader::{Shader, Stage};
use rhi_dx12::windows::core::Interface;
use rhi_dx12::windows::Win32::Foundation::HANDLE;
use rhi_dx12::windows::Win32::Graphics::Direct3D12::*;
use rhi_dx12::windows::Win32::Graphics::Dxgi::Common::*;
use rhi_dx12::Context;
use sor_native::items::{Blend, DepthTest, Item, MeshKey, ModelMesh, StageMesh};

mod fs;
mod fx;
mod gs;
mod shadow;

use crate::{sampler_descs, texture_levels, Kind, PipeKey, Prep, Rec, Target, Tex, SAMPLERS};

pub const COLOR_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16G16B16A16_FLOAT;
pub const DEPTH_FORMAT: DXGI_FORMAT = DXGI_FORMAT_D32_FLOAT;
/// The motion-vector target (`sor_native::backend::MOTION_FORMAT`).
pub const MOTION_FORMAT: DXGI_FORMAT = DXGI_FORMAT_R16G16_FLOAT;

const SLOTS: usize = 3;
/// Command lists in flight (a frame has one per hand-over).
const LISTS: usize = 96;
const CHUNK: u64 = 4 << 20;
const ALIGN: u64 = 256;
const POOL_VIEWS: u32 = 16384;
/// Twice the views: no layout here has more sampler entries than that for
/// its views (`fs_material`: 3 views, 4 entries), so a pool is full when its
/// views are. With 4096 a pool of material tables was full after 1024 of
/// them and three quarters of its views were never used, and each pool takes
/// its views from the one heap all of Direct3D 12 draws from.
const POOL_SAMPLERS: u32 = 2 * POOL_VIEWS;
/// Frames a wrapped wgpu target may go unused before its views go.
const TARGET_FRAMES: u64 = 3;

/// The target of one hand-over: `sor-render`'s wgpu textures.
pub struct DxTarget<'a> {
    pub color: &'a gpu::Texture,
    pub depth: Option<&'a gpu::Texture>,
    /// Motion vectors (`Rg16Float`): models and levels write them as the
    /// wgpu backend's `fs_mv` does.
    pub motion: Option<&'a gpu::Texture>,
    pub t: Target,
}

struct Arena {
    chunks: Vec<Buffer>,
    at: (usize, u64),
    /// Uploads larger than half a chunk, freed with the slot.
    big: Vec<Buffer>,
}

/// Marks an [`Arena::alloc_any`] index as one of `big`.
const BIG: usize = 1 << 30;

impl Arena {
    /// Copies `data` in; returns the chunk and offset. Room is kept up to a
    /// multiple of 256 bytes (constant buffer views cover that much).
    fn alloc(&mut self, ctx: &Arc<Context>, data: &[u8]) -> (usize, u64) {
        let n = (data.len() as u64).next_multiple_of(ALIGN);
        assert!(n <= CHUNK, "native: per-draw data larger than a chunk");
        if self.chunks.is_empty() {
            self.chunks.push(new_chunk(ctx));
            self.at = (0, 0);
        }
        let mut off = self.at.1.next_multiple_of(ALIGN);
        if off + n > CHUNK {
            self.at.0 += 1;
            if self.at.0 == self.chunks.len() {
                self.chunks.push(new_chunk(ctx));
            }
            off = 0;
        }
        self.chunks[self.at.0].write(off as usize, data);
        self.at.1 = off + n;
        (self.at.0, off)
    }

    /// Like `alloc`, but data of any size: big data gets its own buffer
    /// (kept until the slot comes round again). Read back with `buf`.
    fn alloc_any(&mut self, ctx: &Arc<Context>, data: &[u8], name: &str) -> Option<(usize, u64)> {
        if data.len() as u64 > CHUNK / 2 {
            let b = Buffer::with_data(ctx, data, BufferUsage::UNIFORM | BufferUsage::STORAGE | BufferUsage::VERTEX, name).ok()?;
            self.big.push(b);
            return Some((BIG | (self.big.len() - 1), 0));
        }
        Some(self.alloc(ctx, data))
    }

    fn buf(&self, i: usize) -> &Buffer {
        if i & BIG != 0 { &self.big[i & !BIG] } else { &self.chunks[i] }
    }
}

fn new_chunk(ctx: &Arc<Context>) -> Buffer {
    Buffer::new(ctx, CHUNK, BufferUsage::UNIFORM | BufferUsage::STORAGE | BufferUsage::VERTEX, MemoryLocation::CpuToGpu, "native frame data")
        .expect("native: host memory")
}

#[derive(Default)]
struct Garbage {
    pools: Vec<DescriptorPool>,
    buffers: Vec<Buffer>,
    images: Vec<Image>,
    wgpu: Vec<gpu::Texture>,
}

struct Slot {
    arena: Arena,
    pools: Vec<DescriptorPool>,
    pool_at: usize,
    garbage: Garbage,
    /// Fence value of this slot's last list.
    wait: u64,
    /// `ext_fence` value after this slot's last sor-gpu command buffer.
    ext_wait: u64,
}

enum Upload {
    Buffer { src: Buffer, dst: ID3D12Resource, size: u64 },
    /// One staging buffer per level, rows at a 256-byte pitch: (buffer,
    /// footprint width, footprint height, pitch). BC7 levels count rows
    /// of blocks; their footprint is rounded up to whole 4x4 blocks.
    Image { src: Vec<(Buffer, u32, u32, u32)>, dst: ID3D12Resource, format: DXGI_FORMAT },
}

struct Mesh {
    verts: Buffer,
    tris: Buffer,
    /// Bytes of data (the buffers are rounded up).
    vsize: u64,
    tsize: u64,
    /// Model meshes: the continuous strip (clipping programs) and its size.
    tris_cont: Option<(Buffer, u64)>,
    /// Level meshes: the index buffer (`crate::indexed`).
    indices: Option<Buffer>,
}

/// A wgpu target wrapped for our views.
struct Wrapped {
    color: Image,
    _tex: gpu::Texture,
    last: u64,
}

/// One recorded draw of a hand-over.
/// Persistent path: a draw's root views, (set, binding, GPU address), the
/// first `.1` of them used.
type Roots = ([(u32, u32, u64); 4], u8);

fn bind_roots(p: &Pipeline, cl: &ID3D12GraphicsCommandList, r: &Roots) {
    for &(set, binding, addr) in &r.0[..r.1 as usize] {
        p.bind_root(cl, set, binding, addr);
    }
}

/// The model shader source for the path in use (`crate::vk::persist_on`:
/// the same switch, `SOR_RHI_PERSIST`).
fn model_src(persist: bool) -> String {
    if persist { crate::model_wgsl_rhi(crate::MODEL_WGSL) } else { crate::MODEL_WGSL.to_string() }
}

fn model_src_material(persist: bool) -> String {
    let s = crate::model_material_wgsl();
    if persist { crate::model_wgsl_rhi(&s) } else { s }
}

/// The shaders made when something is first drawn, those of an area's first
/// picture first: got ready while the title shows instead.
fn warm_shaders(persist: bool) -> Vec<rhi_dx12::shader::WarmShader> {
    use crate::prep_more::{DECAL_WGSL, FX_WGSL, SMOKE_WGSL};
    use rhi_dx12::shader::WarmShader;
    use std::borrow::Cow;
    use Stage::{Fragment as F, Vertex as V};
    let model = model_src(persist);
    let mut v: Vec<WarmShader> = vec![
        (model.clone().into(), F, "fs_mv".into()),
        (crate::STAGE_WGSL.into(), F, "fs_mv".into()),
        (model_src_material(persist).into(), F, "fs_material_mv".into()),
        (crate::stage_material_wgsl().into(), F, "fs_material_mv".into()),
        (crate::prep_shadows::SHADOW_WGSL.into(), V, "vs_full".into()),
    ];
    for e in ["fs_recv", "fs_factor", "fs_multiply"] {
        v.push((crate::prep_shadows::SHADOW_WGSL.into(), F, e.into()));
    }
    v.push((model.into(), F, "fs_mask".into()));
    for src in [FX_WGSL, crate::gs::GS_WGSL, DECAL_WGSL, SMOKE_WGSL] {
        v.push((src.into(), V, "vs".into()));
        v.push((src.into(), F, "fs".into()));
    }
    for s in crate::fs::FsShader::ALL {
        let Ok(p) = crate::pipe_memo::parse(s.wgsl()) else { continue };
        for ep in &p.module.entry_points {
            let stage = if ep.stage == naga::ShaderStage::Vertex { V } else { F };
            v.push((Cow::Borrowed(s.wgsl()), stage, ep.name.clone()));
        }
    }
    v
}

/// Persistent path (`SOR_RHI_PERSIST`, default on): each mesh's and each
/// texture's (and material's) descriptor tables are made once and kept;
/// a draw's parameters and joints are root views (GPU addresses into the
/// frame's data), so a draw writes no descriptors.
#[derive(Default)]
struct Persist {
    pools: Vec<DescriptorPool>,
    /// (mesh, continuous strip) -> model table.
    model: HashMap<(MeshKey, bool), DescriptorSet>,
    /// mesh -> level table (vertices).
    stage: HashMap<MeshKey, DescriptorSet>,
    /// (image, sampler) -> texture table.
    tex: HashMap<(usize, usize), DescriptorSet>,
    /// material key -> its maps' table.
    mat: HashMap<u64, DescriptorSet>,
    /// Views in tables that point at nothing any more.
    leaked: u32,
}

/// Persistent path: views of kept tables left behind before all are made
/// again (two pools' worth).
const LEAK_MAX: u32 = 2 * POOL_VIEWS;

enum Draw {
    /// `mat`: a material draw's group 2 (`fs_material`); `roots`: the
    /// persistent path's root views; `fix`: the blend factor ([`Blend::AlphaFix`]);
    /// `index`: drawn through this index buffer from this index on.
    Scene { pipe: PipeKey, sets: [DescriptorSet; 2], mat: Option<DescriptorSet>, count: u32, roots: Roots, fix: f32, instances: u32, index: Option<(D3D12_INDEX_BUFFER_VIEW, u32)> },
    Fx(fx::FxDraw),
    Shadow(Box<shadow::ShadowDraw>),
}

/// What the model and level pipelines are made from.
struct Parts {
    shaders: [Shader; 4],
    /// `fs_material` (model.wgsl + shaders/model_material.wgsl).
    material_fs: Shader,
    /// `fs_material` for levels (stage.wgsl + shaders/stage_material.wgsl).
    stage_material_fs: Shader,
    /// Model `fs_mv`, stage `fs_mv`, model and stage `fs_material_mv`
    /// (motion-vector targets), made on first use.
    mv_fs: std::sync::OnceLock<[Shader; 4]>,
    /// Group 2 of material draws: constants, normal map, rmas map, sampler.
    mat_set: SetLayout,
    model_set: SetLayout,
    stage_set: SetLayout,
    tex_set: SetLayout,
}

impl Parts {
    fn make(&self, ctx: &Arc<Context>, key: PipeKey) -> rhi_dx12::Result<Pipeline> {
        if key.motion && self.mv_fs.get().is_none() {
            // Two threads here at once: the first one's are kept.
            let _ = self.mv_fs.set([
                Shader::from_wgsl(ctx, &model_src(crate::vk::persist_on()), Stage::Fragment, "fs_mv")?,
                Shader::from_wgsl(ctx, crate::STAGE_WGSL, Stage::Fragment, "fs_mv")?,
                Shader::from_wgsl(ctx, &model_src_material(crate::vk::persist_on()), Stage::Fragment, "fs_material_mv")?,
                Shader::from_wgsl(ctx, &crate::stage_material_wgsl(), Stage::Fragment, "fs_material_mv")?,
            ]);
        }
        let mv = self.mv_fs.get().filter(|_| key.motion);
        let (vs, fs, set) = match (key.kind, mv) {
            (Kind::Model, Some(m)) => (&self.shaders[0], if key.material { &m[2] } else { &m[0] }, &self.model_set),
            (Kind::Stage, Some(m)) => (&self.shaders[2], if key.material { &m[3] } else { &m[1] }, &self.stage_set),
            (Kind::Model, None) if key.material => (&self.shaders[0], &self.material_fs, &self.model_set),
            (Kind::Model, None) => (&self.shaders[0], &self.shaders[1], &self.model_set),
            (Kind::Stage, None) if key.material => (&self.shaders[2], &self.stage_material_fs, &self.stage_set),
            (Kind::Stage, None) => (&self.shaders[2], &self.shaders[3], &self.stage_set),
        };
        let sets3 = [set, &self.tex_set, &self.mat_set];
        let sets: &[&SetLayout] = if key.material { &sets3 } else { &sets3[..2] };
        use rhi_dx12::pipeline as p;
        let blend = |src, dst, op| {
            Some(p::Blend { src, dst, op, src_alpha: D3D12_BLEND_ONE, dst_alpha: D3D12_BLEND_ZERO, op_alpha: D3D12_BLEND_OP_ADD })
        };
        let blend = match key.blend {
            Blend::Opaque => None,
            Blend::Alpha => blend(D3D12_BLEND_SRC_ALPHA, D3D12_BLEND_INV_SRC_ALPHA, D3D12_BLEND_OP_ADD),
            Blend::Add => blend(D3D12_BLEND_SRC_ALPHA, D3D12_BLEND_ONE, D3D12_BLEND_OP_ADD),
            Blend::Subtract => blend(D3D12_BLEND_SRC_ALPHA, D3D12_BLEND_ONE, D3D12_BLEND_OP_REV_SUBTRACT),
            // FIX is applied in the shader (misc.w).
            Blend::AddFix(_) => blend(D3D12_BLEND_ONE, D3D12_BLEND_ONE, D3D12_BLEND_OP_ADD),
            Blend::AddDst => blend(D3D12_BLEND_DEST_ALPHA, D3D12_BLEND_ONE, D3D12_BLEND_OP_ADD),
            // Cs * FIX in the shader, Cd * (1 - FIX) by the blend factor.
            Blend::AlphaFix(_) => blend(D3D12_BLEND_ONE, D3D12_BLEND_INV_BLEND_FACTOR, D3D12_BLEND_OP_ADD),
        };
        let color = [
            p::ColorTarget { format: COLOR_FORMAT, blend, write: if key.rgb_only { p::WRITE_ALL & 7 } else { p::WRITE_ALL } },
            p::ColorTarget { format: MOTION_FORMAT, blend: None, write: p::WRITE_ALL },
        ];
        let color = &color[..1 + key.motion as usize];
        let depth = key.depth.map(|(test, write)| p::Depth {
            format: DEPTH_FORMAT,
            test: true,
            write,
            compare: match test {
                DepthTest::Always => D3D12_COMPARISON_FUNC_ALWAYS,
                DepthTest::GreaterEqual => D3D12_COMPARISON_FUNC_GREATER_EQUAL,
                DepthTest::Greater => D3D12_COMPARISON_FUNC_GREATER,
                DepthTest::Never => D3D12_COMPARISON_FUNC_NEVER,
            },
        });
        Pipeline::graphics(
            ctx,
            &p::GraphicsDesc {
                vertex: vs,
                fragment: Some(fs),
                buffers: &[],
                topology: p::Topology::TriangleList,
                cull: p::Cull::None,
                front_ccw: true,
                color,
                depth,
                sets,
                push: 0,
            },
        )
    }
}

/// The D3D12 native scene renderer.
pub struct Dx12Native {
    ctx: Arc<Context>,
    /// Material maps by native texture key: (normal, rmas).
    materials: HashMap<u64, (Image, Image)>,
    /// Texture-pack textures kept BC7-compressed (`crate::packtex`).
    pack: crate::packtex::PackTex,
    parts: Arc<Parts>,
    pipes: HashMap<PipeKey, Pipeline>,
    /// Made on a thread before they are drawn with, by `PipeKey::motion`.
    ahead: [Option<crate::pipe_ahead::Ahead<Pipeline>>; 2],
    meshes: HashMap<MeshKey, Mesh>,
    stage_meshes: HashMap<MeshKey, Mesh>,
    textures: HashMap<u64, Image>,
    dummy: Image,
    samplers: Vec<Sampler>,
    slots: Vec<Slot>,
    cur: usize,
    frame: u64,
    uploads: Vec<Upload>,
    /// Render target and depth views of wgpu's textures, by resource.
    colors: HashMap<usize, Wrapped>,
    depths: HashMap<usize, Wrapped>,
    frames: Frames,
    /// Signalled after each command buffer `encode` hands back (they run
    /// when the caller submits them; `frames` covers our own lists).
    ext_fence: ID3D12Fence,
    ext_next: u64,
    pub prep: Prep,
    /// Particles, decals, water (made on first use).
    fx: Option<fx::FxState>,
    /// Planar shadows (made on first use).
    shadow: Option<Box<shadow::ShadowState>>,
    /// The GS draw path (made on first use).
    gs: Option<Box<gs::GsState>>,
    /// Full-screen passes (`fs.rs`), made on first use.
    fs: Option<Box<fs::FsState>>,
    /// Kept tables (`crate::vk::persist_on`); None on the old path.
    persist: Option<Persist>,
    /// Last: everything above is freed while wgpu's device lives.
    _device: gpu::Device,
}

fn storage(binding: u32) -> Binding {
    Binding { binding, kind: BindKind::StorageRead, count: 1 }
}

fn staging(ctx: &Arc<Context>, data: &[u8]) -> Buffer {
    Buffer::with_data(ctx, data, BufferUsage::COPY_SRC, "native upload").expect("native: host memory")
}

fn image_upload(ctx: &Arc<Context>, dst: &Image, levels: &[(u32, u32, Vec<u8>)]) -> Upload {
    let src = levels
        .iter()
        .map(|(w, h, data)| {
            let row = w * 4;
            let pitch = row.next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
            let mut padded = vec![0u8; (pitch * h) as usize];
            for y in 0..*h as usize {
                padded[y * pitch as usize..y * pitch as usize + row as usize]
                    .copy_from_slice(&data[y * row as usize..(y + 1) * row as usize]);
            }
            (staging(ctx, &padded), *w, *h, pitch)
        })
        .collect();
    Upload::Image { src, dst: dst.raw.clone(), format: DXGI_FORMAT_R8G8B8A8_UNORM }
}

/// [`image_upload`] for BC7 levels (rows of 4x4 blocks, 16 bytes each).
fn bc_upload(ctx: &Arc<Context>, dst: &Image, c: &sor_texcomp::Compressed) -> Upload {
    let src = c
        .levels
        .iter()
        .map(|(w, h, data)| {
            let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
            let row = bw * 16;
            let pitch = row.next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT);
            let mut padded = vec![0u8; (pitch * bh) as usize];
            for y in 0..bh as usize {
                padded[y * pitch as usize..y * pitch as usize + row as usize].copy_from_slice(&data[y * row as usize..(y + 1) * row as usize]);
            }
            (staging(ctx, &padded), bw * 4, bh * 4, pitch)
        })
        .collect();
    sor_texcomp::note_upload(c);
    Upload::Image { src, dst: dst.raw.clone(), format: DXGI_FORMAT_BC7_UNORM }
}

impl Dx12Native {
    /// `ctx` must be the context opened on `device`
    /// ([`rhi_dx12::shared::open_shared`]).
    pub fn new(ctx: Arc<Context>, device: gpu::Device) -> rhi_dx12::Result<Self> {
        let persist = crate::vk::persist_on();
        let model = model_src(persist);
        let shaders = [
            Shader::from_wgsl(&ctx, &model, Stage::Vertex, "vs")?,
            Shader::from_wgsl(&ctx, &model, Stage::Fragment, "fs")?,
            Shader::from_wgsl(&ctx, crate::STAGE_WGSL, Stage::Vertex, "vs")?,
            Shader::from_wgsl(&ctx, crate::STAGE_WGSL, Stage::Fragment, "fs")?,
        ];
        rhi_dx12::shader::warm(&ctx, move || warm_shaders(persist));
        let material_fs = Shader::from_wgsl(&ctx, &model_src_material(persist), Stage::Fragment, "fs_material")?;
        // Persistent path: what changes per draw is a root view.
        let (u_root, s_root) = if persist { (BindKind::UniformRoot, BindKind::StorageReadRoot) } else { (BindKind::Uniform, BindKind::StorageRead) };
        let root_u = Binding { binding: 0, kind: u_root, count: 1 };
        let root_s = |binding| Binding { binding, kind: s_root, count: 1 };
        let stage_material_fs = Shader::from_wgsl(&ctx, &crate::stage_material_wgsl(), Stage::Fragment, "fs_material")?;
        let mat_set = SetLayout::new(
            &ctx,
            &[
                root_u,
                Binding { binding: 1, kind: BindKind::Texture, count: 1 },
                Binding { binding: 2, kind: BindKind::Texture, count: 1 },
                Binding { binding: 3, kind: BindKind::Sampler, count: 1 },
            ],
        )?;
        // Persistent path: the model parameters are an array (instances).
        let model_params = if persist { root_s(0) } else { root_u };
        let model_set = SetLayout::new(&ctx, &[model_params, storage(1), storage(2), root_s(3), root_s(4)])?;
        let stage_set = SetLayout::new(&ctx, &[root_u, storage(1), root_s(2)])?;
        let tex_set = SetLayout::new(
            &ctx,
            &[Binding { binding: 0, kind: BindKind::Texture, count: 1 }, Binding { binding: 1, kind: BindKind::Sampler, count: 1 }],
        )?;
        let mut samplers = Vec::with_capacity(SAMPLERS);
        for d in sampler_descs() {
            let filter = match (d.linear, d.mip_linear, d.anisotropy > 1) {
                (_, _, true) => D3D12_FILTER_ANISOTROPIC,
                (true, true, _) => D3D12_FILTER_MIN_MAG_MIP_LINEAR,
                (true, false, _) => D3D12_FILTER_MIN_MAG_LINEAR_MIP_POINT,
                (false, _, _) => D3D12_FILTER_MIN_MAG_MIP_POINT,
            };
            let a = if d.repeat { D3D12_TEXTURE_ADDRESS_MODE_WRAP } else { D3D12_TEXTURE_ADDRESS_MODE_CLAMP };
            samplers.push(Sampler::from_desc(
                &ctx,
                &D3D12_SAMPLER_DESC {
                    Filter: filter,
                    AddressU: a,
                    AddressV: a,
                    AddressW: a,
                    MipLODBias: 0.0,
                    MaxAnisotropy: d.anisotropy as u32,
                    ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
                    BorderColor: [0.0; 4],
                    MinLOD: 0.0,
                    MaxLOD: d.max_lod,
                },
            )?);
        }
        let dummy = Image::new(&ctx, 1, 1, DXGI_FORMAT_R8G8B8A8_UNORM, ImageUsage::SAMPLED | ImageUsage::COPY_DST, 1, "native dummy")?;
        let up = image_upload(&ctx, &dummy, &[(1, 1, vec![0x80; 4])]);
        let slots = (0..SLOTS)
            .map(|_| Slot { arena: Arena { chunks: Vec::new(), at: (0, 0), big: Vec::new() }, pools: Vec::new(), pool_at: 0, garbage: Garbage::default(), wait: 0, ext_wait: 0 })
            .collect();
        let frames = Frames::new(&ctx, LISTS)?;
        // SAFETY: valid device.
        let ext_fence: ID3D12Fence = unsafe { ctx.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.map_err(|e| rhi_dx12::Error::Dx("CreateFence", e.to_string()))?;
        let mut me = Dx12Native {
            ctx,
            materials: HashMap::new(),
            pack: Default::default(),
            parts: Arc::new(Parts {
                shaders,
                material_fs,
                stage_material_fs,
                mv_fs: Default::default(),
                mat_set,
                model_set,
                stage_set,
                tex_set,
            }),
            pipes: HashMap::new(),
            ahead: [None, None],
            meshes: HashMap::new(),
            stage_meshes: HashMap::new(),
            textures: HashMap::new(),
            dummy,
            samplers,
            slots,
            cur: 0,
            frame: 0,
            uploads: vec![up],
            colors: HashMap::new(),
            depths: HashMap::new(),
            frames,
            ext_fence,
            ext_next: 1,
            prep: Prep { indexed: persist, ..Prep::default() },
            fx: None,
            shadow: None,
            gs: None,
            fs: None,
            persist: persist.then(Persist::default),
            _device: device,
        };
        // With motion vectors: the usual setting (TAA, the upscalers).
        me.make_ahead(true);
        Ok(me)
    }

    fn device_buffer(&mut self, data: &[u8], name: &str) -> Buffer {
        let b = Buffer::new(&self.ctx, data.len() as u64, BufferUsage::STORAGE | BufferUsage::INDEX | BufferUsage::COPY_DST, MemoryLocation::GpuOnly, name)
            .expect("native: device memory");
        self.uploads.push(Upload::Buffer { src: staging(&self.ctx, data), dst: b.raw.clone(), size: data.len() as u64 });
        b
    }

    fn mesh(&mut self, verts: &[u8], tris: &[u8], cont: Option<&[u8]>, name: &str) -> Mesh {
        let v = self.device_buffer(verts, name);
        let t = self.device_buffer(tris, name);
        let tris_cont = cont.map(|c| (self.device_buffer(c, name), c.len() as u64));
        Mesh { verts: v, tris: t, vsize: verts.len() as u64, tsize: tris.len() as u64, tris_cont, indices: None }
    }

    fn retire(&mut self, m: Mesh) {
        // Uploads into these buffers not recorded yet are moot (uploads go
        // to the GPU at the next encode, before the draws that would read
        // them): recorded later, they could copy into a buffer the slot
        // has already freed (as on Vulkan, vk-lifetimes-v5).
        let gone: Vec<&ID3D12Resource> = [Some(&m.verts.raw), Some(&m.tris.raw), m.tris_cont.as_ref().map(|t| &t.0.raw), m.indices.as_ref().map(|b| &b.raw)].into_iter().flatten().collect();
        let mut i = 0;
        while i < self.uploads.len() {
            if matches!(&self.uploads[i], Upload::Buffer { dst, .. } if gone.contains(&dst)) {
                if let Upload::Buffer { src, .. } = self.uploads.remove(i) {
                    self.slots[self.cur].garbage.buffers.push(src);
                }
            } else {
                i += 1;
            }
        }
        let g = &mut self.slots[self.cur].garbage;
        g.buffers.push(m.verts);
        g.buffers.push(m.tris);
        g.buffers.extend(m.tris_cont.map(|t| t.0));
        g.buffers.extend(m.indices);
    }

    pub fn upload_mesh(&mut self, key: MeshKey, mesh: &ModelMesh) {
        let d = crate::model_mesh_data_for(key, mesh);
        let m = self.mesh(&d.verts, &d.tris, d.tris_cont.as_deref(), "native mesh");
        if let Some(old) = self.meshes.insert(key, m) {
            self.retire(old);
            self.forget_mesh(key);
        }
        self.prep.note_model(key, mesh, &d);
    }

    /// [`Self::upload_mesh`] with its data made beforehand. (No second index
    /// buffer: both strips are the same list, see the test in lib.rs.)
    pub fn upload_made_mesh(&mut self, key: MeshKey, made: &crate::MadeMesh) {
        let m = self.mesh(&made.data.verts, &made.data.tris, None, "native mesh");
        if let Some(old) = self.meshes.insert(key, m) {
            self.retire(old);
            self.forget_mesh(key);
        }
        self.prep.note_made(key, made);
    }

    pub fn upload_stage_mesh(&mut self, key: MeshKey, mesh: &StageMesh) {
        let d = crate::stage_mesh_data(mesh);
        let mut m = self.mesh(&d.verts, &d.tris, None, "native stage mesh");
        m.indices = Some(self.device_buffer(&d.indices, "native stage indices"));
        if let Some(old) = self.stage_meshes.insert(key, m) {
            self.retire(old);
            self.forget_mesh(key);
        }
        self.prep.note_stage(key, d);
    }

    pub fn has_mesh(&self, key: &MeshKey) -> bool {
        self.meshes.contains_key(key)
    }

    /// Frees these meshes (model or level) once the GPU is done with them.
    /// Model and level meshes held (`SOR_MESH_FORGET_TRACE`).
    pub fn mesh_count(&self) -> usize {
        self.meshes.len() + self.stage_meshes.len()
    }

    pub fn forget_meshes(&mut self, keys: &[MeshKey]) {
        for &k in keys {
            if let Some(m) = self.meshes.remove(&k) {
                self.retire(m);
                self.forget_mesh(k);
            }
            if let Some(m) = self.stage_meshes.remove(&k) {
                self.retire(m);
                self.forget_mesh(k);
            }
            self.prep.forget_mesh(&k);
        }
    }

    pub fn has_stage_mesh(&self, key: &MeshKey) -> bool {
        self.stage_meshes.contains_key(key)
    }

    pub fn upload_texture(&mut self, key: u64, width: u32, height: u32, rgba: &[u8]) {
        self.pack.clear(crate::packtex::Slot::Texture(key));
        self.upload_rgba(key, width, height, rgba, "native texture");
    }

    /// [`Self::upload_texture`] with its levels made beforehand
    /// ([`texture_levels`] with this backend's mip setting, any thread).
    pub fn upload_texture_levels(&mut self, key: u64, levels: &[(u32, u32, Vec<u8>)]) {
        let Some(&(width, height, _)) = levels.first() else { return };
        self.pack.clear(crate::packtex::Slot::Texture(key));
        let img = self.rgba_image(levels, "native texture");
        self.put_texture(key, img, width, height);
    }

    fn upload_rgba(&mut self, key: u64, width: u32, height: u32, rgba: &[u8], name: &str) {
        let levels = texture_levels(width, height, rgba, self.prep.smooth_textures);
        let img = self.rgba_image(&levels, name);
        self.put_texture(key, img, width, height);
    }

    /// A texture pack's colour (or an imported character's atlas) drawn in
    /// place of a game texture: drawn as [`Self::upload_texture`] would,
    /// listed as "pack texture" in the memory report, and kept
    /// BC7-compressed (a quarter of the memory) while the setting is on
    /// (`crate::packtex`). Every
    /// Direct3D 12 device samples BC7.
    pub fn upload_pack_texture(&mut self, key: u64, width: u32, height: u32, rgba: &[u8]) {
        let mips = self.prep.smooth_textures;
        match self.pack.take(crate::packtex::Slot::Texture(key), sor_texcomp::Layer::Colour, width, height, rgba, mips, true) {
            Some(c) => {
                let img = self.bc_image(&c, "pack texture (bc7)");
                self.put_texture(key, img, width, height);
            }
            None => self.upload_rgba(key, width, height, rgba, "pack texture"),
        }
    }

    /// [`Self::upload_pack_texture`] with the CPU work done beforehand
    /// ([`crate::prepare_rgba`] on another thread): only copies it out.
    /// False (nothing done): `p` was made for another mip setting.
    pub fn upload_pack_texture_prepared(&mut self, key: u64, p: &crate::PreparedRgba) -> bool {
        if p.mips != self.prep.smooth_textures || p.levels.is_empty() {
            return false;
        }
        match self.pack.take_prepared(crate::packtex::Slot::Texture(key), p, true) {
            Some(c) => {
                let img = self.bc_image(&c, "pack texture (bc7)");
                self.put_texture(key, img, p.width, p.height);
            }
            None => {
                let img = self.rgba_image(&p.levels, "pack texture");
                self.put_texture(key, img, p.width, p.height);
            }
        }
        true
    }

    /// [`Self::upload_material`] with both layers prepared beforehand
    /// ([`crate::prepare_rgba`], mips on).
    pub fn upload_material_prepared(&mut self, key: u64, normal: &crate::PreparedRgba, rmas: &crate::PreparedRgba) {
        use crate::packtex::Slot;
        let make = |me: &mut Self, slot: Slot, p: &crate::PreparedRgba, name: &str| match me.pack.take_prepared(slot, p, true) {
            Some(c) => me.bc_image(&c, name),
            None => me.rgba_image(&p.levels, name),
        };
        let pair = (make(self, Slot::Normal(key), normal, "material normal"), make(self, Slot::Rmas(key), rmas, "material rmas"));
        if let Some((a, b)) = self.materials.insert(key, pair) {
            self.forget_material(key);
            self.slots[self.cur].garbage.images.extend([a, b]);
        }
        self.prep.material_maps.insert(key);
    }
    fn put_texture(&mut self, key: u64, img: Image, width: u32, height: u32) {
        if let Some(old) = self.textures.insert(key, img) {
            self.forget_image(old.raw.as_raw() as usize);
            self.slots[self.cur].garbage.images.push(old);
        }
        self.prep.textures.insert(key, [width, height]);
    }

    fn rgba_image(&mut self, levels: &[(u32, u32, Vec<u8>)], name: &str) -> Image {
        let img = Image::new(
            &self.ctx,
            levels[0].0,
            levels[0].1,
            DXGI_FORMAT_R8G8B8A8_UNORM,
            ImageUsage::SAMPLED | ImageUsage::COPY_DST,
            levels.len() as u32,
            name,
        )
        .expect("native: texture memory");
        self.uploads.push(image_upload(&self.ctx, &img, levels));
        img
    }

    fn bc_image(&mut self, c: &sor_texcomp::Compressed, name: &str) -> Image {
        let img = Image::new(
            &self.ctx,
            c.width,
            c.height,
            DXGI_FORMAT_BC7_UNORM,
            ImageUsage::SAMPLED | ImageUsage::COPY_DST,
            c.levels.len() as u32,
            name,
        )
        .expect("native: texture memory");
        self.uploads.push(bc_upload(&self.ctx, &img, c));
        img
    }

    /// Uploads a texture's material maps (`crate::material_layers`: RGBA8
    /// normal and roughness/metal/AO/subsurface, mipmapped) under its key.
    /// Pack maps: BC7 while the texture compression setting is on.
    pub fn upload_material(&mut self, key: u64, width: u32, height: u32, normal: &[u8], rmas: &[u8]) {
        use crate::packtex::Slot;
        use sor_texcomp::Layer;
        let make = |me: &mut Self, slot: Slot, layer: Layer, data: &[u8], name: &str| match me.pack.take(slot, layer, width, height, data, true, true) {
            Some(c) => me.bc_image(&c, name),
            None => me.rgba_image(&texture_levels(width, height, data, true), name),
        };
        let pair = (make(self, Slot::Normal(key), Layer::Normal, normal, "material normal"), make(self, Slot::Rmas(key), Layer::Rmas, rmas, "material rmas"));
        if let Some((a, b)) = self.materials.insert(key, pair) {
            self.forget_material(key);
            self.slots[self.cur].garbage.images.extend([a, b]);
        }
        self.prep.material_maps.insert(key);
    }

    /// Swaps in pack textures whose compressed copy just became ready,
    /// and uploads every pack texture again when the setting changed.
    fn poll_pack(&mut self) {
        use crate::packtex::Slot;
        let p = self.pack.poll();
        for k in p.drop {
            self.drop_texture(k);
        }
        for (slot, c) in p.ready {
            match slot {
                Slot::Texture(k) if self.textures.contains_key(&k) => {
                    let img = self.bc_image(&c, "pack texture (bc7)");
                    self.put_texture(k, img, c.width, c.height);
                }
                Slot::Normal(k) | Slot::Rmas(k) if self.materials.contains_key(&k) => {
                    let img = self.bc_image(&c, "material (bc7)");
                    let pair = self.materials.get_mut(&k).expect("checked");
                    let old = if matches!(slot, Slot::Normal(_)) { std::mem::replace(&mut pair.0, img) } else { std::mem::replace(&mut pair.1, img) };
                    self.forget_material(k);
                    self.slots[self.cur].garbage.images.push(old);
                }
                _ => {}
            }
        }
    }

    pub fn has_material(&self, key: u64) -> bool {
        self.materials.contains_key(&key)
    }

    pub fn has_texture(&self, key: u64) -> bool {
        self.textures.contains_key(&key)
    }

    pub fn drop_texture(&mut self, key: u64) {
        self.pack.forget(key);
        if let Some(old) = self.textures.remove(&key) {
            self.forget_image(old.raw.as_raw() as usize);
            self.slots[self.cur].garbage.images.push(old);
        }
        if let Some((a, b)) = self.materials.remove(&key) {
            self.forget_material(key);
            self.slots[self.cur].garbage.images.extend([a, b]);
        }
        self.prep.textures.remove(&key);
        self.prep.material_maps.remove(&key);
    }

    /// Each VSync: history moves on; the next slot is reused once the GPU
    /// has finished its lists; wgpu targets unused for a while are let go.
    pub fn end_frame(&mut self) {
        self.prep.end_frame();
        self.frame += 1;
        if self.frame % 120 == 0 && sor_fast::env::var("SOR_DX12_STATS").is_ok_and(|v| v == "1") {
            self.print_stats();
        }
        self.gs_end_frame();
        let frame = self.frame;
        for map in [&mut self.colors, &mut self.depths] {
            let old: Vec<usize> = map.iter().filter(|(_, w)| w.last + TARGET_FRAMES < frame).map(|(&k, _)| k).collect();
            for k in old {
                if let Some(w) = map.remove(&k) {
                    let g = &mut self.slots[self.cur].garbage;
                    g.images.push(w.color);
                    g.wgpu.push(w._tex);
                }
            }
        }
        self.cur = (self.cur + 1) % SLOTS;
        let fence = self.frames.fence().clone();
        let slot = &mut self.slots[self.cur];
        if slot.wait > 0 {
            // SAFETY: live fence; a null event makes the call block until
            // the value is reached.
            unsafe {
                if fence.GetCompletedValue() < slot.wait {
                    let _ = fence.SetEventOnCompletion(slot.wait, HANDLE::default());
                }
            }
        }
        wait_fence(&self.ext_fence, slot.ext_wait);
        slot.arena.at = (0, 0);
        slot.arena.big.clear();
        for p in &slot.pools {
            let _ = p.reset();
        }
        // Pools the slot's last frame had no use for go back to the heap: one
        // heavy frame would hold them for good. One spare stays.
        slot.pools.truncate(slot.pool_at + 2);
        slot.pool_at = 0;
        slot.garbage = Garbage::default();
        self.poll_pack();
    }

    /// `SOR_DX12_STATS=1`: what this side holds, and video memory in use.
    fn print_stats(&self) {
        let (mut chunks, mut big, mut pools, mut garbage) = (0, 0, 0, 0);
        for s in &self.slots {
            chunks += s.arena.chunks.len();
            big += s.arena.big.len();
            pools += s.pools.len();
            garbage += s.garbage.buffers.len() + s.garbage.images.len() + s.garbage.wgpu.len() + s.garbage.pools.len();
        }
        let (gviews, gpipes) = self.gs.as_ref().map_or((0, 0), |g| g.counts());
        let vram = self.ctx.adapter.as_ref().and_then(|a| a.cast::<rhi_dx12::windows::Win32::Graphics::Dxgi::IDXGIAdapter3>().ok()).and_then(|a| {
            let mut info = rhi_dx12::windows::Win32::Graphics::Dxgi::DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            // SAFETY: plain query on a live adapter.
            unsafe { a.QueryVideoMemoryInfo(0, rhi_dx12::windows::Win32::Graphics::Dxgi::DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info) }.ok()?;
            Some((info.CurrentUsage >> 20, info.Budget >> 20))
        });
        eprintln!(
            "dx12 stats f{}: meshes {} stage {} textures {} materials {} colors {} depths {} pipes {} uploads {} | arena chunks {} big {} pools {} garbage {} | gs views {} pipes {} | vram {:?} MiB (used, budget)",
            self.frame,
            self.meshes.len(),
            self.stage_meshes.len(),
            self.textures.len(),
            self.materials.len(),
            self.colors.len(),
            self.depths.len(),
            self.pipes.len(),
            self.uploads.len(),
            chunks,
            big,
            pools,
            garbage,
            gviews,
            gpipes,
            vram
        );
        let kept = self.persist.as_ref().map_or((0, 0, [0; 4]), |p| (p.pools.len(), p.leaked, [p.model.len(), p.stage.len(), p.tex.len(), p.mat.len()]));
        eprintln!("dx12 tables f{}: {}; frame pools {pools}, kept pools {} {:?} (models, levels, textures, materials), views left behind {}", self.frame, self.ctx.view_heap_report(), kept.0, kept.2, kept.1);
        if let Some((used, cap, blocks, allocs, top)) = self.ctx.memory_report(8) {
            let top: Vec<String> = top.iter().map(|(n, b, c)| format!("{n} {}M x{c}", b >> 20)).collect();
            eprintln!("dx12 mem f{}: allocations {} MiB in {allocs}, heaps {} MiB in {blocks}; top: {}", self.frame, used >> 20, cap >> 20, top.join(", "));
        }
    }

    /// Persistent path: a kept table from the never-reset pools.
    fn keep_set(&mut self, which: u8) -> DescriptorSet {
        let ctx = self.ctx.clone();
        let layout = match which {
            0 => &self.parts.model_set,
            1 => &self.parts.stage_set,
            8 => &self.parts.mat_set,
            _ => &self.parts.tex_set,
        };
        let p = self.persist.as_mut().expect("persistent path");
        if let Some(s) = p.pools.last().and_then(|pool| pool.alloc(layout).ok()) {
            return s;
        }
        p.pools.push(new_pool(&ctx));
        p.pools.last().expect("pushed").alloc(layout).expect("native: descriptor set")
    }

    /// The pool the newest kept table was made in (for writing it).
    fn keep_pool(&self) -> &DescriptorPool {
        self.persist.as_ref().and_then(|p| p.pools.last()).expect("a kept table was just made")
    }

    fn forget_mesh(&mut self, key: MeshKey) {
        if let Some(p) = self.persist.as_mut() {
            let n = p.model.len();
            p.model.retain(|k, _| k.0 != key);
            p.leaked += (n - p.model.len()) as u32 * self.parts.model_set.table_len;
            if p.stage.remove(&key).is_some() {
                p.leaked += self.parts.stage_set.table_len;
            }
        }
    }

    fn forget_image(&mut self, img: usize) {
        if let Some(p) = self.persist.as_mut() {
            let n = p.tex.len();
            p.tex.retain(|k, _| k.0 != img);
            p.leaked += (n - p.tex.len()) as u32 * self.parts.tex_set.table_len;
        }
    }

    fn forget_material(&mut self, key: u64) {
        if let Some(p) = self.persist.as_mut() {
            if p.mat.remove(&key).is_some() {
                p.leaked += self.parts.mat_set.table_len;
            }
        }
    }

    /// Persistent path: once many kept tables point at nothing, all go
    /// (their pools freed once the GPU is past this frame).
    fn sweep_kept(&mut self) {
        let Some(p) = self.persist.as_mut() else { return };
        if p.leaked < LEAK_MAX {
            return;
        }
        let pools = std::mem::take(&mut p.pools);
        *p = Persist::default();
        self.slots[self.cur].garbage.pools.extend(pools);
    }

    fn alloc_set(&mut self, which: u8) -> DescriptorSet {
        let ctx = self.ctx.clone();
        let layout = match which {
            0 => &self.parts.model_set,
            1 => &self.parts.stage_set,
            3 => &self.fx.as_ref().expect("fx made before its sets").set,
            4 => self.shadow.as_ref().expect("shadows made before their sets").set(),
            5 => self.shadow.as_ref().expect("shadows made before their sets").set_multiply(),
            6 => &self.gs.as_ref().expect("gs made before its sets").uset,
            7 => &self.gs.as_ref().expect("gs made before its sets").tset,
            8 => &self.parts.mat_set,
            9 => &self.fx.as_ref().expect("fx made before its sets").decal_set,
            _ => &self.parts.tex_set,
        };
        alloc_in(&ctx, &mut self.slots[self.cur], layout)
    }

    fn pipeline(&mut self, key: PipeKey) -> rhi_dx12::Result<()> {
        if self.pipes.contains_key(&key) {
            return Ok(());
        }
        self.make_ahead(key.motion);
        let made = self.ahead[usize::from(key.motion)].as_ref().and_then(|a| a.take(&key));
        let pipe = match made {
            Some(p) => p,
            None => {
                crate::pipe_ahead::note_late(&key);
                self.parts.make(&self.ctx, key)?
            }
        };
        self.pipes.insert(key, pipe);
        Ok(())
    }

    /// Starts making the pipelines on a thread (once; `crate::pipe_ahead`).
    fn make_ahead(&mut self, motion: bool) {
        let a = &mut self.ahead[usize::from(motion)];
        if a.is_none() && crate::pipe_ahead::on() {
            let (parts, ctx) = (Arc::clone(&self.parts), Arc::clone(&self.ctx));
            *a = Some(crate::pipe_ahead::Ahead::start(crate::pipe_ahead::keys(motion), move |k| parts.make(&ctx, k).ok()));
        }
    }

    /// Wraps (once) a wgpu colour texture of `format` for a render target
    /// view (the GS path's targets: game frame buffers, UI layers).
    fn wrap_as(&mut self, tex: &gpu::Texture, format: DXGI_FORMAT) -> Option<D3D12_CPU_DESCRIPTOR_HANDLE> {
        if format == COLOR_FORMAT {
            return self.wrap(tex, false);
        }
        let raw = tex.raw_dx12()?;
        let key = raw.as_raw() as usize;
        let frame = self.frame;
        if !self.colors.contains_key(&key) {
            let s = tex.size();
            let img = Image::from_raw(&self.ctx, raw, format, s.width, s.height, 1, ImageUsage::COLOR_TARGET).ok()?;
            self.colors.insert(key, Wrapped { color: img, _tex: tex.clone(), last: frame });
        }
        let w = self.colors.get_mut(&key)?;
        w.last = frame;
        Some(w.color.rtv())
    }

    /// Wraps (once) a wgpu texture for a render target or depth view.
    fn wrap(&mut self, tex: &gpu::Texture, depth: bool) -> Option<D3D12_CPU_DESCRIPTOR_HANDLE> {
        let raw = tex.raw_dx12()?;
        let key = raw.as_raw() as usize;
        let frame = self.frame;
        let map = if depth { &mut self.depths } else { &mut self.colors };
        if !map.contains_key(&key) {
            let s = tex.size();
            let (format, usage) = if depth {
                // Sampleable (the shadow map reads it) when sor-gpu made
                // it typeless for its texture use.
                // SAFETY: live resource.
                let typeless = unsafe { raw.GetDesc() }.Format == DXGI_FORMAT_R32_TYPELESS;
                (DEPTH_FORMAT, if typeless { ImageUsage::DEPTH_TARGET | ImageUsage::SAMPLED } else { ImageUsage::DEPTH_TARGET })
            } else {
                (COLOR_FORMAT, ImageUsage::COLOR_TARGET | ImageUsage::SAMPLED)
            };
            let img = Image::from_raw(&self.ctx, raw, format, s.width, s.height, 1, usage).ok()?;
            map.insert(key, Wrapped { color: img, _tex: tex.clone(), last: frame });
        }
        let w = map.get_mut(&key)?;
        w.last = frame;
        Some(if depth { w.color.dsv() } else { w.color.rtv() })
    }

    /// Records `items` into `target`, in order; returns the command buffer to queue with the
    /// frame's others (None: nothing to draw, or `SOR_DX12_OWN_LIST=1`, the
    /// old way that executes a list of its own here).
    pub fn encode(&mut self, target: &DxTarget, items: &[&Item]) -> Option<gpu::CommandBuffer> {
        let Some(rtv) = self.wrap(target.color, false) else { return None };
        let dsv = match target.depth {
            Some(d) => match self.wrap(d, true) {
                Some(h) => Some(h),
                None => return None,
            },
            None => None,
        };
        let mrtv = match target.motion {
            Some(m) => match self.wrap_as(m, MOTION_FORMAT) {
                Some(h) => Some(h),
                None => return None,
            },
            None => None,
        };
        let ctx = self.ctx.clone();
        self.sweep_kept();
        let color_key = target.color.raw_dx12().map_or(0, |r| r.as_raw() as usize);
        let depth_key = target.depth.and_then(|d| d.raw_dx12()).map(|r| r.as_raw() as usize);
        self.prep.motion = mrtv.is_some();
        // Models and level geometry, fx items (particles, decals, water)
        // and planar shadows, in item order, all on one list.
        let mut draws: Vec<Draw> = Vec::new();
        let mut run: Vec<&Item> = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let fx = matches!(item, Item::Fx(_) | Item::Shadows(_));
            if !fx {
                run.push(item);
            }
            if (fx || i + 1 == items.len()) && !run.is_empty() {
                let recs = self.prep.prepare(&target.t, &run);
                run.clear();
                // Persistent path: instanced groups, as Vulkan draws them
                // (same order, so the same pictures).
                let groups = if self.persist.is_some() { crate::vk::instance_groups(&recs) } else { crate::vk::Groups::singles(recs.len()) };
                let mut poses = HashMap::new();
                for g in groups.iter() {
                    if let Some(d) = self.scene_draw(&ctx, &recs, g, &mut poses) {
                        draws.push(d);
                    }
                }
            }
            match item {
                Item::Fx(set) => self.fx_draws(&target.t, set, depth_key, &mut draws),
                Item::Shadows(s) => self.shadow_draws(&target.t, color_key, depth_key, s, &mut draws),
                _ => {}
            }
        }

        self.flush_uploads();
        if self.prep.unseen {
            draws.clear();
        }
        if draws.is_empty() {
            return None;
        }
        self.prep.stats.segments += 1;
        if own_list() {
            // Old way: a list of our own, executed now (the GPU waits for
            // it while it is recorded).
            let cl = match self.frames.begin() {
                Ok(cl) => cl.clone(),
                Err(e) => {
                    eprintln!("native dx12: {e}");
                    return None;
                }
            };
            self.record_draws(&cl, target, &draws, rtv, dsv, mrtv, color_key);
            if let Err(e) = self.frames.submit() {
                eprintln!("native dx12: submit: {e}");
            }
            self.slots[self.cur].wait = self.frames_value();
            return None;
        }
        // Into a sor-gpu command buffer that the caller queues with the
        // rest of the frame (as Vulkan's `VkNative::encode`): no submit
        // here, so the GPU is not left waiting while this is recorded.
        let mut enc = self._device.create_command_encoder(&Default::default());
        // The targets are used by raw resource: alive until the commands
        // finish (the renderer may replace them before this is submitted).
        for t in [Some(target.color), target.depth, target.motion].into_iter().flatten() {
            enc.keep_alive(t.keep_alive());
        }
        enc.record_dx12(|_, cmd| match cmd.list.cast::<ID3D12GraphicsCommandList>() {
            Ok(cl) => self.record_draws(&cl, target, &draws, rtv, dsv, mrtv, color_key),
            Err(e) => eprintln!("native dx12: list: {e}"),
        });
        let v = self.ext_next;
        self.ext_next += 1;
        enc.signal_dx12(self.ext_fence.clone(), v);
        self.slots[self.cur].ext_wait = v;
        Some(enc.finish())
    }

    /// Records `draws` into `cl` (targets moved in and out on the
    /// enhanced-barrier path).
    #[allow(clippy::too_many_arguments)]
    fn record_draws(
        &mut self,
        cl: &ID3D12GraphicsCommandList,
        target: &DxTarget,
        draws: &[Draw],
        rtv: D3D12_CPU_DESCRIPTOR_HANDLE,
        dsv: Option<D3D12_CPU_DESCRIPTOR_HANDLE>,
        mrtv: Option<D3D12_CPU_DESCRIPTOR_HANDLE>,
        color_key: usize,
    ) {
        let ctx = self.ctx.clone();
        let cl = cl.clone();
        // Colour, and the motion vectors for models/levels when the target
        // has them (fx and shadow pipelines have one target).
        let colors = [(rtv, None), (mrtv.unwrap_or(rtv), None)];
        let bind = |mv: bool| {
            rhi_dx12::cmd::begin_rendering(
                &ctx,
                &cl,
                &Targets {
                    color: &colors[..1 + (mv && mrtv.is_some()) as usize],
                    depth: dsv.map(|h| (h, None)),
                    extent: Extent { width: target.t.size[0], height: target.t.size[1] },
                },
            );
        };
        // sor-gpu's textures rest in DIRECT_QUEUE_COMMON (wgpu left them in
        // the target states): move the targets in, and back at the end.
        let handover: Vec<(ID3D12Resource, Use)> = if rhi_dx12::cmd::layouts_on() {
            [
                target.color.raw_dx12().map(|r| (r, Use::COLOR_TARGET)),
                target.depth.and_then(|d| d.raw_dx12()).map(|r| (r, Use::DEPTH_TARGET)),
                target.motion.and_then(|m| m.raw_dx12()).map(|r| (r, Use::COLOR_TARGET)),
            ]
            .into_iter()
            .flatten()
            .collect()
        } else {
            Vec::new()
        };
        for (r, u) in &handover {
            rhi_dx12::cmd::transition_raw(&cl, r, Use::SAMPLED, *u);
        }
        let wants_mv = |d: &Draw| matches!(d, Draw::Scene { pipe, .. } if pipe.motion);
        let mut cur_mv = draws.first().is_some_and(wants_mv);
        bind(cur_mv);
        // Realistic blood reads the depth: while its draws run, the depth is
        // a texture and only the colour is bound.
        let mut decal_depth: Option<ID3D12Resource> = None;
        // What is bound: pipeline (with heaps and root signature), blend
        // factor and tables; only changes are recorded (a new root
        // signature drops every root argument, so the tables go again).
        let mut bound: Option<(PipeKey, f32, [(u32, u32); 3])> = None;
        let none = (u32::MAX, u32::MAX);
        for d in draws {
            let decal = match d {
                Draw::Fx(f) => f.decal.clone(),
                _ => None,
            };
            if decal.is_some() != decal_depth.is_some() {
                match (&decal, decal_depth.take()) {
                    (Some(z), _) => {
                        rhi_dx12::cmd::transition_raw(&cl, z, Use::DEPTH_TARGET, Use::SAMPLED);
                        rhi_dx12::cmd::begin_rendering(
                            &ctx,
                            &cl,
                            &Targets {
                                color: &colors[..1],
                                depth: None,
                                extent: Extent { width: target.t.size[0], height: target.t.size[1] },
                            },
                        );
                        decal_depth = Some(z.clone());
                        bound = None;
                    }
                    (None, Some(z)) => {
                        rhi_dx12::cmd::transition_raw(&cl, &z, Use::SAMPLED, Use::DEPTH_TARGET);
                        cur_mv = wants_mv(d);
                        bind(cur_mv);
                        bound = None;
                    }
                    (None, None) => {}
                }
            }
            let mv = wants_mv(d);
            if decal_depth.is_none() && mv != cur_mv {
                bind(mv);
                cur_mv = mv;
            }
            match d {
                Draw::Scene { pipe, sets, mat, count, roots, fix, instances, index } => {
                    let Some(p) = self.pipes.get(pipe) else { continue };
                    let (mut b_fix, mut b_sets) = (f32::NAN, [none; 3]);
                    match bound {
                        Some((bp, f, s)) if bp == *pipe => (b_fix, b_sets) = (f, s),
                        _ => p.bind(&cl),
                    }
                    if b_fix.to_bits() != fix.to_bits() {
                        // SAFETY: recording list.
                        unsafe { cl.OMSetBlendFactor(Some(&[*fix; 4])) };
                    }
                    let want = [sets[0].key(), sets[1].key(), mat.as_ref().map_or(none, |m| m.key())];
                    for i in 0..2 {
                        if b_sets[i] != want[i] {
                            p.bind_set(&cl, i, &sets[i]);
                        }
                    }
                    if let Some(ms) = mat {
                        if b_sets[2] != want[2] {
                            p.bind_set(&cl, 2, ms);
                        }
                    }
                    bound = Some((*pipe, *fix, want));
                    bind_roots(p, &cl, roots);
                    // SAFETY: recording list with pipeline, root tables and
                    // targets set; the index buffer is one of the mesh's.
                    unsafe {
                        match index {
                            Some((view, first)) => {
                                cl.IASetIndexBuffer(Some(view));
                                cl.DrawIndexedInstanced(*count, *instances, *first, 0, 0);
                            }
                            None => cl.DrawInstanced(*count, *instances, 0, 0),
                        }
                    }
                }
                Draw::Fx(f) => {
                    bound = None;
                    self.record_fx(&cl, f)
                }
                Draw::Shadow(sd) => {
                    bound = None;
                    let extent = Extent { width: target.t.size[0], height: target.t.size[1] };
                    self.record_shadow(&cl, sd, color_key, rtv, dsv, extent);
                }
            }
        }
        if let Some(z) = decal_depth.take() {
            rhi_dx12::cmd::transition_raw(&cl, &z, Use::SAMPLED, Use::DEPTH_TARGET);
        }
        rhi_dx12::cmd::end_rendering(&ctx, &cl);
        for (r, u) in &handover {
            rhi_dx12::cmd::transition_raw(&cl, r, *u, Use::SAMPLED);
        }
    }

    /// Descriptor sets and count for one model or level record (`None`:
    /// its mesh, texture or pipeline is missing).
    fn scene_draw(&mut self, ctx: &Arc<Context>, recs: &[Rec], g: &[usize], poses: &mut HashMap<usize, (usize, u64)>) -> Option<Draw> {
        let ctx = ctx.clone();
        let r = &recs[g[0]];
        let pipe = match r {
            Rec::Model { pipe, .. } | Rec::Stage { pipe, .. } => *pipe,
        };
        if let Err(e) = self.pipeline(pipe) {
            eprintln!("native dx12: pipeline {pipe:?}: {e}");
            return None;
        }
        let (tex, sampler) = match r {
            Rec::Model { tex, sampler, .. } | Rec::Stage { tex, sampler, .. } => (*tex, *sampler),
        };
        if let Tex::Native(k) = tex {
            if !self.textures.contains_key(&k) {
                return None;
            }
        }
        // Material draws: their maps must be here too.
        let material = match r {
            Rec::Model { material, .. } | Rec::Stage { material, .. } => material,
        };
        if let Some((k, _)) = material {
            if pipe.material && !self.materials.contains_key(k) {
                return None;
            }
        }
        match r {
            Rec::Model { mesh, .. } if !self.meshes.contains_key(mesh) => return None,
            Rec::Stage { mesh, .. } if !self.stage_meshes.contains_key(mesh) => return None,
            _ => {}
        }
        if self.persist.is_some() {
            return self.scene_draw_kept(&ctx, recs, g, poses, pipe, tex, sampler);
        }
        let set1 = self.alloc_set(2);
        {
            let img = match tex {
                Tex::Dummy => &self.dummy,
                Tex::Native(k) => &self.textures[&k],
            };
            let pool = &self.slots[self.cur].pools[self.slots[self.cur].pool_at];
            pool.write_image(&set1, 0, 0, BindKind::Texture, img);
            pool.write_sampler(&set1, 1, &self.samplers[sampler]);
        }
        let mat = match material {
            Some((k, mp)) if pipe.material => {
                let ms = self.alloc_set(8);
                let slot = &mut self.slots[self.cur];
                let u = slot.arena.alloc(&ctx, bytemuck::bytes_of(mp));
                let pool = &slot.pools[slot.pool_at];
                let (nm, rm) = &self.materials[k];
                pool.write_buffer(&ms, 0, BindKind::Uniform, &slot.arena.chunks[u.0], u.1, std::mem::size_of_val(mp) as u64);
                pool.write_image(&ms, 1, 0, BindKind::Texture, nm);
                pool.write_image(&ms, 2, 0, BindKind::Texture, rm);
                pool.write_sampler(&ms, 3, &self.samplers[5]);
                Some(ms)
            }
            _ => None,
        };
        match r {
            Rec::Model { params, mesh, joints, prev_joints, vertices, continuous, .. } => {
                let set0 = self.alloc_set(0);
                let mats = |j: &[sor_native::items::Mat4]| -> Vec<u8> {
                    if j.is_empty() {
                        vec![0u8; 64]
                    } else {
                        bytemuck::cast_slice(j).to_vec()
                    }
                };
                let jb = mats(joints);
                let pb = mats(prev_joints.as_ref().unwrap_or(joints));
                let slot = &mut self.slots[self.cur];
                let u = slot.arena.alloc(&ctx, bytemuck::bytes_of(params));
                let j = slot.arena.alloc(&ctx, &jb);
                let pj = slot.arena.alloc(&ctx, &pb);
                let m = &self.meshes[mesh];
                let pool = &slot.pools[slot.pool_at];
                let ch = &slot.arena.chunks;
                pool.write_buffer(&set0, 0, BindKind::Uniform, &ch[u.0], u.1, std::mem::size_of_val(params) as u64);
                pool.write_buffer(&set0, 1, BindKind::StorageRead, &m.verts, 0, m.vsize);
                match (&m.tris_cont, *continuous) {
                    (Some((t, size)), true) => pool.write_buffer(&set0, 2, BindKind::StorageRead, t, 0, *size),
                    _ => pool.write_buffer(&set0, 2, BindKind::StorageRead, &m.tris, 0, m.tsize),
                }
                pool.write_buffer(&set0, 3, BindKind::StorageRead, &ch[j.0], j.1, jb.len() as u64);
                pool.write_buffer(&set0, 4, BindKind::StorageRead, &ch[pj.0], pj.1, pb.len() as u64);
                let fix = if matches!(pipe.blend, Blend::AlphaFix(_)) { params.misc[3] } else { 1.0 };
                Some(Draw::Scene { pipe, sets: [set0, set1], mat, count: *vertices, roots: ([(0, 0, 0); 4], 0), fix, instances: 1, index: None })
            }
            Rec::Stage { params, mesh, first, count, per, .. } => {
                let set0 = self.alloc_set(1);
                let slot = &mut self.slots[self.cur];
                let u = slot.arena.alloc(&ctx, bytemuck::bytes_of(params));
                let m = &self.stage_meshes[mesh];
                let pool = &slot.pools[slot.pool_at];
                let ch = &slot.arena.chunks;
                pool.write_buffer(&set0, 0, BindKind::Uniform, &ch[u.0], u.1, std::mem::size_of_val(params) as u64);
                pool.write_buffer(&set0, 1, BindKind::StorageRead, &m.verts, 0, m.vsize);
                // The group's triangles from the view's start: D3D's
                // SV_VertexID starts at 0 whatever the draw's start.
                pool.write_buffer(&set0, 2, BindKind::StorageRead, &m.tris, *first as u64 * 4, *count as u64 * 4);
                Some(Draw::Scene { pipe, sets: [set0, set1], mat, count: count * per, roots: ([(0, 0, 0); 4], 0), fix: 1.0, instances: 1, index: None })
            }
        }
    }

    /// Table 1 of a draw, a texture (there already) and its sampler: kept on
    /// the persistent path.
    fn tex_group(&mut self, tex: Tex, sampler: usize) -> DescriptorSet {
        let kept = self.persist.is_some();
        let raw = match tex {
            Tex::Dummy => &self.dummy,
            Tex::Native(k) => &self.textures[&k],
        };
        let key = (raw.raw.as_raw() as usize, sampler);
        if let Some(s) = self.persist.as_ref().and_then(|p| p.tex.get(&key).cloned()) {
            return s;
        }
        let s = if kept { self.keep_set(2) } else { self.alloc_set(2) };
        let img = match tex {
            Tex::Dummy => &self.dummy,
            Tex::Native(k) => &self.textures[&k],
        };
        let slot = &self.slots[self.cur];
        let pool = if kept { self.keep_pool() } else { &slot.pools[slot.pool_at] };
        pool.write_image(&s, 0, 0, BindKind::Texture, img);
        pool.write_sampler(&s, 1, &self.samplers[sampler]);
        if let Some(p) = self.persist.as_mut() {
            p.tex.insert(key, s.clone());
        }
        s
    }

    /// `scene_draw` on the persistent path: kept tables, and the draw's
    /// parameters and joints as root views into this frame's data.
    /// `g`: the records drawn as one instanced draw (one, or models that
    /// share pipeline, mesh and texture: `vk::instance_groups`). `poses`:
    /// where a pose of `recs` is in the frame's data, by `Joints::id`.
    fn scene_draw_kept(&mut self, ctx: &Arc<Context>, recs: &[Rec], g: &[usize], poses: &mut HashMap<usize, (usize, u64)>, pipe: PipeKey, tex: Tex, sampler: usize) -> Option<Draw> {
        let r = &recs[g[0]];
        let set1 = self.tex_group(tex, sampler);
        let mut roots: Roots = ([(0, 0, 0); 4], 0);
        let addr = |slot: &Slot, u: (usize, u64)| slot.arena.chunks[u.0].address() + u.1;
        let material = match r {
            Rec::Model { material, .. } | Rec::Stage { material, .. } => material,
        };
        let mat = match material {
            Some((k, mp)) if pipe.material => {
                let ms = match self.persist.as_ref().and_then(|p| p.mat.get(k).cloned()) {
                    Some(s) => s,
                    None => {
                        let s = self.keep_set(8);
                        let (nm, rm) = &self.materials[k];
                        let pool = self.keep_pool();
                        pool.write_image(&s, 1, 0, BindKind::Texture, nm);
                        pool.write_image(&s, 2, 0, BindKind::Texture, rm);
                        pool.write_sampler(&s, 3, &self.samplers[5]);
                        self.persist.as_mut().expect("persistent").mat.insert(*k, s.clone());
                        s
                    }
                };
                let slot = &mut self.slots[self.cur];
                let u = slot.arena.alloc(ctx, bytemuck::bytes_of(mp));
                roots.0[roots.1 as usize] = (2, 0, addr(slot, u));
                roots.1 += 1;
                Some(ms)
            }
            _ => None,
        };
        match r {
            Rec::Model { params, mesh, joints, prev_joints, vertices, continuous, indexed, .. } => {
                let set0 = match self.persist.as_ref().and_then(|p| p.model.get(&(*mesh, *continuous)).cloned()) {
                    Some(s) => s,
                    None => {
                        let s = self.keep_set(0);
                        let m = &self.meshes[mesh];
                        let pool = self.keep_pool();
                        pool.write_buffer(&s, 1, BindKind::StorageRead, &m.verts, 0, m.vsize);
                        match (&m.tris_cont, *continuous) {
                            (Some((t, size)), true) => pool.write_buffer(&s, 2, BindKind::StorageRead, t, 0, *size),
                            _ => pool.write_buffer(&s, 2, BindKind::StorageRead, &m.tris, 0, m.tsize),
                        }
                        self.persist.as_mut().expect("persistent").model.insert((*mesh, *continuous), s.clone());
                        s
                    }
                };
                // As the old path binds them: no joints = one zero matrix.
                fn mats(j: &[sor_native::items::Mat4]) -> &[u8] {
                    const ZERO: [u8; 64] = [0; 64];
                    if j.is_empty() {
                        &ZERO
                    } else {
                        bytemuck::cast_slice(j)
                    }
                }
                // Every instance's parameters back to back, its joints and
                // last frame's joints wherever they were written, or copied
                // where those are not in one chunk (as vk.rs scene_draws).
                let slot = &mut self.slots[self.cur];
                let mut rps = Vec::with_capacity(g.len());
                let mut at: Vec<[(usize, u64); 2]> = Vec::with_capacity(g.len());
                let mut put = |j: &sor_native::items::Joints| *poses.entry(j.id()).or_insert_with(|| slot.arena.alloc(ctx, mats(j)));
                for &k in g {
                    let Rec::Model { params, joints, prev_joints, jlerp, .. } = &recs[k] else { continue };
                    let prev = prev_joints.as_ref().unwrap_or(joints);
                    at.push([put(joints), put(prev)]);
                    rps.push(crate::RhiModelParams {
                        p: *params,
                        jcount: [joints.len().max(1) as u32, prev.len().max(1) as u32, 0, 0],
                        jmix: crate::RhiModelParams::jmix(*jlerp, *indexed),
                    });
                }
                let mut base = [(0, 0); 2];
                for (kind, base) in base.iter_mut().enumerate() {
                    if at.iter().any(|a| a[kind].0 != at[0][kind].0) {
                        let mut all: Vec<u8> = Vec::new();
                        for (rp, &k) in rps.iter_mut().zip(g) {
                            let Rec::Model { joints, prev_joints, .. } = &recs[k] else { continue };
                            rp.jcount[2 + kind] = (all.len() / 64) as u32;
                            all.extend_from_slice(mats(if kind == 0 { joints } else { prev_joints.as_ref().unwrap_or(joints) }));
                        }
                        *base = slot.arena.alloc(ctx, &all);
                    } else {
                        *base = at.iter().map(|a| a[kind]).min().unwrap_or_default();
                        for (rp, a) in rps.iter_mut().zip(&at) {
                            rp.jcount[2 + kind] = ((a[kind].1 - base.1) / 64) as u32;
                        }
                    }
                }
                let u = slot.arena.alloc(ctx, bytemuck::cast_slice(&rps));
                let (u, j, pj) = (addr(slot, u), addr(slot, base[0]), addr(slot, base[1]));
                for (b, a) in [(0u32, u), (3, j), (4, pj)] {
                    roots.0[roots.1 as usize] = (0, b, a);
                    roots.1 += 1;
                }
                let fix = if matches!(pipe.blend, Blend::AlphaFix(_)) { params.misc[3] } else { 1.0 };
                let m = &self.meshes[mesh];
                let index = indexed.then(|| match (&m.tris_cont, *continuous) {
                    (Some((t, _)), true) => (t.index_view(true), 0),
                    _ => (m.tris.index_view(true), 0),
                });
                Some(Draw::Scene { pipe, sets: [set0, set1], mat, count: *vertices, roots, fix, instances: rps.len() as u32, index })
            }
            Rec::Stage { params, mesh, first, count, per, indexed, .. } => {
                let set0 = match self.persist.as_ref().and_then(|p| p.stage.get(mesh).cloned()) {
                    Some(s) => s,
                    None => {
                        let s = self.keep_set(1);
                        let m = &self.stage_meshes[mesh];
                        self.keep_pool().write_buffer(&s, 1, BindKind::StorageRead, &m.verts, 0, m.vsize);
                        self.persist.as_mut().expect("persistent").stage.insert(*mesh, s.clone());
                        s
                    }
                };
                let tris = self.stage_meshes[mesh].tris.address() + u64::from(*first) * 4;
                let slot = &mut self.slots[self.cur];
                let u = slot.arena.alloc(ctx, bytemuck::bytes_of(params));
                roots.0[roots.1 as usize] = (0, 0, addr(slot, u));
                roots.0[roots.1 as usize + 1] = (0, 2, tris);
                roots.1 += 2;
                let index = self.stage_meshes[mesh].indices.as_ref().filter(|_| *indexed).map(|b| (b.index_view(true), first * 3));
                Some(Draw::Scene { pipe, sets: [set0, set1], mat, count: count * per, roots, fix: 1.0, instances: 1, index })
            }
        }
    }

    /// Records pending uploads on a list of their own and executes it
    /// (buffers go back to COMMON after it, where draws can read them).
    fn flush_uploads(&mut self) {
        if self.uploads.is_empty() {
            return;
        }
        // Uploads on their own list first: buffers go back to COMMON after
        // it, where draws can read them (implicit promotion).
        let uploads = std::mem::take(&mut self.uploads);
        if !uploads.is_empty() {
            match self.frames.begin() {
                Ok(cl) => {
                    record_uploads(cl, &uploads);
                    if let Err(e) = self.frames.submit() {
                        eprintln!("native dx12: upload submit: {e}");
                    }
                }
                Err(e) => eprintln!("native dx12: {e}"),
            }
        }
        let slot_garbage = &mut self.slots[self.cur].garbage;
        for u in uploads {
            match u {
                Upload::Buffer { src, .. } => slot_garbage.buffers.push(src),
                Upload::Image { src, .. } => slot_garbage.buffers.extend(src.into_iter().map(|s| s.0)),
            }
        }
        self.slots[self.cur].wait = self.frames.last_value();
    }

    /// The fence value of the last list submitted.
    fn frames_value(&self) -> u64 {
        self.frames.last_value()
    }
}

fn new_pool(ctx: &Arc<Context>) -> DescriptorPool {
    DescriptorPool::with_capacity(ctx, POOL_VIEWS, POOL_SAMPLERS).unwrap_or_else(|e| panic!("native: descriptor pool: {e} ({})", ctx.view_heap_report()))
}

/// SAFETY of the calls: `cl` is recording; resources are live until the
/// slot's fence passes.
/// A set of `layout` from `slot`'s pools (a new pool when they are full).
fn alloc_in(ctx: &Arc<Context>, slot: &mut Slot, layout: &SetLayout) -> DescriptorSet {
    loop {
        if slot.pool_at == slot.pools.len() {
            slot.pools.push(new_pool(ctx));
        }
        match slot.pools[slot.pool_at].alloc(layout) {
            Ok(s) => return s,
            Err(_) => slot.pool_at += 1,
        }
    }
}

fn record_uploads(cl: &ID3D12GraphicsCommandList, uploads: &[Upload]) {
    for u in uploads {
        match u {
            Upload::Buffer { src, dst, size } => unsafe {
                cl.CopyBufferRegion(dst, 0, &src.raw, 0, *size);
            },
            Upload::Image { src, dst, format } => {
                rhi_dx12::cmd::transition_raw(cl, dst, Use::UNDEFINED, Use::COPY_DST);
                for (level, (buf, w, h, pitch)) in src.iter().enumerate() {
                    let to = D3D12_TEXTURE_COPY_LOCATION {
                        // SAFETY: borrowed COM pointer for the call (never released by it).
                        pResource: unsafe { std::mem::transmute_copy(dst) },
                        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: level as u32 },
                    };
                    let from = D3D12_TEXTURE_COPY_LOCATION {
                        // SAFETY: as above.
                        pResource: unsafe { std::mem::transmute_copy(&buf.raw) },
                        Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                            PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                                Offset: 0,
                                Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                                    Format: *format,
                                    Width: *w,
                                    Height: *h,
                                    Depth: 1,
                                    RowPitch: *pitch,
                                },
                            },
                        },
                    };
                    // SAFETY: recording; locations describe live resources.
                    unsafe { cl.CopyTextureRegion(&to, 0, 0, 0, &from, None) };
                }
                rhi_dx12::cmd::transition_raw(cl, dst, Use::COPY_DST, Use::SAMPLED);
            }
        }
    }
}

/// Waits until `fence` reaches `value` (0: nothing to wait for), at most
/// 2 s: a command buffer `encode` handed back may never be submitted (the
/// caller dropped its queue), and then its value only comes with a later
/// one.
fn wait_fence(fence: &ID3D12Fence, value: u64) {
    if value == 0 {
        return;
    }
    let t = std::time::Instant::now();
    // SAFETY: live fence.
    while unsafe { fence.GetCompletedValue() } < value {
        if t.elapsed().as_secs() >= 2 {
            eprintln!("native dx12: gave up waiting for fence value {value}");
            return;
        }
        std::thread::yield_now();
    }
}

/// `SOR_DX12_OWN_LIST=1`: the old way, a list of our own executed in
/// `encode` (the caller has submitted its work before).
pub fn own_list() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_DX12_OWN_LIST").is_ok_and(|v| v == "1"))
}

impl Drop for Dx12Native {
    fn drop(&mut self) {
        let _ = self.frames.wait_all();
        wait_fence(&self.ext_fence, self.ext_next - 1);
    }
}
