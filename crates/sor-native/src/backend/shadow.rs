//! Planar shadows ([`PlanarShadows`]): the casters into a full-resolution
//! mask, then one multiply of the target's colour.
//!
//! Three passes, all at the target's own pixel size:
//!
//! 1. `recv` (cleared): channel `k` is 1 where the target's alpha tag is
//!    `0xf8 + k`, the ground that receives group `k` (the PS2 builds this
//!    from the frame's alpha through a CLUT).
//! 2. The casters, with the model pipeline's vertex stage (skinned, then
//!    flattened by the camera the item carries), into `cast` (cleared):
//!    channel `group` set where they cover; casters that fall on
//!    everything set the same channel of `recv` too. Depth tested against
//!    the scene when the game asks for it, never written; cut-out parts
//!    alpha tested on their texture.
//! 3. `factor`: `(128 - darkness) / 128` where some channel is set in both
//!    masks, else 1.
//! 4. Over the target: colour times the factor, read back softened the way
//!    the PS2's bilinear read of its scratch buffer softens it; alpha kept.
//!
//! The PS2 does the same with one bit per group in a scratch buffer at its
//! own resolution; here the masks follow the render resolution.

use std::collections::HashMap;

use wgpu::util::DeviceExt;

use super::{Backend, TargetViews, DEPTH_FORMAT};
use crate::items::{DepthTest, PlanarShadows};

const MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub(super) struct ShadowState {
    shader: wgpu::ShaderModule,
    bgl: wgpu::BindGroupLayout,
    /// The multiply's: params, factor, linear sampler.
    bgl_multiply: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    recv_pipe: wgpu::RenderPipeline,
    factor_pipe: wgpu::RenderPipeline,
    composite_pipe: wgpu::RenderPipeline,
    /// Caster pipelines by group, falls-on-everything and depth test.
    casters: HashMap<(u8, bool, bool), wgpu::RenderPipeline>,
    masks: Option<Masks>,
}

struct Masks {
    size: [u32; 2],
    cast: wgpu::TextureView,
    recv: wgpu::TextureView,
    factor: wgpu::TextureView,
}

