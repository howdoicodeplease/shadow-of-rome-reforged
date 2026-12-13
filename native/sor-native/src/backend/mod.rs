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

use std::collections::{BTreeMap, HashMap};

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::items::*;
use crate::reference::{depth_scale, strip_indices};

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The views of one GS target, as `sor-render` holds them for a
/// [`TargetKey`]. The integration adds a `Renderer` method that returns
/// these (after flushing its pending GS batch for that target).
pub struct TargetViews<'a> {
    pub color: &'a wgpu::TextureView,
    pub depth: Option<&'a wgpu::TextureView>,
    /// Target size in GS pixels (`FBW * 64` by the frame height). The
    /// texture itself is that times the internal resolution scale.
    pub gs_size: [f32; 2],
    /// `ZBUF.PSM` of the depth view.
    pub zpsm: u8,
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct PipeKey {
    kind: Kind,
    blend: Blend,
    depth: Option<(DepthTest, bool)>,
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
    verts: wgpu::Buffer,
    tris: wgpu::Buffer,
    tri_count: u32,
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
    device: wgpu::Device,
    queue: wgpu::Queue,
    model_shader: wgpu::ShaderModule,
    sprite_shader: wgpu::ShaderModule,
    model_bgl: wgpu::BindGroupLayout,
    sprite_bgl: wgpu::BindGroupLayout,
    tex_bgl: wgpu::BindGroupLayout,
    model_layout: wgpu::PipelineLayout,
    sprite_layout: wgpu::PipelineLayout,
    pipes: HashMap<PipeKey, wgpu::RenderPipeline>,
    meshes: HashMap<MeshKey, GpuMesh>,
    textures: HashMap<TexRef, (wgpu::TextureView, [u32; 2])>,
    samplers: [wgpu::Sampler; 2],
    dummy: wgpu::TextureView,
    source: Option<Box<dyn TextureSource + Send>>,
    pub stats: Stats,
}

fn skip(stats: &mut Stats, why: &'static str) {
    *stats.skipped.entry(why).or_default() += 1;
}

