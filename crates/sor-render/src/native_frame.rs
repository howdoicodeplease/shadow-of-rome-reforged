//! Native frame clear and display copy (`Item::Frame`, see `sor-machine`
//! `native/frame.rs`): the two whole-frame sprites the game draws each
//! frame, drawn here straight into the renderer's targets instead of as GS
//! primitives.
//!
//! - Clear: fills a rectangle of the frame at the item's mark with a colour
//!   and its depth buffer with a depth (when the mark's `ZBUF` writes).
//! - Copy: copies a rectangle of one frame buffer 1:1 into the frame at the
//!   mark (the display buffer), keeping the bits `FBMSK` masks.
//!
//! Values are stored the way the GS path keeps them (`gs.wgsl`): colour
//! `Rgba16Float` with red, green, blue `value / 255` and alpha
//! `value / 128`; depth `Depth32Float` holding `z / 2^bits`.

use sor_gs::draw::NativeCtx;
use sor_gs::regs::psm;
use sor_gs::LocalMemory;
use sor_native::items::{FrameOp, FrameOpKind};

use crate::{Batch, Renderer, DEPTH_FORMAT, TARGET_FORMAT};

const SHADER: &str = r#"
struct U {
    // Clear: colour (target units) and depth. Copy: source minus
    // destination origin in target pixels (xy).
    colour: vec4<f32>,
    misc: vec4<f32>,
    // Scaled copy: texel = floor(a + p * b) per axis at GS pixel p (xy = a,
    // zw = b); stretch.x < -1e8 = 1:1 copy. misc.z = 1: read it smoothly at
    // the source's resolution (upscaled pictures).
    stretch: vec4<f32>,
    // Target pixels per GS pixel: destination xy, source zw.
    scale: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

struct ClearOut {
    @location(0) c: vec4<f32>,
    @builtin(frag_depth) d: f32,
};

@fragment
fn fs_clear() -> ClearOut {
    var o: ClearOut;
    o.c = u.colour;
    o.d = u.misc.x;
    return o;
}

@fragment
fn fs_clear_colour() -> @location(0) vec4<f32> {
    return u.colour;
}

@group(0) @binding(1) var src: texture_2d<f32>;

@fragment
fn fs_copy(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    var p = vec2<i32>(floor(pos.xy)) + vec2<i32>(u.misc.xy);
    if (u.stretch.x > -1e8) {
        let q = pos.xy / u.scale.xy;
        if (u.misc.z > 0.5) {
            // An upscaled picture: the same mapping, continuous, read at
            // the source's resolution (as the GS path reads a scaled copy
            // of an upscaled buffer). Pixel centre p + 0.5 takes texel
            // a + p b, so a rendered pixel at GS position q takes
            // a + (q - 0.5) b. Snapping to GS pixels first repeated a
            // whole GS line (8+ rendered rows at 4K) every 8 lines of the
            // cell's 224-onto-256 copy: horizontal streaks.
            let t = u.stretch.xy + (q - 0.5) * u.stretch.zw;
            p = clamp(vec2<i32>(floor(t * u.scale.zw)), vec2<i32>(0), vec2<i32>(textureDimensions(src)) - 1);
        } else {
            // The GS pixel this target pixel lies in, the texel the GS
            // takes for it, and the same place inside that texel at source
            // scale.
            let g = floor(q);
            let t = floor(u.stretch.xy + g * u.stretch.zw);
            p = vec2<i32>(floor((t + (q - g)) * u.scale.zw));
        }
    }
    let c = textureLoad(src, p, 0);
    // A texture read gives 8-bit values (as the GS path's texel fetch:
    // clamp, then floor with its +0.13 rounding guard).
    let t = floor(vec4<f32>(clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0, clamp(c.a * 128.0, 0.0, 255.0)) + 0.13);
    return vec4<f32>(t.rgb / 255.0, t.a / 128.0);
}
"#;

/// The colour channels `FBMSK` leaves writable (a channel is written when
/// none of its bits is masked; a partly masked channel is not drawn
/// natively).
fn write_mask(fbmsk: u32, fpsm: u8) -> Option<gpu::ColorWrites> {
    let mut m = gpu::ColorWrites::empty();
    for (i, w) in [gpu::ColorWrites::RED, gpu::ColorWrites::GREEN, gpu::ColorWrites::BLUE, gpu::ColorWrites::ALPHA]
        .into_iter()
        .enumerate()
    {
        // CT24 has no alpha to write.
        if i == 3 && fpsm == psm::CT24 {
            continue;
        }
        match (fbmsk >> (8 * i)) & 0xff {
            0 => m |= w,
            0xff => {}
            _ => return None,
        }
    }
    Some(m)
}

#[derive(Default)]
pub(crate) struct FramePool {
    pipelines: std::collections::HashMap<(u8, u32, bool), gpu::RenderPipeline>,
    module: Option<gpu::ShaderModule>,
    pub drawn: u64,
    pub skipped: u64,
}

impl FramePool {
    fn pipeline(&mut self, device: &gpu::Device, kind: u8, mask: gpu::ColorWrites, depth: bool) -> gpu::RenderPipeline {
        let module = self
            .module
            .get_or_insert_with(|| {
                device.create_shader_module(gpu::ShaderModuleDescriptor {
                    label: Some("native frame"),
                    source: gpu::ShaderSource::Wgsl(SHADER.into()),
                })
            })
            .clone();
        self.pipelines
            .entry((kind, mask.bits(), depth))
            .or_insert_with(|| {
                let fs = match (kind, depth) {
                    (0, true) => "fs_clear",
                    (0, false) => "fs_clear_colour",
                    _ => "fs_copy",
                };
                device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                    label: Some("native frame"),
                    layout: None,
                    vertex: gpu::VertexState {
                        module: &module,
                        entry_point: Some("vs"),
                        buffers: &[],
                        compilation_options: Default::default(),
                    },
                    fragment: Some(gpu::FragmentState {
                        module: &module,
                        entry_point: Some(fs),
                        targets: &[Some(gpu::ColorTargetState { format: TARGET_FORMAT, blend: None, write_mask: mask })],
                        compilation_options: Default::default(),
                    }),
                    primitive: gpu::PrimitiveState::default(),
                    depth_stencil: depth.then(|| gpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(gpu::CompareFunction::Always),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: gpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                })
            })
            .clone()
    }
}

