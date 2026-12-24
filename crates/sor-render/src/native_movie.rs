//! Movies the PC way (`Item::Movie` with the decoder's own picture).
//!
//! The PS2 way: the IPU wrote each decoded picture into guest memory as
//! RGBA macroblocks, the game uploaded one field of them into the frame
//! buffer through the GS, and we copied those pixels back out. Here the
//! decoder's YCbCr planes (`sor_platform::mpeg::HostPicture`, one field)
//! go straight into three GPU textures and a small shader turns them into
//! colour while drawing the movie's rectangle at the frame's full
//! resolution (filtered, no 16x16 blocks).
//!
//! HD movies: when the enhance step's pack (`game/movies-hd`) has the
//! movie, its frame for the same field (`2 x picture + half`) is drawn
//! instead, decoded ahead on its own thread (`sor_platform::hdmovie`). A
//! frame not decoded yet (the first moments of a movie, or after a jump)
//! shows the original field.
//!
//! Captions painted into a movie's picture are taken out of it and drawn as
//! text ([`crate::movie_caption`]).

use std::path::PathBuf;
use std::sync::Arc;

use sor_gs::LocalMemory;
use sor_native::items::{MovieFrame, MovieSource};
use sor_platform::hdmovie::{HdMovie, HdPack};

use crate::movie_caption::{self, Art};
use crate::{Batch, Renderer, TARGET_FORMAT};

const SHADER: &str = r#"
struct U {
    // The movie's rectangle in target pixels (x0, y0, x1, y1).
    rect: vec4<f32>,
    // The caption's place in the movie (x0, y0, x1, y1, 0..1), its colour
    // and how strongly it shows.
    text: vec4<f32>,
    ink: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var ty: texture_2d<f32>;
@group(0) @binding(2) var tcb: texture_2d<f32>;
@group(0) @binding(3) var tcr: texture_2d<f32>;
@group(0) @binding(4) var smp: sampler;
@group(0) @binding(5) var tink: texture_2d<f32>;
@group(0) @binding(6) var thalo: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = (pos.xy - u.rect.xy) / (u.rect.zw - u.rect.xy);
    let y = textureSample(ty, smp, uv).r * 255.0;
    let cb = textureSample(tcb, smp, uv).r * 255.0 - 128.0;
    let cr = textureSample(tcr, smp, uv).r * 255.0 - 128.0;
    // ITU-R BT.601 studio range to full range, as the IPU's colour
    // conversion (`sor_platform::mpeg::ycbcr_to_rgb`).
    let l = (y - 16.0) * 298.0 / 256.0;
    let rgb = vec3<f32>(l + 409.0 / 256.0 * cr, l - (100.0 * cb + 208.0 * cr) / 256.0, l + 516.0 / 256.0 * cb);
    var c = clamp(rgb, vec3<f32>(0.0), vec3<f32>(255.0)) / 255.0;
    let q = (uv - u.text.xy) / (u.text.zw - u.text.xy);
    let ink = textureSample(tink, smp, q).r;
    let halo = textureSample(thalo, smp, q).r;
    if (all(q > vec2<f32>(0.0)) && all(q < vec2<f32>(1.0))) {
        c = c * (1.0 - halo * u.ink.a);
        c = mix(c, u.ink.rgb, ink * u.ink.a);
    }
    // Target units: colour value / 255, alpha value / 128 (opaque 0x80).
    return vec4<f32>(c, 1.0);
}
"#;

/// Three planes on the GPU at one size.
struct Planes {
    size: [u32; 4],
    tex: [gpu::Texture; 3],
    views: [gpu::TextureView; 3],
}

/// A caption on the GPU.
struct CaptionTex {
    caption: usize,
    movie: [u32; 2],
    uv: [f32; 4],
    views: [gpu::TextureView; 2],
}

