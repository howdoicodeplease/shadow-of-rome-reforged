//! The native post chain: modern, full-resolution versions of the game's
//! full-screen effects ([`crate::effects::Mode::Modern`]), drawn on the
//! scene picture before it is presented. The HUD and menus live in their
//! own layer (`ui_layer`) and are laid over afterwards, so none of this
//! touches them.
//!
//! The chain reads a frame-buffer target and writes a copy of it of the
//! same size and format, which the present pass reads in its place (it
//! addresses targets by pixel, so nothing else changes):
//!
//! 1. **Edge smoothing**: FXAA on the scene (in place of the game's
//!    half-pixel blur, which only smears at PC resolutions).
//! 2. **Bloom**: bright parts down a mip chain from half size (13-tap
//!    filter, soft-knee threshold) and back up (tent filter).
//! 3. **Final**: scene + bloom, the game's colour-grading curve
//!    ([`crate::effects::GradeLut`], read from its own pass) and a fine,
//!    moving film grain.
//!
//! WGSL only, through wgpu, so it runs the same on Vulkan and D3D12. The
//! native backends (`rhi-vk`, `rhi-dx12`) carry what wgpu cannot: the
//! vendor upscalers and frame generation, which take this chain's output.

use sor_native_rhi::fs::{FsBinding, FsPass, FsShader};
use wgpu::util::DeviceExt;

/// Draws a full-screen pass on the native backend after its hand-over
/// (`native_gs::fs_hook`); false: not drawn there (wgpu draws it).
pub(crate) type Hook<'h> = Option<&'h mut dyn FnMut(&mut wgpu::CommandEncoder, &FsPass) -> bool>;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Bloom levels below the half-size one.
const LEVELS: usize = 5;

/// What to draw this frame. A strength of 0 leaves that effect out.
#[derive(Clone, Copy, Debug, Default)]
pub struct Params<'a> {
    /// Edge smoothing (FXAA), 0..=1.
    pub aa: f32,
    /// Bloom, about 1 for the intended look.
    pub bloom: f32,
    /// Film grain, about 1 for the intended look.
    pub grain: f32,
    /// The colour grade to apply (the game's curve), if any.
    pub grade: Option<&'a [[u8; 3]; 256]>,
    /// Frame number, for the grain's movement.
    pub frame: u32,
}

impl Params<'_> {
    pub fn any(&self) -> bool {
        self.aa > 0.0 || self.bloom > 0.0 || self.grain > 0.0 || self.grade.is_some()
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    src_size: [f32; 2],
    src_texel: [f32; 2],
    bloom: [f32; 4],
    misc: [f32; 4],
}

struct Sized {
    w: u32,
    h: u32,
    /// FXAA output.
    aa: wgpu::Texture,
    /// Bloom levels, largest (half size) first.
    levels: Vec<wgpu::Texture>,
    /// The chain's output.
    out: wgpu::Texture,
    out_view: wgpu::TextureView,
}

/// The post chain's pipelines and textures.
pub struct Post {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    aa: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    fin: wgpu::RenderPipeline,
    lut: wgpu::Texture,
    lut_view: wgpu::TextureView,
    last_lut: Option<[[u8; 3]; 256]>,
    /// A 1x1 black texture for unused bindings.
    black: wgpu::TextureView,
    sized: Option<Sized>,
}

fn tex(device: &wgpu::Device, label: &str, w: u32, h: u32, format: wgpu::TextureFormat, target: bool) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w.max(1),
            height: h.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | if target {
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC
            } else {
                wgpu::TextureUsages::empty()
            },
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

