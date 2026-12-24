//! The GPU interface the ray tracing passes are written against.
//!
//! Ray tracing used to run on wgpu's experimental ray queries. The renderer
//! is moving to its own Vulkan and Direct3D 12 backends (`rhi-vk`,
//! `rhi-dx12`), so the passes now talk to this small trait instead, and
//! `sor-native-rhi` implements it twice: `rt_vk` (VK_KHR_acceleration_structure
//! + VK_KHR_ray_query) and `rt_dx12` (DXR 1.1 inline ray queries). No wgpu.
//!
//! The model is deliberately close to what the passes did on wgpu, so the
//! port stays mechanical:
//!
//! - Resources are opaque handles ([`Buffer`], [`Image`], [`Sampler`],
//!   [`Blas`], [`Tlas`], [`Pipeline`]) owned by the backend. Destroying one
//!   is deferred by the backend until the GPU is done with it.
//! - Shaders are WGSL. A pipeline's resource layout is reflected from the
//!   shader (like wgpu's `layout: None`), so callers only say what to bind
//!   where: [`Bind`] = `@group(g) @binding(b)` + resource.
//! - Recording calls (`build_*`, `dispatch`, `render`, `copy_image`,
//!   `timestamp`) append to the command stream the host gave the backend for
//!   this frame, in call order. The backend inserts every barrier and layout
//!   change itself (it knows what each binding reads and writes).
//! - [`RtGpu::write_buffer`] and [`RtGpu::write_image`] take effect before
//!   any command recorded after the call, and after every command recorded
//!   before it (a staged copy at that point of the stream; the source bytes
//!   are copied at the call). Unlike wgpu's queue writes, two writes to the
//!   same buffer in one frame are fine.
//!
//! Formats and usages are the handful the passes need; add more here and in
//! both backends together.

/// A GPU buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Buffer(pub u32);
/// A 2D image (or 2D array).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Image(pub u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sampler(pub u32);
/// A bottom-level acceleration structure (one triangle geometry).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Blas(pub u32);
/// An opacity micromap (per-triangle opaque/transparent/unknown states
/// over micro-triangles), for cut-out BLAS geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Micromap(pub u32);

/// The data of an opacity micromap: 4-state format (2 bits per
/// micro-triangle, bird-curve order), see `rt::omm`.
pub struct MicromapData<'a> {
    pub level: u32,
    pub data: &'a [u8],
    /// Byte offset into `data` of each micromap triangle.
    pub triangles: &'a [u32],
    /// One per BLAS triangle: micromap triangle or special index (-1
    /// transparent, -2 opaque, -3/-4 unknown).
    pub index: &'a [i32],
}
/// A top-level acceleration structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tlas(pub u32);
/// A compute or raster pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pipeline(pub u32);

/// Image formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Rgba8Unorm,
    Bgra8Unorm,
    Rgba16Float,
    Rgba32Float,
    R32Float,
    Rg16Float,
    Depth32Float,
}

impl Format {
    pub fn bytes_per_texel(self) -> u32 {
        match self {
            Format::Rgba8Unorm | Format::Bgra8Unorm | Format::R32Float | Format::Rg16Float | Format::Depth32Float => 4,
            Format::Rgba16Float => 8,
            Format::Rgba32Float => 16,
        }
    }

    pub fn is_depth(self) -> bool {
        self == Format::Depth32Float
    }
}

/// What a buffer is used for (any combination).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BufferUsage {
    pub uniform: bool,
    /// Read (or written) by shaders as `var<storage>`.
    pub storage: bool,
    pub vertex: bool,
    pub index: bool,
    /// Vertex or index data an acceleration structure is built from.
    pub as_input: bool,
}

impl BufferUsage {
    pub const UNIFORM: BufferUsage = BufferUsage { uniform: true, storage: false, vertex: false, index: false, as_input: false };
    pub const STORAGE: BufferUsage = BufferUsage { uniform: false, storage: true, vertex: false, index: false, as_input: false };
    pub const VERTEX: BufferUsage = BufferUsage { uniform: false, storage: false, vertex: true, index: false, as_input: false };
    pub const INDEX: BufferUsage = BufferUsage { uniform: false, storage: false, vertex: false, index: true, as_input: false };
    /// Geometry pools: traced (BLAS input) and read by hit shading.
    pub const GEOMETRY: BufferUsage = BufferUsage { uniform: false, storage: true, vertex: false, index: false, as_input: true };
}