#[derive(Default)]
pub(crate) struct MovieGpu {
    pipe: Option<(gpu::RenderPipeline, gpu::Sampler)>,
    planes: Option<Planes>,
    /// HD movies on (F1 Movies "HD").
    pub hd_on: bool,
    pack: Option<HdPack>,
    pack_dir: Option<PathBuf>,
    playing: Option<((u8, u16), HdMovie)>,
    caption: Option<CaptionTex>,
    /// Bound when no caption shows.
    no_caption: Option<[gpu::TextureView; 2]>,
    /// Fields drawn from the decoder's planes / from the HD pack.
    pub drawn: u64,
    pub drawn_hd: u64,
}

/// The planes to draw: (luma size, chroma size, y, cb, cr).
type Src<'a> = ([u32; 2], [u32; 2], &'a [u8], &'a [u8], &'a [u8]);

impl MovieGpu {
    /// The HD pack folder (`game/movies-hd`); read when a movie first needs it.
    pub fn set_pack_dir(&mut self, dir: Option<PathBuf>) {
        if self.pack_dir != dir {
            self.pack_dir = dir;
            self.pack = None;
            self.playing = None;
        }
    }

    fn hd_frame(&mut self, src: &MovieSource) -> Option<sor_platform::hdmovie::HdFrame> {
        if !self.hd_on {
            self.playing = None;
            return None;
        }
        if self.pack.is_none() {
            let dir = self.pack_dir.as_ref()?;
            self.pack = Some(HdPack::open(dir).unwrap_or_default());
        }
        let id = (src.bank, src.index);
        let want = src.hd_frame();
        // A new movie, the same one from further back (a restart, a loaded
        // snapshot) or far ahead: decode from the closed GOP holding the
        // field wanted.
        let restart = match &mut self.playing {
            Some((pid, m)) if *pid == id => {
                m.frame(want);
                m.held().is_some_and(|h| want + 2 < h || want > h + 180)
            }
            _ => true,
        };
        if restart {
            self.playing = None;
            let m = self.pack.as_ref()?.movie_at(src.bank, src.index, want)?;
            self.playing = Some((id, m));
        }
        let (_, m) = self.playing.as_mut()?;
        let f = m.frame(want)?;
        // Behind (still catching up): the original field, not a stale frame.
        (f.index + 2 >= want).then(|| f.clone())
    }

    fn pipeline(&mut self, device: &gpu::Device) -> (gpu::RenderPipeline, gpu::Sampler) {
        self.pipe
            .get_or_insert_with(|| {
                let module = device.create_shader_module(gpu::ShaderModuleDescriptor {
                    label: Some("native movie"),
                    source: gpu::ShaderSource::Wgsl(SHADER.into()),
                });
                let pipe = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                    label: Some("native movie"),
                    layout: None,
                    vertex: gpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
                    fragment: Some(gpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs"),
                        targets: &[Some(gpu::ColorTargetState { format: TARGET_FORMAT, blend: None, write_mask: gpu::ColorWrites::ALL })],
                        compilation_options: Default::default(),
                    }),
                    primitive: gpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: gpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                });
                let smp = device.create_sampler(&gpu::SamplerDescriptor {
                    label: Some("native movie"),
                    address_mode_u: gpu::AddressMode::ClampToEdge,
                    address_mode_v: gpu::AddressMode::ClampToEdge,
                    mag_filter: gpu::FilterMode::Linear,
                    min_filter: gpu::FilterMode::Linear,
                    ..Default::default()
                });
                (pipe, smp)
            })
            .clone()
    }

    /// The caption showing in this field, drawn for a movie rectangle of
    /// `movie` pixels: its textures, place and strength.
    fn caption(&mut self, device: &gpu::Device, queue: &gpu::Queue, src: Option<&MovieSource>, movie: [u32; 2]) -> ([gpu::TextureView; 2], [f32; 4], f32) {
        let upload = |size: [u32; 2], data: &[u8]| {
            let t = plane(device, size[0], size[1]);
            write_plane(queue, &t, data, size[0], size[1]);
            t.create_view(&Default::default())
        };
        if let Some((i, k)) = src.and_then(|s| movie_caption::showing((s.bank, s.index), s.hd_frame())) {
            if self.caption.as_ref().is_none_or(|c| c.caption != i || c.movie != movie) {
                self.caption = movie_caption::draw(i, movie).map(|a: Art| CaptionTex {
                    caption: a.caption,
                    movie: a.movie,
                    uv: a.uv,
                    views: [upload(a.size, &a.ink), upload(a.size, &a.halo)],
                });
            }
            if let Some(c) = &self.caption {
                return (c.views.clone(), c.uv, k);
            }
        }
        let none = self.no_caption.get_or_insert_with(|| [upload([1, 1], &[0]), upload([1, 1], &[0])]);
        (none.clone(), [0.0, 0.0, 1.0, 1.0], 0.0)
    }

    fn upload(&mut self, device: &gpu::Device, queue: &gpu::Queue, s: &Src<'_>) {
        let size = [s.0[0], s.0[1], s.1[0], s.1[1]];
        if self.planes.as_ref().is_none_or(|p| p.size != size) {
            let tex = [plane(device, size[0], size[1]), plane(device, size[2], size[3]), plane(device, size[2], size[3])];
            let views = [0, 1, 2].map(|i| tex[i].create_view(&Default::default()));
            self.planes = Some(Planes { size, tex, views });
        }
        let p = self.planes.as_ref().expect("made above");
        for (i, (data, w, h)) in [(s.2, size[0], size[1]), (s.3, size[2], size[3]), (s.4, size[2], size[3])].into_iter().enumerate() {
            if data.len() < (w * h) as usize {
                continue;
            }
            write_plane(queue, &p.tex[i], data, w, h);
        }
    }
}

