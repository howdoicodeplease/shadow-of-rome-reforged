//! Native post effects (`Item::Post`): the game's own screen effects
//! (`classSCREFC`, by `SCREFC_ID_*`) drawn from their parameters instead
//! of their GS sprite strips.
//!
//! The capture (`sor-machine` `native/post.rs`) takes an effect off the GS
//! path whole and hands its work (`PostDraw::wk`) and some game state
//! (`PostDraw::env`). Here the effect draws into the frame it applies to:
//! context 1's frame and depth buffer at the item's mark, the ones the
//! scene was drawn into.
//!
//! Each group of effects has its own file and a `draw(&mut PostCtx) ->
//! bool` (false: not drawn, counted in the stats) plus `IDS`, the effects
//! it draws:
//! - `post_glow.rs`: directional glow 7, light scattering 12, light glare
//!   13, lens flare 14.
//! - `post_color.rs`: gradation fog 5, random noise 11, colour correction
//!   16, heat haze 17.
//! - `post_edge.rs`: edge detect 2, depth of field 3, anti-flicker 6, edge
//!   antialias 10.
//! - `post_focus.rs`: focus 4, star glare 8, bloom glow 15, after image 22.
//! - `post_misc.rs`: water 18, procedural mist 19, cross fade 20,
//!   thermography 23.
//!
//! Frame values are stored the way the GS path keeps them (see `gs.wgsl`):
//! the target is `Rgba16Float` with red, green, blue as `value / 255` and
//! alpha as `value / 128`; depth is `Depth32Float` holding `z / 2^bits`
//! (`PostCtx::zbits`).

use sor_fast::HashMap;

use sor_gs::draw::NativeCtx;
use sor_gs::LocalMemory;
use sor_native::items::PostDraw;

use crate::{Batch, Renderer, DEPTH_FORMAT, TARGET_FORMAT};

/// Effects with a native pass, a bit per `SCREFC_ID_*`.
pub(crate) fn native_passes() -> u32 {
    crate::post_glow::IDS | crate::post_color::IDS | crate::post_edge::IDS | crate::post_focus::IDS | crate::post_misc::IDS
}

#[cfg(test)]
mod pass_ids_tests {
    #[test]
    fn sor_native_knows_the_passes() {
        assert_eq!(super::native_passes(), sor_native::post::NATIVE_PASS_IDS);
    }
}

/// Textures and pipelines the native effects keep between frames.
#[derive(Default)]
pub(crate) struct PostPool {
    textures: HashMap<(&'static str, u32), gpu::Texture>,
    pipelines: HashMap<(&'static str, bool), gpu::RenderPipeline>,
    samplers: HashMap<bool, gpu::Sampler>,
    /// Effects not drawn, by id (`SOR_NATIVE_TRACE` prints them once).
    pub skipped: [u64; 24],
    pub drawn: [u64; 24],
}

/// What a native effect draws with (not every group uses every field).
#[allow(dead_code)]
pub(crate) struct PostCtx<'a> {
    pub device: &'a gpu::Device,
    pub queue: &'a gpu::Queue,
    pub enc: &'a mut gpu::CommandEncoder,
    pub draw: &'a PostDraw,
    /// The frame the effect applies to (render attachment, sampled, copy
    /// source and destination).
    pub color: &'a gpu::Texture,
    pub color_view: &'a gpu::TextureView,
    /// The frame's depth buffer (render attachment, copy source). Sample a
    /// copy: [`PostCtx::depth_copy`].
    pub depth: Option<&'a gpu::Texture>,
    pub depth_view: Option<&'a gpu::TextureView>,
    /// Bits of the depth format (32, 24 or 16): depth `d` is GS z
    /// `d * 2^zbits`.
    pub zbits: f32,
    /// The frame's size in GS pixels and in texture pixels (larger when
    /// the renderer draws above PS2 resolution).
    pub gs: [u32; 2],
    pub px: [u32; 2],
    /// Capture frame number.
    pub frame: u64,
    pub pool: &'a mut PostPool,
    /// Set by a pass that blends into the frame with possible overflow: the
    /// area (GS pixels: x0, y0, x1, y1) the renderer clamps to 0..=255 later.
    pub dirty: Option<[u32; 4]>,
    /// Every frame buffer the renderer holds, for effects that read another
    /// one (see [`PostCtx::target_at`]).
    pub targets: &'a HashMap<u32, crate::Target>,
}

impl PostCtx<'_> {
    /// The frame buffer that starts at page `fbp` (any width), with its
    /// size in GS pixels: what a GS texture at `TBP0 = fbp * 32` reads
    /// (the anti-flicker pass reads the display buffer this way).
    #[allow(dead_code)]
    pub fn target_at(&self, fbp: u32) -> Option<(&gpu::Texture, [u32; 2])> {
        let mut keys: Vec<u32> = self.targets.keys().copied().filter(|k| k & 0xffff == fbp).collect();
        keys.sort_unstable();
        let t = &self.targets[keys.first()?];
        Some((&t.tex, [t.width, t.height]))
    }

