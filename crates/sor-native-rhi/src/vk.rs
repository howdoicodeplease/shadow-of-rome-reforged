//! Vulkan: native scene items recorded with `rhi-vk` into wgpu's own
//! command stream.
//!
//! Each hand-over is a command buffer made by [`rhi_vk::shared::record`]:
//! wgpu submits it between its own, in one `queue.submit`, so it runs in
//! place with no extra queue submissions. The integration first ends wgpu's
//! use of the target with an empty render pass (colour then in
//! `COLOR_ATTACHMENT_OPTIMAL`, depth in the layout wgpu-hal derives for a
//! depth-write, stencil-read attachment), and this module records with the
//! same layouts and full memory barriers before and after, so wgpu's
//! tracking stays right.

use sor_fast::HashMap;
use std::sync::Arc;

use rhi_vk::ash::vk;
use rhi_vk::pipeline::{Binding, DescriptorPool, Pipeline, SetLayout};
use rhi_vk::resource::{Buffer, Image, MemoryLocation};
use rhi_vk::shader::{Shader, Stage};
use rhi_vk::Context;
use sor_native::items::{Blend, DepthTest, Item, MeshKey, ModelMesh, StageMesh};

use crate::prep_more::FxKey;
use crate::{sampler_descs, texture_levels, Kind, PipeKey, Prep, Rec, Target, Tex, SAMPLERS};

/// Sampler slot the material maps are read with (smooth, repeating).
const MATERIAL_SAMPLER: usize = 5;

mod fs;
mod fx;
pub mod gs;
mod shadow;

pub const COLOR_FORMAT: vk::Format = vk::Format::R16G16B16A16_SFLOAT;
pub const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;
/// The layout wgpu-hal leaves a `Depth32Float` attachment in after a pass
/// that writes depth with no stencil ops (`DEPTH_WRITE | STENCIL_READ`,
/// `wgpu_hal::vulkan::conv::derive_image_layout`).
/// Records raw Vulkan commands into a sor-gpu command buffer (between
/// full barriers), in order with the renderer's other work.
/// `keep`: what the commands use by raw handle (targets, views), kept
/// alive until they finish: the renderer may drop or replace a target
/// before this command buffer is submitted.
pub(crate) fn record(device: &gpu::Device, keep: Vec<Keep>, f: impl FnOnce(vk::CommandBuffer)) -> Option<gpu::CommandBuffer> {
    let mut enc = device.create_command_encoder(&gpu::CommandEncoderDescriptor { label: Some("native vk") });
    for k in keep {
        enc.keep_alive(k);
    }
    enc.record_vk(|_, cb| f(cb));
    Some(enc.finish())
}

pub(crate) type Keep = Arc<dyn std::any::Any + Send + Sync>;

pub const DEPTH_LAYOUT: vk::ImageLayout = vk::ImageLayout::GENERAL;

/// Frames of per-draw data in flight.
const SLOTS: usize = 3;
const CHUNK: u64 = 4 << 20;
const ALIGN: u64 = 256;
const SETS_PER_POOL: u32 = 4096;
/// Persistent path: room bound for one draw's joint matrices (dynamic
/// storage range); a draw with more gets a set of its own.
const JOINT_RANGE: u64 = 1024 * 64;

/// The stretch of the draw buffer a draw's poses lie in.
struct Reach(u32, u32);

impl Default for Reach {
    fn default() -> Self {
        Reach(u32::MAX, 0)
    }
}

impl Reach {
    /// `n` matrices at `off`.
    fn add(&mut self, off: u32, n: u32) {
        self.0 = self.0.min(off);
        self.1 = self.1.max(off + n * 64);
    }
    /// Where a binding of them starts.
    fn start(&self) -> u32 {
        self.0 / ALIGN as u32 * ALIGN as u32
    }
    /// One binding sees them all.
    fn fits(&self) -> bool {
        u64::from(self.1 - self.start()) <= JOINT_RANGE
    }
}
/// Persistent path: most instances in one model draw.
pub(crate) const MAX_INSTANCES: usize = 64;
/// Persistent path: first size of a slot's draw buffer.
const DRAW_BUF: u64 = 8 << 20;
/// Persistent path: sets left behind (their mesh, texture or draw buffer
/// gone) before every cached set is dropped and made again.
const LEAK_MAX: u32 = 16384;

/// `SOR_RHI_PERSIST=0`: every model/level draw writes descriptor sets of
/// its own each frame (the path before Dec 18 2026). Default on: the sets
/// of a mesh, texture and material are made once and kept; per draw only
/// its parameters and joints are written into the frame's draw buffer and
/// bound by dynamic offset.
pub fn persist_on() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_RHI_PERSIST").map_or(true, |v| v != "0"))
}

/// Kept descriptor sets of the persistent path (see `persist_on`), from
/// pools that are never reset per frame.
#[derive(Default)]
struct Persist {
    pools: Vec<DescriptorPool>,
    in_pool: u32,
    /// (mesh, continuous strip, draw buffer) -> model group 0.
    model: HashMap<(MeshKey, bool, vk::Buffer), vk::DescriptorSet>,
    /// (mesh, draw buffer) -> level group 0.
    stage: HashMap<(MeshKey, vk::Buffer), vk::DescriptorSet>,
    /// (image view, sampler) -> group 1.
    tex: HashMap<(vk::ImageView, usize), vk::DescriptorSet>,
    /// (material key, draw buffer) -> group 2.
    mat: HashMap<(u64, vk::Buffer), vk::DescriptorSet>,
    /// Draw buffer -> effect draws' group 0.
    fx: HashMap<vk::Buffer, vk::DescriptorSet>,
    /// Sets no cache entry points at any more.
    leaked: u32,
    /// Counts for tests and stats: sets made, draws bound from kept sets.
    pub made: u64,
    pub reused: u64,
}

/// The target of one hand-over: `sor-render`'s wgpu textures.
pub struct VkTarget<'a> {
    pub color: &'a gpu::Texture,
    pub color_view: &'a gpu::TextureView,
    pub depth: Option<(&'a gpu::Texture, &'a gpu::TextureView)>,
    /// Motion vectors (`Rg16Float`, the target's size): models and levels
    /// write them as the wgpu backend's `fs_mv` does.
    pub motion: Option<(&'a gpu::Texture, &'a gpu::TextureView)>,
    pub t: Target,
}

/// Format of the motion-vector target (`sor_native::backend::MOTION_FORMAT`).
pub const MOTION_FORMAT: vk::Format = vk::Format::R16G16_SFLOAT;

/// Host-visible memory for one frame's parameters and uploads.
struct Arena {
    chunks: Vec<Buffer>,
    /// Chunk in use and the bytes used in it.
    at: (usize, u64),
    /// Uploads larger than a chunk.
    big: Vec<Buffer>,
}

fn new_chunk(ctx: &Arc<Context>) -> Buffer {
    Buffer::new(
        ctx,
        CHUNK,
        vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::VERTEX_BUFFER,
        MemoryLocation::CpuToGpu,
        "native frame data",
    )
    .expect("native: host memory")
}

impl Arena {
    fn alloc(&mut self, ctx: &Arc<Context>, data: &[u8]) -> (vk::Buffer, u64) {
        let n = data.len() as u64;
        if n > CHUNK / 2 {
            let b = Buffer::with_data(
                ctx,
                data,
                vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::VERTEX_BUFFER,
                "native big upload",
            )
            .expect("native: host memory");
            let raw = b.raw;
            self.big.push(b);
            return (raw, 0);
        }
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
        let c = &mut self.chunks[self.at.0];
        c.write(off as usize, data);
        self.at.1 = off + n;
        (c.raw, off)
    }

    fn reset(&mut self) {
        self.at = (0, 0);
        self.big.clear();
    }
}

/// Things dropped while the GPU may still use them.
#[derive(Default)]
struct Garbage {
    buffers: Vec<Buffer>,
    pools: Vec<DescriptorPool>,
    images: Vec<Image>,
    wgpu: Vec<gpu::Texture>,
    views: Vec<gpu::TextureView>,
}

struct Slot {
    /// Meshlet culling's indirect draws (`cull`), grown as needed.
    cull_buf: Option<Buffer>,
    arena: Arena,
    pools: Vec<DescriptorPool>,
    pool_at: usize,
    sets_in_pool: u32,
    garbage: Garbage,
    /// Persistent path: the frame's draw parameters and joints (bound by
    /// dynamic offset), and the bytes used in it.
    draw_buf: Option<Buffer>,
    draw_at: u64,
    /// The wgpu submission that holds this slot's last commands.
    wait: Option<gpu::SubmissionIndex>,
    /// Recorded since the last submission.
    dirty: bool,
}

/// A copy waiting for the next hand-over; it owns its staging memory
/// (moved to the slot's garbage once recorded).
enum Upload {
    Buffer { src: Buffer, dst: vk::Buffer },
    Image { src: Vec<Buffer>, dst: vk::Image, levels: Vec<(u32, u32)> },
}

fn staging(ctx: &Arc<Context>, data: &[u8]) -> Buffer {
    Buffer::with_data(ctx, data, vk::BufferUsageFlags::TRANSFER_SRC, "native upload").expect("native: host memory")
}

struct Mesh {
    verts: Buffer,
    tris: Buffer,
    /// Model meshes: the continuous strip (clipping programs).
    tris_cont: Option<Buffer>,
    /// Level meshes: meshlet bounding spheres (`meshlet_cull.wgsl`).
    clusters: Option<Buffer>,
    /// Level meshes: the index buffer (`crate::indexed`).
    indices: Option<Buffer>,
}

/// One stage draw's meshlet culling: its parameters, the mesh's spheres,
/// and where its indirect draws go.
struct CullJob {
    params: (vk::Buffer, u64),
    spheres: (vk::Buffer, u64),
    clusters: u32,
    set: vk::DescriptorSet,
}

/// `meshlet_cull.wgsl`'s `Cull`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CullParams {
    ws: [[f32; 4]; 4],
    rect: [f32; 4],
    range: [u32; 4],
}

/// `SOR_MESHLET_CULL_ALL=1` (tests): every culled cluster is dropped, to
/// see which level draws go through meshlet culling.
fn cull_test_all() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_MESHLET_CULL_ALL").is_ok_and(|v| v == "1"))
}

/// Stage draws with fewer triangles than this are drawn whole.
const CULL_MIN_TRIS: u32 = 2 * crate::MESHLET_TRIS;

