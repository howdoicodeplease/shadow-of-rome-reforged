//! The UI layer: the HUD, menus and text kept apart from the scene.
//!
//! The game draws its HUD straight into the frame buffer after the post
//! passes. An upscaler (DLSS, FSR, XeSS) or frame generation must see the
//! scene without it, and the HUD must be laid over their output, sharp and
//! never interpolated. This module finds the HUD's draws in each frame and
//! draws them into a layer of their own, one per frame buffer, which the
//! present pass lays over the scene.
//!
//! **The layer is exact for the GS blends the HUD uses.** Every blend
//! `(A - B) * C + D` whose `Cd` terms do not depend on `Cd`'s alpha is
//! affine in the destination: `Cd' = k * Cd + c`. A chain of them is too,
//! so the layer keeps `c` in its colour channels and `k` in alpha, starting
//! at `c = 0`, `k = 1`. Laying it over the scene gives
//! `scene * k + c`, the same as drawing the HUD into the scene. A draw the
//! layer cannot hold (destination-alpha blends or tests, bit masks) folds the
//! layer into the scene and is drawn there, so nothing is ever lost.
//!
//! **Which draws are the HUD.** In each frame, the draws into the buffer the
//! frame ends on, after the last full-screen draw into it (the last post
//! pass, or the clear on a screen with no 3D), that are screen-space (texel
//! coordinates, or untextured). Only a buffer that is displayed, or copied
//! whole into one that is, gets a layer. A layer follows such a copy: this
//! game shows the previous frame's buffer, copied at the start of the next
//! frame.
//!
//! Nothing reads the layer back: a draw that samples the buffer sees the
//! scene only. The one visible difference is that the PS2's motion blur no
//! longer drags a faint copy of the previous frame's HUD across the scene.

use sor_fast::{HashMap, HashSet};

use sor_gs::draw::{Command, Draw, DrawState};

use super::{tkey, TARGET_FORMAT};

/// One frame buffer's UI layer.
pub(crate) struct Layer {
    pub tex: gpu::Texture,
    pub view: gpu::TextureView,
    /// Frame it was started in.
    pub frame: u64,
    /// Layer pixels per pixel of the target it belongs to: above 1 while an
    /// upscaler is on, when the scene is drawn smaller than the screen but
    /// the HUD at the screen's size (`Renderer::hud_up`).
    pub up: [f32; 2],
}

/// The size of a layer with `up` pixels per pixel of a target of `size`.
pub(crate) fn scaled(size: gpu::Extent3d, up: [f32; 2]) -> gpu::Extent3d {
    if up == [1.0, 1.0] {
        return size;
    }
    gpu::Extent3d {
        width: (size.width as f32 * up[0]).round() as u32,
        height: (size.height as f32 * up[1]).round() as u32,
        depth_or_array_layers: 1,
    }
}

impl Layer {
    /// Whether it lies over a target of `size` pixel for pixel (at its own
    /// scale).
    pub fn fits(&self, size: gpu::Extent3d) -> bool {
        self.tex.size() == scaled(size, self.up)
    }
}

pub(crate) struct UiLayers {
    /// Whether HUD draws are split off at all (`SOR_UI_LAYER=1`).
    pub on: bool,
    /// Set while the current draw is one of the HUD's.
    pub route: bool,
    /// The game's display copy stretches the picture down: (source lines,
    /// destination lines), 224 onto 256 on a PAL disc. The layer is laid
    /// over the stretched picture, see [`reach_bottom`].
    pub lines: Option<[f32; 2]>,
    /// A frame in which routing stopped (a draw the layer cannot hold).
    pub stopped: Option<u64>,
    /// Target key -> its layer.
    pub layers: HashMap<u32, Layer>,
    /// A layer no longer used, kept for reuse.
    pub spare: Option<Layer>,
    /// Target keys the last present showed.
    pub displayed: HashSet<u32>,
    /// 1x1 layer that changes nothing (`c = 0`, `k = 1`).
    pub none: gpu::TextureView,
    _none_tex: gpu::Texture,
    fold_layout: gpu::BindGroupLayout,
    fold: gpu::RenderPipeline,
    /// The scene raised to the HUD renderer's floor, then lowered to its
    /// ceiling, after a fold (`sor_ui`: the game's clamping).
    fold_max: gpu::RenderPipeline,
    fold_min: gpu::RenderPipeline,
    /// Present the scene alone (`SOR_UI_LAYER=scene`, for checking the split).
    pub hide: bool,
    /// Draws drawn into layers, and folds (for SOR_RENDER_STATS).
    pub drawn: u64,
    pub folds: u64,
}