/// What an image is used for (any combination). Every image can be copied
/// from and to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImageUsage {
    /// `texture_2d` / `texture_2d_array` / `texture_depth_2d` in shaders.
    pub sampled: bool,
    /// `texture_storage_2d<_, write>` in compute shaders.
    pub storage: bool,
    /// Colour or depth attachment of [`RtGpu::render`].
    pub target: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageDesc<'a> {
    pub label: &'a str,
    pub width: u32,
    pub height: u32,
    /// 1 for a plain 2D image. More than 1 binds as `texture_2d_array`.
    pub layers: u32,
    pub format: Format,
    pub usage: ImageUsage,
}

/// A resource bound at `@group(group) @binding(binding)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bind {
    pub group: u32,
    pub binding: u32,
    pub res: Res,
}

impl Bind {
    pub fn new(group: u32, binding: u32, res: Res) -> Self {
        Bind { group, binding, res }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Res {
    /// `var<uniform>`: `size` bytes at `offset` (256-aligned).
    Uniform { buffer: Buffer, offset: u64, size: u64 },
    /// `var<storage, read>` over the whole buffer.
    Storage(Buffer),
    /// Sampled image (all layers).
    Texture(Image),
    /// `texture_storage_2d<_, write>`.
    StorageImage(Image),
    Sampler(Sampler),
    Tlas(Tlas),
}

/// Whole-buffer uniform binding.
pub fn uniform(buffer: Buffer, size: u64) -> Res {
    Res::Uniform { buffer, offset: 0, size }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VertexFormat {
    Float32x2,
    Float32x3,
    Float32x4,
    Unorm8x4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VertexAttr {
    pub location: u32,
    pub format: VertexFormat,
    pub offset: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compare {
    Always,
    Equal,
    Greater,
    GreaterEqual,
    Less,
    LessEqual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorTarget {
    pub format: Format,
    /// False keeps the target's alpha (write RGB only).
    pub write_alpha: bool,
}

/// What a raster pipeline does to one target's old value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetWrite {
    /// Red, green, blue and alpha replaced.
    All,
    /// Red, green and blue replaced.
    Rgb,
    /// Nothing written.
    Keep,
    /// Laid over by the shader's alpha, the target's alpha going to 1 as
    /// what covers it does.
    Blend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DepthState {
    pub format: Format,
    pub compare: Compare,
    pub write: bool,
}

/// A raster pipeline: triangle list, no culling, no blending (but see
/// [`RtGpu::raster_pipeline_writes`]).
pub struct RasterDesc<'a> {
    pub label: &'a str,
    pub wgsl: &'a str,
    pub vs: &'a str,
    pub fs: &'a str,
    /// One vertex buffer (or none: `vertex_stride` 0, vertices from
    /// `vertex_index`).
    pub vertex_stride: u32,
    pub attributes: &'a [VertexAttr],
    pub targets: &'a [ColorTarget],
    pub depth: Option<DepthState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlasDesc {
    pub vertex_count: u32,
    pub index_count: u32,
    /// No any-hit work (ray queries commit candidates without asking).
    pub opaque: bool,
    /// Prefer fast build (rebuilt every frame) over fast trace.
    pub fast_build: bool,
    /// Can be brought to its vertices' new places ([`BlasBuild::update`])
    /// instead of built again.
    pub refit: bool,
    /// Opacity micromap of a cut-out (non-opaque) mesh, same triangle
    /// count; `None` traces every candidate through the shader.
    pub micromap: Option<Micromap>,
}

/// One BLAS (re)build from a vertex and index pool. Vertex positions are
/// three f32 at the start of each `vertex_stride`-byte vertex; indices are
/// u32 relative to `first_vertex`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlasBuild {
    pub blas: Blas,
    pub vertices: Buffer,
    pub first_vertex: u32,
    pub vertex_stride: u32,
    pub indices: Buffer,
    pub first_index: u32,
    /// Only move the boxes to where the vertices are now: the BLAS
    /// ([`BlasDesc::refit`]) was built before from the same triangles.
    pub update: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TlasInstance {
    pub blas: Blas,
    /// Object to world, row-major 3x4.
    pub transform: [f32; 12],
    /// `rq.committed_instance_custom_data` (24 bits).
    pub custom_index: u32,
    pub mask: u8,
    /// Trace the mesh as non-opaque (cut-out texels tested per hit) even
    /// when it was built opaque: level groups drawn with an alpha test.
    pub cutout: bool,
}

/// Colour attachment of a render pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attachment {
    pub image: Image,
    /// Clear first, or keep what is there.
    pub clear: Option<[f32; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthAttachment {
    pub image: Image,
    pub clear: Option<f32>,
}

/// One draw in a [`RtGpu::render`] pass.
#[derive(Debug, Clone, PartialEq)]
pub struct Draw<'a> {
    pub binds: &'a [Bind],
    /// Vertex buffer and byte offset (ignored without a vertex layout).
    pub vertices: Option<(Buffer, u64)>,
    /// Index buffer (u32) and byte offset, or a non-indexed draw.
    pub indices: Option<(Buffer, u64)>,
    /// Indices (indexed) or vertices (not indexed) to draw.
    pub count: u32,
}

/// The backend the ray tracing passes run on. See the module docs for the
/// rules; handles from one backend are meaningless to another.
/// A pipeline's shaders for [`RtGpu::warm_pipelines`]: a compute entry
/// point, or a vertex + fragment pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarmEntry {
    Compute(&'static str),
    Raster(&'static str, &'static str),
}

pub trait RtGpu {
    /// The device can build acceleration structures and trace ray queries.
    fn ray_tracing(&self) -> bool;
    /// Short backend name for logs ("vulkan", "d3d12").
    fn backend_name(&self) -> &'static str;

    fn create_buffer(&mut self, label: &str, size: u64, usage: BufferUsage) -> Buffer;
    fn buffer_size(&self, buffer: Buffer) -> u64;
    /// See the module docs for when the bytes land.
    fn write_buffer(&mut self, buffer: Buffer, offset: u64, data: &[u8]);
    /// Copies the first `size` bytes of one buffer to another, on the
    /// graphics card. False: not done (outside a frame), send them instead.
    fn copy_buffer(&mut self, _src: Buffer, _dst: Buffer, _size: u64) -> bool {
        false
    }

    fn create_image(&mut self, desc: &ImageDesc) -> Image {
        self.create_image_mips(desc, 1)
    }
    /// [`Self::create_image`] with `mips` levels, for sampled images whose
    /// every level is written ([`Self::write_image_mip`]).
    fn create_image_mips(&mut self, desc: &ImageDesc, mips: u32) -> Image;
    fn image_size(&self, image: Image) -> [u32; 2];
    /// Writes one whole layer (`width * height * bytes_per_texel` bytes,
    /// rows tightly packed).
    fn write_image(&mut self, image: Image, layer: u32, data: &[u8]) {
        self.write_image_mip(image, layer, 0, data);
    }
    /// [`Self::write_image`] for one mip level (its own size).
    fn write_image_mip(&mut self, image: Image, layer: u32, mip: u32, data: &[u8]);

    fn create_sampler(&mut self, linear: bool, repeat: bool) -> Sampler;

    /// A compute pipeline from WGSL (entry point `entry`). Shaders that
    /// trace start with `enable wgpu_ray_query;` themselves. Panics on a
    /// shader that does not compile (they are compiled in).
    fn compute_pipeline(&mut self, label: &str, wgsl: &str, entry: &str) -> Pipeline;
    /// [`compute_pipeline`](Self::compute_pipeline) for work that has
    /// another way of being done: an error instead of a panic.
    fn try_compute_pipeline(&mut self, label: &str, wgsl: &str, entry: &str) -> Result<Pipeline, String> {
        Ok(self.compute_pipeline(label, wgsl, entry))
    }
    fn raster_pipeline(&mut self, desc: &RasterDesc) -> Pipeline {
        let writes: Vec<TargetWrite> = desc.targets.iter().map(|t| if t.write_alpha { TargetWrite::All } else { TargetWrite::Rgb }).collect();
        self.raster_pipeline_writes(desc, &writes)
    }
    /// [`Self::raster_pipeline`] with each target's `writes` in place of
    /// [`ColorTarget::write_alpha`].
    fn raster_pipeline_writes(&mut self, desc: &RasterDesc, writes: &[TargetWrite]) -> Pipeline;
    /// Starts the CPU side of these pipelines' shaders (parsing, SPIR-V or
    /// DXIL) on a worker thread, so a later [`RtGpu::compute_pipeline`] /
    /// [`RtGpu::raster_pipeline`] with the same source and entry points only
    /// makes the device objects. Returns at once; a backend without it
    /// ignores the call.
    fn warm_pipelines(&mut self, _jobs: Vec<(String, Vec<WarmEntry>)>) {}
    /// Whether every pipeline `jobs` names (as for [`RtGpu::warm_pipelines`])
    /// is ready to be made without compiling on the caller's thread: its
    /// shaders done and, where the backend makes them on the worker too, its
    /// device objects. Never waits. A backend with nothing to wait for says
    /// true.
    fn pipelines_ready(&mut self, _jobs: &[(String, Vec<WarmEntry>)]) -> bool {
        true
    }

    fn create_blas(&mut self, desc: &BlasDesc) -> Blas;
    /// One BLAS over several meshes, a geometry each, in order (a hit's
    /// `geometry_index` tells which). Their micromaps are not used. When the
    /// first says [`BlasDesc::refit`], all of it can be.
    fn create_joined_blas(&mut self, parts: &[BlasDesc]) -> Blas;
    /// Records the build of a [`create_joined_blas`](Self::create_joined_blas)
    /// one: `parts` in the same order, all naming that BLAS. Goes before the
    /// [`build_acceleration_structures`](Self::build_acceleration_structures)
    /// that uses it.
    fn build_joined_blas(&mut self, blas: Blas, parts: &[BlasBuild]);
    /// True when [`RtGpu::create_micromap`] can make micromaps.
    fn micromaps(&self) -> bool {
        false
    }
    /// Makes and records the build of an opacity micromap (before any
    /// BLAS build that uses it). `None` where micromaps are not supported.
    fn create_micromap(&mut self, _data: &MicromapData) -> Option<Micromap> {
        None
    }
    fn destroy_micromap(&mut self, _micromap: Micromap) {}
    /// A TLAS for up to `max_instances` instances.
    fn create_tlas(&mut self, max_instances: u32) -> Tlas;

    fn destroy_buffer(&mut self, buffer: Buffer);
    fn destroy_image(&mut self, image: Image);
    fn destroy_blas(&mut self, blas: Blas);
    fn destroy_tlas(&mut self, tlas: Tlas);

    // ---- recording, in call order ----

    /// Builds the BLASes (or updates them), then the TLAS over `instances`
    /// (which must fit its `max_instances`). A joined BLAS has an entry for
    /// each of its meshes, in order, one after another.
    fn build_acceleration_structures(&mut self, blas: &[BlasBuild], tlas: Tlas, instances: &[TlasInstance]);
    fn dispatch(&mut self, pipeline: Pipeline, binds: &[Bind], groups: [u32; 3]);
    /// Dispatches that may run at the same time: none reads or writes what
    /// another writes.
    fn dispatch_together(&mut self, all: &[(Pipeline, &[Bind], [u32; 3])]) {
        for &(pipeline, binds, groups) in all {
            self.dispatch(pipeline, binds, groups);
        }
    }
    /// One render pass with one raster pipeline over the whole first
    /// attachment (viewport = its size).
    fn render(&mut self, pipeline: Pipeline, colors: &[Attachment], depth: Option<DepthAttachment>, draws: &[Draw]) {
        self.render_steps(colors, depth, &[(pipeline, draws)]);
    }
    /// One render pass whose draws change pipeline: each step's draws with
    /// its raster pipeline, in order. The pipelines' targets and depth
    /// format match the attachments, and either all test depth or none.
    fn render_steps(&mut self, colors: &[Attachment], depth: Option<DepthAttachment>, steps: &[(Pipeline, &[Draw])]);
    /// Copies the whole of `src` to `dst` (same size and format).
    fn copy_image(&mut self, src: Image, dst: Image);
    /// Copies every layer of `src`, all mip levels, to the same layers of
    /// `dst`: same size, format and levels, at least as many layers.
    fn copy_layers(&mut self, src: Image, dst: Image);

    /// Starts a GPU timer phase named `name` (ends at the next call or at
    /// [`RtGpu::end_timer`]). Backends without timers ignore it.
    fn timer(&mut self, _name: &'static str) {}
    fn end_timer(&mut self) {}
    /// Average GPU milliseconds per phase name since the last call, when
    /// timers are on.
    fn take_times(&mut self) -> Option<Vec<(&'static str, f32)>> {
        None
    }

    /// Tests and tools: submits everything recorded so far, waits, and
    /// returns the image's texels (layer 0, tightly packed). Hosts that
    /// record into a frame they submit themselves may refuse (`None`).
    fn read_image(&mut self, image: Image) -> Option<Vec<u8>>;
}