impl Backend {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let shader = |label: &str, src: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(src.into()),
            })
        };
        let model_shader = shader("native model", include_str!("model.wgsl"));
        let sprite_shader = shader("native sprite", include_str!("sprite.wgsl"));
        let uniform = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let storage = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let model_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native model"),
            entries: &[uniform(0), storage(1), storage(2), storage(3)],
        });
        let sprite_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native sprite"),
            entries: &[uniform(0)],
        });
        let tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native texture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = |label: &str, first: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(first), Some(&tex_bgl)],
                immediate_size: 0,
            })
        };
        let model_layout = layout("native model", &model_bgl);
        let sprite_layout = layout("native sprite", &sprite_bgl);
        let sampler = |f: wgpu::FilterMode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("native"),
                mag_filter: f,
                min_filter: f,
                ..Default::default()
            })
        };
        let samplers = [sampler(wgpu::FilterMode::Nearest), sampler(wgpu::FilterMode::Linear)];
        let dummy = device
            .create_texture_with_data(
                &queue,
                &wgpu::TextureDescriptor {
                    label: Some("native dummy"),
                    size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &[0x80, 0x80, 0x80, 0x80],
            )
            .create_view(&Default::default());
        Backend {
            device,
            queue,
            model_shader,
            sprite_shader,
            model_bgl,
            sprite_bgl,
            tex_bgl,
            model_layout,
            sprite_layout,
            pipes: HashMap::new(),
            meshes: HashMap::new(),
            textures: HashMap::new(),
            samplers,
            dummy,
            source: None,
            stats: Stats::default(),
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
        let buf = |label: &str, data: &[u8]| {
            // Storage bindings may not be empty.
            let data = if data.is_empty() { &[0u8; 16][..] } else { data };
            self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: data,
                usage: wgpu::BufferUsages::STORAGE,
            })
        };
        let gpu = GpuMesh {
            verts: buf("native mesh vertices", bytemuck::cast_slice(&verts)),
            tris: buf("native mesh triangles", bytemuck::cast_slice(&tris)),
            tri_count,
        };
        self.meshes.insert(key, gpu);
    }

    /// Drops meshes whose guest memory was reloaded (older generation).
    pub fn retire_meshes(&mut self, keep: impl Fn(&MeshKey) -> bool) {
        self.meshes.retain(|k, _| keep(k));
    }

    /// Uploads an RGBA8 texture under a native key.
    pub fn upload_texture(&mut self, key: u64, width: u32, height: u32, rgba: &[u8]) {
        let view = self.make_texture(width, height, rgba);
        self.textures.insert(TexRef::Native(key), (view, [width, height]));
    }

    fn make_texture(&self, width: u32, height: u32, rgba: &[u8]) -> wgpu::TextureView {
        self.device
            .create_texture_with_data(
                &self.queue,
                &wgpu::TextureDescriptor {
                    label: Some("native texture"),
                    size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                rgba,
            )
            .create_view(&Default::default())
    }

    /// GS-memory textures are decoded once per frame (the game may rewrite
    /// local memory between frames); call at each VSync.
    pub fn end_frame(&mut self) {
        self.textures.retain(|k, _| matches!(k, TexRef::Native(_)));
    }

    fn texture(&mut self, t: TexRef) -> Option<(wgpu::TextureView, [u32; 2])> {
        if let Some(v) = self.textures.get(&t) {
            return Some(v.clone());
        }
        let TexRef::Gs { tex0, texa } = t else { return None };
        let img = self.source.as_mut()?.decode(tex0, texa)?;
        let v = (self.make_texture(img.width, img.height, &img.rgba), [img.width, img.height]);
        self.textures.insert(t, v.clone());
        Some(v)
    }

    fn tex_bind(&mut self, m: &Material) -> Result<(wgpu::BindGroup, [u32; 2], bool), &'static str> {
        let (view, size, textured) = match m.texture {
            None => (self.dummy.clone(), [1, 1], false),
            Some(t) => match self.texture(t) {
                Some((v, s)) => (v, s, true),
                None => return Err("texture not available"),
            },
        };
        let sampler = &self.samplers[(m.filter == Filter::Linear) as usize];
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("native texture"),
            layout: &self.tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        });
        Ok((bind, size, textured))
    }

    fn pipeline(&mut self, key: PipeKey) -> &wgpu::RenderPipeline {
        let (device, model_shader, sprite_shader) = (&self.device, &self.model_shader, &self.sprite_shader);
        let (model_layout, sprite_layout) = (&self.model_layout, &self.sprite_layout);
        self.pipes.entry(key).or_insert_with(|| {
            let (module, layout) = match key.kind {
                Kind::Model => (model_shader, model_layout),
                Kind::Sprite => (sprite_shader, sprite_layout),
            };
            let sprite_attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Unorm8x4, 3 => Uint32];
            let sprite_buffers = [Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GpuSprite>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &sprite_attrs,
            })];
            let blend = |src, dst, operation| {
                Some(wgpu::BlendState {
                    color: wgpu::BlendComponent { src_factor: src, dst_factor: dst, operation },
                    alpha: wgpu::BlendComponent::REPLACE,
                })
            };
            use wgpu::{BlendFactor as F, BlendOperation as O};
            let blend = match key.blend {
                Blend::Opaque => None,
                Blend::Alpha => blend(F::SrcAlpha, F::OneMinusSrcAlpha, O::Add),
                Blend::Add => blend(F::SrcAlpha, F::One, O::Add),
                Blend::Subtract => blend(F::SrcAlpha, F::One, O::ReverseSubtract),
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(match key.kind {
                    Kind::Model => "native model",
                    Kind::Sprite => "native sprite",
                }),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: if key.kind == Kind::Sprite { &sprite_buffers } else { &[] },
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: key.depth.map(|(test, write)| wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(write),
                    depth_compare: Some(match test {
                        DepthTest::Always => wgpu::CompareFunction::Always,
                        DepthTest::GreaterEqual => wgpu::CompareFunction::GreaterEqual,
                        DepthTest::Greater => wgpu::CompareFunction::Greater,
                        DepthTest::Never => wgpu::CompareFunction::Never,
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: COLOR_FORMAT,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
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
    pub fn encode(&mut self, enc: &mut wgpu::CommandEncoder, t: &TargetViews, items: &[&Item]) {
        // Build everything first: the pass borrows the encoder.
        enum Rec {
            Model { pipe: PipeKey, b0: wgpu::BindGroup, b1: wgpu::BindGroup, verts: u32 },
            Sprite { pipe: PipeKey, b0: wgpu::BindGroup, b1: wgpu::BindGroup, inst: wgpu::Buffer, n: u32 },
        }
        let mut recs = Vec::new();
        for item in items {
            self.stats.items += 1;
            match item {
                Item::Model(d) => match self.model(d, t) {
                    Ok((pipe, b0, b1, verts)) => recs.push(Rec::Model { pipe, b0, b1, verts }),
                    Err(why) => skip(&mut self.stats, why),
                },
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
            }
        }
        for r in &recs {
            let k = match r {
                Rec::Model { pipe, .. } | Rec::Sprite { pipe, .. } => *pipe,
            };
            self.pipeline(k);
        }
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("native"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: t.color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: t.depth.map(|v| wgpu::RenderPassDepthStencilAttachment {
                view: v,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for r in &recs {
            match r {
                Rec::Model { pipe, b0, b1, verts } => {
                    pass.set_pipeline(&self.pipes[pipe]);
                    pass.set_bind_group(0, b0, &[]);
                    pass.set_bind_group(1, b1, &[]);
                    pass.draw(0..*verts, 0..1);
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
    ) -> Result<(PipeKey, wgpu::BindGroup, wgpu::BindGroup, u32), &'static str> {
        let program = match d.program {
            ModelProgram::Base => 0,
            ModelProgram::NoReject | ModelProgram::Clipped { back_face: false } => 1,
            // The back-face test is not in the shader yet: drawn like Base so
            // the gap shows in the diff rather than as missing parts.
            ModelProgram::BackFace => 2,
            ModelProgram::Clipped { back_face: true } => 1,
            ModelProgram::Unlit => 3,
            ModelProgram::World => 4,
            ModelProgram::Effect(_) => return Err("model effect program (not native yet)"),
        };
        let Some(mesh) = self.meshes.get(&d.mesh) else {
            return Err("mesh not uploaded");
        };
        let (tris, verts_buf, tri_count) = (mesh.tris.clone(), mesh.verts.clone(), mesh.tri_count);
        let (b1, _, textured) = self.tex_bind(&d.material)?;
        let m = &d.material;
        let params = ModelParams {
            wc: d.camera.wc,
            ws: d.camera.ws,
            lv: d.lights.lv,
            lc: d.lights.lc,
            offset_size: [d.camera.offset[0], d.camera.offset[1], t.gs_size[0], t.gs_size[1]],
            misc: [
                d.alpha as f32,
                depth_scale(t.zpsm),
                m.alpha_ref.map_or(-1.0, |a| a as f32),
                0.0,
            ],
            flags: [program, textured as u32, m.tfx as u32, m.tcc as u32],
        };
        let uniform = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("native model params"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let joints: &[Mat4] = if d.joints.is_empty() { &[[[0.0; 4]; 4]] } else { &d.joints };
        let joints = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("native joints"),
            contents: bytemuck::cast_slice(joints),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let b0 = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("native model"),
            layout: &self.model_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: verts_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: tris.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: joints.as_entire_binding() },
            ],
        });
        self.stats.triangles += tri_count as u64;
        let pipe = PipeKey { kind: Kind::Model, blend: m.blend, depth: Self::depth_key(m, t.depth.is_some()) };
        Ok((pipe, b0, b1, tri_count * 3))
    }

    #[allow(clippy::type_complexity)]
    fn sprites(
        &mut self,
        sprites: &[Sprite],
        tex_size: [u32; 2],
        m: &Material,
        t: &TargetViews,
    ) -> Result<(PipeKey, wgpu::BindGroup, wgpu::BindGroup, wgpu::Buffer, u32), &'static str> {
        if sprites.is_empty() {
            return Err("empty sprite batch");
        }
        let (b1, size, textured) = self.tex_bind(m)?;
        let tex_size = if tex_size == [0, 0] { size } else { tex_size };
        let params = SpriteParams {
            size: [t.gs_size[0], t.gs_size[1], depth_scale(t.zpsm), m.alpha_ref.map_or(-1.0, |a| a as f32)],
            flags: [textured as u32, m.tfx as u32, m.tcc as u32, 0],
            tex_size: [tex_size[0] as f32, tex_size[1] as f32, 0.0, 0.0],
        };
        let uniform = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("native sprite params"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let b0 = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("native sprite"),
            layout: &self.sprite_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let gpu: Vec<GpuSprite> =
            sprites.iter().map(|s| GpuSprite { rect: s.rect, uv: s.uv, rgba: s.rgba, z: s.z }).collect();
        let inst = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("native sprites"),
            contents: bytemuck::cast_slice(&gpu),
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.stats.sprites += sprites.len() as u64;
        let pipe = PipeKey { kind: Kind::Sprite, blend: m.blend, depth: Self::depth_key(m, t.depth.is_some()) };
        Ok((pipe, b0, b1, inst, sprites.len() as u32))
    }
}