const FOLD_WGSL: &str = r#"
@group(0) @binding(0) var ui: texture_2d<f32>;
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}
@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let d = vec2<i32>(textureDimensions(ui)) - 1;
    return textureLoad(ui, min(vec2<i32>(p.xy), d), 0);
}
"#;

impl UiLayers {
    pub fn new(device: &gpu::Device, queue: &gpu::Queue) -> Self {
        let none_tex = device.create_texture(&gpu::TextureDescriptor {
            label: Some("no ui layer"),
            size: gpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        // Half floats 0, 0, 0, 1.
        let px: [u16; 4] = [0, 0, 0, 0x3c00];
        let bytes: Vec<u8> = px.iter().flat_map(|v| v.to_le_bytes()).collect();
        queue.write_texture(
            none_tex.as_image_copy(),
            &bytes,
            gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(8), rows_per_image: None },
            gpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );
        let none = none_tex.create_view(&Default::default());
        let fold_layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("ui fold"),
            entries: &[gpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: gpu::ShaderStages::FRAGMENT,
                ty: gpu::BindingType::Texture {
                    sample_type: gpu::TextureSampleType::Float { filterable: true },
                    view_dimension: gpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("ui fold"),
            source: gpu::ShaderSource::Wgsl(FOLD_WGSL.into()),
        });
        let pl = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("ui fold"),
            bind_group_layouts: &[Some(&fold_layout)],
            immediate_size: 0,
        });
        let fold = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("ui fold"),
            layout: Some(&pl),
            vertex: gpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: gpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: gpu::MultisampleState::default(),
            fragment: Some(gpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(gpu::ColorTargetState {
                    format: TARGET_FORMAT,
                    // scene * k + c; the scene's alpha stays.
                    blend: Some(gpu::BlendState {
                        color: gpu::BlendComponent {
                            src_factor: gpu::BlendFactor::One,
                            dst_factor: gpu::BlendFactor::SrcAlpha,
                            operation: gpu::BlendOperation::Add,
                        },
                        alpha: gpu::BlendComponent {
                            src_factor: gpu::BlendFactor::Zero,
                            dst_factor: gpu::BlendFactor::One,
                            operation: gpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: gpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let bound = |op: gpu::BlendOperation| {
            device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some("ui fold bound"),
                layout: Some(&pl),
                vertex: gpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: gpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: gpu::MultisampleState::default(),
                fragment: Some(gpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(gpu::ColorTargetState {
                        format: TARGET_FORMAT,
                        blend: Some(gpu::BlendState {
                            color: gpu::BlendComponent {
                                src_factor: gpu::BlendFactor::One,
                                dst_factor: gpu::BlendFactor::One,
                                operation: op,
                            },
                            alpha: gpu::BlendComponent {
                                src_factor: gpu::BlendFactor::Zero,
                                dst_factor: gpu::BlendFactor::One,
                                operation: gpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: gpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let fold_max = bound(gpu::BlendOperation::Max);
        let fold_min = bound(gpu::BlendOperation::Min);
        UiLayers {
            fold_max,
            fold_min,
            on: sor_fast::env::var("SOR_UI_LAYER").is_ok_and(|v| v == "1" || v == "scene"),
            hide: sor_fast::env::var("SOR_UI_LAYER").is_ok_and(|v| v == "scene"),
            route: false,
            lines: None,
            stopped: None,
            layers: HashMap::new(),
            spare: None,
            displayed: HashSet::new(),
            none,
            _none_tex: none_tex,
            fold_layout,
            fold,
            drawn: 0,
            folds: 0,
        }
    }

    /// The layers kept, and the spare one.
    pub fn live_views(&self) -> impl Iterator<Item = &gpu::TextureView> {
        self.layers.values().chain(self.spare.as_ref()).map(|l| &l.view)
    }

    /// Drops every layer (a rescale, or the layer turned off).
    pub fn clear(&mut self) {
        self.layers.clear();
        self.spare = None;
        self.route = false;
    }

    /// A layer of `size` (`up` pixels per target pixel) for target `key`, started (cleared) if it was not
    /// already in `frame`. A layer started earlier in the frame keeps its
    /// contents, copied over if the target grew.
    pub fn begin(
        &mut self,
        device: &gpu::Device,
        enc: &mut gpu::CommandEncoder,
        key: u32,
        size: gpu::Extent3d,
        up: [f32; 2],
        frame: u64,
    ) {
        let old = self.layers.remove(&key);
        let keep = old.as_ref().is_some_and(|l| l.frame == frame);
        if let (true, Some(l)) = (keep, &old) {
            if l.tex.size() == size && l.up == up {
                self.layers.insert(key, old.unwrap());
                return;
            }
        }
        let reuse = |l: Option<Layer>| l.filter(|l| l.tex.size() == size);
        let (old_keep, old_spare) = if keep { (old, None) } else { (None, old) };
        let l = match reuse(old_spare).or_else(|| reuse(self.spare.take())) {
            Some(l) => l,
            None => {
                let tex = device.create_texture(&gpu::TextureDescriptor {
                    label: Some("ui layer"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: gpu::TextureDimension::D2,
                    format: TARGET_FORMAT,
                    usage: gpu::TextureUsages::RENDER_ATTACHMENT
                        | gpu::TextureUsages::TEXTURE_BINDING
                        | gpu::TextureUsages::COPY_DST
                        | gpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                let view = tex.create_view(&Default::default());
                Layer { tex, view, frame, up }
            }
        };
        {
            let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("ui layer clear"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &l.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations {
                        load: gpu::LoadOp::Clear(gpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }),
                        store: gpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
        if let Some(o) = old_keep {
            let s = o.tex.size();
            enc.copy_texture_to_texture(
                o.tex.as_image_copy(),
                l.tex.as_image_copy(),
                gpu::Extent3d {
                    width: s.width.min(size.width),
                    height: s.height.min(size.height),
                    depth_or_array_layers: 1,
                },
            );
        }
        self.layers.insert(key, Layer { frame, up, ..l });
    }

    /// Takes target `key`'s layer away (its picture is being redrawn).
    pub fn drop_layer(&mut self, key: u32) {
        if let Some(l) = self.layers.remove(&key) {
            self.spare = Some(l);
        }
    }

    /// Draws target `key`'s layer into the scene (`view`) and drops it.
    /// `bounds`: the HUD renderer's floor and ceiling for the layer
    /// (`sor_ui`), applied after it. `small`: the layer at the target's
    /// size, for one of another size.
    pub fn fold(
        &mut self,
        device: &gpu::Device,
        enc: &mut gpu::CommandEncoder,
        key: u32,
        view: &gpu::TextureView,
        small: Option<gpu::TextureView>,
        bounds: Option<(gpu::TextureView, gpu::TextureView)>,
    ) {
        let Some(l) = self.layers.remove(&key) else {
            return;
        };
        let bind_of = |v: &gpu::TextureView| {
            device.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("ui fold"),
                layout: &self.fold_layout,
                entries: &[gpu::BindGroupEntry { binding: 0, resource: gpu::BindingResource::TextureView(v) }],
            })
        };
        let bind = bind_of(small.as_ref().unwrap_or(&l.view));
        let bounds = bounds.map(|(m, c)| (bind_of(&m), bind_of(&c)));
        {
            let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("ui fold"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.fold);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
            if let Some((m, c)) = &bounds {
                pass.set_pipeline(&self.fold_max);
                pass.set_bind_group(0, m, &[]);
                pass.draw(0..3, 0..1);
                pass.set_pipeline(&self.fold_min);
                pass.set_bind_group(0, c, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        self.folds += 1;
        self.spare = Some(l);
    }

    /// Which layer each target holds (for [`UiLayers::reassign`]).
    pub fn assignment(&self) -> Vec<(u32, gpu::Texture, u64)> {
        self.layers.iter().map(|(&k, l)| (k, l.tex.clone(), l.frame)).collect()
    }

    /// Gives each target back the layer `saved` says it held (a replayed
    /// frame moves layers between targets with its display copy; the
    /// next real frame must find them where the real frame left them).
    /// A saved layer no longer around is left out.
    pub fn reassign(&mut self, saved: &[(u32, gpu::Texture, u64)]) {
        let mut pool: Vec<Layer> = self.layers.drain().map(|(_, l)| l).collect();
        pool.extend(self.spare.take());
        for (k, tex, frame) in saved {
            if let Some(i) = pool.iter().position(|l| &l.tex == tex) {
                let mut l = pool.swap_remove(i);
                l.frame = *frame;
                self.layers.insert(*k, l);
            }
        }
        self.spare = pool.pop();
    }

    /// Layer pixels per target pixel of `key`'s layer (1 without one).
    pub fn up(&self, key: u32) -> [f32; 2] {
        self.layers.get(&key).filter(|_| !self.hide).map_or([1.0, 1.0], |l| l.up)
    }

    /// The layer's view for target `key`, or the one that changes nothing.
    pub fn view(&self, key: u32) -> &gpu::TextureView {
        self.layers.get(&key).filter(|_| !self.hide).map(|l| &l.view).unwrap_or(&self.none)
    }
}

/// Whether a draw's result can be kept in a layer (see the module doc).
pub(crate) fn holds(st: &DrawState) -> bool {
    let t = st.test;
    // Alpha-test fails that write only RGB still update the layer's k
    // (the layer has no GS alpha to keep).
    if t.date() {
        return false;
    }
    // Colour channels must be written whole (alpha is the layer's own).
    let m = st.frame.fbmsk();
    if (0..3).any(|c| (m >> (c * 8)) & 0xff != 0) {
        return false;
    }
    if !st.abe {
        return true;
    }
    let al = st.alpha;
    if al.c() == 1 {
        return false;
    }
    // `(Cd - Cs) * C + D` and `(0 - Cs) * C + D` can go below 0, where the
    // GS clamps against the scene below; the layer's `c` cannot hold that
    // (the boot warning's subtractive glyphs went dark).
    if al.b() == 0 && al.a() != 0 {
        return false;
    }
    let da = (al.a() == 1) as i32 - (al.b() == 1) as i32;
    let dd = (al.d() == 1) as i32;
    // k = 0, 1, 1 - C or C.
    matches!((da, dd), (0, 0) | (0, 1) | (-1, 1) | (1, 0))
}

/// The draw's bounding box.
pub(crate) fn bbox(d: &Draw) -> [f32; 4] {
    let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for v in &d.vertices {
        r = [r[0].min(v.x), r[1].min(v.y), r[2].max(v.x), r[3].max(v.y)];
    }
    r
}

/// A wipe or fade as it must be drawn into a layer whose picture the
/// display copy stretches from `lines[0]` to `lines[1]` lines: the layer is
/// not stretched, so a cover drawn 224 lines high left the last 32 of the
/// 256 on screen open (a strip of the scene under the black of the arena's
/// opening wipe). Only plain shapes from the top of the picture to its
/// bottom; `None` for the rest of the HUD, which stays where it is.
pub(crate) fn reach_bottom(d: &Draw, lines: [f32; 2]) -> Option<Draw> {
    let [from, to] = lines;
    if d.state.tme || from < 1.0 || to <= from {
        return None;
    }
    let [_, y0, _, y1] = bbox(d);
    if y0 > 1.0 || y1 < from - 1.0 {
        return None;
    }
    let mut d = d.clone();
    for v in &mut d.vertices {
        v.y *= to / from;
    }
    // The scissor ends with the picture: it goes down with it.
    let s = d.state.scissor;
    if s.y1() as f32 + 1.0 >= from - 1.0 {
        let y1 = (s.y1()).max(to as u32 - 1) as u64;
        d.state.scissor = sor_gs::regs::Scissor(s.0 & !(0x7ff << 48) | y1 << 48);
    }
    Some(d)
}

/// Whether a draw covers its whole buffer (a clear, a post pass, a copy).
pub(crate) fn full_screen(d: &Draw) -> bool {
    let w = d.state.frame.fbw().max(1) as f32 * 64.0;
    let [x0, y0, x1, y1] = bbox(d);
    x0 <= w * 0.05 && x1 >= w * 0.95 && y0 <= 8.0 && y1 - y0 >= w * 0.4
}

/// A whole-buffer copy: an opaque full-screen draw reading another buffer.
/// Returns the page it reads.
pub(crate) fn copy_source(d: &Draw) -> Option<u32> {
    let st = &d.state;
    let t0 = st.tex0;
    let whole = st.frame.fbmsk() & 0x00ff_ffff == 0;
    (st.tme && !st.abe && whole && t0.tbp0() % 32 == 0 && t0.tbp0() / 32 != st.frame.fbp() && full_screen(d))
        .then_some(t0.tbp0() / 32)
}

/// Screen-space: texel coordinates, or no texture.
fn flat(d: &Draw) -> bool {
    d.state.fst || !d.state.tme
}

/// What a native item (`Command::Native`) means for finding the HUD: the
/// frame clear, display copy and post passes are drawn natively, so there
/// is no GS draw left to mark where the scene ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeMark {
    /// A full-screen pass over the picture (clear, post effect, movie).
    Boundary,
    /// A whole-buffer copy of page `.0` (the display copy).
    Copy(u32),
    /// 3D drawn into the target (models, stage, effects).
    Scene,
}

/// Marks the HUD's draws in `cmds`, frame by frame (see the module doc).
/// `displayed` holds the target keys the last present showed; `native`
/// says what each native item is.
pub(crate) fn split(
    cmds: &[Command],
    displayed: &HashSet<u32>,
    native: &dyn Fn(&Command) -> Option<NativeMark>,
) -> Vec<bool> {
    let mut out = vec![false; cmds.len()];
    let mut start = 0;
    for end in (0..=cmds.len()).filter(|&i| i == cmds.len() || matches!(cmds[i], Command::VSync { .. })) {
        mark(&cmds[start..end], displayed, native, &mut out[start..end]);
        start = end + 1;
    }
    out
}

fn mark(cmds: &[Command], displayed: &HashSet<u32>, native: &dyn Fn(&Command) -> Option<NativeMark>, out: &mut [bool]) {
    // Native items: (index, target key, what).
    let natives: Vec<(usize, u32, NativeMark)> = cmds
        .iter()
        .enumerate()
        .filter_map(|(i, c)| match c {
            Command::Native { ctx, .. } => native(c).map(|m| (i, tkey(ctx.frame.fbp(), ctx.frame.fbw()), m)),
            _ => None,
        })
        .collect();
    let draws: Vec<(usize, &Draw)> = cmds
        .iter()
        .enumerate()
        .filter_map(|(i, c)| match c {
            Command::Draw(d) => Some((i, d)),
            _ => None,
        })
        .collect();
    let key = |d: &Draw| tkey(d.state.frame.fbp(), d.state.frame.fbw());
    let Some(&(_, last)) = draws.last() else {
        return;
    };
    let t = key(last);
    // Shown, or copied whole into a shown buffer.
    let page = t & 0xffff;
    let shown = displayed.contains(&t)
        || draws
            .iter()
            .any(|(_, d)| copy_source(d) == Some(page) && displayed.contains(&key(d)))
        || natives.iter().any(|&(_, k, m)| m == NativeMark::Copy(page) && displayed.contains(&k));
    if !shown {
        return;
    }
    // The boundary: the last full-screen pass over the picture, which is a
    // draw that reads a buffer drawn this frame (post effects, copies), an
    // opaque untextured clear, or an opaque still image. Full-screen fades and 2D backdrops are not
    // boundaries: they belong to the UI drawn after them.
    let drawn: HashSet<u32> = draws
        .iter()
        .flat_map(|(_, d)| [d.state.frame.fbp(), d.state.zbuf.zbp()])
        .collect();
    let boundary = |d: &Draw| {
        let st = &d.state;
        let reads_target = st.tme && st.tex0.tbp0() % 32 == 0 && drawn.contains(&(st.tex0.tbp0() / 32));
        let clear = !st.tme && !st.abe;
        // An opaque full-screen picture (a still image) hides everything
        // before it: it is the scene, not UI.
        let still = st.tme && !st.abe;
        full_screen(d) && (reads_target || clear || still)
    };
    // A picture written into the buffer (a movie frame's upload) is the
    // scene too: the subtitles drawn over a movie are UI.
    let fbp = last.state.frame.fbp();
    let upload = cmds.iter().rposition(|c| {
        matches!(c, Command::MemWrite { rect, pixels: Some(_) } if rect.bp == fbp * 32)
    });
    let drawn_at = draws.iter().rposition(|(_, d)| key(d) == t && boundary(d)).map(|l| draws[l].0);
    let native_at = natives
        .iter()
        .rposition(|&(_, k, m)| k == t && m != NativeMark::Scene)
        .map(|l| natives[l].0);
    let Some(at) = drawn_at.max(upload).max(native_at) else {
        return;
    };
    let tail: Vec<(usize, &Draw)> = draws.iter().copied().filter(|(i, _)| *i > at).collect();
    // Everything after the last draw elsewhere or in 3D.
    let mut first = tail
        .iter()
        .rposition(|(_, d)| key(d) != t || !flat(d))
        .map_or(0, |p| p + 1);
    // Native 3D (or any native item into another buffer) after the
    // boundary ends what came before it, as a 3D draw does.
    if let Some(&(n, _, _)) = natives.iter().rev().find(|&&(i, k, m)| i > at && (k != t || m == NativeMark::Scene)) {
        first = first.max(tail.iter().position(|(i, _)| *i > n).unwrap_or(tail.len()));
    }
    for (i, _) in &tail[first..] {
        out[*i] = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_reach_the_bottom_of_a_stretched_picture() {
        let lines = [224.0, 256.0];
        let mut wipe = draw(0, [-15.0, 0.0, 572.0, 224.0], false, false, 0);
        let Command::Draw(d) = &mut wipe else { unreachable!() };
        d.state.scissor = sor_gs::regs::Scissor(511 << 16 | 223 << 48);
        let r = reach_bottom(d, lines).expect("a wipe");
        assert_eq!(bbox(&r), [-15.0, 0.0, 572.0, 256.0]);
        assert_eq!((r.state.scissor.x1(), r.state.scissor.y1()), (511, 255));
        // Not stretched: as drawn.
        assert!(reach_bottom(d, [224.0, 224.0]).is_none());
        // A HUD box, and anything textured, stay where they are.
        for (rect, tme) in [([10.0, 20.0, 100.0, 40.0], false), ([0.0, 0.0, 512.0, 224.0], true)] {
            let Command::Draw(d) = draw(0, rect, true, tme, 0x1600) else { unreachable!() };
            assert!(reach_bottom(&d, lines).is_none());
        }
    }
    use sor_gs::draw::{DrawKind, Vertex};
    use sor_gs::regs::{Alpha, Frame, Test, Tex0};

    fn draw(fbp: u32, rect: [f32; 4], fst: bool, tme: bool, tbp: u32) -> Command {
        let mut st = DrawState::default();
        st.frame = Frame((fbp as u64) | (8 << 16));
        st.fst = fst;
        st.tme = tme;
        st.tex0 = Tex0(tbp as u64);
        let v = |x: f32, y: f32| Vertex { x, y, ..Default::default() };
        Command::Draw(Draw {
            state: st,
            vertices: vec![v(rect[0], rect[1]), v(rect[2], rect[3])],
            kind: DrawKind::Sprites,
            texture: None,
            palette: None,
            path: if fst { 3 } else { 1 },
        })
    }

    #[test]
    fn hud_is_the_flat_tail_after_the_last_full_screen_draw() {
        let full = [0.0, 0.0, 512.0, 224.0];
        let cmds = vec![
            draw(0x38, full, true, true, 0),            // copy fb0 -> 0x38
            draw(0, full, false, false, 0),            // clear
            draw(0, [10.0, 10.0, 90.0, 90.0], false, true, 0x1000), // 3D
            draw(0, full, true, true, 0x700),          // post
            draw(0, [5.0, 5.0, 50.0, 20.0], true, true, 0x1600), // HUD
            draw(0, [5.0, 30.0, 50.0, 40.0], false, false, 0), // HUD, untextured
            Command::VSync { field: 0 },
        ];
        let shown: HashSet<u32> = [tkey(0x38, 8)].into();
        assert_eq!(split(&cmds, &shown, &|_| None), [false, false, false, false, true, true, false]);
        // Not shown and not copied into a shown buffer: no layer.
        assert!(split(&cmds, &HashSet::new(), &|_| None).iter().all(|&m| !m));
    }

    /// Native frame clear, post and display copy (no GS full-screen draw
    /// left): the flat tail after the last of them is still the HUD.
    #[test]
    fn native_frame_and_post_items_are_boundaries() {
        let native = |fbp: u32, anchor: u32| {
            let mut ctx = sor_gs::draw::NativeCtx::default();
            ctx.frame = Frame((fbp as u64) | (8 << 16));
            Command::Native { frame: 1, anchor, ctx: Box::new(ctx) }
        };
        let cmds = vec![
            native(0x38, 0),                                        // copy fb0 -> 0x38
            native(0, 1),                                           // clear
            native(0, 2),                                           // models
            native(0, 3),                                           // post
            draw(0, [5.0, 5.0, 50.0, 20.0], true, true, 0x1600),    // HUD
            draw(0, [5.0, 30.0, 50.0, 40.0], false, false, 0),      // HUD, untextured
            Command::VSync { field: 0 },
        ];
        let kind = |c: &Command| match c {
            Command::Native { anchor, .. } => Some(match anchor {
                0 => NativeMark::Copy(0),
                2 => NativeMark::Scene,
                _ => NativeMark::Boundary,
            }),
            _ => None,
        };
        let shown: HashSet<u32> = [tkey(0x38, 8)].into();
        assert_eq!(split(&cmds, &shown, &kind), [false, false, false, false, true, true, false]);
        // Models after the post pass: the HUD starts after them.
        let mut late = cmds.clone();
        late.swap(2, 3);
        assert_eq!(split(&late, &shown, &kind), [false, false, false, false, true, true, false]);
        // Without the native items' meaning nothing is found.
        assert!(split(&cmds, &shown, &|_| None).iter().all(|&m| !m));
    }

    #[test]
    fn subtitles_before_a_full_screen_fade_are_ui() {
        let full = [0.0, 0.0, 512.0, 224.0];
        let mut fade = draw(0, full, true, false, 0);
        if let Command::Draw(d) = &mut fade {
            d.state.abe = true;
        }
        let cmds = vec![
            draw(0, full, false, false, 0),                      // clear
            draw(0, [10.0, 10.0, 90.0, 90.0], false, true, 0x1000), // 3D
            draw(0, [40.0, 190.0, 470.0, 210.0], true, true, 0x2320), // subtitle
            fade,                                                // fade
        ];
        let shown: HashSet<u32> = [tkey(0, 8)].into();
        assert_eq!(split(&cmds, &shown, &|_| None), [false, false, true, true]);
    }

    #[test]
    fn a_3d_draw_after_the_hud_starts_ends_it() {
        let full = [0.0, 0.0, 512.0, 224.0];
        let cmds = vec![
            draw(0, full, false, false, 0),
            draw(0, [5.0, 5.0, 50.0, 20.0], true, true, 0x1600),
            draw(0, [5.0, 5.0, 50.0, 20.0], false, true, 0x1600),
            draw(0, [5.0, 5.0, 50.0, 20.0], true, true, 0x1600),
        ];
        let shown: HashSet<u32> = [tkey(0, 8)].into();
        assert_eq!(split(&cmds, &shown, &|_| None), [false, false, false, true]);
    }

    #[test]
    fn blends_the_layer_can_hold() {
        let mut st = DrawState::default();
        assert!(holds(&st));
        st.abe = true;
        // (Cs - Cd) * As + Cd, (Cs - 0) * As + Cd.
        for a in [0b01_00_01_00u64, 0b01_00_10_00] {
            st.alpha = Alpha(a);
            assert!(holds(&st), "{a:#b}");
        }
        // (0 - Cs) * FIX + Cd and (Cd - Cs) * FIX + Cd go below 0, where
        // the GS clamps.
        for a in [0b01_10_00_10u64, 0b01_10_00_01] {
            st.alpha = Alpha(a);
            assert!(!holds(&st), "{a:#b}");
        }
        // C = Ad reads the layer's own alpha.
        st.alpha = Alpha(0b01_01_01_00);
        assert!(!holds(&st));
        // Destination alpha test.
        st.alpha = Alpha(0b01_00_01_00);
        st.test = Test(1 << 14);
        assert!(!holds(&st));
    }
}