/// What the model and level pipelines are made from.
struct Parts {
    shaders: [Shader; 4],
    /// `fs_material` (model.wgsl + shaders/model_material.wgsl).
    material_fs: Shader,
    /// `fs_material` for levels (stage.wgsl + shaders/stage_material.wgsl).
    stage_material_fs: Shader,
    /// The same four fragment shaders writing motion vectors too (model
    /// `fs_mv`, stage `fs_mv`, model and stage `fs_material_mv`), made on
    /// first use.
    mv_fs: std::sync::OnceLock<[Shader; 4]>,
    /// Group 2 of material draws: constants, normal map, rmas map, sampler.
    mat_set: SetLayout,
    model_set: SetLayout,
    stage_set: SetLayout,
    tex_set: SetLayout,
}

impl Parts {
    fn make(&self, ctx: &Arc<Context>, key: PipeKey) -> rhi_vk::Result<Pipeline> {
        if key.motion && self.mv_fs.get().is_none() {
            // Two threads here at once: the first one's are kept.
            let _ = self.mv_fs.set([
                Shader::from_wgsl(ctx, &model_src(persist_on(), false), Stage::Fragment, "fs_mv")?,
                Shader::from_wgsl(ctx, crate::STAGE_WGSL, Stage::Fragment, "fs_mv")?,
                Shader::from_wgsl(ctx, &model_src_material(persist_on()), Stage::Fragment, "fs_material_mv")?,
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
        use rhi_vk::pipeline as p;
        let blend = |src, dst, op| {
            Some(p::Blend { src, dst, op, src_alpha: vk::BlendFactor::ONE, dst_alpha: vk::BlendFactor::ZERO, op_alpha: vk::BlendOp::ADD })
        };
        use vk::BlendFactor as F;
        let blend = match key.blend {
            Blend::Opaque => None,
            Blend::Alpha => blend(F::SRC_ALPHA, F::ONE_MINUS_SRC_ALPHA, vk::BlendOp::ADD),
            Blend::Add => blend(F::SRC_ALPHA, F::ONE, vk::BlendOp::ADD),
            Blend::Subtract => blend(F::SRC_ALPHA, F::ONE, vk::BlendOp::REVERSE_SUBTRACT),
            // FIX is applied in the shader (misc.w).
            Blend::AddFix(_) => blend(F::ONE, F::ONE, vk::BlendOp::ADD),
            Blend::AddDst => blend(F::DST_ALPHA, F::ONE, vk::BlendOp::ADD),
            // Cs * FIX in the shader, Cd * (1 - FIX) by the blend constant.
            Blend::AlphaFix(_) => blend(F::ONE, F::ONE_MINUS_CONSTANT_COLOR, vk::BlendOp::ADD),
        };
        let write = if key.rgb_only {
            vk::ColorComponentFlags::R | vk::ColorComponentFlags::G | vk::ColorComponentFlags::B
        } else {
            vk::ColorComponentFlags::RGBA
        };
        let color = [
            p::ColorTarget { format: COLOR_FORMAT, blend, write },
            p::ColorTarget { format: MOTION_FORMAT, blend: None, write: vk::ColorComponentFlags::RGBA },
        ];
        let color = &color[..1 + key.motion as usize];
        let depth = key.depth.map(|(test, write)| p::Depth {
            format: DEPTH_FORMAT,
            test: true,
            write,
            compare: compare(test),
        });
        Pipeline::graphics(
            ctx,
            &p::GraphicsDesc {
                vertex: vs,
                fragment: Some(fs),
                buffers: &[],
                topology: vk::PrimitiveTopology::TRIANGLE_LIST,
                cull: vk::CullModeFlags::NONE,
                front_ccw: true,
                color,
                depth,
                sets,
                push: 0,
            },
        )
    }
}

/// The Vulkan native scene renderer.
pub struct VkNative {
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
    samplers: [vk::Sampler; SAMPLERS],
    slots: Vec<Slot>,
    cur: usize,
    uploads: Vec<Upload>,
    /// Particles, decals, water (`fx.rs`), made on first use.
    fx: Option<fx::FxState>,
    /// The GS draw path (`gs.rs`), made on first use.
    gs: Option<gs::GsState>,
    /// Planar shadows (`shadow.rs`), made on first use.
    shadow: Option<Box<shadow::ShadowState>>,
    /// Full-screen passes (`fs.rs`), made on first use.
    fs: Option<fs::FsState>,
    /// The last GS flush's uploads: (batch id, slot, uniform set, uniforms,
    /// vertices).
    gs_data: Option<(u64, usize, vk::DescriptorSet, (vk::Buffer, u64), (vk::Buffer, u64))>,
    pub prep: Prep,
    /// Meshlet culling: set layout and compute pipeline (made on first use),
    /// and this encode's jobs.
    cull: Option<(SetLayout, Pipeline)>,
    cull_jobs: Vec<CullJob>,
    /// Kept sets (`persist_on`); None on the old path.
    persist: Option<Persist>,
    /// Last: everything above is freed while wgpu's device lives (when the
    /// renderer was opened on a shared wgpu device).
    device: Option<gpu::Device>,
}

/// The model shader source for the path in use (`persist_on`).
pub(super) fn model_src(persist: bool, _material: bool) -> String {
    if persist { crate::model_wgsl_rhi(crate::MODEL_WGSL) } else { crate::MODEL_WGSL.to_string() }
}

fn model_src_material(persist: bool) -> String {
    let s = crate::model_material_wgsl();
    if persist { crate::model_wgsl_rhi(&s) } else { s }
}

fn compare(t: DepthTest) -> vk::CompareOp {
    match t {
        DepthTest::Always => vk::CompareOp::ALWAYS,
        DepthTest::GreaterEqual => vk::CompareOp::GREATER_OR_EQUAL,
        DepthTest::Greater => vk::CompareOp::GREATER,
        DepthTest::Never => vk::CompareOp::NEVER,
    }
}

fn storage(binding: u32) -> Binding {
    Binding { binding, kind: vk::DescriptorType::STORAGE_BUFFER, count: 1, stages: vk::ShaderStageFlags::VERTEX }
}

fn uniform() -> Binding {
    Binding {
        binding: 0,
        kind: vk::DescriptorType::UNIFORM_BUFFER,
        count: 1,
        stages: vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
    }
}

impl VkNative {
    /// `ctx` must be the context opened on `device`
    /// ([`rhi_vk::shared::open_shared`]). The wgpu device only orders
    /// destruction; the native-only [`VkNative::new_native`] has none.
    pub fn new(ctx: Arc<Context>, device: gpu::Device) -> rhi_vk::Result<Self> {
        Self::build(ctx, Some(device))
    }

    /// Opens the native renderer on a context this crate owns (no wgpu).
    pub fn new_native(ctx: Arc<Context>) -> rhi_vk::Result<Self> {
        Self::build(ctx, None)
    }

    fn build(ctx: Arc<Context>, device: Option<gpu::Device>) -> rhi_vk::Result<Self> {
        let persist = persist_on();
        let model_src = model_src(persist, false);
        let shaders = [
            Shader::from_wgsl(&ctx, &model_src, Stage::Vertex, "vs")?,
            Shader::from_wgsl(&ctx, &model_src, Stage::Fragment, "fs")?,
            Shader::from_wgsl(&ctx, crate::STAGE_WGSL, Stage::Vertex, "vs")?,
            Shader::from_wgsl(&ctx, crate::STAGE_WGSL, Stage::Fragment, "fs")?,
        ];
        let material_fs = Shader::from_wgsl(&ctx, &model_src_material(persist), Stage::Fragment, "fs_material")?;
        // Persistent path: what changes per draw is bound by dynamic offset.
        let (ub, sb) = if persist {
            (vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC, vk::DescriptorType::STORAGE_BUFFER_DYNAMIC)
        } else {
            (vk::DescriptorType::UNIFORM_BUFFER, vk::DescriptorType::STORAGE_BUFFER)
        };
        let dyn_uniform = Binding { kind: ub, ..uniform() };
        let dyn_storage = |b: u32| Binding { kind: sb, ..storage(b) };
        let stage_material_fs = Shader::from_wgsl(&ctx, &crate::stage_material_wgsl(), Stage::Fragment, "fs_material")?;
        let frag = |binding, kind| Binding { binding, kind, count: 1, stages: vk::ShaderStageFlags::FRAGMENT };
        let mat_set = SetLayout::new(
            &ctx,
            &[
                frag(0, ub),
                frag(1, vk::DescriptorType::SAMPLED_IMAGE),
                frag(2, vk::DescriptorType::SAMPLED_IMAGE),
                frag(3, vk::DescriptorType::SAMPLER),
            ],
        )?;
        // Persistent path: the model parameters are an array (instances).
        let model_params = if persist { Binding { kind: sb, ..uniform() } } else { dyn_uniform };
        let model_set = SetLayout::new(&ctx, &[model_params, storage(1), storage(2), dyn_storage(3), dyn_storage(4)])?;
        let stage_set = SetLayout::new(&ctx, &[dyn_uniform, storage(1), storage(2)])?;
        let tex_set = SetLayout::new(
            &ctx,
            &[
                Binding { binding: 0, kind: vk::DescriptorType::SAMPLED_IMAGE, count: 1, stages: vk::ShaderStageFlags::FRAGMENT },
                Binding { binding: 1, kind: vk::DescriptorType::SAMPLER, count: 1, stages: vk::ShaderStageFlags::FRAGMENT },
            ],
        )?;
        let samplers = sampler_descs().map(|d| {
            let (f, m) = (
                if d.linear { vk::Filter::LINEAR } else { vk::Filter::NEAREST },
                if d.mip_linear { vk::SamplerMipmapMode::LINEAR } else { vk::SamplerMipmapMode::NEAREST },
            );
            let a = if d.repeat { vk::SamplerAddressMode::REPEAT } else { vk::SamplerAddressMode::CLAMP_TO_EDGE };
            let ci = vk::SamplerCreateInfo::default()
                .mag_filter(f)
                .min_filter(f)
                .mipmap_mode(m)
                .address_mode_u(a)
                .address_mode_v(a)
                .address_mode_w(a)
                .anisotropy_enable(d.anisotropy > 1)
                .max_anisotropy(d.anisotropy as f32)
                .min_lod(0.0)
                .max_lod(d.max_lod);
            // SAFETY: valid device and create info; destroyed in Drop.
            unsafe { ctx.device.create_sampler(&ci, None) }.expect("native: vkCreateSampler")
        });
        let dummy = Image::new(
            &ctx,
            1,
            1,
            vk::Format::R8G8B8A8_UNORM,
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            1,
            "native dummy",
        )?;
        let slots = (0..SLOTS)
            .map(|_| Slot {
                cull_buf: None,
                arena: Arena { chunks: Vec::new(), at: (0, 0), big: Vec::new() },
                pools: Vec::new(),
                pool_at: 0,
                sets_in_pool: 0,
                garbage: Garbage::default(),
                draw_buf: None,
                draw_at: 0,
                wait: None,
                dirty: false,
            })
            .collect();
        let mut me = VkNative {
            ctx,
            device,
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
            uploads: Vec::new(),
            fx: None,
            gs: None,
            shadow: None,
            fs: None,
            gs_data: None,
            prep: Prep { joint_lerp: persist, indexed: persist, ..Prep::default() },
            cull: None,
            cull_jobs: Vec::new(),
            persist: persist.then(Persist::default),
        };
        let src = vec![staging(&me.ctx, &[0x80, 0x80, 0x80, 0x80])];
        me.uploads.push(Upload::Image { src, dst: me.dummy.raw, levels: vec![(1, 1)] });
        // With motion vectors: the usual setting (TAA, the upscalers).
        me.make_ahead(true);
        Ok(me)
    }

    fn device_buffer(&mut self, data: &[u8], name: &str) -> Buffer {
        let b = Buffer::new(
            &self.ctx,
            data.len() as u64,
            vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::INDEX_BUFFER | vk::BufferUsageFlags::TRANSFER_DST,
            MemoryLocation::GpuOnly,
            name,
        )
        .expect("native: device memory");
        let src = staging(&self.ctx, data);
        self.uploads.push(Upload::Buffer { src, dst: b.raw });
        b
    }

    pub fn upload_mesh(&mut self, key: MeshKey, mesh: &ModelMesh) {
        let d = crate::model_mesh_data_for(key, mesh);
        let m = Mesh {
            verts: self.device_buffer(&d.verts, "native mesh vertices"),
            tris: self.device_buffer(&d.tris, "native mesh triangles"),
            tris_cont: d.tris_cont.as_ref().map(|c| self.device_buffer(c, "native mesh triangles (continuous)")),
            clusters: None,
            indices: None,
        };
        if let Some(old) = self.meshes.insert(key, m) {
            self.retire(old);
            self.forget_mesh(key);
        }
        self.prep.note_model(key, mesh, &d);
    }

    /// [`Self::upload_mesh`] with its data made beforehand. (No second index
    /// buffer: both strips are the same list, see the test in lib.rs.)
    pub fn upload_made_mesh(&mut self, key: MeshKey, made: &crate::MadeMesh) {
        let m = Mesh {
            verts: self.device_buffer(&made.data.verts, "native mesh vertices"),
            tris: self.device_buffer(&made.data.tris, "native mesh triangles"),
            tris_cont: None,
            clusters: None,
            indices: None,
        };
        if let Some(old) = self.meshes.insert(key, m) {
            self.retire(old);
            self.forget_mesh(key);
        }
        self.prep.note_made(key, made);
    }

    pub fn upload_stage_mesh(&mut self, key: MeshKey, mesh: &StageMesh) {
        let d = crate::stage_mesh_data(mesh);
        let m = Mesh {
            verts: self.device_buffer(&d.verts, "native stage vertices"),
            tris: self.device_buffer(&d.tris, "native stage triangles"),
            tris_cont: None,
            clusters: Some(self.device_buffer(&d.clusters, "native stage meshlets")),
            indices: Some(self.device_buffer(&d.indices, "native stage indices")),
        };
        if let Some(old) = self.stage_meshes.insert(key, m) {
            self.retire(old);
            self.forget_mesh(key);
        }
        self.prep.note_stage(key, d);
    }

    fn retire(&mut self, m: Mesh) {
        // Uploads into these buffers not recorded yet are moot: uploads and
        // draws are recorded together at the next encode, so nothing drawn
        // reads them. Recorded later, they would copy into a buffer the
        // slot may already have freed.
        let gone: Vec<vk::Buffer> =
            [Some(&m.verts), Some(&m.tris), m.tris_cont.as_ref(), m.clusters.as_ref(), m.indices.as_ref()].into_iter().flatten().map(|b| b.raw).collect();
        let mut i = 0;
        while i < self.uploads.len() {
            if matches!(&self.uploads[i], Upload::Buffer { dst, .. } if gone.contains(dst)) {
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
        g.buffers.extend(m.tris_cont);
        // Level meshes' meshlet spheres too: dropped here they were
        // destroyed at once, while the GPU (or a pending upload into them)
        // still used them; wind-moved foliage replaces its mesh every frame
        // (Vulkan DEVICE_LOST, validation: copy into a destroyed VkBuffer).
        g.buffers.extend(m.clusters);
        g.buffers.extend(m.indices);
    }

    pub fn has_mesh(&self, key: &MeshKey) -> bool {
        self.meshes.contains_key(key)
    }

    pub fn has_stage_mesh(&self, key: &MeshKey) -> bool {
        self.stage_meshes.contains_key(key)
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

    pub fn retire_meshes(&mut self, keep: impl Fn(&MeshKey) -> bool) {
        let drop_m: Vec<MeshKey> = self.meshes.keys().filter(|k| !keep(k)).copied().collect();
        for k in drop_m {
            if let Some(m) = self.meshes.remove(&k) {
                self.retire(m);
                self.forget_mesh(k);
            }
            self.prep.forget_mesh(&k);
        }
        let drop_s: Vec<MeshKey> = self.stage_meshes.keys().filter(|k| !keep(k)).copied().collect();
        for k in drop_s {
            if let Some(m) = self.stage_meshes.remove(&k) {
                self.retire(m);
                self.forget_mesh(k);
            }
            self.prep.forget_mesh(&k);
        }
    }

    /// Uploads an RGBA8 texture under a native key (mipmapped with the
    /// smooth-textures option, as the wgpu backend does).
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
    /// (`crate::packtex`).
    pub fn upload_pack_texture(&mut self, key: u64, width: u32, height: u32, rgba: &[u8]) {
        let mips = self.prep.smooth_textures;
        let bc = self.ctx.texture_compression_bc;
        match self.pack.take(crate::packtex::Slot::Texture(key), sor_texcomp::Layer::Colour, width, height, rgba, mips, bc) {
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
        match self.pack.take_prepared(crate::packtex::Slot::Texture(key), p, self.ctx.texture_compression_bc) {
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
        let bc = self.ctx.texture_compression_bc;
        let make = |me: &mut Self, slot: Slot, p: &crate::PreparedRgba, name: &str| match me.pack.take_prepared(slot, p, bc) {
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
            self.forget_view(old.view);
            self.slots[self.cur].garbage.images.push(old);
        }
        self.prep.textures.insert(key, [width, height]);
    }

    fn rgba_image(&mut self, levels: &[(u32, u32, Vec<u8>)], name: &str) -> Image {
        let img = Image::new(
            &self.ctx,
            levels[0].0,
            levels[0].1,
            vk::Format::R8G8B8A8_UNORM,
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            levels.len() as u32,
            name,
        )
        .expect("native: texture memory");
        let src = levels.iter().map(|(_, _, d)| staging(&self.ctx, d)).collect();
        self.uploads.push(Upload::Image { src, dst: img.raw, levels: levels.iter().map(|l| (l.0, l.1)).collect() });
        img
    }

    /// A BC7 image with its levels queued for upload (block rows tightly
    /// packed: a zero buffer row length counts in blocks).
    fn bc_image(&mut self, c: &sor_texcomp::Compressed, name: &str) -> Image {
        let img = Image::new(
            &self.ctx,
            c.width,
            c.height,
            vk::Format::BC7_UNORM_BLOCK,
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            c.levels.len() as u32,
            name,
        )
        .expect("native: texture memory");
        let src = c.levels.iter().map(|(_, _, d)| staging(&self.ctx, d)).collect();
        self.uploads.push(Upload::Image { src, dst: img.raw, levels: c.levels.iter().map(|l| (l.0, l.1)).collect() });
        sor_texcomp::note_upload(c);
        img
    }

    /// Uploads a texture's material maps (`crate::material_layers`: RGBA8
    /// normal and roughness/metal/AO/subsurface, mipmapped) under its key.
    /// Models drawn with that texture get material shading while
    /// `prep.materials` is on. Pack maps: BC7 while the texture
    /// compression setting is on (`crate::packtex`).
    pub fn upload_material(&mut self, key: u64, width: u32, height: u32, normal: &[u8], rmas: &[u8]) {
        use crate::packtex::Slot;
        use sor_texcomp::Layer;
        let bc = self.ctx.texture_compression_bc;
        let make = |me: &mut Self, slot: Slot, layer: Layer, data: &[u8], name: &str| match me.pack.take(slot, layer, width, height, data, true, bc) {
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
            self.forget_view(old.view);
            self.slots[self.cur].garbage.images.push(old);
        }
        if let Some((a, b)) = self.materials.remove(&key) {
            self.forget_material(key);
            self.slots[self.cur].garbage.images.extend([a, b]);
        }
        self.prep.textures.remove(&key);
        self.prep.material_maps.remove(&key);
    }

    /// Each VSync: motion history moves on, and the next slot of per-frame
    /// memory is reused once the GPU is done with it.
    pub fn end_frame(&mut self) {
        self.prep.end_frame();
        self.cur = (self.cur + 1) % SLOTS;
        let slot = &mut self.slots[self.cur];
        if let Some(i) = slot.wait.take() {
            if let Some(d) = &self.device {
                let _ = d.poll(gpu::PollType::Wait { submission_index: Some(i), timeout: None });
            }
        }
        slot.arena.reset();
        slot.draw_at = 0;
        for p in &slot.pools {
            let _ = p.reset();
        }
        slot.pool_at = 0;
        slot.sets_in_pool = 0;
        slot.garbage = Garbage::default();
        self.poll_pack();
    }

    /// The renderer submitted wgpu's queue: everything recorded so far is
    /// in that submission (or an earlier one).
    pub fn submitted(&mut self, index: &gpu::SubmissionIndex) {
        for s in &mut self.slots {
            if s.dirty {
                s.wait = Some(index.clone());
                s.dirty = false;
            }
        }
    }

    /// Persistent path counts: (sets made, model/level draws bound from a
    /// kept set); None on the old path (`SOR_RHI_PERSIST=0`).
    pub fn persist_stats(&self) -> Option<(u64, u64)> {
        self.persist.as_ref().map(|p| (p.made, p.reused))
    }

    /// Persistent path: a set that is kept (from the never-reset pools).
    fn keep_set(&mut self, layout: Kind3) -> vk::DescriptorSet {
        let ctx = self.ctx.clone();
        let l = match layout {
            Kind3::Model => &self.parts.model_set,
            Kind3::Stage => &self.parts.stage_set,
            Kind3::Tex => &self.parts.tex_set,
            Kind3::Material => &self.parts.mat_set,
            Kind3::Fx => &self.fx.as_ref().expect("fx made before its sets").set,
            _ => unreachable!("only scene sets are kept"),
        };
        let p = self.persist.as_mut().expect("persistent path");
        if p.pools.is_empty() || p.in_pool >= SETS_PER_POOL {
            p.pools.push(DescriptorPool::new(&ctx, SETS_PER_POOL).expect("native: descriptor pool"));
            p.in_pool = 0;
        }
        p.in_pool += 1;
        p.made += 1;
        p.pools.last().expect("pushed").alloc(l).expect("native: descriptor set")
    }

    /// Group 1 of a draw, a texture and its sampler: kept on the persistent
    /// path. `writes`: what is still to be written into new sets.
    fn tex_group(&mut self, view: vk::ImageView, sampler: usize, writes: &mut Vec<(vk::DescriptorSet, vk::ImageView, vk::Sampler)>) -> vk::DescriptorSet {
        let key = (view, sampler);
        if let Some(s) = self.persist.as_ref().and_then(|p| p.tex.get(&key).copied()) {
            return s;
        }
        let s = if self.persist.is_some() { self.keep_set(Kind3::Tex) } else { self.alloc_set(Kind3::Tex) };
        writes.push((s, view, self.samplers[sampler]));
        if let Some(p) = self.persist.as_mut() {
            p.tex.insert(key, s);
        }
        s
    }

    /// Persistent path: a mesh's kept sets go (its buffers are retired).
    fn forget_mesh(&mut self, key: MeshKey) {
        if let Some(p) = self.persist.as_mut() {
            let n = p.model.len() + p.stage.len();
            p.model.retain(|k, _| k.0 != key);
            p.stage.retain(|k, _| k.0 != key);
            p.leaked += (n - p.model.len() - p.stage.len()) as u32;
        }
    }

    fn forget_view(&mut self, view: vk::ImageView) {
        if let Some(p) = self.persist.as_mut() {
            let n = p.tex.len();
            p.tex.retain(|k, _| k.0 != view);
            p.leaked += (n - p.tex.len()) as u32;
        }
    }

    fn forget_material(&mut self, key: u64) {
        if let Some(p) = self.persist.as_mut() {
            let n = p.mat.len();
            p.mat.retain(|k, _| k.0 != key);
            p.leaked += (n - p.mat.len()) as u32;
        }
    }

    fn forget_buffer(&mut self, buf: vk::Buffer) {
        if let Some(p) = self.persist.as_mut() {
            let n = p.model.len() + p.stage.len() + p.mat.len() + p.fx.len();
            p.model.retain(|k, _| k.2 != buf);
            p.stage.retain(|k, _| k.1 != buf);
            p.mat.retain(|k, _| k.1 != buf);
            p.fx.remove(&buf);
            p.leaked += (n - p.model.len() - p.stage.len() - p.mat.len() - p.fx.len()) as u32;
        }
    }

    /// Persistent path: once many kept sets point at nothing, all are
    /// dropped (their pools freed once the GPU is past this frame) and made
    /// again as draws need them. Called between encodes.
    fn sweep_kept(&mut self) {
        let Some(p) = self.persist.as_mut() else { return };
        if p.leaked < LEAK_MAX {
            return;
        }
        // Every table starts empty again, whichever there are: one that was
        // forgotten here handed out sets of freed pools.
        let old = std::mem::take(p);
        (p.made, p.reused) = (old.made, old.reused);
        let pools = old.pools;
        self.slots[self.cur].garbage.pools.extend(pools);
    }

    /// Persistent path: room for `n` more bytes (plus a joint range of
    /// slack, as dynamic storage ranges are fixed) in the slot's draw
    /// buffer, so the next allocations share one buffer.
    fn draw_reserve(&mut self, n: u64) -> vk::Buffer {
        let need = |at: u64| at.next_multiple_of(ALIGN) + n + JOINT_RANGE + ALIGN * 4;
        let slot = &self.slots[self.cur];
        let fits = slot.draw_buf.as_ref().is_some_and(|b| need(slot.draw_at) <= b.size);
        if !fits {
            let old_size = slot.draw_buf.as_ref().map_or(0, |b| b.size);
            let size = (old_size * 2).max(DRAW_BUF).max(need(0).next_power_of_two());
            let b = Buffer::new(
                &self.ctx,
                size,
                vk::BufferUsageFlags::UNIFORM_BUFFER | vk::BufferUsageFlags::STORAGE_BUFFER,
                MemoryLocation::CpuToGpu,
                "native draw data",
            )
            .expect("native: host memory");
            let slot = &mut self.slots[self.cur];
            slot.draw_at = 0;
            if let Some(old) = slot.draw_buf.replace(b) {
                let raw = old.raw;
                slot.garbage.buffers.push(old);
                self.forget_buffer(raw);
            }
        }
        self.slots[self.cur].draw_buf.as_ref().expect("made above").raw
    }

    /// Persistent path: writes `data` into the slot's draw buffer (room
    /// reserved with `draw_reserve`) and returns its offset.
    fn draw_put(&mut self, data: &[u8]) -> u32 {
        let slot = &mut self.slots[self.cur];
        let off = slot.draw_at.next_multiple_of(ALIGN);
        let b = slot.draw_buf.as_mut().expect("reserved");
        debug_assert!(off + data.len() as u64 + JOINT_RANGE <= b.size);
        b.write(off as usize, data);
        slot.draw_at = off + data.len() as u64;
        off as u32
    }

    /// `draw_put` right after what was written last (matrices after
    /// matrices: at a multiple of 64 bytes).
    fn draw_put_next(&mut self, data: &[u8]) -> u32 {
        let slot = &mut self.slots[self.cur];
        let off = slot.draw_at.next_multiple_of(64);
        slot.draw_buf.as_mut().expect("reserved").write(off as usize, data);
        slot.draw_at = off + data.len() as u64;
        off as u32
    }

    fn alloc_set(&mut self, layout: Kind3) -> vk::DescriptorSet {
        let ctx = self.ctx.clone();
        let l = match layout {
            Kind3::Model => &self.parts.model_set,
            Kind3::Stage => &self.parts.stage_set,
            Kind3::Tex => &self.parts.tex_set,
            Kind3::Material => &self.parts.mat_set,
            Kind3::Fx => &self.fx.as_ref().expect("fx made before its sets").set,
            Kind3::FxDecal => &self.fx.as_ref().expect("fx made before its sets").decal_set,
            Kind3::GsUniform => &self.gs.as_ref().expect("gs made before its sets").uset,
            Kind3::GsTex => &self.gs.as_ref().expect("gs made before its sets").tset,
            Kind3::Shadow => &self.shadow.as_ref().expect("shadows made before their sets").set,
            Kind3::ShadowMultiply => &self.shadow.as_ref().expect("shadows made before their sets").set_multiply,
            Kind3::Fs(sh, ref sig) => &self.fs.as_ref().expect("fs made before its sets").layouts[&(sh, sig.clone())],
            Kind3::Cull => &self.cull.as_ref().expect("cull made before its sets").0,
        };
        let slot = &mut self.slots[self.cur];
        if slot.pools.is_empty() || slot.sets_in_pool >= SETS_PER_POOL {
            if slot.pools.is_empty() || slot.pool_at + 1 >= slot.pools.len() {
                slot.pools.push(DescriptorPool::new(&ctx, SETS_PER_POOL).expect("native: descriptor pool"));
                slot.pool_at = slot.pools.len() - 1;
            } else {
                slot.pool_at += 1;
            }
            slot.sets_in_pool = 0;
        }
        slot.sets_in_pool += 1;
        slot.pools[slot.pool_at].alloc(l).expect("native: descriptor set")
    }

    fn pipeline(&mut self, key: PipeKey) -> rhi_vk::Result<()> {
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

    /// Records `items` into `target`, in order. `None` when nothing is to
    /// be drawn; otherwise a command buffer to submit in place.
    pub fn encode(&mut self, target: &VkTarget, items: &[&Item]) -> Option<gpu::CommandBuffer> {
        let color_view = target.color_view.raw_vk();
        let depth_view = match target.depth {
            Some((_, v)) => Some(v.raw_vk()),
            None => None,
        };
        // Pipelines and descriptor sets first (recording borrows nothing).
        // Models and level geometry, and fx items, in item order.
        let ctx = self.ctx.clone();
        let prof = rhi_prof_on();
        let t0 = std::time::Instant::now();
        let (mut t_prep, mut t_scene, mut n_recs, mut n_runs) = (0f64, 0f64, 0usize, 0usize);
        self.sweep_kept();
        let mut draws = Vec::new();
        let mut w = Writes::default();
        let mut run: Vec<&Item> = Vec::new();
        self.prep.motion = target.motion.is_some();
        for (i, item) in items.iter().enumerate() {
            let fx = matches!(item, Item::Fx(_) | Item::Shadows(_));
            if !fx {
                run.push(*item);
            }
            if (fx || i + 1 == items.len()) && !run.is_empty() {
                let ta = std::time::Instant::now();
                let recs = self.prep.prepare(&target.t, &run);
                run.clear();
                let tb = std::time::Instant::now();
                self.scene_draws(&ctx, &recs, &mut draws, &mut w);
                if prof {
                    t_prep += (tb - ta).as_secs_f64();
                    t_scene += tb.elapsed().as_secs_f64();
                    n_recs += recs.len();
                    n_runs += 1;
                }
            }
            if let Item::Fx(set) = item {
                self.fx_draws(&ctx, &target.t, set, depth_view, &mut draws, &mut w);
            }
            if let Item::Shadows(set) = item {
                self.shadow_draws(&ctx, &target.t, color_view, depth_view, set, &mut draws, &mut w);
            }
        }
        if draws.is_empty() && self.uploads.is_empty() {
            self.cull_jobs.clear();
            return None;
        }
        let n_draws = draws.len();
        let tc = std::time::Instant::now();
        if self.prep.unseen {
            draws.clear();
            self.cull_jobs.clear();
        } else {
            self.cull_sets(&mut w);
        }
        self.write_sets(&ctx, &w);
        let td = std::time::Instant::now();
        let cb = self.record(target, color_view, depth_view, draws);
        if prof {
            rhi_prof_add([t_prep, t_scene, (td - tc).as_secs_f64(), td.elapsed().as_secs_f64(), t0.elapsed().as_secs_f64()], [n_recs, n_runs, n_draws]);
        }
        cb
    }

    /// Sets and draws for prepared model/level records.
    fn scene_draws(&mut self, ctx: &Arc<Context>, recs: &[Rec], draws: &mut Vec<Draw>, w: &mut Writes) {
        let buf_infos = &mut w.bufs;
        let img_infos = &mut w.imgs;
        let groups = if self.persist.is_some() { instance_groups(recs) } else { Groups::singles(recs.len()) };
        // Where a pose is in the draw buffer: the parts of a model share
        // theirs (`Joints`), so it is written once.
        let mut poses: HashMap<(vk::Buffer, usize), u32> = HashMap::new();
        for g in groups.iter() {
            let r = &recs[g[0]];
            let pipe = match r {
                Rec::Model { pipe, .. } | Rec::Stage { pipe, .. } => *pipe,
            };
            if let Err(e) = self.pipeline(pipe) {
                eprintln!("native vk: pipeline {pipe:?}: {e}");
                continue;
            }
            let (tex, sampler) = match r {
                Rec::Model { tex, sampler, .. } | Rec::Stage { tex, sampler, .. } => (*tex, *sampler),
            };
            let view = match tex {
                Tex::Dummy => self.dummy.view,
                Tex::Native(k) => match self.textures.get(&k) {
                    Some(i) => i.view,
                    None => continue,
                },
            };
            let set1 = self.tex_group(view, sampler, img_infos);
            let mut dyn_mat = None;
            // Material draws: group 2 (constants, maps, sampler).
            let material = match r {
                Rec::Model { material, .. } | Rec::Stage { material, .. } => material,
            };
            let mat = match material {
                Some((k, mp)) if pipe.material && self.persist.is_some() => {
                    let Some((nm, rm)) = self.materials.get(k).map(|(a, b)| (a.view, b.view)) else { continue };
                    let buf = self.draw_reserve(std::mem::size_of_val(mp) as u64);
                    dyn_mat = Some(self.draw_put(bytemuck::bytes_of(mp)));
                    let key = (*k, buf);
                    match self.persist.as_ref().and_then(|p| p.mat.get(&key).copied()) {
                        Some(ms) => Some(ms),
                        None => {
                            let ms = self.keep_set(Kind3::Material);
                            let info = vk::DescriptorBufferInfo { buffer: buf, offset: 0, range: std::mem::size_of_val(mp) as u64 };
                            buf_infos.push((ms, 0, vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC, info));
                            w.raw_imgs.push((ms, 1, nm));
                            w.raw_imgs.push((ms, 2, rm));
                            w.samplers.push((ms, 3, self.samplers[MATERIAL_SAMPLER]));
                            self.persist.as_mut().expect("persistent").mat.insert(key, ms);
                            Some(ms)
                        }
                    }
                }
                Some((k, mp)) if pipe.material => {
                    let Some((nm, rm)) = self.materials.get(k).map(|(a, b)| (a.view, b.view)) else { continue };
                    let ms = self.alloc_set(Kind3::Material);
                    let u = self.slots[self.cur].arena.alloc(ctx, bytemuck::bytes_of(mp));
                    let info = vk::DescriptorBufferInfo { buffer: u.0, offset: u.1, range: std::mem::size_of_val(mp) as u64 };
                    buf_infos.push((ms, 0, vk::DescriptorType::UNIFORM_BUFFER, info));
                    w.raw_imgs.push((ms, 1, nm));
                    w.raw_imgs.push((ms, 2, rm));
                    w.samplers.push((ms, 3, self.samplers[MATERIAL_SAMPLER]));
                    Some(ms)
                }
                _ => None,
            };
            match r {
                Rec::Model { params, mesh, joints, prev_joints, vertices, continuous, indexed, .. } if self.persist.is_some() => {
                    let Some(m) = self.meshes.get(mesh) else { continue };
                    let t = if *continuous { m.tris_cont.as_ref().unwrap_or(&m.tris) } else { &m.tris };
                    let (verts, tris) = (m.verts.raw, t.raw);
                    let (vsize, tsize) = (m.verts.size, t.size);
                    // As the old path binds them: no joints = one zero matrix.
                    fn mats(j: &[sor_native::items::Mat4]) -> &[u8] {
                        const ZERO: [u8; 64] = [0; 64];
                        if j.is_empty() {
                            &ZERO
                        } else {
                            bytemuck::cast_slice(j)
                        }
                    }
                    let jlen = |k: usize| match &recs[k] {
                        Rec::Model { joints, prev_joints, .. } => {
                            (mats(joints).len(), mats(prev_joints.as_ref().unwrap_or(joints)).len())
                        }
                        Rec::Stage { .. } => (0, 0),
                    };
                    let (jn, pn) = g.iter().fold((0, 0), |a, &k| {
                        let (j, p) = jlen(k);
                        (a.0 + j, a.1 + p)
                    });
                    // Every instance's parameters back to back (the group
                    // shares the mesh, texture and pipeline), its joints and
                    // last frame's joints wherever they were written: all
                    // within one binding's reach, or copied to be.
                    let psize = std::mem::size_of::<crate::RhiModelParams>() as u64;
                    let buf = self.draw_reserve(psize * g.len() as u64 + 2 * (jn + pn) as u64 + (4 * g.len() as u64 + 3) * ALIGN);
                    let mut rps = Vec::with_capacity(g.len());
                    let (mut reach_j, mut reach_p) = (Reach::default(), Reach::default());
                    let mut put = |j: &sor_native::items::Joints| *poses.entry((buf, j.id())).or_insert_with(|| self.draw_put(mats(j)));
                    for &k in g {
                        let Rec::Model { params, joints, prev_joints, jlerp, .. } = &recs[k] else { unreachable!("grouped with a model") };
                        let prev = prev_joints.as_ref().unwrap_or(joints);
                        let (jn, pn) = (joints.len().max(1) as u32, prev.len().max(1) as u32);
                        let (oj, opj) = (put(joints), put(prev));
                        reach_j.add(oj, jn);
                        reach_p.add(opj, pn);
                        rps.push(crate::RhiModelParams { p: *params, jcount: [jn, pn, oj, opj], jmix: crate::RhiModelParams::jmix(*jlerp, *indexed) });
                    }
                    if g.len() > 1 && !reach_j.fits() {
                        reach_j = Reach::default();
                        for (i, (rp, &k)) in rps.iter_mut().zip(g).enumerate() {
                            let Rec::Model { joints, .. } = &recs[k] else { unreachable!("grouped with a model") };
                            rp.jcount[2] = if i == 0 { self.draw_put(mats(joints)) } else { self.draw_put_next(mats(joints)) };
                            reach_j.add(rp.jcount[2], rp.jcount[0]);
                        }
                    }
                    if g.len() > 1 && !reach_p.fits() {
                        reach_p = Reach::default();
                        for (i, (rp, &k)) in rps.iter_mut().zip(g).enumerate() {
                            let Rec::Model { joints, prev_joints, .. } = &recs[k] else { unreachable!("grouped with a model") };
                            rp.jcount[3] = if i == 0 { self.draw_put(mats(prev_joints.as_ref().unwrap_or(joints))) } else { self.draw_put_next(mats(prev_joints.as_ref().unwrap_or(joints))) };
                            reach_p.add(rp.jcount[3], rp.jcount[1]);
                        }
                    }
                    let (oj, opj) = (reach_j.start(), reach_p.start());
                    for rp in &mut rps {
                        rp.jcount[2] = (rp.jcount[2] - oj) / 64;
                        rp.jcount[3] = (rp.jcount[3] - opj) / 64;
                    }
                    let all = bytemuck::cast_slice::<_, u8>(&rps);
                    let op = self.draw_put(all);
                    let psize_all = all.len() as u64;
                    let _ = params;
                    let info = |b: vk::Buffer, off: u64, size: u64| vk::DescriptorBufferInfo { buffer: b, offset: off, range: size };
                    let (set0, dyn0) = if jn as u64 > JOINT_RANGE || pn as u64 > JOINT_RANGE {
                        // Too many joints for the kept range: a set of its own.
                        let s = self.alloc_set(Kind3::Model);
                        buf_infos.push((s, 0, vk::DescriptorType::STORAGE_BUFFER_DYNAMIC, info(buf, u64::from(op), psize_all)));
                        buf_infos.push((s, 1, vk::DescriptorType::STORAGE_BUFFER, info(verts, 0, vsize)));
                        buf_infos.push((s, 2, vk::DescriptorType::STORAGE_BUFFER, info(tris, 0, tsize)));
                        buf_infos.push((s, 3, vk::DescriptorType::STORAGE_BUFFER_DYNAMIC, info(buf, u64::from(oj), jn as u64)));
                        buf_infos.push((s, 4, vk::DescriptorType::STORAGE_BUFFER_DYNAMIC, info(buf, u64::from(opj), pn as u64)));
                        (s, [0, 0, 0])
                    } else {
                        let key = (*mesh, *continuous, buf);
                        let s = match self.persist.as_ref().and_then(|p| p.model.get(&key).copied()) {
                            Some(s) => {
                                self.persist.as_mut().expect("persistent").reused += 1;
                                s
                            }
                            None => {
                                let s = self.keep_set(Kind3::Model);
                                buf_infos.push((s, 0, vk::DescriptorType::STORAGE_BUFFER_DYNAMIC, info(buf, 0, psize * MAX_INSTANCES as u64)));
                                buf_infos.push((s, 1, vk::DescriptorType::STORAGE_BUFFER, info(verts, 0, vsize)));
                                buf_infos.push((s, 2, vk::DescriptorType::STORAGE_BUFFER, info(tris, 0, tsize)));
                                buf_infos.push((s, 3, vk::DescriptorType::STORAGE_BUFFER_DYNAMIC, info(buf, 0, JOINT_RANGE)));
                                buf_infos.push((s, 4, vk::DescriptorType::STORAGE_BUFFER_DYNAMIC, info(buf, 0, JOINT_RANGE)));
                                self.persist.as_mut().expect("persistent").model.insert(key, s);
                                s
                            }
                        };
                        (s, [op, oj, opj])
                    };
                    draws.push(Draw { pipe: DrawPipe::Scene(pipe), sets: [set0, set1], mat, first: 0, count: *vertices, vb: None, fix: if matches!(pipe.blend, Blend::AlphaFix(_)) { params.misc[3] } else { 1.0 }, shadow: None, indirect: None, index: indexed.then_some(tris), dyn0: (dyn0, 3), dyn_mat, instances: g.len() as u32 });
                }
                Rec::Model { params, mesh, joints, prev_joints, vertices, continuous, .. } => {
                    let Some(m) = self.meshes.get(mesh) else { continue };
                    let t = if *continuous { m.tris_cont.as_ref().unwrap_or(&m.tris) } else { &m.tris };
                    let (verts, tris) = (m.verts.raw, t.raw);
                    let (vsize, tsize) = (m.verts.size, t.size);
                    let set0 = self.alloc_set(Kind3::Model);
                    let arena = &mut self.slots[self.cur].arena;
                    let u = arena.alloc(ctx, bytemuck::bytes_of(params));
                    let mats = |j: &[sor_native::items::Mat4]| -> Vec<u8> {
                        if j.is_empty() {
                            vec![0u8; 64]
                        } else {
                            bytemuck::cast_slice(j).to_vec()
                        }
                    };
                    let jb = mats(joints);
                    let pb = mats(prev_joints.as_ref().unwrap_or(joints));
                    let j = arena.alloc(ctx, &jb);
                    let pj = arena.alloc(ctx, &pb);
                    let info = |b: (vk::Buffer, u64), size: u64| vk::DescriptorBufferInfo { buffer: b.0, offset: b.1, range: size };
                    buf_infos.push((set0, 0, vk::DescriptorType::UNIFORM_BUFFER, info(u, std::mem::size_of_val(params) as u64)));
                    buf_infos.push((set0, 1, vk::DescriptorType::STORAGE_BUFFER, info((verts, 0), vsize)));
                    buf_infos.push((set0, 2, vk::DescriptorType::STORAGE_BUFFER, info((tris, 0), tsize)));
                    buf_infos.push((set0, 3, vk::DescriptorType::STORAGE_BUFFER, info(j, jb.len() as u64)));
                    buf_infos.push((set0, 4, vk::DescriptorType::STORAGE_BUFFER, info(pj, pb.len() as u64)));
                    let fix = if matches!(pipe.blend, Blend::AlphaFix(_)) { params.misc[3] } else { 1.0 };
                    draws.push(Draw { pipe: DrawPipe::Scene(pipe), sets: [set0, set1], mat, first: 0, count: *vertices, vb: None, fix, shadow: None, indirect: None, index: None, dyn0: ([0; 3], 0), dyn_mat, instances: 1 });
                }
                Rec::Stage { params, mesh, first, count, per, indexed, .. } => {
                    let Some(m) = self.stage_meshes.get(mesh) else { continue };
                    let index = m.indices.as_ref().filter(|_| *indexed).map(|b| b.raw);
                    let (verts, tris) = (m.verts.raw, m.tris.raw);
                    let (vsize, tsize) = (m.verts.size, m.tris.size);
                    let spheres = m.clusters.as_ref().map(|c| (c.raw, c.size));
                    let info = |b: (vk::Buffer, u64), size: u64| vk::DescriptorBufferInfo { buffer: b.0, offset: b.1, range: size };
                    let psize = std::mem::size_of_val(params) as u64;
                    let (set0, dyn0) = if self.persist.is_some() {
                        let buf = self.draw_reserve(psize);
                        let op = self.draw_put(bytemuck::bytes_of(params));
                        let key = (*mesh, buf);
                        let s = match self.persist.as_ref().and_then(|p| p.stage.get(&key).copied()) {
                            Some(s) => {
                                self.persist.as_mut().expect("persistent").reused += 1;
                                s
                            }
                            None => {
                                let s = self.keep_set(Kind3::Stage);
                                buf_infos.push((s, 0, vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC, info((buf, 0), psize)));
                                buf_infos.push((s, 1, vk::DescriptorType::STORAGE_BUFFER, info((verts, 0), vsize)));
                                buf_infos.push((s, 2, vk::DescriptorType::STORAGE_BUFFER, info((tris, 0), tsize)));
                                self.persist.as_mut().expect("persistent").stage.insert(key, s);
                                s
                            }
                        };
                        (s, ([op, 0, 0], 1u8))
                    } else {
                        let s = self.alloc_set(Kind3::Stage);
                        let u = self.slots[self.cur].arena.alloc(ctx, bytemuck::bytes_of(params));
                        buf_infos.push((s, 0, vk::DescriptorType::UNIFORM_BUFFER, info(u, psize)));
                        buf_infos.push((s, 1, vk::DescriptorType::STORAGE_BUFFER, info((verts, 0), vsize)));
                        buf_infos.push((s, 2, vk::DescriptorType::STORAGE_BUFFER, info((tris, 0), tsize)));
                        (s, ([0; 3], 0u8))
                    };
                    let mut indirect = None;
                    if let Some(sp) = spheres.filter(|_| !*indexed && *count >= CULL_MIN_TRIS && sor_native::items::meshlets() && self.ctx.multi_draw_indirect) {
                        if self.cull_ready() {
                            let mt = crate::MESHLET_TRIS;
                            let clusters = (first + count).div_ceil(mt) - first / mt;
                            let first_cmd = self.cull_jobs.iter().map(|j| j.clusters).sum::<u32>();
                            let o = params.offset_size;
                            // A pixel of margin for TAA jitter and rounding.
                            let cp = CullParams {
                                ws: params.ws,
                                rect: if cull_test_all() { [1.0, 1.0, 0.0, 0.0] } else { [o[0] - 2.0, o[1] - 2.0, o[0] + o[2] + 2.0, o[1] + o[3] + 2.0] },
                                range: [*first, *count, *per, first_cmd],
                            };
                            let pu = self.slots[self.cur].arena.alloc(ctx, bytemuck::bytes_of(&cp));
                            let set = self.alloc_set(Kind3::Cull);
                            self.cull_jobs.push(CullJob { params: pu, spheres: (sp.0, sp.1), clusters, set });
                            indirect = Some((first_cmd, clusters));
                        }
                    }
                    draws.push(Draw { pipe: DrawPipe::Scene(pipe), sets: [set0, set1], mat, first: first * per, count: count * per, vb: None, fix: 1.0, shadow: None, indirect, index, dyn0, dyn_mat, instances: 1 });
                }
            }
        }
    }

    /// Makes the meshlet culling pipeline on first use; false when it
    /// cannot be made (levels are then drawn whole).
    fn cull_ready(&mut self) -> bool {
        if self.cull.is_none() {
            let comp = |binding, kind| Binding { binding, kind, count: 1, stages: vk::ShaderStageFlags::COMPUTE };
            let made = (|| -> rhi_vk::Result<(SetLayout, Pipeline)> {
                let set = SetLayout::new(
                    &self.ctx,
                    &[
                        comp(0, vk::DescriptorType::UNIFORM_BUFFER),
                        comp(1, vk::DescriptorType::STORAGE_BUFFER),
                        comp(2, vk::DescriptorType::STORAGE_BUFFER),
                    ],
                )?;
                let sh = Shader::from_wgsl(&self.ctx, crate::MESHLET_CULL_WGSL, Stage::Compute, "cull")?;
                let pipe = Pipeline::compute(&self.ctx, &sh, &[&set], 0)?;
                Ok((set, pipe))
            })();
            match made {
                Ok(c) => self.cull = Some(c),
                Err(e) => {
                    eprintln!("native vk: meshlet culling off: {e}");
                    self.ctx_cull_failed();
                    return false;
                }
            }
        }
        true
    }

    fn ctx_cull_failed(&mut self) {
        sor_native::items::MESHLETS.store(false, std::sync::atomic::Ordering::Relaxed);
    }

    /// The slot's cull buffer, big enough for this encode's jobs, and their
    /// descriptor writes.
    fn cull_sets(&mut self, w: &mut Writes) {
        let n: u32 = self.cull_jobs.iter().map(|j| j.clusters).sum();
        if n == 0 {
            return;
        }
        let need = u64::from(n) * 16;
        let ctx = self.ctx.clone();
        let slot = &mut self.slots[self.cur];
        if slot.cull_buf.as_ref().is_none_or(|b| b.size < need) {
            let b = Buffer::new(
                &ctx,
                need.next_power_of_two().max(64 * 1024),
                vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::INDIRECT_BUFFER,
                MemoryLocation::GpuOnly,
                "native meshlet draws",
            )
            .expect("native: device memory");
            if let Some(old) = slot.cull_buf.replace(b) {
                slot.garbage.buffers.push(old);
            }
        }
        let cb = slot.cull_buf.as_ref().expect("made above");
        let (cbuf, csize) = (cb.raw, cb.size);
        for j in &self.cull_jobs {
            let info = |b: vk::Buffer, off: u64, range: u64| vk::DescriptorBufferInfo { buffer: b, offset: off, range };
            w.bufs.push((j.set, 0, vk::DescriptorType::UNIFORM_BUFFER, info(j.params.0, j.params.1, std::mem::size_of::<CullParams>() as u64)));
            w.bufs.push((j.set, 1, vk::DescriptorType::STORAGE_BUFFER, info(j.spheres.0, 0, j.spheres.1)));
            w.bufs.push((j.set, 2, vk::DescriptorType::STORAGE_BUFFER, info(cbuf, 0, csize)));
        }
    }

    /// Writes the collected descriptors.
    fn write_sets(&self, ctx: &Arc<Context>, w: &Writes) {
        let (buf_infos, img_infos) = (&w.bufs, &w.imgs);
        let binfos: Vec<[vk::DescriptorBufferInfo; 1]> = buf_infos.iter().map(|b| [b.3]).collect();
        let iinfos: Vec<([vk::DescriptorImageInfo; 1], [vk::DescriptorImageInfo; 1])> = img_infos
            .iter()
            .map(|&(_, view, s)| {
                (
                    [vk::DescriptorImageInfo { sampler: vk::Sampler::null(), image_view: view, image_layout: vk::ImageLayout::GENERAL }],
                    [vk::DescriptorImageInfo { sampler: s, image_view: vk::ImageView::null(), image_layout: vk::ImageLayout::UNDEFINED }],
                )
            })
            .collect();
        let mut writes = Vec::with_capacity(binfos.len() + iinfos.len() * 2);
        for (b, info) in buf_infos.iter().zip(&binfos) {
            writes.push(vk::WriteDescriptorSet::default().dst_set(b.0).dst_binding(b.1).descriptor_type(b.2).buffer_info(info));
        }
        for (i, (img, samp)) in img_infos.iter().zip(&iinfos) {
            writes.push(vk::WriteDescriptorSet::default().dst_set(i.0).dst_binding(0).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).image_info(img));
            writes.push(vk::WriteDescriptorSet::default().dst_set(i.0).dst_binding(1).descriptor_type(vk::DescriptorType::SAMPLER).image_info(samp));
        }
        let rinfos: Vec<[vk::DescriptorImageInfo; 1]> = w
            .raw_imgs
            .iter()
            .map(|&(_, _, view)| [vk::DescriptorImageInfo { sampler: vk::Sampler::null(), image_view: view, image_layout: vk::ImageLayout::GENERAL }])
            .collect();
        let sinfos: Vec<[vk::DescriptorImageInfo; 1]> = w
            .samplers
            .iter()
            .map(|&(_, _, s)| [vk::DescriptorImageInfo { sampler: s, image_view: vk::ImageView::null(), image_layout: vk::ImageLayout::UNDEFINED }])
            .collect();
        for (i, info) in w.raw_imgs.iter().zip(&rinfos) {
            writes.push(vk::WriteDescriptorSet::default().dst_set(i.0).dst_binding(i.1).descriptor_type(vk::DescriptorType::SAMPLED_IMAGE).image_info(info));
        }
        for (i, info) in w.samplers.iter().zip(&sinfos) {
            writes.push(vk::WriteDescriptorSet::default().dst_set(i.0).dst_binding(i.1).descriptor_type(vk::DescriptorType::SAMPLER).image_info(info));
        }
        // SAFETY: sets from our pools, not in use by the GPU (their slot's
        // pool was reset after the GPU finished it); infos are live.
        unsafe { ctx.device.update_descriptor_sets(&writes, &[]) };
    }

    /// Records uploads and `draws` into one command buffer.
    fn record(
        &mut self,
        target: &VkTarget,
        color_view: vk::ImageView,
        depth_view: Option<vk::ImageView>,
        draws: Vec<Draw>,
    ) -> Option<gpu::CommandBuffer> {
        let ctx = self.ctx.clone();
        let motion_view = target.motion.map(|(_, v)| v.raw_vk());

        let uploads = std::mem::take(&mut self.uploads);
        let uploads_ref = &uploads;
        let jobs = std::mem::take(&mut self.cull_jobs);
        let cull_pipe = self.cull.as_ref().map(|c| &c.1);
        let cull_buf = self.slots[self.cur].cull_buf.as_ref().map(|b| b.raw);
        let pipes = &self.pipes;
        let fx_pipes = self.fx.as_ref().map(|f| &f.pipes);
        let decal_pipe = self.fx.as_ref().and_then(|f| f.decal.as_ref());
        let smoke_pipe = self.fx.as_ref().and_then(|f| f.smoke.as_ref());
        let (w, h) = (target.t.size[0], target.t.size[1]);
        let has_shadows = draws.iter().any(|d| d.shadow.is_some());
        let shadow_rec = match (has_shadows, self.shadow_state(), Some(target.color.raw_vk())) {
            (true, Some(st), Some(color)) => Some(shadow::ShadowRec { st, color, color_view, depth_view, size: [w, h] }),
            _ => None,
        };
        let mut fresh = self.shadow_state().and_then(|s| s.masks_fresh()).unwrap_or(false);
        let mut keep: Vec<Keep> = vec![target.color.keep_alive(), target.color_view.keep_alive()];
        for (t, v) in target.depth.into_iter().chain(target.motion) {
            keep.push(t.keep_alive());
            keep.push(v.keep_alive());
        }
        let cb = crate::vk::record(self.device.as_ref().expect("native vk: encode needs a wgpu device"), keep, |cb| {
            let d = &ctx.device;
            // SAFETY (whole closure): `cb` is recording; every handle is
            // alive until this submission completes (per-frame slots, the
            // renderer's targets are kept in the slot's garbage); barriers
            // order everything with wgpu's work before and after.
            unsafe {
                record_uploads(d, cb, uploads_ref);
                full_barrier(d, cb);
                // Meshlet culling: every culled draw's indirect commands.
                if let (Some(p), false) = (cull_pipe, jobs.is_empty()) {
                    p.bind(cb);
                    for j in &jobs {
                        d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::COMPUTE, p.layout, 0, &[j.set], &[]);
                        d.cmd_dispatch(cb, j.clusters.div_ceil(64), 1, 1);
                    }
                    full_barrier(d, cb);
                }
                let attach = |v: vk::ImageView| {
                    vk::RenderingAttachmentInfo::default()
                        .image_view(v)
                        .image_layout(vk::ImageLayout::GENERAL)
                        .load_op(vk::AttachmentLoadOp::LOAD)
                        .store_op(vk::AttachmentStoreOp::STORE)
                };
                // Colour, and the motion vectors for models/levels when the
                // target has them (fx and shadow pipelines have one target:
                // the pass is begun again when that changes).
                let color = [attach(color_view), attach(motion_view.unwrap_or(color_view))];
                let depth = depth_view.map(|v| {
                    vk::RenderingAttachmentInfo::default()
                        .image_view(v)
                        .image_layout(DEPTH_LAYOUT)
                        .load_op(vk::AttachmentLoadOp::LOAD)
                        .store_op(vk::AttachmentStoreOp::STORE)
                });
                let area = vk::Rect2D { offset: vk::Offset2D::default(), extent: vk::Extent2D { width: w, height: h } };
                let begin = |mv: bool| {
                    let n = 1 + (mv && motion_view.is_some()) as usize;
                    let mut ri = vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&color[..n]);
                    if let Some(z) = depth.as_ref() {
                        ri = ri.depth_attachment(z);
                    }
                    d.cmd_begin_rendering(cb, &ri);
                    // wgpu's convention: y flipped with a negative height.
                    d.cmd_set_viewport(
                        cb,
                        0,
                        &[vk::Viewport { x: 0.0, y: h as f32, width: w as f32, height: -(h as f32), min_depth: 0.0, max_depth: 1.0 }],
                    );
                    d.cmd_set_scissor(cb, 0, &[area]);
                };
                let wants_mv = |dr: &Draw| matches!(dr.pipe, DrawPipe::Scene(k) if k.motion) && dr.shadow.is_none();
                let mut cur_mv = draws.first().is_some_and(|dr| wants_mv(dr));
                // Realistic blood reads the depth: rendered colour only, after
                // the depth writes before it are done.
                let begin_decals = || {
                    let mb = [vk::MemoryBarrier2::default()
                        .src_stage_mask(vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS)
                        .src_access_mask(vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE)
                        .dst_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADER)
                        .dst_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)];
                    d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().memory_barriers(&mb));
                    let ri = vk::RenderingInfo::default().render_area(area).layer_count(1).color_attachments(&color[..1]);
                    d.cmd_begin_rendering(cb, &ri);
                    d.cmd_set_viewport(
                        cb,
                        0,
                        &[vk::Viewport { x: 0.0, y: h as f32, width: w as f32, height: -(h as f32), min_depth: 0.0, max_depth: 1.0 }],
                    );
                    d.cmd_set_scissor(cb, 0, &[area]);
                };
                let mut in_decals = false;
                begin(cur_mv);
                for dr in &draws {
                    let decal = matches!(dr.pipe, DrawPipe::Decal(_));
                    if decal != in_decals {
                        d.cmd_end_rendering(cb);
                        if decal {
                            begin_decals();
                        } else {
                            // The depth reads finish before depth is written again.
                            let mb = [vk::MemoryBarrier2::default()
                                .src_stage_mask(vk::PipelineStageFlags2::FRAGMENT_SHADER)
                                .src_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)
                                .dst_stage_mask(vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS)
                                .dst_access_mask(vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_WRITE | vk::AccessFlags2::DEPTH_STENCIL_ATTACHMENT_READ)];
                            d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().memory_barriers(&mb));
                            cur_mv = wants_mv(dr);
                            begin(cur_mv);
                        }
                        in_decals = decal;
                    }
                    let mv = wants_mv(dr);
                    if !decal && mv != cur_mv {
                        d.cmd_end_rendering(cb);
                        begin(mv);
                        cur_mv = mv;
                    }
                    if let (Some(sd), Some(r)) = (dr.shadow.as_deref(), shadow_rec.as_ref()) {
                        shadow::record_shadow(d, &ctx, cb, r, sd, fresh);
                        fresh = false;
                        continue;
                    }
                    let p = match dr.pipe {
                        DrawPipe::Scene(k) => pipes.get(&k),
                        DrawPipe::Fx(k) => fx_pipes.and_then(|f| f.get(&k)),
                        DrawPipe::Decal(crate::prep_more::DecalKind::Blood) => decal_pipe,
                        DrawPipe::Decal(crate::prep_more::DecalKind::Smoke) => smoke_pipe,
                        DrawPipe::Shadow => None,
                    };
                    let Some(p) = p else { continue };
                    p.bind(cb);
                    d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, p.layout, 0, &dr.sets, &dr.dyn0.0[..dr.dyn0.1 as usize]);
                    if let Some(ms) = dr.mat {
                        let off = dr.dyn_mat.map(|o| [o]);
                        d.cmd_bind_descriptor_sets(cb, vk::PipelineBindPoint::GRAPHICS, p.layout, 2, &[ms], off.as_ref().map_or(&[][..], |o| &o[..]));
                    }
                    if let Some((buf, off)) = dr.vb {
                        d.cmd_bind_vertex_buffers(cb, 0, &[buf], &[off]);
                    }
                    d.cmd_set_blend_constants(cb, &[dr.fix; 4]);
                    if let Some(ib) = dr.index {
                        d.cmd_bind_index_buffer(cb, ib, 0, vk::IndexType::UINT32);
                        d.cmd_draw_indexed(cb, dr.count, dr.instances, dr.first, 0, 0);
                        continue;
                    }
                    match (dr.indirect, cull_buf) {
                        (Some((first, n)), Some(buf)) if cull_pipe.is_some() => d.cmd_draw_indirect(cb, buf, u64::from(first) * 16, n, 16),
                        _ => d.cmd_draw(cb, dr.count, dr.instances, dr.first, 0),
                    }
                }
                d.cmd_end_rendering(cb);
                full_barrier(d, cb);
            }
        });
        drop(shadow_rec);
        if has_shadows {
            self.shadows_recorded();
        }
        let slot = &mut self.slots[self.cur];
        for u in uploads {
            match u {
                Upload::Buffer { src, .. } => slot.garbage.buffers.push(src),
                Upload::Image { src, .. } => slot.garbage.buffers.extend(src),
            }
        }
        let cb = cb?;
        slot.dirty = true;
        slot.garbage.wgpu.push(target.color.clone());
        if let Some((t, _)) = target.depth {
            slot.garbage.wgpu.push(t.clone());
        }
        if let Some((t, _)) = target.motion {
            slot.garbage.wgpu.push(t.clone());
        }
        self.prep.stats.segments += 1;
        Some(cb)
    }
}

