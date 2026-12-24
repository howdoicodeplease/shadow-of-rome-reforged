//! The native backend: draws [`Item`]s with wgpu into `sor-render`'s targets.
//!
//! wgpu is the backend layer on purpose (see the plan, "Backend choice"):
//! it drives D3D12 and Vulkan directly, it is already the device the game
//! renders with, and its API is safe Rust, which the workspace's
//! `unsafe_code = "forbid"` requires. The native path shares the device and
//! the render targets with `sor-render`, so a native item and a GS draw can
//! sit side by side in one frame.
//!
//! Formats and conventions are `sor-render`'s: colour targets are
//! `Rgba16Float` holding rgb/255 and alpha/128 (the GS's 0x80 = 1.0), depth
//! is `Depth32Float` holding raw Z times [`crate::reference::depth_scale`],
//! and the GS keeps the larger Z.
//!
//! Done: model parts (VU1 model[0] family; the effect programs are counted
//! and left to the GS path), sprites, movie frames. Post effects, particles,
//! water, stage geometry and shadows are counted in [`Stats::skipped`] until
//! their phases add them.

use std::collections::BTreeMap;
use sor_fast::HashMap;

use bytemuck::{Pod, Zeroable};
use gpu::util::DeviceExt;

mod fx;

use crate::items::*;

mod shadow;
use crate::reference::{depth_scale, stage_back_face, stage_lit, stage_strip, strip_indices, strip_indices_continuous};

/// Vertex invocations per triangle of a clipping stage draw (stage.wgsl
/// `CLIP_PER`): up to six fan triangles of its clipped piece.
pub const CLIP_PER: u32 = 18;

/// Whether stage draws into a target of `gs_size` are clipped to the screen
/// band (stage.wgsl `band`, flags.x bit 4): targets shorter than the GS
/// path's 512 lines (the PC frame's screen-height picture). GS-shaped
/// targets keep the VU's clipping exactly.
pub fn band_clip(gs_size: [f32; 2]) -> bool {
    gs_size[1] < 512.0
}

pub const COLOR_FORMAT: gpu::TextureFormat = gpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: gpu::TextureFormat = gpu::TextureFormat::Depth32Float;
/// Motion vectors, previous minus current position, in GS pixels.
pub const MOTION_FORMAT: gpu::TextureFormat = gpu::TextureFormat::Rg16Float;

/// The views of one GS target, as `sor-render` holds them for a
/// [`TargetKey`]. The integration adds a `Renderer` method that returns
/// these (after flushing its pending GS batch for that target).
pub struct TargetViews<'a> {
    pub color: &'a gpu::TextureView,
    pub depth: Option<&'a gpu::TextureView>,
    /// Target size in GS pixels (`FBW * 64` by the frame height). The
    /// texture itself is that times the internal resolution scale.
    pub gs_size: [f32; 2],
    /// `ZBUF.PSM` of the depth view.
    pub zpsm: u8,
    /// Motion-vector target (scene layer, when an upscaler or frame
    /// generation is on). `None` on the UI layer and when off.
    pub motion: Option<&'a gpu::TextureView>,
}

/// A texture image for [`TexRef::Gs`], decoded by the integration from GS
/// local memory with `sor_gs::tex` (RGBA8, alpha raw, 0x80 = 1.0).
pub struct TexImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Where GS-memory textures come from. The integration implements this over
/// `sor_gs::LocalMemory`; tests use none.
pub trait TextureSource {
    fn decode(&mut self, tex0: u64, texa: u64) -> Option<TexImage>;
}