impl ShadowState {
    fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("native shadow"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shadow.wgsl").into()),
        });
        let tex = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native shadow"),
            entries: &[
                tex(0),
                tex(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let uniform = wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let bgl_multiply = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("native shadow multiply"),
            entries: &[
                uniform,
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("native shadow factor"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("native shadow"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let layout_multiply = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("native shadow multiply"),
            bind_group_layouts: &[Some(&bgl_multiply)],
            immediate_size: 0,
        });
        let pipe = |label: &str, entry: &str, format: wgpu::TextureFormat, blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(if entry == "fs_multiply" { &layout_multiply } else { &layout }),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_full"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let recv_pipe = pipe("native shadow receivers", "fs_recv", MASK_FORMAT, None);
        let factor_pipe = pipe("native shadow factor", "fs_factor", MASK_FORMAT, None);
        use wgpu::{BlendComponent as C, BlendFactor as F, BlendOperation as O};
        let multiply = wgpu::BlendState {
            color: C { src_factor: F::Zero, dst_factor: F::SrcAlpha, operation: O::Add },
            alpha: C { src_factor: F::Zero, dst_factor: F::One, operation: O::Add },
        };
        let composite_pipe = pipe("native shadow multiply", "fs_multiply", super::COLOR_FORMAT, Some(multiply));
        ShadowState { shader, bgl, bgl_multiply, sampler, recv_pipe, factor_pipe, composite_pipe, casters: HashMap::new(), masks: None }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ShadowParams {
    /// x: colour scale where shadowed; yz: one GS pixel in target pixels.
    scale: [f32; 4],
}

impl Backend {
    fn shadow_state(&mut self) -> &mut ShadowState {
        if self.shadow.is_none() {
            self.shadow = Some(Box::new(ShadowState::new(&self.device)));
        }
        self.shadow.as_mut().expect("just made")
    }

    fn shadow_masks(&mut self, size: [u32; 2]) {
        let device = self.device.clone();
        let st = self.shadow_state();
        if st.masks.as_ref().is_some_and(|m| m.size == size) {
            return;
        }
        let make = |label| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: MASK_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        st.masks = Some(Masks {
            size,
            cast: make("native shadow casters"),
            recv: make("native shadow receivers"),
            factor: make("native shadow factor"),
        });
    }

    fn caster_pipe(&mut self, group: u8, everywhere: bool, depth_test: bool) -> wgpu::RenderPipeline {
        let device = self.device.clone();
        let model_shader = self.model_shader.clone();
        let model_layout = self.model_layout.clone();
        let st = self.shadow_state();
        st.casters
            .entry((group, everywhere, depth_test))
            .or_insert_with(|| {
                let bit = match group {
                    0 => wgpu::ColorWrites::RED,
                    1 => wgpu::ColorWrites::GREEN,
                    2 => wgpu::ColorWrites::BLUE,
                    _ => wgpu::ColorWrites::ALPHA,
                };
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("native shadow caster"),
                    layout: Some(&model_layout),
                    vertex: wgpu::VertexState {
                        module: &model_shader,
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(false),
                        depth_compare: Some(if depth_test {
                            wgpu::CompareFunction::GreaterEqual
                        } else {
                            wgpu::CompareFunction::Always
                        }),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &model_shader,
                        entry_point: Some("fs_mask"),
                        compilation_options: Default::default(),
                        targets: &[
                            Some(wgpu::ColorTargetState { format: MASK_FORMAT, blend: None, write_mask: bit }),
                            Some(wgpu::ColorTargetState {
                                format: MASK_FORMAT,
                                blend: None,
                                write_mask: if everywhere { bit } else { wgpu::ColorWrites::empty() },
                            }),
                        ],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            })
            .clone()
    }

    /// Draws planar shadows onto `t` (its colour and depth views; `px` is
    /// the colour target's size in pixels).
    pub fn encode_shadows(&mut self, enc: &mut wgpu::CommandEncoder, t: &TargetViews, px: [u32; 2], s: &PlanarShadows) {
        self.stats.items += 1;
        let Some(depth) = t.depth else {
            super::skip(&mut self.stats, "shadows without a depth buffer");
            return;
        };
        if s.casters.is_empty() || px[0] == 0 || px[1] == 0 {
            return;
        }
        self.shadow_masks(px);
        // Caster draws: the model pipeline's bindings, own pipelines.
        let mt = TargetViews { color: t.color, depth: t.depth, gs_size: t.gs_size, zpsm: t.zpsm, motion: None };
        let mut recs = Vec::new();
        for c in &s.casters {
            match self.model(&c.draw, &mt) {
                Ok((_, b0, b1, verts)) => {
                    let pipe = self.caster_pipe(c.group, c.everywhere, c.draw.material.depth_test != DepthTest::Always);
                    recs.push((pipe, b0, b1, verts));
                }
                Err(why) => super::skip(&mut self.stats, why),
            }
        }
        let scale = (128.0 - s.darkness.min(128) as f32) / 128.0;
        let params = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("native shadow params"),
            contents: bytemuck::bytes_of(&ShadowParams {
                scale: [scale, px[0] as f32 / t.gs_size[0].max(1.0), px[1] as f32 / t.gs_size[1].max(1.0), 0.0],
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let device = self.device.clone();
        let st = self.shadow.as_ref().expect("made in shadow_masks");
        let masks = st.masks.as_ref().expect("made in shadow_masks");
        let bind = |a: &wgpu::TextureView, b: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("native shadow"),
                layout: &st.bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(a) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(b) },
                    wgpu::BindGroupEntry { binding: 2, resource: params.as_entire_binding() },
                ],
            })
        };
        // 1. Receivers from the target's alpha tags.
        {
            let b = bind(t.color, t.color);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("native shadow receivers"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &masks.recv,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&st.recv_pipe);
            pass.set_bind_group(0, &b, &[]);
            pass.draw(0..3, 0..1);
        }
        // 2. Casters.
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("native shadow casters"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &masks.cast,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &masks.recv,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            for (pipe, b0, b1, verts) in &recs {
                pass.set_pipeline(pipe);
                pass.set_bind_group(0, b0, &[]);
                pass.set_bind_group(1, b1, &[]);
                pass.draw(0..*verts, 0..1);
            }
        }
        // 3. The factor.
        {
            let b = bind(&masks.cast, &masks.recv);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("native shadow factor"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &masks.factor,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::WHITE), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&st.factor_pipe);
            pass.set_bind_group(0, &b, &[]);
            pass.draw(0..3, 0..1);
        }
        // 4. The multiply.
        {
            let b = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("native shadow multiply"),
                layout: &st.bgl_multiply,
                entries: &[
                    wgpu::BindGroupEntry { binding: 2, resource: params.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&masks.factor) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&st.sampler) },
                ],
            });
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("native shadow multiply"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: t.color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&st.composite_pipe);
            pass.set_bind_group(0, &b, &[]);
            pass.draw(0..3, 0..1);
        }
        let _ = &st.shader;
    }
}