impl Renderer {
    /// Draws a frame clear or display copy into the frame at the mark.
    pub(crate) fn draw_frame_op(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, op: &FrameOp, ctx: &NativeCtx, mem: &LocalMemory) {
        let _prof = crate::prof::time(crate::prof::Part::FrameOp);
        if op.inner {
            self.draw_frame_op_inner(enc, b, op, ctx, mem);
            return;
        }
        if matches!(op.kind, FrameOpKind::Clear { .. }) {
            let now = self.movie_now();
            if let Some(m) = self.movie.as_mut() {
                m.native_clear(op.rect, ctx.frame.fbw(), op.fbmsk, now);
            }
        }
        self.pc_frame_op(enc, b, op, ctx);
        // A PC tick's display copy needs no GS buffers (`pc_direct_copy`).
        if self.pc_direct_copy(enc, b, op, ctx) || self.pc_direct_clear(op, ctx) {
            return;
        }
        // With anti-aliasing, the PC picture's display copy resolves the
        // picture itself (`pc_aa_copy_begin`).
        let pc_aa = self.pc_aa_copy_begin(enc, b, op, ctx);
        self.draw_frame_op_inner(enc, b, op, ctx, mem);
        self.pc_aa_copy_end(enc, b, pc_aa);
    }

    fn draw_frame_op_inner(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, op: &FrameOp, ctx: &NativeCtx, mem: &LocalMemory) {
        let (fbp, fbw, fpsm) = (ctx.frame.fbp(), ctx.frame.fbw(), ctx.frame.psm());
        let Some(mask) = write_mask(op.fbmsk, fpsm) else {
            self.frame_native.skipped += 1;
            return;
        };
        let r = op.rect;
        let key = self.ensure_target(enc, b, fbp, fbw, fpsm, r[3], mem);
        let src_key = match &op.kind {
            FrameOpKind::Copy { fbp, fbw, psm, .. } => {
                // The PC picture in the back buffer's place (`pc_aa_copy_begin`)
                // is kept at its own size (screen height).
                let k = if self.pc.aa_swapped { crate::tkey(*fbp, *fbw) } else { self.ensure_target(enc, b, *fbp, *fbw, *psm, r[3], mem) };
                if k == key {
                    // Copying a frame onto itself: nothing native for that.
                    self.frame_native.skipped += 1;
                    return;
                }
                Some(k)
            }
            FrameOpKind::Clear { .. } => None,
        };
        // Everything drawn so far must be in the frames first.
        self.flush(enc, b);
        self.rhi_flush(enc);
        // HUD layers, as for the GS path's copies and clears (`draw`): a
        // whole-buffer copy carries the source's layer along, a whole
        // clear leaves the buffer without one.
        if !self.ui.layers.is_empty() && !op.inner {
            let w = fbw.max(1) * 64;
            let whole = r[0] <= w / 20 && r[2] * 20 >= w * 19 && r[1] <= 8;
            match (&op.kind, src_key) {
                (FrameOpKind::Copy { .. }, Some(src)) if whole => {
                    if let Some(l) = self.ui.layers.remove(&src) {
                        if l.tex.size() == self.targets[&key].tex.size() {
                            self.ui.drop_layer(key);
                            self.ui.layers.insert(key, l);
                        } else {
                            self.ui.spare = Some(l);
                        }
                    }
                }
                (FrameOpKind::Clear { .. }, _) if whole => self.ui.drop_layer(key),
                _ => {}
            }
        }
        // Anti-aliasing resolves the finished frame here (`taa`).
        let mut resolved = None;
        if let Some(k) = src_key {
            self.clamp_target(enc, b, k, mem);
            self.flush(enc, b);
            let region = match &op.kind {
                FrameOpKind::Copy { src, stretch: None, .. } => Some(crate::upscale::CopyRegion { dst: key, rect: [r[0], r[1], r[2], r[3]], src: [src[0], src[1]] }),
                // A stretching copy that reads its source 1:1 in texels
                // (the PC picture drawn at the destination's density,
                // `pc_density`): upscaled like an unstretched one, over the
                // source's rectangle (GS pixels of the source).
                FrameOpKind::Copy { src, stretch: Some(st), .. } => {
                    let [[_, kx], [_, ky]] = st.affine();
                    let d = &self.targets[&key];
                    let s = &self.targets[&k];
                    let dens = |t: &crate::Target| [t.tex.width() as f64 / t.width.max(1) as f64, t.tex.height() as f64 / t.height.max(1) as f64];
                    let (dd, ds) = (dens(d), dens(s));
                    let one = (ds[0] * kx - dd[0]).abs() < 0.01 * dd[0] && (ds[1] * ky - dd[1]).abs() < 0.01 * dd[1];
                    one.then(|| {
                        let w = (f64::from(r[2] - r[0]) * kx).round() as u32;
                        let h = (f64::from(r[3] - r[1]) * ky).round() as u32;
                        crate::upscale::CopyRegion { dst: key, rect: [r[0], r[1], r[0] + w, r[1] + h], src: [src[0], src[1]] }
                    })
                }
                _ => None,
            };
            if !op.inner {
                resolved = self.taa_resolve(enc, k, region);
            }
        }
        let (tw, th) = {
            let t = &self.targets[&key];
            (t.width, t.height)
        };
        let zwrite = matches!(op.kind, FrameOpKind::Clear { .. }) && !ctx.zbuf.zmsk();
        let zkey = zwrite.then(|| self.ensure_depth(enc, b, ctx.zbuf.zbp(), ctx.zbuf.psm(), tw, th));
        let zbits = match ctx.zbuf.psm() {
            psm::Z32 => 32.0f32,
            psm::Z24 => 24.0,
            _ => 16.0,
        };
        let t = &self.targets[&key];
        let (sx, sy) = (t.tex.width() as f32 / t.width as f32, t.tex.height() as f32 / t.height as f32);
        let px = |x: u32, s: f32| (x as f32 * s).round() as u32;
        let (x0, y0) = (px(r[0], sx).min(t.tex.width()), px(r[1], sy).min(t.tex.height()));
        let (x1, y1) = (px(r[2], sx).min(t.tex.width()), px(r[3], sy).min(t.tex.height()));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let mut stretch = [-1e9f32, 0.0, 0.0, 0.0];
        let mut scale = [sx, sy, sx, sy];
        let (kind, colour, misc) = match &op.kind {
            FrameOpKind::Clear { rgba, z } => {
                let c = [rgba[0] as f32 / 255.0, rgba[1] as f32 / 255.0, rgba[2] as f32 / 255.0, rgba[3] as f32 / 128.0];
                let max = (2f64.powf(zbits as f64) - 1.0) as f32;
                let z = (*z as f32).min(max) / 2f32.powf(zbits);
                (0u8, c, [z, 0.0, 0.0, 0.0])
            }
            FrameOpKind::Copy { src, stretch: st, .. } => {
                // Point sampled as the GS registers describe (224 lines onto
                // 256 in the PAL menus and movies), 2D included, as a PS2
                // shows it. The GS path stretches the picture but lays the
                // HUD/menu layer over 1:1, so menus differ from Original
                // there. SOR_FRAME_STRETCH=0: 1:1 like the GS path's layer.
                let hw = std::env::var("SOR_FRAME_STRETCH").map_or(true, |v| v != "0");
                let mut smooth = 0.0f32;
                if let (Some(st), Some(k), true) = (st, src_key, hw) {
                    let [[ax, bx], [ay, by]] = st.affine();
                    stretch = [ax as f32, ay as f32, bx as f32, by as f32];
                    let s = &self.targets[&k];
                    scale[2] = s.tex.width() as f32 / s.width as f32;
                    scale[3] = s.tex.height() as f32 / s.height as f32;
                    // At the PS2's own size the GS's point sampling is kept
                    // exactly; upscaled, it is read smoothly (see fs_copy).
                    // SOR_FRAME_STRETCH_GS=1: snap to GS pixels as before.
                    let upscaled = scale.iter().any(|&k| k > 1.001);
                    if upscaled && std::env::var("SOR_FRAME_STRETCH_GS").map_or(true, |v| v != "1") {
                        smooth = 1.0;
                    }
                }
                let (dx, dy) = (px(src[0], sx) as f32 - x0 as f32, px(src[1], sy) as f32 - y0 as f32);
                (1u8, [0.0; 4], [dx, dy, smooth, 0.0])
            }
        };
        let mut bytes = Vec::with_capacity(64);
        for v in colour.iter().chain(misc.iter()).chain(stretch.iter()).chain(scale.iter()) {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        let ubuf = gpu::util::DeviceExt::create_buffer_init(
            &self.device,
            &gpu::util::BufferInitDescriptor { label: Some("native frame"), contents: &bytes, usage: gpu::BufferUsages::UNIFORM },
        );
        let pipe = self.frame_native.pipeline(&self.device, kind, mask, zwrite);
        let src_view = resolved.or_else(|| src_key.map(|k| self.targets[&k].tex.create_view(&Default::default())));
        let mut entries = vec![gpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() }];
        if let Some(v) = &src_view {
            entries.push(gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(v) });
        }
        let bind = self.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("native frame"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &entries,
        });
        let t = &self.targets[&key];
        let d = zkey.and_then(|k| self.depths.get(&k));
        {
            let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("native frame"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &t.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
                })],
                depth_stencil_attachment: d.map(|d| gpu::RenderPassDepthStencilAttachment {
                    view: &d.view,
                    depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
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
            if matches!(fpsm, psm::CT32 | psm::CT24) {
                t.wrote16 = false;
            }
            t.last_used = self.frame;
        }
        // Copies of targets the GS path keeps for feedback reads may now be
        // stale.
        self.fb_copy = None;
        self.frame_native.drawn += 1;
        self.work[0] += 1;
    }
}