#[derive(Clone)]
enum Kind3 {
    Model,
    Stage,
    Tex,
    Material,
    Fx,
    /// Realistic blood: uniform and the scene depth.
    FxDecal,
    GsUniform,
    GsTex,
    Shadow,
    ShadowMultiply,
    Fs(crate::fs::FsShader, Vec<(u32, bool)>),
    Cull,
}

/// Which pipeline a draw uses.
#[derive(Clone, Copy)]
enum DrawPipe {
    Scene(PipeKey),
    Fx(FxKey),
    /// Realistic blood and fire smoke (`fx::FxState::decal`, `smoke`):
    /// colour only, the target's depth sampled, so rendering is begun
    /// again without it.
    Decal(crate::prep_more::DecalKind),
    /// A shadow item (`Draw::shadow`).
    Shadow,
}

/// One draw, its sets written, ready to record.
struct Draw {
    pipe: DrawPipe,
    sets: [vk::DescriptorSet; 2],
    /// Material draws: their group 2.
    mat: Option<vk::DescriptorSet>,
    first: u32,
    count: u32,
    /// Vertex buffer input (fx), and the blend constant.
    vb: Option<(vk::Buffer, u64)>,
    fix: f32,
    shadow: Option<Box<shadow::ShadowDraw>>,
    /// Meshlet culled: (first indirect command, commands) in the slot's
    /// cull buffer, in place of `first`/`count`.
    indirect: Option<(u32, u32)>,
    /// Drawn through this index buffer (u32), `first` and `count` in it.
    index: Option<vk::Buffer>,
    /// Persistent path: group 0's dynamic offsets (and how many), group
    /// 2's.
    dyn0: ([u32; 3], u8),
    dyn_mat: Option<u32>,
    /// Instances (persistent path: a run of the same model mesh, each with
    /// its own parameters and joints).
    instances: u32,
}

