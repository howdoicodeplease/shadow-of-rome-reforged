//! The ray-traced scene: geometry pools, acceleration structures, the
//! instance and material tables a hit is shaded from.
//!
//! Two pools, because PS2 content splits cleanly in two:
//! - **static** meshes (level geometry) are added once, get one BLAS each
//!   that is built once (fast-trace), and stay until [`RtScene::clear`] on
//!   an area load;
//! - **dynamic** meshes (skinned characters, anything animated per vertex)
//!   are handed over every frame already in their posed shape, and their
//!   BLAS is rebuilt every frame (fast-build). wgpu cannot refit a BLAS yet,
//!   and at PS2 triangle counts (a character is a few thousand triangles) a
//!   full rebuild costs less than the bookkeeping to avoid it.
//!
//! The TLAS is rebuilt every frame from this frame's instances.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};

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
}

impl RtInstance {
    pub const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

    pub fn new(mesh: u64, material: PbrId) -> Self {
        RtInstance { mesh, transform: Self::IDENTITY, material, mask: MASK_ALL }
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

struct Pool {
    verts: Vec<RtVertex>,
    indices: Vec<u32>,
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    /// How much of the CPU copy the GPU buffers already hold.
    uploaded: (usize, usize),
}

impl Pool {
    fn new(device: &wgpu::Device, label: &str) -> Self {
        Pool { verts: Vec::new(), indices: Vec::new(), vbuf: vertex_buffer(device, label, 1024), ibuf: index_buffer(device, label, 4096), uploaded: (0, 0) }
    }

    fn push(&mut self, mesh: &RtMesh) -> (u32, u32) {
        let at = (self.verts.len() as u32, self.indices.len() as u32);
        self.verts.extend_from_slice(mesh.vertices);
        self.indices.extend_from_slice(mesh.indices);
        at
    }

    fn reset(&mut self) {
        self.verts.clear();
        self.indices.clear();
        self.uploaded = (0, 0);
    }

    /// Brings the GPU buffers up to date with the CPU copy.
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, label: &str) {
        let vcap = (self.vbuf.size() / VERTEX_STRIDE) as usize;
        if self.verts.len() > vcap {
            self.vbuf = vertex_buffer(device, label, self.verts.len().next_power_of_two());
            self.uploaded.0 = 0;
        }
        let icap = (self.ibuf.size() / 4) as usize;
        if self.indices.len() > icap {
            self.ibuf = index_buffer(device, label, self.indices.len().next_power_of_two());
            self.uploaded.1 = 0;
        }
        if self.verts.len() > self.uploaded.0 {
            queue.write_buffer(&self.vbuf, self.uploaded.0 as u64 * VERTEX_STRIDE, bytemuck::cast_slice(&self.verts[self.uploaded.0..]));
        }
        if self.indices.len() > self.uploaded.1 {
            queue.write_buffer(&self.ibuf, self.uploaded.1 as u64 * 4, bytemuck::cast_slice(&self.indices[self.uploaded.1..]));
        }
        self.uploaded = (self.verts.len(), self.indices.len());
    }
}

fn vertex_buffer(device: &wgpu::Device, label: &str, vertices: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: vertices.max(1) as u64 * VERTEX_STRIDE,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::BLAS_INPUT | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn index_buffer(device: &wgpu::Device, label: &str, indices: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: indices.max(1) as u64 * 4,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::BLAS_INPUT | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

struct MeshEntry {
    blas: wgpu::Blas,
    size: wgpu::BlasTriangleGeometrySizeDescriptor,
    first_vertex: u32,
    first_index: u32,
    dynamic: bool,
    /// Needs a build this frame.
    dirty: bool,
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
    pub triangles: u64,
    /// BLASes built in the last [`RtScene::build`].
    pub blas_builds: u32,
}

pub struct RtScene {
    device: wgpu::Device,
    queue: wgpu::Queue,
    statics: Pool,
    dynamics: Pool,
    meshes: HashMap<u64, MeshEntry>,
    instances: Vec<RtInstance>,
    tlas: wgpu::Tlas,
    tlas_capacity: u32,
    instance_buf: wgpu::Buffer,
    materials: Vec<GpuPbrMaterial>,
    materials_dirty: bool,
    material_buf: wgpu::Buffer,
    albedo: wgpu::Texture,
    albedo_view: wgpu::TextureView,
    albedo_layers: u32,
    /// CPU copies of the layers, so the array can grow.
    albedo_data: Vec<Vec<u8>>,
    albedo_sampler: wgpu::Sampler,
    frame: u64,
    stats: SceneStats,
}

fn make_tlas(device: &wgpu::Device, capacity: u32) -> wgpu::Tlas {
    device.create_tlas(&wgpu::CreateTlasDescriptor {
        label: Some("rt tlas"),
        max_instances: capacity,
        flags: wgpu::AccelerationStructureFlags::PREFER_FAST_BUILD,
        update_mode: wgpu::AccelerationStructureUpdateMode::Build,
    })
}

fn make_albedo(device: &wgpu::Device, layers: u32) -> (wgpu::Texture, wgpu::TextureView) {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rt albedo layers"),
        size: wgpu::Extent3d { width: ALBEDO_SIZE, height: ALBEDO_SIZE, depth_or_array_layers: layers },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    (tex, view)
}

/// Resamples an image to one albedo layer (box filter down, nearest up).
fn to_layer(img: &AlbedoImage) -> Vec<u8> {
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

impl RtScene {
    /// The device must have been created with `sor_rt_token::FEATURES`.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let (albedo, albedo_view) = make_albedo(device, 16);
        let storage = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
        };
        let mut scene = RtScene {
            device: device.clone(),
            queue: queue.clone(),
            statics: Pool::new(device, "rt static"),
            dynamics: Pool::new(device, "rt dynamic"),
            meshes: HashMap::new(),
            instances: Vec::new(),
            tlas: make_tlas(device, 256),
            tlas_capacity: 256,
            instance_buf: storage("rt instances", 256 * 16),
            materials: Vec::new(),
            materials_dirty: true,
            material_buf: storage("rt materials", 64 * 80),
            albedo,
            albedo_view,
            albedo_layers: 16,
            albedo_data: Vec::new(),
            albedo_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("rt albedo"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            frame: 0,
            stats: SceneStats::default(),
        };
        scene.set_material(PbrId(0), &PbrMaterial::default(), None);
        scene
    }

    /// Whether the device can trace at all.
    pub fn supported(device: &wgpu::Device) -> bool {
        device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
    }

    /// Drops everything (area load).
    pub fn clear(&mut self) {
        self.meshes.clear();
        self.statics.reset();
        self.dynamics.reset();
        self.instances.clear();
    }

    pub fn has_mesh(&self, key: u64) -> bool {
        self.meshes.contains_key(&key)
    }

    fn make_blas(&self, mesh: &RtMesh, dynamic: bool) -> (wgpu::Blas, wgpu::BlasTriangleGeometrySizeDescriptor) {
        let size = wgpu::BlasTriangleGeometrySizeDescriptor {
            vertex_format: wgpu::VertexFormat::Float32x3,
            vertex_count: mesh.vertices.len() as u32,
            index_format: Some(wgpu::IndexFormat::Uint32),
            index_count: Some(mesh.indices.len() as u32),
            flags: if mesh.opaque { wgpu::AccelerationStructureGeometryFlags::OPAQUE } else { wgpu::AccelerationStructureGeometryFlags::empty() },
        };
        let blas = self.device.create_blas(
            &wgpu::CreateBlasDescriptor {
                label: Some(if dynamic { "rt dynamic blas" } else { "rt static blas" }),
                flags: if dynamic { wgpu::AccelerationStructureFlags::PREFER_FAST_BUILD } else { wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE },
                update_mode: wgpu::AccelerationStructureUpdateMode::Build,
            },
            wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] },
        );
        (blas, size)
    }

    /// Adds level geometry under `key`. A key that already exists is kept
    /// as it is (static meshes do not change; [`clear`](Self::clear) on an
    /// area load).
    pub fn add_static(&mut self, key: u64, mesh: &RtMesh) {
        if mesh.indices.len() < 3 || self.meshes.contains_key(&key) {
            return;
        }
        let (blas, size) = self.make_blas(mesh, false);
        let (first_vertex, first_index) = self.statics.push(mesh);
        self.meshes.insert(key, MeshEntry { blas, size, first_vertex, first_index, dynamic: false, dirty: true, frame: self.frame });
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
        let reuse = self.meshes.get(&key).is_some_and(|m| {
            m.dynamic
                && m.size.vertex_count == mesh.vertices.len() as u32
                && m.size.index_count == Some(mesh.indices.len() as u32)
                && m.size.flags.contains(wgpu::AccelerationStructureGeometryFlags::OPAQUE) == mesh.opaque
        });
        if reuse {
            let m = self.meshes.get_mut(&key).expect("checked");
            m.first_vertex = first_vertex;
            m.first_index = first_index;
            m.dirty = true;
            m.frame = self.frame;
        } else {
            let (blas, size) = self.make_blas(mesh, true);
            self.meshes.insert(key, MeshEntry { blas, size, first_vertex, first_index, dynamic: true, dirty: true, frame: self.frame });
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
                let (tex, view) = make_albedo(&self.device, self.albedo_layers);
                self.albedo = tex;
                self.albedo_view = view;
                for l in 0..self.albedo_data.len() as u32 {
                    self.write_layer(l);
                }
            } else {
                self.write_layer(layer);
            }
            gpu.albedo = layer as i32;
        } else if layer >= 0 {
            gpu.albedo = layer;
        }
        self.materials[i] = gpu;
        self.materials_dirty = true;
    }