#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub items: u64,
    pub triangles: u64,
    pub sprites: u64,
    /// Items not drawn, by reason. In shadow mode these are exactly the gaps
    /// the diff will show.
    pub skipped: BTreeMap<&'static str, u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Model,
    Sprite,
    Stage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PipeKey {
    kind: Kind,
    motion: bool,
    blend: Blend,
    depth: Option<(DepthTest, bool)>,
    /// Colour without alpha ([`Material::alpha_fail`]).
    rgb_only: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ModelParams {
    wc: Mat4,
    ws: Mat4,
    lv: Mat4,
    lc: Mat4,
    offset_size: [f32; 4],
    misc: [f32; 4],
    flags: [u32; 4],
    prev_ws: Mat4,
    jitter: [f32; 4],
    /// Effect constants (see `ModelProgram::fx`).
    fx: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StageParams {
    wc: Mat4,
    ws: Mat4,
    lc: Mat4,
    lv: Mat4,
    offset_size: [f32; 4],
    misc: [f32; 4],
    flags: [u32; 4],
    fog: [f32; 4],
    prev_ws: Mat4,
    jitter: [f32; 4],
}

/// Stage vertex as `stage.wgsl` reads it (32 bytes: `vec3` alignment).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuStageVertex {
    pos: [f32; 3],
    uv: u32,
    rgbf: u32,
    _pad: [u32; 3],
}

struct GpuStageMesh {
    verts: gpu::Buffer,
    /// The closing vertex of each triangle, group after group.
    tris: gpu::Buffer,
    /// Per group: first triangle and count.
    ranges: Vec<(u32, u32)>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SpriteParams {
    size: [f32; 4],
    flags: [u32; 4],
    tex_size: [f32; 4],
}

/// Vertex layout as the shader reads it (`uv` packed into one word).
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuModelVertex {
    pos: [f32; 3],
    mat_a: u32,
    normal: [f32; 3],
    mat_b: u32,
    uv: u32,
    h: u32,
    _pad: [u32; 2],
}

struct GpuMesh {
    verts: gpu::Buffer,
    tris: gpu::Buffer,
    tri_count: u32,
    /// The strip carried across batches, for the clipping programs
    /// (`strip_indices_continuous`).
    tris_cont: gpu::Buffer,
    tri_count_cont: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuSprite {
    rect: [f32; 4],
    uv: [f32; 4],
    rgba: [u8; 4],
    z: u32,
}

pub struct Backend {
    device: gpu::Device,
    queue: gpu::Queue,
    model_shader: gpu::ShaderModule,
    sprite_shader: gpu::ShaderModule,
    stage_shader: gpu::ShaderModule,
    model_bgl: gpu::BindGroupLayout,
    sprite_bgl: gpu::BindGroupLayout,
    stage_bgl: gpu::BindGroupLayout,
    tex_bgl: gpu::BindGroupLayout,
    model_layout: gpu::PipelineLayout,
    sprite_layout: gpu::PipelineLayout,
    stage_layout: gpu::PipelineLayout,
    pipes: HashMap<PipeKey, gpu::RenderPipeline>,
    meshes: HashMap<MeshKey, GpuMesh>,
    stage_meshes: HashMap<MeshKey, GpuStageMesh>,
    textures: HashMap<TexRef, (gpu::TextureView, [u32; 2])>,
    /// Nearest, linear; then the same repeating (`Material::repeat`);
    /// then the smooth (trilinear, anisotropic) clamp and repeat ones.
    samplers: [gpu::Sampler; 6],
    /// PC option (`Settings::smooth_textures` in the renderer): mipmaps
    /// for native textures, sampled trilinear and anisotropic by 3D items.
    smooth_textures: bool,
    /// Added to model and level vertices, in GS pixels: half a rendered
    /// pixel, so a GS pixel's sample point (its corner) lands on the
    /// rendered pixel's centre as on the GS path (see `set_pixel_shift`).
    pixel_shift: [f32; 2],
    dummy: gpu::TextureView,
    source: Option<Box<dyn TextureSource + Send>>,
    /// Sub-pixel offset of this frame's scene draws (see `crate::upscale`).
    jitter: [f32; 2],
    /// Parallax relief depth of the native textures that carry a height in
    /// alpha (`crate::parallax`), by key.
    parallax: HashMap<u64, f32>,
    /// Joints and Ws of every part drawn last frame / this frame.
    history: HashMap<PartKey, (crate::items::Joints, Mat4)>,
    current: HashMap<PartKey, (crate::items::Joints, Mat4)>,
    /// The history the last real frame drew against (the frame before it).
    before: HashMap<PartKey, (crate::items::Joints, Mat4)>,
    /// While an in-between frame is drawn: the real frame's own matrices,
    /// put back as the history when it ends (see `replay_begin`).
    replay_kept: Option<HashMap<PartKey, (crate::items::Joints, Mat4)>>,
    /// While an in-between frame is drawn (`begin_replay`): the pose each
    /// part had one game tick before the one drawn, which its motion
    /// vectors point back to in place of `history`. Real frames' history
    /// is left alone by in-between frames.
    replay_prev: Option<HashMap<PartKey, (crate::items::Joints, Mat4)>>,
    pub stats: Stats,
    /// Particles, blood decals and water (`fx.rs`).
    fx: fx::FxPipes,
    /// Planar shadow pipelines and masks, made on first use (`shadow.rs`).
    shadow: Option<Box<shadow::ShadowState>>,
}

fn skip(stats: &mut Stats, why: &'static str) {
    *stats.skipped.entry(why).or_default() += 1;
}

impl Backend {
    pub fn new(device: gpu::Device, queue: gpu::Queue) -> Self {
        let shader = |label: &str, src: &'static str| {
            device.create_shader_module(gpu::ShaderModuleDescriptor {
                label: Some(label),
                source: gpu::ShaderSource::Wgsl(src.into()),
            })
        };
        let model_shader = shader("native model", include_str!("model.wgsl"));
        let sprite_shader = shader("native sprite", include_str!("sprite.wgsl"));
        let stage_shader = shader("native stage", include_str!("stage.wgsl"));
        let uniform = |binding: u32| gpu::BindGroupLayoutEntry {
            binding,
            visibility: gpu::ShaderStages::VERTEX_FRAGMENT,
            ty: gpu::BindingType::Buffer {
                ty: gpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let storage = |binding: u32| gpu::BindGroupLayoutEntry {
            binding,
            visibility: gpu::ShaderStages::VERTEX,
            ty: gpu::BindingType::Buffer {
                ty: gpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let model_bgl = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("native model"),
            entries: &[uniform(0), storage(1), storage(2), storage(3), storage(4)],
        });
        let sprite_bgl = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("native sprite"),
            entries: &[uniform(0)],
        });
        let stage_bgl = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("native stage"),
            entries: &[uniform(0), storage(1), storage(2)],
        });
        let tex_bgl = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("native texture"),
            entries: &[
                gpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Texture {
                        sample_type: gpu::TextureSampleType::Float { filterable: true },
                        view_dimension: gpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                gpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Sampler(gpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = |label: &str, first: &gpu::BindGroupLayout| {
            device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(first), Some(&tex_bgl)],
                immediate_size: 0,
            })
        };
        let model_layout = layout("native model", &model_bgl);
        let sprite_layout = layout("native sprite", &sprite_bgl);
        let stage_layout = layout("native stage", &stage_bgl);
        let sampler = |f: gpu::FilterMode, a: gpu::AddressMode| {
            device.create_sampler(&gpu::SamplerDescriptor {
                label: Some("native"),
                mag_filter: f,
                min_filter: f,
                address_mode_u: a,
                address_mode_v: a,
                // Level 0 only, as the GS samples (textures may carry mips
                // for the smooth samplers).
                lod_max_clamp: 0.0,
                ..Default::default()
            })
        };
        let smooth = |a: gpu::AddressMode| {
            device.create_sampler(&gpu::SamplerDescriptor {
                label: Some("native smooth"),
                mag_filter: gpu::FilterMode::Linear,
                min_filter: gpu::FilterMode::Linear,
                mipmap_filter: gpu::MipmapFilterMode::Linear,
                address_mode_u: a,
                address_mode_v: a,
                anisotropy_clamp: 16,
                ..Default::default()
            })
        };
        use gpu::{AddressMode as A, FilterMode as Fm};
        let samplers = [
            sampler(Fm::Nearest, A::ClampToEdge),
            sampler(Fm::Linear, A::ClampToEdge),
            sampler(Fm::Nearest, A::Repeat),
            sampler(Fm::Linear, A::Repeat),
            smooth(A::ClampToEdge),
            smooth(A::Repeat),
        ];
        let dummy = device
            .create_texture_with_data(
                &queue,
                &gpu::TextureDescriptor {
                    label: Some("native dummy"),
                    size: gpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: gpu::TextureDimension::D2,
                    format: gpu::TextureFormat::Rgba8Unorm,
                    usage: gpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                gpu::util::TextureDataOrder::LayerMajor,
                &[0x80, 0x80, 0x80, 0x80],
            )
            .create_view(&Default::default());
        Backend {
            device,
            queue,
            model_shader,
            sprite_shader,
            stage_shader,
            model_bgl,
            sprite_bgl,
            stage_bgl,
            tex_bgl,
            model_layout,
            sprite_layout,
            stage_layout,
            pipes: HashMap::new(),
            meshes: HashMap::new(),
            stage_meshes: HashMap::new(),
            textures: HashMap::new(),
            samplers,
            smooth_textures: false,
            pixel_shift: [0.0; 2],
            dummy,
            source: None,
            jitter: [0.0; 2],
            parallax: HashMap::new(),
            history: HashMap::new(),
            current: HashMap::new(),
            before: HashMap::new(),
            replay_kept: None,
            replay_prev: None,
            stats: Stats::default(),
            fx: Default::default(),
            shadow: None,
        }
    }

    pub fn set_texture_source(&mut self, s: Box<dyn TextureSource + Send>) {
        self.source = Some(s);
    }

    /// Uploads a mesh once; later items reference it by key.
    pub fn upload_mesh(&mut self, key: MeshKey, mesh: &ModelMesh) {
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
        let buf = |label: &str, data: &[u8]| {
            // Storage bindings may not be empty.
            let data = if data.is_empty() { &[0u8; 16][..] } else { data };
            self.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: data,
                usage: gpu::BufferUsages::STORAGE,
            })
        };
        let gpu = GpuMesh {
            verts: buf("native mesh vertices", bytemuck::cast_slice(&verts)),
            tris: buf("native mesh triangles", bytemuck::cast_slice(&tris)),
            tri_count,
            tris_cont: buf("native mesh triangles (continuous)", bytemuck::cast_slice(&tris_cont)),
            tri_count_cont,
        };
        self.meshes.insert(key, gpu);
    }

    /// Uploads a level-geometry mesh once; later items reference it by key.
    pub fn upload_stage_mesh(&mut self, key: MeshKey, mesh: &StageMesh) {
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
        let mut ranges = vec![(0u32, 0u32); mesh.groups.len()];
        for (n, &(g, _)) in strip.iter().enumerate() {
            let r = &mut ranges[g as usize];
            if r.1 == 0 {
                r.0 = n as u32;
            }
            r.1 += 1;
        }
        let tris: Vec<u32> = strip.iter().map(|&(_, i)| i).collect();
        let buf = |label: &str, data: &[u8]| {
            let data = if data.is_empty() { &[0u8; 32][..] } else { data };
            self.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: data,
                usage: gpu::BufferUsages::STORAGE,
            })
        };
        let gpu = GpuStageMesh {
            verts: buf("native stage vertices", bytemuck::cast_slice(&verts)),
            tris: buf("native stage triangles", bytemuck::cast_slice(&tris)),
            ranges,
        };
        self.stage_meshes.insert(key, gpu);
    }

    /// Whether a level-geometry mesh is held.
    pub fn has_stage_mesh(&self, key: &MeshKey) -> bool {
        self.stage_meshes.contains_key(key)
    }

    /// Drops these meshes (model or level).
    pub fn forget_meshes(&mut self, keys: &[MeshKey]) {
        for k in keys {
            self.meshes.remove(k);
            self.stage_meshes.remove(k);
        }
    }

    /// Drops meshes whose guest memory was reloaded (older generation).
    pub fn retire_meshes(&mut self, keep: impl Fn(&MeshKey) -> bool) {
        self.meshes.retain(|k, _| keep(k));
        self.stage_meshes.retain(|k, _| keep(k));
    }

    /// Uploads an RGBA8 texture under a native key.
    pub fn upload_texture(&mut self, key: u64, width: u32, height: u32, rgba: &[u8]) {
        let view = self.make_texture(width, height, rgba);
        self.textures.insert(TexRef::Native(key), (view, [width, height]));
    }

    /// Holds a view of a texture the caller owns (a render target the
    /// game drew this frame, sampled by water) under a native key, at
    /// `size` texels. Drop it with [`Backend::drop_texture`] once encoded.
    pub fn set_view_texture(&mut self, key: u64, view: gpu::TextureView, size: [u32; 2]) {
        self.textures.insert(TexRef::Native(key), (view, size));
    }

    /// Marks a native texture as a parallax variant (height in alpha,
    /// `crate::parallax`) with relief depth `depth` (0 = plain).
    pub fn set_parallax(&mut self, key: u64, depth: f32) {
        if depth > 0.0 {
            self.parallax.insert(key, depth);
        } else {
            self.parallax.remove(&key);
        }
    }

    /// Whether a native texture is held.
    pub fn has_texture(&self, key: u64) -> bool {
        self.textures.contains_key(&TexRef::Native(key))
    }

    /// Drops a native texture (the integration evicts unused ones).
    pub fn drop_texture(&mut self, key: u64) {
        self.textures.remove(&TexRef::Native(key));
    }

    /// Whether a mesh is held.
    pub fn has_mesh(&self, key: &MeshKey) -> bool {
        self.meshes.contains_key(key)
    }

    /// The renderer's smooth-textures option: native textures uploaded
    /// from now on get mipmaps, and models and level geometry sample them
    /// trilinear and anisotropic, as the GS path does for 3D draws. Off
    /// (the default) samples level 0 exactly as the GS.
    pub fn set_smooth_textures(&mut self, on: bool) {
        self.smooth_textures = on;
    }

    /// The renderer's rendered pixels per GS pixel: model and level
    /// geometry then moves by half a rendered pixel, the GS path's
    /// convention (the GS samples a pixel at its corner, the GPU at its
    /// centre). The default (no shift) is what the GPU tests compare.
    pub fn set_pixel_shift(&mut self, scale: [f32; 2]) {
        self.pixel_shift = scale.map(|s| if s > 0.0 { 0.5 / s } else { 0.0 });
    }

    fn make_texture(&self, width: u32, height: u32, rgba: &[u8]) -> gpu::TextureView {
        let levels = if self.smooth_textures { 32 - width.max(height).max(1).leading_zeros() } else { 1 };
        let mut data = rgba.to_vec();
        let (mut w, mut h, mut level) = (width, height, rgba.to_vec());
        for _ in 1..levels {
            (w, h, level) = downsample(w, h, &level);
            data.extend_from_slice(&level);
        }
        self.device
            .create_texture_with_data(
                &self.queue,
                &gpu::TextureDescriptor {
                    label: Some("native texture"),
                    size: gpu::Extent3d { width, height, depth_or_array_layers: 1 },
                    mip_level_count: levels,
                    sample_count: 1,
                    dimension: gpu::TextureDimension::D2,
                    format: gpu::TextureFormat::Rgba8Unorm,
                    usage: gpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                gpu::util::TextureDataOrder::LayerMajor,
                &data,
            )
            .create_view(&Default::default())
    }

    /// Starts a frame: the scene jitter (GS pixels; zero with no temporal
    /// upscaler) and whether the camera cut, which drops motion history.
    pub fn begin_frame(&mut self, jitter: [f32; 2], camera_cut: bool) {
        self.jitter = jitter;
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

    /// Ends a frame (each VSync): this frame's part matrices become the
    /// history, and GS-memory textures are dropped (the game may rewrite
    /// local memory between frames).
    pub fn end_frame(&mut self) {
        if self.replay_kept.is_some() {
            // An in-between frame: the history stays the real frame's.
            self.current.clear();
        } else {
            self.before = std::mem::replace(&mut self.history, std::mem::take(&mut self.current));
        }
        self.textures.retain(|k, _| matches!(k, TexRef::Native(_)));
    }

    /// An in-between frame (between the last real frame's previous one and
    /// it) starts: its motion vectors are measured from where the parts
    /// were in the frame before the real one, as the real frame's were.
    pub fn replay_begin(&mut self) {
        // Motion vectors of the parts given by `set_motion_prev` point
        // there instead (one tick back from the pose drawn).
        self.replay_prev = Some(HashMap::new());
        if self.replay_kept.is_none() {
            self.replay_kept = Some(std::mem::replace(&mut self.history, self.before.clone()));
        }
    }

    /// The in-between frame ended: the real frame's matrices are the
    /// history again (for the next real frame's motion vectors).
    pub fn replay_end(&mut self) {
        self.replay_prev = None;
        if let Some(h) = self.replay_kept.take() {
            self.history = h;
            self.current.clear();
        }
    }

    fn texture(&mut self, t: TexRef) -> Option<(gpu::TextureView, [u32; 2])> {
        if let Some(v) = self.textures.get(&t) {
            return Some(v.clone());
        }
        let TexRef::Gs { tex0, texa } = t else { return None };
        let img = self.source.as_mut()?.decode(tex0, texa)?;
        let v = (self.make_texture(img.width, img.height, &img.rgba), [img.width, img.height]);
        self.textures.insert(t, v.clone());
        Some(v)
    }

    /// `scene`: a 3D item (model, level), which samples smoothly with the
    /// smooth-textures option.
    fn tex_bind(&mut self, m: &Material, scene: bool) -> Result<(gpu::BindGroup, [u32; 2], bool), &'static str> {
        let (view, size, textured) = match m.texture {
            None => (self.dummy.clone(), [1, 1], false),
            Some(t) => match self.texture(t) {
                Some((v, s)) => (v, s, true),
                None => return Err("texture not available"),
            },
        };
        let sampler = if scene && self.smooth_textures && matches!(m.texture, Some(TexRef::Native(_))) {
            &self.samplers[4 + m.repeat as usize]
        } else {
            &self.samplers[(m.filter == Filter::Linear) as usize + 2 * m.repeat as usize]
        };
        let bind = self.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("native texture"),
            layout: &self.tex_bgl,
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: gpu::BindingResource::TextureView(&view) },
                gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::Sampler(sampler) },
            ],
        });
        Ok((bind, size, textured))
    }

    fn pipeline(&mut self, key: PipeKey) -> &gpu::RenderPipeline {
        let (device, model_shader, sprite_shader, stage_shader) =
            (&self.device, &self.model_shader, &self.sprite_shader, &self.stage_shader);
        let (model_layout, sprite_layout, stage_layout) = (&self.model_layout, &self.sprite_layout, &self.stage_layout);
        self.pipes.entry(key).or_insert_with(|| {
            let (module, layout) = match key.kind {
                Kind::Model => (model_shader, model_layout),
                Kind::Sprite => (sprite_shader, sprite_layout),
                Kind::Stage => (stage_shader, stage_layout),
            };
            let sprite_attrs = gpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Unorm8x4, 3 => Uint32];
            let sprite_buffers = [Some(gpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuSprite>() as u64,
                step_mode: gpu::VertexStepMode::Instance,
                attributes: &sprite_attrs,
            })];
            let blend = |src, dst, operation| {
                Some(gpu::BlendState {
                    color: gpu::BlendComponent { src_factor: src, dst_factor: dst, operation },
                    alpha: gpu::BlendComponent::REPLACE,
                })
            };
            use gpu::{BlendFactor as F, BlendOperation as O};
            let blend = match key.blend {
                Blend::Opaque => None,
                Blend::Alpha => blend(F::SrcAlpha, F::OneMinusSrcAlpha, O::Add),
                Blend::Add => blend(F::SrcAlpha, F::One, O::Add),
                Blend::Subtract => blend(F::SrcAlpha, F::One, O::ReverseSubtract),
                // FIX is applied in the shader (`misc.w`), so one pipeline
                // serves every FIX.
                Blend::AddFix(_) => blend(F::One, F::One, O::Add),
                Blend::AddDst => blend(F::DstAlpha, F::One, O::Add),
                // Cs * FIX in the shader, Cd * (1 - FIX) by the constant.
                Blend::AlphaFix(_) => blend(F::One, F::OneMinusConstant, O::Add),
            };
            device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some(match key.kind {
                    Kind::Model => "native model",
                    Kind::Sprite => "native sprite",
                    Kind::Stage => "native stage",
                }),
                layout: Some(layout),
                vertex: gpu::VertexState {
                    module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: if key.kind == Kind::Sprite { &sprite_buffers } else { &[] },
                },
                primitive: gpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: key.depth.map(|(test, write)| gpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(match test {
                        DepthTest::Always => gpu::CompareFunction::Always,
                        DepthTest::GreaterEqual => gpu::CompareFunction::GreaterEqual,
                        DepthTest::Greater => gpu::CompareFunction::Greater,
                        DepthTest::Never => gpu::CompareFunction::Never,
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: gpu::MultisampleState::default(),
                fragment: Some(gpu::FragmentState {
                    module,
                    compilation_options: Default::default(),
                    entry_point: if key.motion { Some("fs_mv") } else { Some("fs") },
                    targets: &[
                        Some(gpu::ColorTargetState {
                            format: COLOR_FORMAT,
                            blend,
                            write_mask: if key.rgb_only { gpu::ColorWrites::COLOR } else { gpu::ColorWrites::ALL },
                        }),
                        key.motion.then_some(gpu::ColorTargetState {
                            format: MOTION_FORMAT,
                            blend: None,
                            write_mask: gpu::ColorWrites::ALL,
                        }),
                    ][..1 + key.motion as usize],
                }),
                multiview_mask: None,
                cache: None,
            })
        })
    }

    /// A pass with a depth view needs a depth state in every pipeline it
    /// runs (ALWAYS without writes when the item ignores depth).
    fn depth_key(m: &Material, has_depth: bool) -> Option<(DepthTest, bool)> {
        has_depth.then_some((m.depth_test, m.depth_write))
    }

    /// Draws `items`, all on the target `t`, in order, into one render pass
    /// that loads and stores what is there.
    pub fn encode(&mut self, enc: &mut gpu::CommandEncoder, t: &TargetViews, items: &[&Item]) {
        // Build everything first: the pass borrows the encoder.
        enum Rec {
            /// `fix`: the blend constant ([`Blend::AlphaFix`]).
            Model { pipe: PipeKey, b0: gpu::BindGroup, b1: gpu::BindGroup, verts: std::ops::Range<u32>, fix: f64 },
            Sprite { pipe: PipeKey, b0: gpu::BindGroup, b1: gpu::BindGroup, inst: gpu::Buffer, n: u32 },
        }
        let mut recs = Vec::new();
        for item in items {
            self.stats.items += 1;
            match item {
                Item::Model(d) => match self.model(d, t) {
                    Ok((pipe, b0, b1, verts)) => recs.push(Rec::Model { pipe, b0, b1, verts: 0..verts, fix: match d.material.blend { Blend::AlphaFix(f) => f as f64 / 128.0, _ => 1.0 } }),
                    Err(why) => skip(&mut self.stats, why),
                },
                Item::Models(set) => {
                    for d in &set.draws {
                        match self.model(d, t) {
                            Ok((pipe, b0, b1, verts)) => recs.push(Rec::Model { pipe, b0, b1, verts: 0..verts, fix: match d.material.blend { Blend::AlphaFix(f) => f as f64 / 128.0, _ => 1.0 } }),
                            Err(why) => skip(&mut self.stats, why),
                        }
                    }
                }
                Item::Stage(set) => {
                    for d in &set.draws {
                        match self.stage(d, t) {
                            Ok(groups) => {
                                for (pipe, b0, b1, verts) in groups {
                                    recs.push(Rec::Model { pipe, b0, b1, verts, fix: 1.0 });
                                }
                            }
                            Err(why) => skip(&mut self.stats, why),
                        }
                    }
                }
                Item::Sprites(b) => match self.sprites(&b.sprites, b.tex_size, &b.material, t) {
                    Ok((pipe, b0, b1, inst, n)) => recs.push(Rec::Sprite { pipe, b0, b1, inst, n }),
                    Err(why) => skip(&mut self.stats, why),
                },
                Item::Movie(m) => {
                    let view = self.make_texture(m.width, m.height, &m.rgba);
                    let key = TexRef::Native(u64::MAX);
                    self.textures.insert(key, (view, [m.width, m.height]));
                    let mat = Material { texture: Some(key), filter: Filter::Linear, tfx: TexFunc::Decal, ..Default::default() };
                    let s = Sprite {
                        rect: m.rect,
                        uv: [0.0, 0.0, m.width as f32, m.height as f32],
                        rgba: [0x80; 4],
                        z: 0,
                    };
                    match self.sprites(&[s], [m.width, m.height], &mat, t) {
                        Ok((pipe, b0, b1, inst, n)) => recs.push(Rec::Sprite { pipe, b0, b1, inst, n }),
                        Err(why) => skip(&mut self.stats, why),
                    }
                    self.textures.remove(&key);
                }
                Item::Post(_) => skip(&mut self.stats, "post effect (not native yet)"),
                Item::Frame(_) => skip(&mut self.stats, "frame clear/copy (drawn by the renderer)"),
                Item::Ui(_) | Item::Hud(_) => skip(&mut self.stats, "2D list (drawn by the renderer's 2D path)"),
                // Drawn by `encode_fx`, in a pass of its own.
                Item::Fx(_) => skip(&mut self.stats, "fx item through encode"),
                Item::Shadows(_) => skip(&mut self.stats, "planar shadows (drawn by encode_shadows)"),
                // Drawn through `encode_fx` by the renderer (`native_water`).
                Item::Water(_) => skip(&mut self.stats, "water item through encode"),
            }
        }
        for r in &recs {
            let k = match r {
                Rec::Model { pipe, .. } | Rec::Sprite { pipe, .. } => *pipe,
            };
            self.pipeline(k);
        }
        let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("native"),
            color_attachments: &[
                Some(gpu::RenderPassColorAttachment {
                    view: t.color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
                }),
                t.motion.map(|v| gpu::RenderPassColorAttachment {
                    view: v,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
                }),
            ][..1 + t.motion.is_some() as usize],
            depth_stencil_attachment: t.depth.map(|v| gpu::RenderPassDepthStencilAttachment {
                view: v,
                depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for r in &recs {
            match r {
                Rec::Model { pipe, b0, b1, verts, fix } => {
                    pass.set_pipeline(&self.pipes[pipe]);
                    pass.set_blend_constant(gpu::Color { r: *fix, g: *fix, b: *fix, a: *fix });
                    pass.set_bind_group(0, b0, &[]);
                    pass.set_bind_group(1, b1, &[]);
                    pass.draw(verts.clone(), 0..1);
                }
                Rec::Sprite { pipe, b0, b1, inst, n } => {
                    pass.set_pipeline(&self.pipes[pipe]);
                    pass.set_bind_group(0, b0, &[]);
                    pass.set_bind_group(1, b1, &[]);
                    pass.set_vertex_buffer(0, inst.slice(..));
                    pass.draw(0..6, 0..*n);
                }
            }
        }
    }

    #[allow(clippy::type_complexity)]
    fn model(
        &mut self,
        d: &ModelDraw,
        t: &TargetViews,
    ) -> Result<(PipeKey, gpu::BindGroup, gpu::BindGroup, u32), &'static str> {
        let program = match d.program {
            ModelProgram::Base => 0,
            ModelProgram::NoReject => 1,
            // Base plus the screen-space back-face test (model.wgsl).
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
            ModelProgram::Effect(_) => return Err("model effect program (not native yet)"),
        };
        let Some(mesh) = self.meshes.get(&d.mesh) else {
            return Err("mesh not uploaded");
        };
        let (tris, verts_buf, tri_count) = if program >= 5 {
            (mesh.tris_cont.clone(), mesh.verts.clone(), mesh.tri_count_cont)
        } else {
            (mesh.tris.clone(), mesh.verts.clone(), mesh.tri_count)
        };
        let (b1, _, textured) = self.tex_bind(&d.material, true)?;
        let m = &d.material;
        let prev = self.replay_prev.as_ref().unwrap_or(&self.history).get(&d.part).cloned();
        let prev = prev.as_ref();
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
                    Blend::AddFix(fix) | Blend::AlphaFix(fix) => fix as f32 / 128.0,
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
        let uniform = self.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
            label: Some("native model params"),
            contents: bytemuck::bytes_of(&params),
            usage: gpu::BufferUsages::UNIFORM,
        });
        let mats = |label: &str, j: &[Mat4]| {
            let j: &[Mat4] = if j.is_empty() { &[[[0.0; 4]; 4]] } else { j };
            self.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(j),
                usage: gpu::BufferUsages::STORAGE,
            })
        };
        let joints = mats("native joints", &d.joints);
        let prev_joints = mats("native previous joints", prev.map_or(&d.joints[..], |p| &p.0[..]));
        let b0 = self.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("native model"),
            layout: &self.model_bgl,
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                gpu::BindGroupEntry { binding: 1, resource: verts_buf.as_entire_binding() },
                gpu::BindGroupEntry { binding: 2, resource: tris.as_entire_binding() },
                gpu::BindGroupEntry { binding: 3, resource: joints.as_entire_binding() },
                gpu::BindGroupEntry { binding: 4, resource: prev_joints.as_entire_binding() },
            ],
        });
        self.stats.triangles += tri_count as u64;
        self.current.insert(d.part, (d.joints.clone(), d.camera.ws));
        let pipe = PipeKey {
            kind: Kind::Model,
            motion: t.motion.is_some(),
            blend: pipe_blend(m.blend),
            depth: Self::depth_key(m, t.depth.is_some()),
            rgb_only: m.alpha_fail,
        };
        Ok((pipe, b0, b1, tri_count * if program >= 5 { 9 } else { 3 }))
    }

    /// One stage part: a draw per texture group, all sharing the part's
    /// vertex and triangle buffers.
    #[allow(clippy::type_complexity)]
    fn stage(
        &mut self,
        d: &StageDraw,
        t: &TargetViews,
    ) -> Result<Vec<(PipeKey, gpu::BindGroup, gpu::BindGroup, std::ops::Range<u32>)>, &'static str> {
        let Some(mesh) = self.stage_meshes.get(&d.mesh) else {
            return Err("stage mesh not uploaded");
        };
        if mesh.ranges.len() != d.groups.len() {
            return Err("stage mesh groups differ from the draw's");
        }
        let (verts, tris, ranges) = (mesh.verts.clone(), mesh.tris.clone(), mesh.ranges.clone());
        let prev = self.replay_prev.as_ref().unwrap_or(&self.history).get(&d.part).map(|p| p.1);
        let mut out = Vec::new();
        for (m, &(first, count)) in d.groups.iter().zip(&ranges) {
            if count == 0 {
                continue;
            }
            // A GS texture the front end could not resolve: the GS drew
            // nothing with it this frame, so neither does the group.
            if matches!(m.texture, Some(TexRef::Gs { .. })) && self.texture(m.texture.unwrap()).is_none() {
                skip(&mut self.stats, "stage group texture unused by the GS");
                continue;
            }
            let (b1, _, textured) = self.tex_bind(m, true)?;
            let params = StageParams {
                wc: d.camera.wc,
                ws: d.camera.ws,
                lc: d.lights.lc,
                lv: d.lights.lv,
                offset_size: [d.camera.offset[0], d.camera.offset[1], t.gs_size[0], t.gs_size[1]],
                misc: [
                    d.alpha as f32,
                    depth_scale(t.zpsm),
                    m.alpha_param(),
                    d.camera.fog_scale,
                ],
                flags: [
                    stage_back_face(d.program) as u32 | (stage_lit(d.program) as u32) << 1 | (d.clip as u32) << 2 | crate::items::stage_light_tag_bit() | (band_clip(t.gs_size) as u32) << 4 | (crate::reference::stage_mirror(d.program) as u32) << 5,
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
            let uniform = self.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
                label: Some("native stage params"),
                contents: bytemuck::bytes_of(&params),
                usage: gpu::BufferUsages::UNIFORM,
            });
            let b0 = self.device.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("native stage"),
                layout: &self.stage_bgl,
                entries: &[
                    gpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                    gpu::BindGroupEntry { binding: 1, resource: verts.as_entire_binding() },
                    gpu::BindGroupEntry { binding: 2, resource: tris.as_entire_binding() },
                ],
            });
            self.stats.triangles += count as u64;
            let pipe = PipeKey {
                kind: Kind::Stage,
                motion: t.motion.is_some(),
                blend: pipe_blend(m.blend),
                depth: Self::depth_key(m, t.depth.is_some()),
                rgb_only: m.alpha_fail,
            };
            // Clipping programs: nine invocations per triangle, up to three
            // fan triangles of its clipped piece (stage.wgsl).
            let per = if d.clip || band_clip(t.gs_size) { CLIP_PER } else { 3 };
            out.push((pipe, b0, b1, first * per..(first + count) * per));
        }
        self.current.insert(d.part, (crate::items::Joints::none(), d.camera.ws));
        Ok(out)
    }

    #[allow(clippy::type_complexity)]
    fn sprites(
        &mut self,
        sprites: &[Sprite],
        tex_size: [u32; 2],
        m: &Material,
        t: &TargetViews,
    ) -> Result<(PipeKey, gpu::BindGroup, gpu::BindGroup, gpu::Buffer, u32), &'static str> {
        if sprites.is_empty() {
            return Err("empty sprite batch");
        }
        let (b1, size, textured) = self.tex_bind(m, false)?;
        let tex_size = if tex_size == [0, 0] { size } else { tex_size };
        let params = SpriteParams {
            size: [t.gs_size[0], t.gs_size[1], depth_scale(t.zpsm), m.alpha_ref.map_or(-1.0, |a| a as f32)],
            flags: [textured as u32, m.tfx as u32, m.tcc as u32, 0],
            tex_size: [tex_size[0] as f32, tex_size[1] as f32, 0.0, 0.0],
        };
        let uniform = self.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
            label: Some("native sprite params"),
            contents: bytemuck::bytes_of(&params),
            usage: gpu::BufferUsages::UNIFORM,
        });
        let b0 = self.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("native sprite"),
            layout: &self.sprite_bgl,
            entries: &[gpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let gpu: Vec<GpuSprite> =
            sprites.iter().map(|s| GpuSprite { rect: s.rect, uv: s.uv, rgba: s.rgba, z: s.z }).collect();
        let inst = self.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
            label: Some("native sprites"),
            contents: bytemuck::cast_slice(&gpu),
            usage: gpu::BufferUsages::VERTEX,
        });
        self.stats.sprites += sprites.len() as u64;
        let pipe = PipeKey {
            kind: Kind::Sprite,
            motion: t.motion.is_some(),
            blend: pipe_blend(m.blend),
            depth: Self::depth_key(m, t.depth.is_some()),
            rgb_only: m.alpha_fail,
        };
        Ok((pipe, b0, b1, inst, sprites.len() as u32))
    }
}

/// One mip level down: 2x2 box filter on RGBA8 texels (edges repeat), as
/// the GS path builds its smooth-texture mips.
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

/// A material's blend as a pipeline key: all FIX values share one pipeline
/// (FIX scales the colour in the shader, `misc.w`), so a fading effect
/// does not make a pipeline per step.
fn pipe_blend(b: Blend) -> Blend {
    match b {
        Blend::AddFix(_) => Blend::AddFix(0),
        Blend::AlphaFix(_) => Blend::AlphaFix(0),
        b => b,
    }
}