/// Descriptor writes collected while making draws.
#[derive(Default)]
struct Writes {
    bufs: Vec<(vk::DescriptorSet, u32, vk::DescriptorType, vk::DescriptorBufferInfo)>,
    imgs: Vec<(vk::DescriptorSet, vk::ImageView, vk::Sampler)>,
    /// (set, binding, view) sampled images and (set, binding, sampler).
    raw_imgs: Vec<(vk::DescriptorSet, u32, vk::ImageView)>,
    samplers: Vec<(vk::DescriptorSet, u32, vk::Sampler)>,
}

/// Every earlier command's writes visible to every later command.
///
/// SAFETY: `cb` is recording.
unsafe fn full_barrier(d: &rhi_vk::ash::Device, cb: vk::CommandBuffer) {
    let m = [vk::MemoryBarrier2::default()
        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
        .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
        .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)];
    d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().memory_barriers(&m));
}

/// SAFETY: `cb` is recording, outside rendering; sources and destinations
/// are alive until the submission completes.
unsafe fn record_uploads(d: &rhi_vk::ash::Device, cb: vk::CommandBuffer, uploads: &[Upload]) {
    if uploads.is_empty() {
        return;
    }
    let range = |levels: u32| vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: levels,
        base_array_layer: 0,
        layer_count: 1,
    };
    let to = |img: vk::Image, levels: u32, from: vk::ImageLayout, to: vk::ImageLayout, src: (vk::PipelineStageFlags2, vk::AccessFlags2), dst: (vk::PipelineStageFlags2, vk::AccessFlags2)| {
        vk::ImageMemoryBarrier2::default()
            .src_stage_mask(src.0)
            .src_access_mask(src.1)
            .dst_stage_mask(dst.0)
            .dst_access_mask(dst.1)
            .old_layout(from)
            .new_layout(to)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(img)
            .subresource_range(range(levels))
    };
    let copy = (vk::PipelineStageFlags2::ALL_TRANSFER, vk::AccessFlags2::TRANSFER_WRITE);
    let none = (vk::PipelineStageFlags2::TOP_OF_PIPE, vk::AccessFlags2::NONE);
    let read = (vk::PipelineStageFlags2::FRAGMENT_SHADER, vk::AccessFlags2::SHADER_SAMPLED_READ);
    let before: Vec<vk::ImageMemoryBarrier2> = uploads
        .iter()
        .filter_map(|u| match u {
            Upload::Image { dst, levels, .. } => {
                Some(to(*dst, levels.len() as u32, vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL, none, copy))
            }
            _ => None,
        })
        .collect();
    d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&before));
    for u in uploads {
        match u {
            Upload::Buffer { src, dst } => {
                rhi_vk::track::check(*dst, "native upload dst");
                d.cmd_copy_buffer(cb, src.raw, *dst, &[vk::BufferCopy { src_offset: 0, dst_offset: 0, size: src.size }]);
            }
            Upload::Image { src, dst, levels } => {
                let regions: Vec<vk::BufferImageCopy> = levels
                    .iter()
                    .enumerate()
                    .map(|(l, &(w, h))| {
                        vk::BufferImageCopy::default()
                            .image_subresource(vk::ImageSubresourceLayers {
                                aspect_mask: vk::ImageAspectFlags::COLOR,
                                mip_level: l as u32,
                                base_array_layer: 0,
                                layer_count: 1,
                            })
                            .image_extent(vk::Extent3D { width: w, height: h, depth: 1 })
                    })
                    .collect();
                for (r, s) in regions.iter().zip(src) {
                    d.cmd_copy_buffer_to_image(cb, s.raw, *dst, vk::ImageLayout::TRANSFER_DST_OPTIMAL, std::slice::from_ref(r));
                }
            }
        }
    }
    let after: Vec<vk::ImageMemoryBarrier2> = uploads
        .iter()
        .filter_map(|u| match u {
            Upload::Image { dst, levels, .. } => Some(to(
                *dst,
                levels.len() as u32,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::GENERAL,
                copy,
                read,
            )),
            _ => None,
        })
        .collect();
    d.cmd_pipeline_barrier2(cb, &vk::DependencyInfo::default().image_memory_barriers(&after));
}

