//! The ray-traced scene: geometry pools, acceleration structures, the
//! instance and material tables a hit is shaded from.
//!
//! Two pools, because PS2 content splits cleanly in two:
//! - **static** meshes (level geometry) are added once, get one BLAS each
//!   that is built once (fast-trace), and stay until [`RtScene::clear`] on
//!   an area load;
//! - **dynamic** meshes (skinned characters, anything animated per vertex)
//!   are handed over every frame already in their posed shape, and their
//!   BLAS is rebuilt every frame (fast-build). At PS2 triangle counts (a character is a few thousand triangles) a
//!   full rebuild costs less than the bookkeeping to avoid it.
//!
//! The TLAS is rebuilt every frame from this frame's instances.

use sor_fast::HashMap;

use bytemuck::{Pod, Zeroable};

use super::gpu::{Bind, Blas, BlasBuild, BlasDesc, Buffer, BufferUsage, Format, Image, ImageDesc, ImageUsage, Res, RtGpu, Sampler, Tlas, TlasInstance};
use crate::pbr::{GpuPbrMaterial, PbrId, PbrMaterial};

/// Instance mask bit: casts shadows and occludes ambient light. Leave it
/// off for geometry drawn with a PS2 blend mode (glass, fades, effects).
pub const MASK_SHADOW: u8 = 1;
/// Every instance is visible to reflection and bounce rays.
pub const MASK_ALL: u8 = 0xff;

/// A vertex as the tracer stores it: position for the BLAS, the rest for
/// shading a hit. 48 bytes; `RtVertex` in `rt_trace.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct RtVertex {
    pub pos: [f32; 3],
    /// RGBA8 vertex colour (255 = 1.0). For prelit level geometry this is
    /// the game's baked light.
    pub color: [u8; 4],
    pub normal: [f32; 3],
    pub _pad0: u32,
    pub uv: [f32; 2],
    pub _pad1: [f32; 2],
}

impl RtVertex {
    pub fn new(pos: [f32; 3], normal: [f32; 3], uv: [f32; 2], color: [u8; 4]) -> Self {
        RtVertex { pos, color, normal, _pad0: 0, uv, _pad1: [0.0; 2] }
    }
}

const VERTEX_STRIDE: u64 = std::mem::size_of::<RtVertex>() as u64;

/// A triangle mesh to trace against.
pub struct RtMesh<'a> {
    pub vertices: &'a [RtVertex],
    /// Three per triangle, into `vertices`.
    pub indices: &'a [u32],
    /// False for cut-out (alpha-tested) meshes: rays then check the
    /// texture's alpha at each hit, which costs more, so keep it true
    /// wherever the texture has no holes.
    pub opaque: bool,
    /// Opacity micromap for a cut-out mesh (see [`super::omm`]).
    pub micromap: Option<super::gpu::Micromap>,
}

/// One placed mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtInstance {
    /// The key the mesh was added under.
    pub mesh: u64,
    /// Object to world, three rows of four (row-major 3x4). Dynamic meshes
    /// are already in world space and use [`RtInstance::IDENTITY`].
    pub transform: [f32; 12],
    pub material: PbrId,
    pub mask: u8,
    /// Cut-out: hits are tested against the texture's alpha even though
    /// the mesh was built opaque (level groups drawn with an alpha test).
    pub cutout: bool,
}

impl RtInstance {
    pub const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

    pub fn new(mesh: u64, material: PbrId) -> Self {
        RtInstance { mesh, transform: Self::IDENTITY, material, mask: MASK_ALL, cutout: false }
    }
}

/// A material's albedo for ray hits. Hits are seen through a bounce or a
/// rough reflection, so the tracer keeps its own small copy of each albedo
/// (one layer of a texture array) instead of the full-size texture set the
/// forward pass uses.
pub struct AlbedoImage<'a> {
    pub width: u32,
    pub height: u32,
    /// RGBA8, linear or sRGB as the forward pass treats the same texture;
    /// alpha is coverage for cut-out meshes.
    pub rgba: &'a [u8],
}

/// Side of one albedo layer.
pub const ALBEDO_SIZE: u32 = 128;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuInstance {
    first_index: u32,
    base_vertex: u32,
    material: u32,
    flags: u32,
}

/// Vertices a dynamic mesh keeps with its maker
/// ([`RtScene::set_dynamic_shared`]): written to the GPU from there, with
/// no copy into the scene's own arena first.
pub trait SharedVertices: Send + Sync {
    fn rt_vertices(&self) -> &[RtVertex];
}

/// Indices kept with their maker (a mesh's, the same every frame).
pub trait SharedIndices: Send + Sync {
    fn rt_indices(&self) -> &[u32];
}