impl Post {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post"),
            source: wgpu::ShaderSource::Wgsl(include_str!("post.wgsl").into()),
        });
        let t = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                t(1, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                t(3, false),
                t(4, false),
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipe = |entry: &str, additive: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: FORMAT,
                        blend: additive.then_some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent::REPLACE,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let lut = tex(device, "post grade", 256, 1, wgpu::TextureFormat::Rgba8Unorm, false);
        let lut_view = lut.create_view(&Default::default());
        let black = tex(device, "post black", 1, 1, FORMAT, false).create_view(&Default::default());
        Self {
            aa: pipe("fs_aa", false),
            bright: pipe("fs_bright", false),
            down: pipe("fs_down", false),
            up: pipe("fs_up", true),
            fin: pipe("fs_final", false),
            layout,
            sampler,
            lut,
            lut_view,
            last_lut: None,
            black,
            sized: None,
        }
    }

    fn size(&mut self, device: &wgpu::Device, w: u32, h: u32) {
        if self.sized.as_ref().is_some_and(|s| s.w == w && s.h == h) {
            return;
        }
        let mut levels = Vec::new();
        let (mut lw, mut lh) = ((w / 2).max(1), (h / 2).max(1));
        for _ in 0..=LEVELS {
            levels.push(tex(device, "post bloom", lw, lh, FORMAT, true));
            if lw <= 8 || lh <= 8 {
                break;
            }
            lw = (lw / 2).max(1);
            lh = (lh / 2).max(1);
        }
        let out = tex(device, "post out", w, h, FORMAT, true);
        self.sized = Some(Sized {
            w,
            h,
            aa: tex(device, "post aa", w, h, FORMAT, true),
            levels,
            out_view: out.create_view(&Default::default()),
            out,
        });
    }

    /// Runs the chain on `src` (a frame-buffer target, [`FORMAT`]) and
    /// returns the view to present in its place, or `None` when nothing is
    /// on (present `src` itself).
    pub fn run(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        src: &wgpu::Texture,
        p: &Params,
    ) -> Option<&wgpu::TextureView> {
        self.run_with(device, queue, enc, src, p, None)
    }

    /// [`Post::run`], each pass drawn through `hook` when given.
    pub(crate) fn run_with(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        src: &wgpu::Texture,
        p: &Params,
        mut hook: Hook,
    ) -> Option<&wgpu::TextureView> {
        if !p.any() {
            return None;
        }
        let (w, h) = (src.width(), src.height());
        self.size(device, w, h);
        if let Some(g) = p.grade {
            if self.last_lut.as_ref() != Some(g) {
                let px: Vec<u8> = g.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect();
                queue.write_texture(
                    self.lut.as_image_copy(),
                    &px,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(256 * 4),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: 256,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                );
                self.last_lut = Some(*g);
            }
        }
        let s = self.sized.as_ref().expect("sized");
        let src_view = src.create_view(&Default::default());
        let aa_view;
        let scene: &wgpu::TextureView = if p.aa > 0.0 {
            aa_view = s.aa.create_view(&Default::default());
            let u = Uniforms {
                src_size: [w as f32, h as f32],
                src_texel: [1.0 / w as f32, 1.0 / h as f32],
                bloom: [0.0; 4],
                misc: [p.aa.min(1.0), 0.0, 0.0, 0.0],
            };
            self.pass(device, enc, (&self.aa, "fs_aa", false), (&aa_view, [w, h]), &src_view, &self.black, &u, true, &mut hook);
            &aa_view
        } else {
            &src_view
        };
        let views: Vec<wgpu::TextureView> = s.levels.iter().map(|t| t.create_view(&Default::default())).collect();
        let bloom = p.bloom > 0.0 && !views.is_empty();
        if bloom {
            // Down: scene -> level 0 (bright parts) -> 1 -> ... -> last.
            let mut from: (&wgpu::TextureView, u32, u32) = (scene, w, h);
            for (i, v) in views.iter().enumerate() {
                let u = Uniforms {
                    src_size: [from.1 as f32, from.2 as f32],
                    src_texel: [1.0 / from.1 as f32, 1.0 / from.2 as f32],
                    bloom: [0.8, 0.5, 0.0, 0.0],
                    misc: [0.0; 4],
                };
                let pipe = if i == 0 { (&self.bright, "fs_bright", false) } else { (&self.down, "fs_down", false) };
                let size = [s.levels[i].width(), s.levels[i].height()];
                self.pass(device, enc, pipe, (v, size), from.0, &self.black, &u, true, &mut hook);
                from = (v, s.levels[i].width(), s.levels[i].height());
            }
            // Up: last -> ... -> 0, each added onto the next larger level.
            for i in (1..views.len()).rev() {
                let t = &s.levels[i];
                let u = Uniforms {
                    src_size: [t.width() as f32, t.height() as f32],
                    src_texel: [1.0 / t.width() as f32, 1.0 / t.height() as f32],
                    bloom: [0.0; 4],
                    misc: [0.0; 4],
                };
                let size = [s.levels[i - 1].width(), s.levels[i - 1].height()];
                self.pass(device, enc, (&self.up, "fs_up", true), (&views[i - 1], size), &views[i], &self.black, &u, false, &mut hook);
            }
        }
        let u = Uniforms {
            src_size: [w as f32, h as f32],
            src_texel: [1.0 / w as f32, 1.0 / h as f32],
            // Spread over the levels' sum: about 0.08 of the glow added.
            bloom: [0.0, 0.0, if bloom { 0.08 * p.bloom / views.len() as f32 } else { 0.0 }, 0.0],
            misc: [0.0, 0.035 * p.grain, p.grade.is_some() as u32 as f32, (p.frame % 1_000_000) as f32],
        };
        let bloom_view = if bloom { &views[0] } else { &self.black };
        // The final pass reads the scene at binding 3 and the bloom at 1.
        let bind = self.bind(device, &u, bloom_view, scene);
        if let Some(h) = hook.as_mut() {
            let fp = self.fs_pass("fs_final", false, (&s.out_view, [w, h_of(&s.out)]), &u, bloom_view, scene);
            hand_over(enc, &s.out_view, true, &bind);
            if h(enc, &fp) {
                return Some(&self.sized.as_ref().expect("sized").out_view);
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post final"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &s.out_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.fin);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        Some(&self.sized.as_ref().expect("sized").out_view)
    }

    /// The chain's output texture (for tests and captures).
    pub fn output(&self) -> Option<&wgpu::Texture> {
        self.sized.as_ref().map(|s| &s.out)
    }

    fn bind(&self, device: &wgpu::Device, u: &Uniforms, src: &wgpu::TextureView, scene: &wgpu::TextureView) -> wgpu::BindGroup {
        let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("post uniforms"),
            contents: bytemuck::bytes_of(u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ubuf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(src),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(scene),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&self.lut_view),
                },
            ],
        })
    }

    /// One pass for the native backend: bindings as [`Post::bind`] makes.
    fn fs_pass<'a>(
        &'a self,
        entry: &'static str,
        additive: bool,
        dst: (&'a wgpu::TextureView, [u32; 2]),
        u: &'a Uniforms,
        src: &'a wgpu::TextureView,
        scene: &'a wgpu::TextureView,
    ) -> FsPass<'a> {
        FsPass {
            shader: FsShader::Post,
            entry,
            blend: additive.then_some((wgpu::BlendFactor::One, wgpu::BlendFactor::One, wgpu::BlendOperation::Add)),
            format: FORMAT,
            dst: dst.0,
            size: dst.1,
            viewport: None,
            uniforms: bytemuck::bytes_of(u),
            bindings: vec![
                (1, FsBinding::Texture(src)),
                (2, FsBinding::LinearClamp),
                (3, FsBinding::Texture(scene)),
                (4, FsBinding::Texture(&self.lut_view)),
            ],
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn pass(
        &self,
        device: &wgpu::Device,
        enc: &mut wgpu::CommandEncoder,
        pipe: (&wgpu::RenderPipeline, &'static str, bool),
        dst: (&wgpu::TextureView, [u32; 2]),
        src: &wgpu::TextureView,
        scene: &wgpu::TextureView,
        u: &Uniforms,
        clear: bool,
        hook: &mut Hook,
    ) {
        let bind = self.bind(device, u, src, scene);
        if let Some(h) = hook.as_mut() {
            let fp = self.fs_pass(pipe.1, pipe.2, dst, u, src, scene);
            hand_over(enc, dst.0, clear, &bind);
            if h(enc, &fp) {
                return;
            }
        }
        let (pipe, dst) = (pipe.0, dst.0);
        let clear = clear && hook.is_none();
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("post"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if clear {
                        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn h_of(t: &wgpu::Texture) -> u32 {
    t.height()
}

/// Ends wgpu's use of `dst` (cleared to black or loaded) with `bind` set,
/// so the textures it reads are in their shader-read layout (see
/// `native_gs`).
pub(crate) fn hand_over(enc: &mut wgpu::CommandEncoder, dst: &wgpu::TextureView, clear: bool, bind: &wgpu::BindGroup) {
    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("fs hand-over"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: dst,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load },
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_bind_group(0, bind, &[]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        pollster::block_on(adapter.request_device(&Default::default())).ok()
    }

    fn f16(v: f32) -> u16 {
        // Enough for 0..=1 test values.
        let b = v.to_bits();
        if v == 0.0 {
            return 0;
        }
        let e = ((b >> 23) & 0xff) as i32 - 127 + 15;
        let m = (b >> 13) & 0x3ff;
        ((e as u32) << 10 | m) as u16
    }

    fn from_f16(h: u16) -> f32 {
        let e = ((h >> 10) & 0x1f) as i32;
        let m = (h & 0x3ff) as f32 / 1024.0;
        if e == 0 {
            m * 2f32.powi(-14)
        } else {
            (1.0 + m) * 2f32.powi(e - 15)
        }
    }

    /// Uploads an RGB picture (alpha 1), runs the chain, reads it back.
    fn run(dev: &wgpu::Device, q: &wgpu::Queue, w: u32, h: u32, px: &[[f32; 3]], p: &Params) -> Vec<[f32; 3]> {
        let src = tex(dev, "src", w, h, FORMAT, true);
        let data: Vec<u16> = px.iter().flat_map(|c| [f16(c[0]), f16(c[1]), f16(c[2]), f16(1.0)]).collect();
        q.write_texture(
            src.as_image_copy(),
            bytemuck::cast_slice(&data),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 8),
                rows_per_image: None,
            },
            src.size(),
        );
        let mut post = Post::new(dev);
        let mut enc = dev.create_command_encoder(&Default::default());
        assert!(post.run(dev, q, &mut enc, &src, p).is_some());
        let out = post.output().unwrap();
        let row = (w * 8).div_ceil(256) * 256;
        let buf = dev.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            out.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            out.size(),
        );
        q.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let m = buf.slice(..).get_mapped_range().unwrap();
        let mut v = Vec::new();
        for y in 0..h {
            let r: &[u16] = bytemuck::cast_slice(&m[(y * row) as usize..(y * row + w * 8) as usize]);
            for x in 0..w as usize {
                v.push([from_f16(r[x * 4]), from_f16(r[x * 4 + 1]), from_f16(r[x * 4 + 2])]);
            }
        }
        v
    }

    #[test]
    fn post_chain_effects() {
        let Some((dev, q)) = gpu() else {
            eprintln!("no GPU: skipped");
            return;
        };
        let (w, h) = (64u32, 64u32);
        // Grey with a white block in the middle and a hard diagonal edge.
        let px: Vec<[f32; 3]> = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                if (28..36).contains(&x) && (28..36).contains(&y) {
                    [1.0; 3]
                } else if x > y {
                    [0.2; 3]
                } else {
                    [0.0; 3]
                }
            })
            .collect();
        let at = |v: &[[f32; 3]], x: u32, y: u32| v[(y * w + x) as usize];

        // Inverting grade: every channel through 255 - i.
        let mut inv = [[0u8; 3]; 256];
        for (i, c) in inv.iter_mut().enumerate() {
            *c = [255 - i as u8; 3];
        }
        let g = run(&dev, &q, w, h, &px, &Params { grade: Some(&inv), ..Default::default() });
        assert!((at(&g, 2, 60)[0] - 1.0).abs() < 0.01, "black -> white: {:?}", at(&g, 2, 60));
        assert!((at(&g, 60, 2)[0] - 0.8).abs() < 0.01, "0.2 -> 0.8: {:?}", at(&g, 60, 2));

        // Bloom: light spills around the white block onto the dark side.
        let b = run(&dev, &q, w, h, &px, &Params { bloom: 1.0, ..Default::default() });
        let near = at(&b, 26, 40)[0];
        assert!(near > 0.0 && near < 0.5, "glow next to the block: {near}");
        assert!(at(&b, 2, 60)[0] < near, "less glow far away");
        assert!((at(&b, 32, 32)[0] - 1.0).abs() < 0.01);

        // Edge smoothing: the diagonal edge gets in-between values; flat
        // areas stay as they are.
        let a = run(&dev, &q, w, h, &px, &Params { aa: 1.0, ..Default::default() });
        let mut between = 0;
        for i in 5..25 {
            for (x, y) in [(i, i), (i + 1, i), (i, i + 1)] {
                let v = at(&a, x, y)[0];
                if v > 0.01 && v < 0.19 {
                    between += 1;
                }
            }
        }
        assert!(between > 10, "smoothed edge pixels: {between}");
        assert!((at(&a, 60, 2)[0] - 0.2).abs() < 0.001);
        assert_eq!(at(&a, 2, 60)[0], 0.0);

        // Grain: small changes, different between frames.
        let g1 = run(&dev, &q, w, h, &px, &Params { grain: 1.0, frame: 1, ..Default::default() });
        let g2 = run(&dev, &q, w, h, &px, &Params { grain: 1.0, frame: 2, ..Default::default() });
        let mut diff = 0;
        for y in 0..h {
            for x in 40..w {
                if y < x {
                    let d = (at(&g1, x, y)[0] - 0.2).abs();
                    assert!(d < 0.03, "grain too strong: {d}");
                    if at(&g1, x, y)[0] != at(&g2, x, y)[0] {
                        diff += 1;
                    }
                }
            }
        }
        assert!(diff > 100, "grain moves between frames: {diff}");
    }
}