impl Drop for VkNative {
    fn drop(&mut self) {
        match &self.device {
            Some(d) => {
                let _ = d.poll(gpu::PollType::wait_indefinitely());
            }
            None => {
                let _ = self.ctx.wait_idle();
            }
        }
        for s in self.samplers {
            // SAFETY: the device is idle for our work (waited above).
            unsafe { self.ctx.device.destroy_sampler(s, None) };
        }
    }
}

/// Persistent path: the order to draw `recs` in, as groups drawn as one
/// instanced draw. Runs of opaque, depth-writing model records (whose order
/// only matters where two surfaces sit at exactly the same depth) are
/// sorted by what they bind, and neighbours with the same pipeline, mesh,
/// texture and no material constants merge (up to [`MAX_INSTANCES`], and
/// joints within [`JOINT_RANGE`]). Everything else keeps its place, alone.
/// `SOR_RHI_INSTANCE=0`: no merging or sorting.
pub(crate) fn instance_groups(recs: &[Rec]) -> Groups {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let on = *ON.get_or_init(|| !matches!(std::env::var("SOR_RHI_INSTANCE").as_deref(), Ok("0") | Ok("off")));
    if !on {
        return Groups::singles(recs.len());
    }
    type Key = (PipeKey, MeshKey, [bool; 2], Tex, usize);
    let key = |r: &Rec| -> Option<Key> {
        match r {
            Rec::Model { pipe, mesh, continuous, indexed, tex, sampler, material: None, .. }
                if pipe.blend == Blend::Opaque && matches!(pipe.depth, Some((_, true))) && !pipe.material =>
            {
                Some((*pipe, *mesh, [*continuous, *indexed], *tex, *sampler))
            }
            _ => None,
        }
    };
    let joints = |r: &Rec| -> u64 {
        match r {
            Rec::Model { joints, prev_joints, .. } => (joints.len().max(1).max(prev_joints.as_ref().map_or(0, |p| p.len())) * 64) as u64,
            _ => 0,
        }
    };
    let mut out = Groups { order: Vec::with_capacity(recs.len()), ends: Vec::with_capacity(recs.len()) };
    let mut i = 0;
    while i < recs.len() {
        if key(&recs[i]).is_none() {
            out.order.push(i);
            out.ends.push(out.order.len());
            i += 1;
            continue;
        }
        // A run of sortable records.
        let start = i;
        while i < recs.len() && key(&recs[i]).is_some() {
            i += 1;
        }
        // Sort by a hash of the key (cheap: no strings; each kept, as keys
        // come back every picture); equal keys end up
        // next to each other in their original order, and the merge below
        // still compares the keys themselves.
        let hash = |k: &Key| {
            use std::hash::{Hash, Hasher};
            let (p, m, c, t, s) = k;
            let mut h = std::collections::hash_map::DefaultHasher::new();
            p.hash(&mut h);
            m.addr.hash(&mut h);
            m.generation.hash(&mut h);
            c.hash(&mut h);
            t.hash(&mut h);
            s.hash(&mut h);
            h.finish()
        };
        thread_local!(static HASHES: std::cell::RefCell<HashMap<Key, u64>> = std::cell::RefCell::default());
        let mut idx: Vec<(u64, usize)> = HASHES.with_borrow_mut(|kept| {
            if kept.len() > 4096 {
                kept.clear();
            }
            (start..i)
                .map(|j| {
                    let k = key(&recs[j]).expect("sortable");
                    (*kept.entry(k).or_insert_with_key(hash), j)
                })
                .collect()
        });
        idx.sort_by_key(|&(h, _)| h);
        let idx = idx.into_iter().map(|(_, j)| j);
        // The open group: its first record and size.
        let mut g: Option<(usize, usize)> = None;
        let mut used = 0u64;
        for j in idx {
            let fits = g.is_some_and(|(f, n)| key(&recs[f]) == key(&recs[j]) && n < MAX_INSTANCES) && used + joints(&recs[j]) <= JOINT_RANGE;
            if !fits && g.is_some() {
                out.ends.push(out.order.len());
                g = None;
                used = 0;
            }
            used += joints(&recs[j]);
            out.order.push(j);
            g = Some(g.map_or((j, 1), |(f, n)| (f, n + 1)));
        }
        if g.is_some() {
            out.ends.push(out.order.len());
        }
    }
    out
}