/// A run of the pool's own vertices and indices and where it sits in the
/// GPU buffers (once shared pieces sit between runs, the two differ).
struct Run {
    v_at: usize,
    i_at: usize,
    vs: usize,
    vn: usize,
    is: usize,
    ins: usize,
}

/// A shared mesh's place in the GPU buffers.
struct SharedPiece {
    v_at: usize,
    i_at: usize,
    verts: std::sync::Arc<dyn SharedVertices>,
    indices: std::sync::Arc<dyn SharedIndices>,
}

struct Pool {
    verts: Vec<RtVertex>,
    indices: Vec<u32>,
    vbuf: Option<Buffer>,
    ibuf: Option<Buffer>,
    /// How much of the CPU copy the GPU buffers already hold.
    uploaded: (usize, usize),
    label: &'static str,
    /// Vertices and indices in the GPU buffers this frame: the pool's own
    /// and the shared pieces'.
    len: (usize, usize),
    /// The pool's own runs (used to place them once shared pieces exist).
    runs: Vec<Run>,
    shared: Vec<SharedPiece>,
}

impl Pool {
    fn new(label: &'static str) -> Self {
        Pool { verts: Vec::new(), indices: Vec::new(), vbuf: None, ibuf: None, uploaded: (0, 0), label, len: (0, 0), runs: Vec::new(), shared: Vec::new() }
    }

    fn push(&mut self, mesh: &RtMesh) -> (u32, u32) {
        let at = (self.len.0 as u32, self.len.1 as u32);
        self.runs.push(Run { v_at: self.len.0, i_at: self.len.1, vs: self.verts.len(), vn: mesh.vertices.len(), is: self.indices.len(), ins: mesh.indices.len() });
        self.verts.extend_from_slice(mesh.vertices);
        self.indices.extend_from_slice(mesh.indices);
        self.len.0 += mesh.vertices.len();
        self.len.1 += mesh.indices.len();
        at
    }

    /// Places a shared mesh after everything so far (no CPU copy).
    fn push_shared(&mut self, verts: std::sync::Arc<dyn SharedVertices>, indices: std::sync::Arc<dyn SharedIndices>) -> (u32, u32) {
        let at = (self.len.0 as u32, self.len.1 as u32);
        let (vn, ins) = (verts.rt_vertices().len(), indices.rt_indices().len());
        self.shared.push(SharedPiece { v_at: self.len.0, i_at: self.len.1, verts, indices });
        self.len.0 += vn;
        self.len.1 += ins;
        at
    }

    fn reset(&mut self) {
        self.verts.clear();
        self.indices.clear();
        self.runs.clear();
        self.shared.clear();
        self.len = (0, 0);
        self.uploaded = (0, 0);
    }

    fn buffers(&self) -> (Buffer, Buffer) {
        (self.vbuf.expect("pool uploaded"), self.ibuf.expect("pool uploaded"))
    }

    /// Brings the GPU buffers up to date with the CPU copy.
    fn upload(&mut self, gpu: &mut dyn RtGpu) {
        let (nv, ni) = self.len;
        let need_v = nv.max(1) as u64 * VERTEX_STRIDE;
        if self.vbuf.is_none_or(|b| gpu.buffer_size(b) < need_v) {
            if let Some(old) = self.vbuf.take() {
                gpu.destroy_buffer(old);
            }
            let size = (nv.max(1024).next_power_of_two()) as u64 * VERTEX_STRIDE;
            self.vbuf = Some(gpu.create_buffer(self.label, size, BufferUsage::GEOMETRY));
            self.uploaded.0 = 0;
        }
        let need_i = ni.max(1) as u64 * 4;
        if self.ibuf.is_none_or(|b| gpu.buffer_size(b) < need_i) {
            if let Some(old) = self.ibuf.take() {
                gpu.destroy_buffer(old);
            }
            let size = (ni.max(4096).next_power_of_two()) as u64 * 4;
            self.ibuf = Some(gpu.create_buffer(self.label, size, BufferUsage::GEOMETRY));
            self.uploaded.1 = 0;
        }
        let (vbuf, ibuf) = self.buffers();
        if !self.shared.is_empty() {
            // Shared pieces between the pool's own runs: every piece at
            // its place (the pool is rebuilt each frame, so all of it).
            for r in &self.runs {
                if r.vn > 0 {
                    gpu.write_buffer(vbuf, r.v_at as u64 * VERTEX_STRIDE, bytemuck::cast_slice(&self.verts[r.vs..r.vs + r.vn]));
                }
                if r.ins > 0 {
                    gpu.write_buffer(ibuf, r.i_at as u64 * 4, bytemuck::cast_slice(&self.indices[r.is..r.is + r.ins]));
                }
            }
            for p in &self.shared {
                gpu.write_buffer(vbuf, p.v_at as u64 * VERTEX_STRIDE, bytemuck::cast_slice(p.verts.rt_vertices()));
                gpu.write_buffer(ibuf, p.i_at as u64 * 4, bytemuck::cast_slice(p.indices.rt_indices()));
            }
            self.uploaded = (nv, ni);
            return;
        }
        if self.verts.len() > self.uploaded.0 {
            gpu.write_buffer(vbuf, self.uploaded.0 as u64 * VERTEX_STRIDE, bytemuck::cast_slice(&self.verts[self.uploaded.0..]));
        }
        if self.indices.len() > self.uploaded.1 {
            gpu.write_buffer(ibuf, self.uploaded.1 as u64 * 4, bytemuck::cast_slice(&self.indices[self.uploaded.1..]));
        }
        self.uploaded = (self.verts.len(), self.indices.len());
    }
}