    /// A texture kept under `key` (and `slot`) between calls and frames,
    /// remade when the size or format changes. Usage: render attachment,
    /// sampled, copy source and destination.
    pub fn scratch(&mut self, key: &'static str, slot: u32, size: [u32; 2], format: gpu::TextureFormat) -> gpu::Texture {
        let size = [size[0].max(1), size[1].max(1)];
        if let Some(t) = self.pool.textures.get(&(key, slot)) {
            if t.width() == size[0] && t.height() == size[1] && t.format() == format {
                return t.clone();
            }
        }
        let usage = if format == DEPTH_FORMAT {
            gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC | gpu::TextureUsages::COPY_DST | gpu::TextureUsages::RENDER_ATTACHMENT
        } else {
            gpu::TextureUsages::RENDER_ATTACHMENT
                | gpu::TextureUsages::TEXTURE_BINDING
                | gpu::TextureUsages::COPY_SRC
                | gpu::TextureUsages::COPY_DST
        };
        let t = self.device.create_texture(&gpu::TextureDescriptor {
            label: Some(key),
            size: gpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.pool.textures.insert((key, slot), t.clone());
        t
    }

    /// A copy of the frame as it is now (same size and format), to sample
    /// while drawing into the frame.
    pub fn frame_copy(&mut self) -> gpu::Texture {
        let t = self.scratch("post frame copy", 0, self.px, TARGET_FORMAT);
        self.enc.copy_texture_to_texture(
            self.color.as_image_copy(),
            t.as_image_copy(),
            gpu::Extent3d { width: self.px[0], height: self.px[1], depth_or_array_layers: 1 },
        );
        t
    }

    /// The frame as it is now, kept beside [`PostCtx::frame_copy`]'s copy
    /// (which the effects overwrite), for [`apply_strength`].
    fn keep_frame(&mut self, slot: u32) -> gpu::Texture {
        let t = self.scratch("post strength", slot, self.px, TARGET_FORMAT);
        self.enc.copy_texture_to_texture(
            self.color.as_image_copy(),
            t.as_image_copy(),
            gpu::Extent3d { width: self.px[0], height: self.px[1], depth_or_array_layers: 1 },
        );
        t
    }

    /// A sampleable copy of the depth buffer as it is now (`Depth32Float`,
    /// see [`PostCtx::zbits`]), or None without one.
    pub fn depth_copy(&mut self) -> Option<gpu::Texture> {
        let d = self.depth?;
        let size = [d.width(), d.height()];
        let t = self.scratch("post depth copy", 0, size, DEPTH_FORMAT);
        self.enc.copy_texture_to_texture(
            d.as_image_copy(),
            t.as_image_copy(),
            gpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );
        Some(t)
    }

    /// A sampler: linear filtering or nearest, clamped to the edge.
    pub fn sampler(&mut self, linear: bool) -> gpu::Sampler {
        let device = self.device;
        self.pool
            .samplers
            .entry(linear)
            .or_insert_with(|| {
                let f = if linear { gpu::FilterMode::Linear } else { gpu::FilterMode::Nearest };
                device.create_sampler(&gpu::SamplerDescriptor {
                    label: Some("post sampler"),
                    mag_filter: f,
                    min_filter: f,
                    ..Default::default()
                })
            })
            .clone()
    }

    /// A pipeline made once under `key` by `make`.
    pub fn pipeline(&mut self, key: &'static str, make: impl FnOnce(&gpu::Device) -> gpu::RenderPipeline) -> gpu::RenderPipeline {
        let device = self.device;
        self.pool.pipelines.entry((key, hd_effects())).or_insert_with(|| make(device)).clone()
    }
}

/// PC setting "Screen effects": `true` (Modern, default) draws the game's
/// glow, bloom, glare and focus effects with full-resolution sampling: the
/// frame is averaged over each work texel's whole footprint going in
/// (no shimmer on bright edges), and the small work buffers come back out
/// with a smooth B-spline filter and without the GS's 8-bit steps (no
/// blocks or banding at 4K). Their size, shape and strength are the
/// game's. `false` (PS2): exactly as the GS drew them.
/// Always on: the PS2 way (low-res work buffers read back with the GS's
/// 8-bit steps) only made the effects blocky and banded, so it is gone
/// (Dec 21: no original option for PS2 faults).
pub fn hd_effects() -> bool {
    true
}

/// WGSL shared by the passes that honour [`hd_effects`]: `const HD`, a
/// footprint average and a B-spline (bicubic) sample.
pub(crate) fn hd_prelude() -> String {
    format!(
        "const HD: bool = {};\n{}",
        hd_effects(),
        r#"
// Mean of `t` over the rectangle [lo, hi) in normalised coordinates, from
// a 4x4 grid of bilinear taps (each a 2x2 box): the whole footprint of a
// work texel at any render size.
fn hd_area(t: texture_2d<f32>, s: sampler, lo: vec2<f32>, hi: vec2<f32>) -> vec4<f32> {
    var acc = vec4<f32>(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let f = (vec2<f32>(f32(x), f32(y)) + 0.5) / 4.0;
            acc += textureSampleLevel(t, s, mix(lo, hi, f), 0.0);
        }
    }
    return acc / 16.0;
}

// Cubic B-spline sample at normalised `uv` from four bilinear taps: smooth
// (no blocks, no diamond pattern) when a small buffer covers a big frame.
fn hd_bicubic(t: texture_2d<f32>, s: sampler, uv: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(t));
    let p = uv * size - 0.5;
    let i = floor(p);
    let f = p - i;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w2 = (1.0 + 3.0 * f + 3.0 * f2 - 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    let h0 = (i - 1.0 + w1 / g0 + 0.5) / size;
    let h1 = (i + 1.0 + w3 / g1 + 0.5) / size;
    return g0.y * (g0.x * textureSampleLevel(t, s, vec2<f32>(h0.x, h0.y), 0.0) + g1.x * textureSampleLevel(t, s, vec2<f32>(h1.x, h0.y), 0.0))
         + g1.y * (g0.x * textureSampleLevel(t, s, vec2<f32>(h0.x, h1.y), 0.0) + g1.x * textureSampleLevel(t, s, vec2<f32>(h1.x, h1.y), 0.0));
}
"#
    )
}

/// A full-screen pass helper: the vertex stage of [`FULLSCREEN_VS`] with
/// the fragment entry `fs` of `module`, auto layout, one colour target.
pub(crate) fn fullscreen_pipeline(
    device: &gpu::Device,
    label: &str,
    module: &gpu::ShaderModule,
    fs: &str,
    format: gpu::TextureFormat,
    blend: Option<gpu::BlendState>,
) -> gpu::RenderPipeline {
    device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: None,
        vertex: gpu::VertexState {
            module,
            entry_point: Some("fullscreen_vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(gpu::FragmentState {
            module,
            entry_point: Some(fs),
            targets: &[Some(gpu::ColorTargetState { format, blend, write_mask: gpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        primitive: gpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: gpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// WGSL for a full-screen triangle (`fullscreen_vs`, draw 3 vertices):
/// `uv` 0..1 across the target, top-left origin. Prepend it to a shader
/// that uses [`fullscreen_pipeline`].
pub(crate) const FULLSCREEN_VS: &str = r#"
struct FsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn fullscreen_vs(@builtin(vertex_index) i: u32) -> FsOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: FsOut;
    o.pos = vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
    o.uv = p;
    return o;
}
"#;

/// Runs one render pass into `view` with `pipeline` and `bind` (group 0),
/// drawing `vertices` vertices (3 for [`FULLSCREEN_VS`]). `clear`: clear
/// to transparent first, else load.
pub(crate) fn run_pass(
    enc: &mut gpu::CommandEncoder,
    label: &str,
    view: &gpu::TextureView,
    clear: bool,
    pipeline: &gpu::RenderPipeline,
    bind: &gpu::BindGroup,
    vertices: u32,
) {
    let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(gpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: gpu::Operations {
                load: if clear { gpu::LoadOp::Clear(gpu::Color::TRANSPARENT) } else { gpu::LoadOp::Load },
                store: gpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind, &[]);
    pass.draw(0..vertices, 0..1);
}

/// The picture with the effect (`after`), the one before it (`before`) and
/// how strong the effect is wanted: 0 as before, 1 the effect as the game
/// has it, 2 its change twice.
const STRENGTH_FS: &str = r#"
@group(0) @binding(0) var before: texture_2d<f32>;
@group(0) @binding(1) var after: texture_2d<f32>;
@group(0) @binding(2) var<uniform> strength: vec4<f32>;

@fragment
fn fs_strength(i: FsOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.pos.xy);
    let a = textureLoad(before, p, 0);
    let b = textureLoad(after, p, 0);
    // Under 100% it is between the two. Over it, light it adds is added
    // again and what it darkens is darkened by the same share again (taken
    // off twice, a strong grade would leave black).
    let part = mix(a.rgb, b.rgb, strength.x);
    let again = b.rgb * pow(clamp(b.rgb / max(a.rgb, vec3<f32>(1e-4)), vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(strength.x - 1.0));
    let over = select(part, again, b.rgb < a.rgb);
    let top = max(vec3<f32>(1.0), max(a.rgb, b.rgb));
    return vec4<f32>(clamp(select(part, over, strength.x > 1.0), vec3<f32>(0.0), top), b.a);
}
"#;

/// F1 > Effects > Strength for an effect just drawn over `before`.
fn apply_strength(c: &mut PostCtx, before: &gpu::Texture, strength: f32) {
    let after = c.keep_frame(1);
    let buf = c.device.create_buffer(&gpu::BufferDescriptor {
        label: Some("post strength"),
        size: 16,
        usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    c.queue.write_buffer(&buf, 0, bytemuck::cast_slice(&[strength, 0.0, 0.0, 0.0f32]));
    let pipe = c.pipeline("post strength", |device| {
        let module = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("post strength"),
            source: gpu::ShaderSource::Wgsl(format!("{FULLSCREEN_VS}\n{STRENGTH_FS}").into()),
        });
        fullscreen_pipeline(device, "post strength", &module, "fs_strength", TARGET_FORMAT, None)
    });
    let (va, vb) = (before.create_view(&Default::default()), after.create_view(&Default::default()));
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some("post strength"),
        layout: &pipe.get_bind_group_layout(0),
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: gpu::BindingResource::TextureView(&va) },
            gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&vb) },
            gpu::BindGroupEntry { binding: 2, resource: buf.as_entire_binding() },
        ],
    });
    run_pass(c.enc, "post strength", c.color_view, false, &pipe, &bind, 3);
}

impl Renderer {
    /// Draws a native post effect (or nothing, for an effect taken over to
    /// be left out).
    pub(crate) fn draw_post(
        &mut self,
        enc: &mut gpu::CommandEncoder,
        b: &mut Batch,
        p: &PostDraw,
        ctx: &NativeCtx,
        mem: &LocalMemory,
        frame: u64,
    ) {
        let _prof = crate::prof::time(crate::prof::Part::Post);
        if !p.draw {
            return;
        }
        // attr 0x800: the effect's update found nothing to draw (a light
        // off screen or hidden) and the game skips the module this frame.
        // Cross fade 20 captures the frame on its first frame (attr 0x4000)
        // while drawing nothing (0x800).
        let id = p.id();
        if p.u32(4) & 0x800 != 0 && !(id == 20 && p.u32(4) & 0x4000 != 0) {
            return;
        }
        // The cutscene bars are left out: the effect covers their lines too.
        let opened = self.wide.bars_hidden.then(|| {
            let mut p = p.clone();
            p.env.open_scissor(self.display.1);
            p
        });
        let p = opened.as_ref().unwrap_or(p);
        // Context 1 at the mark: the scene's frame and depth buffer (the
        // effects draw through context 2 into the same frame).
        let c1 = ctx.env.ctx[0];
        let (fbp, fbw, fpsm) = (c1.frame.fbp(), c1.frame.fbw(), c1.frame.psm());
        let zpsm = c1.zbuf.psm();
        // The PC frame: on the picture (`pc_frame`); the displayed buffer
        // an effect reads is the picture shown.
        let mut swapped = None;
        let (key, zkey, tw, th) = match self.pc_prep(enc, b, crate::tkey(fbp, fbw)) {
            Some((k, z, w, h, _)) => {
                if std::env::var("SOR_PC_SKIP_POST").is_ok_and(|v| v.split(',').any(|x| x.trim().parse() == Ok(id))) {
                    return;
                }
                if id == 6 {
                    swapped = self.pc_display_swap(None);
                }
                (k, z, w, h)
            }
            None => {
                let key = self.ensure_target(enc, b, fbp, fbw, fpsm, c1.scissor.y1() + 1, mem);
                let (tw, th) = {
                    let t = &self.targets[&key];
                    (t.width, t.height)
                };
                let zkey = self.ensure_depth(enc, b, c1.zbuf.zbp(), zpsm, tw, th);
                (key, zkey, tw, th)
            }
        };
        // Everything drawn so far must be in the frame first.
        self.flush(enc, b);
        self.rhi_flush(enc);
        let zbits = match zpsm {
            sor_gs::regs::psm::Z32 => 32.0,
            sor_gs::regs::psm::Z24 => 24.0,
            _ => 16.0,
        };
        let t = &self.targets[&key];
        let d = self.depths.get(&zkey);
        let mut pc = PostCtx {
            device: &self.device,
            queue: &self.queue,
            enc,
            draw: p,
            color: &t.tex,
            color_view: &t.view,
            depth: d.map(|d| &d._tex),
            depth_view: d.map(|d| &d.view),
            zbits,
            gs: [tw, th],
            px: [t.tex.width(), t.tex.height()],
            frame,
            pool: &mut self.post_native,
            dirty: None,
            targets: &self.targets,
        };
        // The strength set for it (1: as the game has it, nothing more to do).
        let strength = crate::effects::game_strength(id, self.settings.effects, &self.settings.effect_strength);
        let before = (strength != 1.0).then(|| pc.keep_frame(0));
        let drawn = if crate::post_glow::IDS & (1 << id) != 0 {
            crate::post_glow::draw(&mut pc)
        } else if crate::post_color::IDS & (1 << id) != 0 {
            crate::post_color::draw(&mut pc)
        } else if crate::post_edge::IDS & (1 << id) != 0 {
            crate::post_edge::draw(&mut pc)
        } else if crate::post_focus::IDS & (1 << id) != 0 {
            crate::post_focus::draw(&mut pc)
        } else if crate::post_misc::IDS & (1 << id) != 0 {
            crate::post_misc::draw(&mut pc)
        } else {
            false
        };
        if let Some(before) = before.filter(|_| drawn) {
            apply_strength(&mut pc, &before, strength);
        }
        if let (Some(r), Some(t)) = (pc.dirty, self.targets.get_mut(&key)) {
            if r[0] < r[2] && r[1] < r[3] {
                t.dirty = if t.unclamped {
                    [t.dirty[0].min(r[0]), t.dirty[1].min(r[1]), t.dirty[2].max(r[2]), t.dirty[3].max(r[3])]
                } else {
                    r
                };
                t.unclamped = true;
            }
        }
        // Only put back a swap made above: `pc_display_swap(None)` makes a
        // new one. Called for every effect, it left the picture shown
        // swapped out after an odd number of effects in a tick: the HUD
        // over the displayed buffer (black) on every game frame.
        if swapped.is_some() {
            self.pc_display_swap(swapped);
        }
        let i = (id as usize).min(23);
        if drawn {
            self.post_native.drawn[i] += 1;
            self.work[0] += 1;
        } else {
            if self.post_native.skipped[i] == 0 && std::env::var_os("SOR_NATIVE_TRACE").is_some() {
                eprintln!("native post: effect {id} ({}) not drawn", sor_native::post::NAMES[i]);
            }
            self.post_native.skipped[i] += 1;
        }
    }
}

#[cfg(test)]
mod shader_tests {
    /// The effect shaders parse and validate as they are built (they are
    /// otherwise only compiled when an area turns the effect on).
    #[test]
    fn effect_shaders_validate() {
        let vs = super::FULLSCREEN_VS;
        let pre = super::hd_prelude();
        let (g0, g1) = crate::post_glow::glare::shader_halves();
        let srcs = [
            ("focus", format!("{pre}\n{vs}\n{}", crate::post_focus::SHADER)),
            ("glow", format!("{pre}\n{vs}\n{}", crate::post_glow::SHADER)),
            ("glare cover", format!("{vs}\n{g0}")),
            ("glare shape", format!("{g1}")),
            ("scatter", crate::post_glow::scatter::SHADER.to_string()),
            ("strength", format!("{vs}\n{}", super::STRENGTH_FS)),
        ];
        for (name, src) in srcs {
            let m = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
                .validate(&m)
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
    }
}