    fn write_layer(&self, layer: u32) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.albedo, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: 0, z: layer }, aspect: wgpu::TextureAspect::All },
            &self.albedo_data[layer as usize],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ALBEDO_SIZE * 4), rows_per_image: Some(ALBEDO_SIZE) },
            wgpu::Extent3d { width: ALBEDO_SIZE, height: ALBEDO_SIZE, depth_or_array_layers: 1 },
        );
    }

    /// Uploads what changed, builds the BLASes that need it and the TLAS,
    /// and ends the frame's instance list. Call once per frame, before any
    /// [`RtView::render`](super::RtView::render) in the same encoder.
    pub fn build(&mut self, encoder: &mut wgpu::CommandEncoder) {
        // Dynamic meshes not submitted this frame are gone.
        let frame = self.frame;
        self.meshes.retain(|_, m| !m.dynamic || m.frame == frame);

        self.statics.upload(&self.device, &self.queue, "rt static");
        self.dynamics.upload(&self.device, &self.queue, "rt dynamic");

        if self.materials_dirty {
            let bytes: &[u8] = bytemuck::cast_slice(&self.materials);
            if bytes.len() as u64 > self.material_buf.size() {
                self.material_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("rt materials"),
                    size: (bytes.len() as u64).next_power_of_two(),
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            self.queue.write_buffer(&self.material_buf, 0, bytes);
            self.materials_dirty = false;
        }

        // Instances whose mesh is missing are skipped.
        let placed: Vec<RtInstance> = self.instances.drain(..).filter(|i| self.meshes.contains_key(&i.mesh)).collect();
        if placed.len() as u32 > self.tlas_capacity {
            self.tlas_capacity = (placed.len() as u32).next_power_of_two();
            self.tlas = make_tlas(&self.device, self.tlas_capacity);
        }
        let mut table = Vec::with_capacity(placed.len().max(1));
        let mut triangles = 0u64;
        for (slot, inst) in placed.iter().enumerate() {
            let m = &self.meshes[&inst.mesh];
            let material = (inst.material.0 as usize).min(self.materials.len() - 1) as u32;
            table.push(GpuInstance { first_index: m.first_index, base_vertex: m.first_vertex, material, flags: m.dynamic as u32 });
            triangles += m.size.index_count.unwrap_or(0) as u64 / 3;
            self.tlas[slot] = Some(wgpu::TlasInstance::new(&m.blas, inst.transform, slot as u32, inst.mask, 0, wgpu::AccelerationStructureInstanceFlags::empty()));
        }
        for slot in placed.len()..self.tlas_capacity as usize {
            if self.tlas[slot].is_some() {
                self.tlas[slot] = None;
            }
        }
        if table.is_empty() {
            table.push(GpuInstance::zeroed());
        }
        let bytes: &[u8] = bytemuck::cast_slice(&table);
        if bytes.len() as u64 > self.instance_buf.size() {
            self.instance_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rt instances"),
                size: (bytes.len() as u64).next_power_of_two(),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        self.queue.write_buffer(&self.instance_buf, 0, bytes);

        let dirty: Vec<&MeshEntry> = self.meshes.values().filter(|m| m.dirty).collect();
        let entries: Vec<wgpu::BlasBuildEntry> = dirty
            .iter()
            .map(|m| {
                let pool = if m.dynamic { &self.dynamics } else { &self.statics };
                wgpu::BlasBuildEntry {
                    blas: &m.blas,
                    geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry {
                        size: &m.size,
                        vertex_buffer: &pool.vbuf,
                        first_vertex: m.first_vertex,
                        vertex_stride: VERTEX_STRIDE,
                        index_buffer: Some(&pool.ibuf),
                        first_index: Some(m.first_index),
                        transform_buffer: None,
                        transform_buffer_offset: None,
                    }]),
                }
            })
            .collect();
        encoder.build_acceleration_structures(entries.iter(), std::iter::once(&self.tlas));

        self.stats = SceneStats {
            static_meshes: self.meshes.values().filter(|m| !m.dynamic).count() as u32,
            dynamic_meshes: self.meshes.values().filter(|m| m.dynamic).count() as u32,
            instances: placed.len() as u32,
            triangles,
            blas_builds: entries.len() as u32,
        };
        drop(entries);
        for m in self.meshes.values_mut() {
            m.dirty = false;
        }
        // Next frame's dynamic meshes start a fresh pool.
        self.dynamics.reset();
        self.frame += 1;
    }

    pub fn stats(&self) -> SceneStats {
        self.stats
    }

    /// The scene's bind group for the trace pass (group 1 of
    /// `rt_trace.wgsl`). Made per frame: buffers move when they grow.
    pub(super) fn bind_group(&self, layout: &wgpu::BindGroupLayout) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rt scene"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.tlas.as_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: self.statics.vbuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: self.statics.ibuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: self.dynamics.vbuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: self.dynamics.ibuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: self.instance_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 6, resource: self.material_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&self.albedo_view) },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::Sampler(&self.albedo_sampler) },
            ],
        })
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