/// How this frame's acceleration structures are made (for comparing).
#[derive(Clone, Copy)]
struct Ways {
    /// `SOR_RT_JOIN=0` turns it off: every level mesh on its own.
    join: bool,
    /// `SOR_RT_REFIT=0` turns it off: every moving mesh's BLAS built from
    /// scratch each frame it moves.
    refit: bool,
    /// `SOR_RT_WHOLE=0` turns it off: every part of a person on its own.
    whole: bool,
}

impl Ways {
    /// `SOR_RT_ALTERNATE=N`: N frames of each in turn, each with one more
    /// of these on (from none to all), so one run times them all under the
    /// same conditions.
    fn at(frame: u64) -> Self {
        static SET: std::sync::OnceLock<(Ways, u64)> = std::sync::OnceLock::new();
        let (ways, turn) = *SET.get_or_init(|| {
            let on = |name: &'static str| sor_fast::env::var(name).as_deref() != Ok("0");
            let turn = std::env::var("SOR_RT_ALTERNATE").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
            (Ways { join: on("SOR_RT_JOIN"), refit: on("SOR_RT_REFIT"), whole: on("SOR_RT_WHOLE") }, turn)
        });
        match frame.checked_div(turn) {
            Some(n) => Ways { join: n % 4 > 0, refit: n % 4 > 1, whole: n % 4 > 2 },
            None => ways,
        }
    }
}

struct MeshEntry {
    blas: Option<Blas>,
    desc: BlasDesc,
    first_vertex: u32,
    first_index: u32,
    dynamic: bool,
    /// Needs a build this frame.
    dirty: bool,
    /// [`Placed::shape`](super::skin::Placed::shape) it was last built from
    /// (meshes skinned on the GPU).
    shape: u64,
    /// [`Placed::triangles`](super::skin::Placed::triangles) it was last
    /// built from, and the updates since (meshes skinned on the GPU).
    triangles: u64,
    updates: u32,
    /// The same for the next build.
    next_triangles: u64,
    /// The next build only moves its boxes.
    update: bool,
    /// The model it is a part of (meshes skinned on the GPU), and whether it
    /// was last built as part of it ([`super::person`]).
    who: Option<u64>,
    in_whole: bool,
    /// Frame the mesh was last submitted in (dynamic meshes not submitted
    /// this frame are dropped).
    frame: u64,
}

/// Counters for the performance overlay and the tests.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SceneStats {
    pub static_meshes: u32,
    pub dynamic_meshes: u32,
    pub instances: u32,
    /// Of those, the level meshes traced as one joined piece.
    pub joined: u32,
    /// People traced as one piece each.
    pub whole: u32,
    pub triangles: u64,
    /// BLASes built in the last [`RtScene::build`].
    pub blas_builds: u32,
    /// Of those, the ones only brought to their vertices' new places.
    pub blas_updates: u32,
}

/// The scene's GPU objects for this frame's trace (group 1 of
/// `rt_trace.wgsl`): see [`RtScene::binds`].
pub struct RtScene {
    statics: Pool,
    dynamics: Pool,
    /// The buffers of dynamic meshes skinned on the GPU
    /// ([`Self::set_dynamic_buffers`]), and whether they are this frame's.
    placed: Option<(Buffer, Buffer)>,
    placed_now: bool,
    meshes: HashMap<u64, MeshEntry>,
    /// The level's meshes joined into one BLAS.
    join: super::join::Join,
    /// Each person's parts joined.
    people: super::person::People,
    /// BLASes to free at the next build (meshes dropped since).
    dead: Vec<Blas>,
    instances: Vec<RtInstance>,
    tlas: Option<Tlas>,
    tlas_capacity: u32,
    instance_buf: Option<Buffer>,
    materials: Vec<GpuPbrMaterial>,
    materials_dirty: bool,
    material_buf: Option<Buffer>,
    albedo: Option<Image>,
    albedo_layers: u32,
    /// CPU copies of the layers, so the array can grow.
    albedo_data: Vec<Vec<u8>>,
    /// Layers to upload at the next build.
    albedo_dirty: Vec<u32>,
    albedo_rebuild: bool,
    albedo_sampler: Option<Sampler>,
    frame: u64,
    stats: SceneStats,
}