/// Draw order and group bounds from [`instance_groups`]: group `n` is
/// `order[ends[n - 1]..ends[n]]` (one allocation each, not one per group).
pub(crate) struct Groups {
    order: Vec<usize>,
    ends: Vec<usize>,
}

impl Groups {
    pub(crate) fn singles(n: usize) -> Self {
        Groups { order: (0..n).collect(), ends: (1..=n).collect() }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &[usize]> {
        self.ends.iter().scan(0, move |start, &end| {
            let g = &self.order[*start..end];
            *start = end;
            Some(g)
        })
    }
}

/// `SOR_RHI_PROF=1`: CPU time of `VkNative::encode` by part, printed every
/// 300 encodes (as ms per encode call and counts per call).
fn rhi_prof_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RHI_PROF").is_ok_and(|v| v == "1"))
}

fn rhi_prof_add(t: [f64; 5], n: [usize; 3]) {
    static ACC: std::sync::Mutex<([f64; 5], [usize; 3], usize)> = std::sync::Mutex::new(([0.0; 5], [0; 3], 0));
    let mut a = ACC.lock().unwrap_or_else(|e| e.into_inner());
    for i in 0..5 {
        a.0[i] += t[i];
    }
    for i in 0..3 {
        a.1[i] += n[i];
    }
    a.2 += 1;
    if a.2 == 300 {
        let k = a.2 as f64;
        eprintln!(
            "rhi prof per encode: prep {:.3} scene {:.3} sets {:.3} record {:.3} total {:.3} ms; recs {:.0} runs {:.1} draws {:.0}",
            a.0[0] * 1e3 / k, a.0[1] * 1e3 / k, a.0[2] * 1e3 / k, a.0[3] * 1e3 / k, a.0[4] * 1e3 / k,
            a.1[0] as f64 / k, a.1[1] as f64 / k, a.1[2] as f64 / k
        );
        *a = ([0.0; 5], [0; 3], 0);
    }
}