fn plane(device: &gpu::Device, w: u32, h: u32) -> gpu::Texture {
    device.create_texture(&gpu::TextureDescriptor {
        label: Some("movie plane"),
        size: gpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: gpu::TextureDimension::D2,
        format: gpu::TextureFormat::R8Unorm,
        usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn write_plane(queue: &gpu::Queue, tex: &gpu::Texture, data: &[u8], w: u32, h: u32) {
    queue.write_texture(
        gpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: gpu::Origin3d::ZERO, aspect: gpu::TextureAspect::All },
        &data[..(w * h) as usize],
        gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: Some(h) },
        gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}

impl Renderer {
    /// F1 Movies: HD pack on/off and where it is.
    pub fn set_hd_movies(&mut self, on: bool, dir: Option<PathBuf>) {
        self.movie_gpu.hd_on = on;
        self.movie_gpu.set_pack_dir(dir);
    }

    /// Draws a movie field from the decoder's planes (or the HD pack's
    /// frame for it) into the frame buffer at the item's rectangle. False
    /// when the item has no planes (the PS2 way: its RGBA rows are written
    /// as before).
    pub(crate) fn draw_movie_native(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, m: &MovieFrame, mem: &LocalMemory) -> bool {
        let Some(yuv) = &m.yuv else { return false };
        let hd = m.source.as_ref().and_then(|s| self.movie_gpu.hd_frame(s));
        let hd_pic: Option<Arc<sor_platform::hdmovie::Picture>> = hd.as_ref().map(|f| f.pic.clone());
        let src: Src<'_> = match &hd_pic {
            Some(p) => ([p.width, p.height], [p.chroma_width(), p.chroma_height()], &p.y, &p.cb, &p.cr),
            None => ([yuv.width, yuv.height], yuv.chroma, &yuv.y, &yuv.cb, &yuv.cr),
        };
        let clean = m.source.as_ref().and_then(|s| movie_caption::clean((s.bank, s.index), s.hd_frame(), src.0, src.1, [src.2, src.3, src.4]));
        let src: Src<'_> = clean.as_ref().map_or(src, |p| (p.size, p.chroma, &p.y, &p.cb, &p.cr));
        let (gx, gy) = (m.rect[0].max(0.0) as u32, m.rect[1].max(0.0) as u32);
        let (gw, gh) = (m.width, m.height);
        let key = self.ensure_target(enc, b, m.target.fbp, m.target.fbw, m.target.psm, gy + gh, mem);
        if self.targets.get(&key).is_none_or(|t| gy + gh > t.height) {
            return true;
        }
        // Bookkeeping the movie framing reads (`movie_view`), as for a
        // CPU-written picture.
        let r = [gx, gy, gx + gw, gy + gh];
        let e = self.movie_acc.entry(key).or_insert(r);
        *e = [e[0].min(r[0]), e[1].min(r[1]), e[2].max(r[2]), e[3].max(r[3])];
        self.flush(enc, b);
        self.rhi_flush(enc);
        if self.ui.layers.contains_key(&key) {
            self.ui.drop_layer(key);
        }
        self.movie_gpu.upload(&self.device, &self.queue, &src);
        let (pipe, smp) = self.movie_gpu.pipeline(&self.device);
        let t = &self.targets[&key];
        let (sx, sy) = (t.tex.width() as f32 / t.width as f32, t.tex.height() as f32 / t.height as f32);
        let rect = [gx as f32 * sx, gy as f32 * sy, (gx + gw) as f32 * sx, (gy + gh) as f32 * sy];
        let shown = [(rect[2] - rect[0]).round() as u32, (rect[3] - rect[1]).round() as u32];
        let (text, place, strength) = self.movie_gpu.caption(&self.device, &self.queue, m.source.as_ref(), shown);
        let ink = movie_caption::INK;
        let mut bytes = Vec::with_capacity(48);
        for v in rect.into_iter().chain(place).chain([ink[0], ink[1], ink[2], strength]) {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        let ubuf = gpu::util::DeviceExt::create_buffer_init(
            &self.device,
            &gpu::util::BufferInitDescriptor { label: Some("native movie"), contents: &bytes, usage: gpu::BufferUsages::UNIFORM },
        );
        let planes = self.movie_gpu.planes.as_ref().expect("uploaded above");
        let bind = self.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("native movie"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&planes.views[0]) },
                gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(&planes.views[1]) },
                gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&planes.views[2]) },
                gpu::BindGroupEntry { binding: 4, resource: gpu::BindingResource::Sampler(&smp) },
                gpu::BindGroupEntry { binding: 5, resource: gpu::BindingResource::TextureView(&text[0]) },
                gpu::BindGroupEntry { binding: 6, resource: gpu::BindingResource::TextureView(&text[1]) },
            ],
        });
        let x0 = (rect[0].round() as u32).min(t.tex.width());
        let y0 = (rect[1].round() as u32).min(t.tex.height());
        let x1 = (rect[2].round() as u32).min(t.tex.width());
        let y1 = (rect[3].round() as u32).min(t.tex.height());
        if x0 < x1 && y0 < y1 {
            let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("native movie"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &t.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipe);
            pass.set_bind_group(0, &bind, &[]);
            pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            pass.draw(0..3, 0..1);
        }
        if let Some(t) = self.targets.get_mut(&key) {
            t.wrote16 = false;
            t.last_used = self.frame;
        }
        self.fb_copy = None;
        if hd_pic.is_some() {
            self.movie_gpu.drawn_hd += 1;
        } else {
            self.movie_gpu.drawn += 1;
        }
        if sor_fast::env::var_os("SOR_MOVIE_LOG").is_some() && (self.movie_gpu.drawn + self.movie_gpu.drawn_hd) % 30 == 1 {
            eprintln!(
                "[movie] f{} {:?} drawn {} hd {} from {}x{} into {}x{} target px",
                self.frame,
                m.source,
                self.movie_gpu.drawn,
                self.movie_gpu.drawn_hd,
                src.0[0],
                src.0[1],
                x1.saturating_sub(x0),
                y1.saturating_sub(y0)
            );
        }
        true
    }
}