/// Resamples an image to one albedo layer (box filter down, nearest up).
pub(crate) fn to_layer(img: &AlbedoImage) -> Vec<u8> {
    let (w, h) = (img.width.max(1) as usize, img.height.max(1) as usize);
    let s = ALBEDO_SIZE as usize;
    let mut out = vec![0u8; s * s * 4];
    for y in 0..s {
        let (y0, y1) = (y * h / s, ((y + 1) * h).div_ceil(s).max(y * h / s + 1).min(h));
        for x in 0..s {
            let (x0, x1) = (x * w / s, ((x + 1) * w).div_ceil(s).max(x * w / s + 1).min(w));
            let mut sum = [0u32; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let i = (sy * w + sx) * 4;
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += img.rgba.get(i + c).copied().unwrap_or(255) as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            for c in 0..4 {
                out[(y * s + x) * 4 + c] = (sum[c] / n.max(1)) as u8;
            }
        }
    }
    out
}

impl Default for RtScene {
    fn default() -> Self {
        Self::new()
    }
}

impl RtScene {
    /// GPU objects are made at the first [`build`](Self::build).
    pub fn new() -> Self {
        let mut scene = RtScene {
            statics: Pool::new("rt static"),
            dynamics: Pool::new("rt dynamic"),
            placed: None,
            placed_now: false,
            meshes: HashMap::new(),
            join: Default::default(),
            people: Default::default(),
            dead: Vec::new(),
            instances: Vec::new(),
            tlas: None,
            tlas_capacity: 0,
            instance_buf: None,
            materials: Vec::new(),
            materials_dirty: true,
            material_buf: None,
            albedo: None,
            albedo_layers: 16,
            albedo_data: Vec::new(),
            albedo_dirty: Vec::new(),
            albedo_rebuild: true,
            albedo_sampler: None,
            frame: 0,
            stats: SceneStats::default(),
        };
        scene.set_material(PbrId(0), &PbrMaterial::default(), None);
        scene
    }

    /// Drops everything (area load).
    pub fn clear(&mut self) {
        for (_, m) in self.meshes.drain() {
            self.dead.extend(m.blas);
        }
        self.dead.extend(self.join.clear());
        self.dead.extend(self.people.clear());
        self.statics.reset();
        self.dynamics.reset();
        self.instances.clear();
    }

    pub fn has_mesh(&self, key: u64) -> bool {
        self.meshes.contains_key(&key)
    }

    fn desc(mesh: &RtMesh, dynamic: bool) -> BlasDesc {
        BlasDesc { vertex_count: mesh.vertices.len() as u32, index_count: mesh.indices.len() as u32, opaque: mesh.opaque, fast_build: dynamic, refit: false, micromap: if mesh.opaque { None } else { mesh.micromap } }
    }

    /// Adds level geometry under `key`. A key that already exists is kept
    /// as it is (static meshes do not change; [`clear`](Self::clear) on an
    /// area load).
    pub fn add_static(&mut self, key: u64, mesh: &RtMesh) {
        if mesh.indices.len() < 3 || self.meshes.contains_key(&key) {
            return;
        }
        let desc = Self::desc(mesh, false);
        let (first_vertex, first_index) = self.statics.push(mesh);
        self.meshes.insert(key, MeshEntry { blas: None, desc, first_vertex, first_index, dynamic: false, dirty: true, shape: 0, triangles: 0, updates: 0, next_triangles: 0, update: false, who: None, in_whole: false, frame: self.frame });
    }

    /// Hands over this frame's shape of an animated mesh, vertices in world
    /// space (or in the space its instance transform expects). Call every
    /// frame the mesh is drawn; a mesh not submitted is dropped at
    /// [`build`](Self::build).
    pub fn set_dynamic(&mut self, key: u64, mesh: &RtMesh) {
        if mesh.indices.len() < 3 {
            return;
        }
        let (first_vertex, first_index) = self.dynamics.push(mesh);
        let desc = Self::desc(mesh, true);
        self.dynamic_entry(key, desc, first_vertex, first_index);
    }

    /// [`set_dynamic`](Self::set_dynamic) with vertices and indices kept
    /// by their maker: written straight to the GPU at upload, never copied
    /// into the scene's arena. The same bytes land at the same places.
    pub fn set_dynamic_shared(&mut self, key: u64, verts: std::sync::Arc<dyn SharedVertices>, indices: std::sync::Arc<dyn SharedIndices>, opaque: bool, micromap: Option<super::gpu::Micromap>) {
        let desc = {
            let mesh = RtMesh { vertices: verts.rt_vertices(), indices: indices.rt_indices(), opaque, micromap };
            if mesh.indices.len() < 3 {
                return;
            }
            Self::desc(&mesh, true)
        };
        let (first_vertex, first_index) = self.dynamics.push_shared(verts, indices);
        self.dynamic_entry(key, desc, first_vertex, first_index);
    }

    /// [`set_dynamic`](Self::set_dynamic) for a mesh skinned on the GPU
    /// ([`super::skin`]): its place in the buffers handed over with
    /// [`set_dynamic_buffers`](Self::set_dynamic_buffers) before the build.
    /// `who`: the model it is a part of.
    pub fn set_dynamic_placed(&mut self, key: u64, who: u64, at: &super::skin::Placed, opaque: bool, micromap: Option<super::gpu::Micromap>) {
        if at.indices < 3 {
            return;
        }
        let refit = Ways::at(self.frame).refit;
        let desc = BlasDesc { vertex_count: at.vertices, index_count: at.indices, opaque, fast_build: !refit, refit, micromap: if opaque { None } else { micromap } };
        // A mesh that did not move keeps its BLAS: only its vertices' place
        // changed, which the instance table tells the shaders.
        let still = match self.meshes.get(&key) {
            Some(m) => m.dynamic && m.desc == desc && !m.dirty && m.shape == at.shape && (m.blas.is_some() || m.in_whole),
            None => false,
        };
        self.dynamic_entry(key, desc, at.first_vertex, at.first_index);
        let m = self.meshes.get_mut(&key).expect("just made");
        m.shape = at.shape;
        m.who = Some(who);
        m.dirty = !still;
        // A person takes a new pose every tick with the same triangles:
        // moving the boxes costs a fraction of building them, and they are
        // built afresh every few times (each in its own frame) so they
        // never grow loose.
        m.update = m.desc.refit && m.blas.is_some() && m.triangles == at.triangles && m.updates < super::person::UPDATES + (key % 4) as u32;
        m.next_triangles = at.triangles;
    }

    /// This frame's dynamic meshes (all of them, placed with
    /// [`set_dynamic_placed`](Self::set_dynamic_placed)) are in these
    /// buffers, until the frame after.
    pub fn set_dynamic_buffers(&mut self, vertices: Buffer, indices: Buffer) {
        debug_assert_eq!(self.dynamics.len, (0, 0), "a frame's dynamic meshes are all placed or none");
        self.placed = Some((vertices, indices));
        self.placed_now = true;
    }

    /// The dynamic meshes' vertices and indices this frame.
    fn dynamic_buffers(&self) -> (Buffer, Buffer) {
        self.placed.unwrap_or_else(|| self.dynamics.buffers())
    }

    fn dynamic_entry(&mut self, key: u64, desc: BlasDesc, first_vertex: u32, first_index: u32) {
        let frame = self.frame;
        match self.meshes.get_mut(&key) {
            Some(m) if m.dynamic && m.desc == desc => {
                m.first_vertex = first_vertex;
                m.first_index = first_index;
                m.dirty = true;
                m.frame = frame;
            }
            _ => {
                if let Some(old) = self.meshes.insert(key, MeshEntry { blas: None, desc, first_vertex, first_index, dynamic: true, dirty: true, shape: 0, triangles: 0, updates: 0, next_triangles: 0, update: false, who: None, in_whole: false, frame }) {
                    self.dead.extend(old.blas);
                }
            }
        }
    }

    /// Places a mesh for this frame. Instances are cleared by
    /// [`build`](Self::build), so add them every frame, like draws.
    pub fn add_instance(&mut self, instance: RtInstance) {
        self.instances.push(instance);
    }

    /// Sets a material's record and, optionally, its albedo for ray hits.
    pub fn set_material(&mut self, id: PbrId, material: &PbrMaterial, albedo: Option<AlbedoImage>) {
        let i = id.0 as usize;
        if self.materials.len() <= i {
            self.materials.resize(i + 1, GpuPbrMaterial::from(&PbrMaterial::default()));
        }
        let layer = self.materials.get(i).map_or(-1, |m| m.albedo);
        let mut gpu = GpuPbrMaterial::from(material);
        gpu.albedo = -1;
        if let Some(img) = albedo {
            let data = to_layer(&img);
            let layer = if layer >= 0 {
                self.albedo_data[layer as usize] = data;
                layer as u32
            } else {
                self.albedo_data.push(data);
                self.albedo_data.len() as u32 - 1
            };
            if layer >= self.albedo_layers {
                // Grow the array and put every layer back.
                self.albedo_layers = (layer + 1).next_power_of_two();
                self.albedo_rebuild = true;
            } else {
                self.albedo_dirty.push(layer);
            }
            gpu.albedo = layer as i32;
        } else if layer >= 0 {
            gpu.albedo = layer;
        }
        self.materials[i] = gpu;
        self.materials_dirty = true;
    }

    fn upload_albedo(&mut self, gpu: &mut dyn RtGpu) {
        if self.albedo_rebuild {
            if let Some(old) = self.albedo.take() {
                gpu.destroy_image(old);
            }
            self.albedo = Some(gpu.create_image(&ImageDesc {
                label: "rt albedo layers",
                width: ALBEDO_SIZE,
                height: ALBEDO_SIZE,
                layers: self.albedo_layers,
                format: Format::Rgba8Unorm,
                usage: ImageUsage { sampled: true, ..Default::default() },
            }));
            self.albedo_dirty = (0..self.albedo_data.len() as u32).collect();
            self.albedo_rebuild = false;
        }
        let img = self.albedo.expect("made above");
        self.albedo_dirty.sort_unstable();
        self.albedo_dirty.dedup();
        for l in self.albedo_dirty.drain(..) {
            gpu.write_image(img, l, &self.albedo_data[l as usize]);
        }
    }

    /// Uploads what changed, builds the BLASes that need it and the TLAS,
    /// and ends the frame's instance list. Call once per frame, before any
    /// [`RtView::render`](super::RtView::render) recorded after it.
    pub fn build(&mut self, gpu: &mut dyn RtGpu) {
        // Dynamic meshes not submitted this frame are gone.
        let frame = self.frame;
        let mut dead = std::mem::take(&mut self.dead);
        self.meshes.retain(|_, m| {
            let keep = !m.dynamic || m.frame == frame;
            if !keep {
                dead.extend(m.blas.take());
            }
            keep
        });
        for b in dead {
            gpu.destroy_blas(b);
        }
        if self.albedo_sampler.is_none() {
            self.albedo_sampler = Some(gpu.create_sampler(true, true));
        }
        let at = std::time::Instant::now();
        self.upload_albedo(gpu);
        super::game::step_since("scene-textures", at);

        let at = std::time::Instant::now();
        self.statics.upload(gpu);
        if !std::mem::take(&mut self.placed_now) {
            self.placed = None;
            self.dynamics.upload(gpu);
        }
        super::game::step_since("scene-meshes", at);

        if self.materials_dirty || self.material_buf.is_none() {
            let bytes: &[u8] = bytemuck::cast_slice(&self.materials);
            if self.material_buf.is_none_or(|b| gpu.buffer_size(b) < bytes.len() as u64) {
                if let Some(old) = self.material_buf.take() {
                    gpu.destroy_buffer(old);
                }
                self.material_buf = Some(gpu.create_buffer("rt materials", (bytes.len() as u64).next_power_of_two().max(64 * 80), BufferUsage::STORAGE));
            }
            gpu.write_buffer(self.material_buf.expect("made"), 0, bytes);
            self.materials_dirty = false;
        }

        // Instances whose mesh is missing are skipped.
        let placed: Vec<RtInstance> = self.instances.drain(..).filter(|i| self.meshes.contains_key(&i.mesh)).collect();
        if self.tlas.is_none() || placed.len() as u32 > self.tlas_capacity {
            if let Some(old) = self.tlas.take() {
                gpu.destroy_tlas(old);
            }
            self.tlas_capacity = (placed.len() as u32).next_power_of_two().max(256);
            self.tlas = Some(gpu.create_tlas(self.tlas_capacity));
        }

        // BLASes: make missing ones, build the dirty ones.
        let (sv, si) = self.statics.buffers();
        let (dv, di) = self.dynamic_buffers();
        let mut builds = Vec::new();
        let at = std::time::Instant::now();
        // People's parts go into one BLAS a person.
        let mut dead = Vec::new();
        let parts: Vec<Option<super::person::Part>> = if Ways::at(self.frame).whole {
            placed
                .iter()
                .map(|i| {
                    let m = &self.meshes[&i.mesh];
                    let who = m.who.filter(|_| m.dynamic && m.desc.micromap.is_none() && !i.cutout && i.transform == RtInstance::IDENTITY)?;
                    Some(super::person::Part { who, mesh: i.mesh, mask: i.mask, desc: m.desc, triangles: m.next_triangles, moved: m.dirty || !m.in_whole })
                })
                .collect()
        } else {
            Vec::new()
        };
        let whole = self.people.plan(&parts, |descs| gpu.create_joined_blas(descs), &mut dead);
        for m in self.meshes.values_mut() {
            m.in_whole = false;
        }
        for w in &whole {
            for &s in &w.slots {
                let m = self.meshes.get_mut(&placed[s].mesh).expect("placed");
                dead.extend(m.blas.take());
                (m.in_whole, m.dirty, m.update, m.updates) = (true, false, false, 0);
                m.triangles = m.next_triangles;
                if let Some(update) = w.build {
                    builds.push(BlasBuild {
                        blas: w.blas,
                        vertices: dv,
                        first_vertex: m.first_vertex,
                        vertex_stride: VERTEX_STRIDE as u32,
                        indices: di,
                        first_index: m.first_index,
                        update,
                    });
                }
            }
        }
        for b in dead {
            gpu.destroy_blas(b);
        }
        for m in self.meshes.values_mut().filter(|m| !m.in_whole) {
            if m.blas.is_none() {
                m.blas = Some(gpu.create_blas(&m.desc));
                m.dirty = true;
                m.update = false;
            }
            if m.dirty {
                let (vertices, indices) = if m.dynamic { (dv, di) } else { (sv, si) };
                builds.push(BlasBuild {
                    blas: m.blas.expect("made"),
                    vertices,
                    first_vertex: m.first_vertex,
                    vertex_stride: VERTEX_STRIDE as u32,
                    indices,
                    first_index: m.first_index,
                    update: m.update,
                });
                m.updates = if m.update { m.updates + 1 } else { 0 };
                m.triangles = m.next_triangles;
                m.update = false;
                m.dirty = false;
            }
        }

        super::game::step_since("make-blas", at);

        // The level's still meshes go into one BLAS ([`super::join`]).
        let at = std::time::Instant::now();
        let mut dead = Vec::new();
        let meshes = &self.meshes;
        let plan = if Ways::at(self.frame).join {
            self.join.plan(
                &placed,
                |i| meshes.get(&i.mesh).is_some_and(|m| !m.dynamic && m.desc.micromap.is_none()),
                |parts| gpu.create_joined_blas(&parts.iter().map(|(mesh, cutout)| BlasDesc { opaque: meshes[mesh].desc.opaque && !cutout, ..meshes[mesh].desc }).collect::<Vec<_>>()),
                &mut dead,
            )
        } else {
            super::join::Plan::separate(placed.len())
        };
        for &n in &plan.build {
            let piece = &self.join.pieces[n];
            let parts: Vec<BlasBuild> = piece
                .parts
                .iter()
                .map(|p| {
                    let m = &self.meshes[&p.mesh];
                    BlasBuild { blas: piece.blas, vertices: sv, first_vertex: m.first_vertex, vertex_stride: VERTEX_STRIDE as u32, indices: si, first_index: m.first_index, update: false }
                })
                .collect();
            gpu.build_joined_blas(piece.blas, &parts);
        }
        for b in dead {
            gpu.destroy_blas(b);
        }
        super::game::step_since("join", at);

        let mut table = Vec::with_capacity(placed.len().max(1));
        let mut tlas_instances = Vec::with_capacity(placed.len());
        let mut triangles = 0u64;
        let mut row = |inst: &RtInstance| {
            let m = &self.meshes[&inst.mesh];
            let material = (inst.material.0 as usize).min(self.materials.len() - 1) as u32;
            table.push(GpuInstance { first_index: m.first_index, base_vertex: m.first_vertex, material, flags: m.dynamic as u32 });
            triangles += m.desc.index_count as u64 / 3;
            table.len() as u32 - 1
        };
        // A joined piece's entries lie together, in its geometries' order.
        for (n, slots) in &plan.use_pieces {
            let piece = &self.join.pieces[*n];
            let first = slots.iter().map(|&s| row(&placed[s])).min().expect("a piece has parts");
            tlas_instances.push(TlasInstance { blas: piece.blas, transform: piece.transform, custom_index: first, mask: piece.mask, cutout: false });
        }
        let mut in_whole = vec![false; placed.len()];
        for w in &whole {
            let first = w.slots.iter().map(|&s| row(&placed[s])).min().expect("a person has parts");
            tlas_instances.push(TlasInstance { blas: w.blas, transform: RtInstance::IDENTITY, custom_index: first, mask: w.mask, cutout: false });
            for &s in &w.slots {
                in_whole[s] = true;
            }
        }
        for &s in plan.alone.iter().filter(|&&s| !in_whole[s]) {
            let inst = &placed[s];
            let slot = row(inst);
            tlas_instances.push(TlasInstance { blas: self.meshes[&inst.mesh].blas.expect("made"), transform: inst.transform, custom_index: slot, mask: inst.mask, cutout: inst.cutout });
        }
        if table.is_empty() {
            table.push(GpuInstance::zeroed());
        }
        let bytes: &[u8] = bytemuck::cast_slice(&table);
        if self.instance_buf.is_none_or(|b| gpu.buffer_size(b) < bytes.len() as u64) {
            if let Some(old) = self.instance_buf.take() {
                gpu.destroy_buffer(old);
            }
            self.instance_buf = Some(gpu.create_buffer("rt instances", (bytes.len() as u64).next_power_of_two().max(256 * 16), BufferUsage::STORAGE));
        }
        gpu.write_buffer(self.instance_buf.expect("made"), 0, bytes);

        let at = std::time::Instant::now();
        gpu.build_acceleration_structures(&builds, self.tlas.expect("made"), &tlas_instances);
        super::game::step_since("acceleration", at);

        self.stats = SceneStats {
            static_meshes: self.meshes.values().filter(|m| !m.dynamic).count() as u32,
            dynamic_meshes: self.meshes.values().filter(|m| m.dynamic).count() as u32,
            instances: placed.len() as u32,
            joined: plan.use_pieces.iter().map(|p| p.1.len() as u32).sum(),
            triangles,
            whole: whole.len() as u32,
            blas_builds: (builds.chunk_by(|a, b| a.blas == b.blas).count() + plan.build.len()) as u32,
            blas_updates: builds.chunk_by(|a, b| a.blas == b.blas).filter(|b| b[0].update).count() as u32,
        };
        // Next frame's dynamic meshes start a fresh pool.
        self.dynamics.reset();
        self.frame += 1;
    }

    /// Ends a frame without building anything (the screen-space tracer,
    /// which never reads the acceleration structures): this frame's
    /// instances and dynamic meshes are dropped as [`build`](Self::build)
    /// would drop them. Old BLASes are freed at the next build or
    /// [`destroy`](Self::destroy).
    pub fn skip(&mut self) {
        let frame = self.frame;
        let mut dead = std::mem::take(&mut self.dead);
        self.meshes.retain(|_, m| {
            let keep = !m.dynamic || m.frame == frame;
            if !keep {
                dead.extend(m.blas.take());
            }
            keep
        });
        self.dead = dead;
        self.placed_now = false;
        self.instances.clear();
        self.dynamics.reset();
        self.frame += 1;
    }

    pub fn stats(&self) -> SceneStats {
        self.stats
    }

    /// The scene's bindings for a trace pass, at `group` (group 1 of
    /// `rt_trace.wgsl`). Valid after [`build`](Self::build).
    pub fn binds(&self, group: u32) -> Vec<Bind> {
        let (sv, si) = self.statics.buffers();
        let (dv, di) = self.dynamic_buffers();
        vec![
            Bind::new(group, 0, Res::Tlas(self.tlas.expect("built"))),
            Bind::new(group, 1, Res::Storage(sv)),
            Bind::new(group, 2, Res::Storage(si)),
            Bind::new(group, 3, Res::Storage(dv)),
            Bind::new(group, 4, Res::Storage(di)),
            Bind::new(group, 5, Res::Storage(self.instance_buf.expect("built"))),
            Bind::new(group, 6, Res::Storage(self.material_buf.expect("built"))),
            Bind::new(group, 7, Res::Texture(self.albedo.expect("built"))),
            Bind::new(group, 8, Res::Sampler(self.albedo_sampler.expect("built"))),
        ]
    }

    /// Frees every GPU object (before the backend goes away).
    pub fn destroy(&mut self, gpu: &mut dyn RtGpu) {
        self.clear();
        for b in self.dead.drain(..) {
            gpu.destroy_blas(b);
        }
        for b in [self.statics.vbuf.take(), self.statics.ibuf.take(), self.dynamics.vbuf.take(), self.dynamics.ibuf.take(), self.instance_buf.take(), self.material_buf.take()].into_iter().flatten() {
            gpu.destroy_buffer(b);
        }
        if let Some(t) = self.tlas.take() {
            gpu.destroy_tlas(t);
        }
        if let Some(i) = self.albedo.take() {
            gpu.destroy_image(i);
        }
        self.albedo_rebuild = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_is_48_bytes() {
        assert_eq!(std::mem::size_of::<RtVertex>(), 48);
        assert_eq!(std::mem::size_of::<GpuInstance>(), 16);
    }

    #[test]
    fn layers_resample() {
        // 2x2 checker up to a layer: each quadrant keeps its colour.
        let rgba = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 128];
        let layer = to_layer(&AlbedoImage { width: 2, height: 2, rgba: &rgba });
        let s = ALBEDO_SIZE as usize;
        assert_eq!(&layer[0..4], &[255, 0, 0, 255]);
        assert_eq!(&layer[(s - 1) * 4..s * 4], &[0, 255, 0, 255]);
        assert_eq!(&layer[(s * (s - 1)) * 4..(s * (s - 1)) * 4 + 4], &[0, 0, 255, 255]);
        assert_eq!(&layer[(s * s - 1) * 4..], &[255, 255, 255, 128]);
        // 256x256 flat grey down to a layer stays grey.
        let big = vec![100u8; 256 * 256 * 4];
        let layer = to_layer(&AlbedoImage { width: 256, height: 256, rgba: &big });
        assert!(layer.iter().all(|&b| b == 100));
    }
}
