//! The near-camera fade: scenery between the camera and the player (arena
//! pillars) turned see-through (model attribute 0x80000000).
//!
//! The game copies the picture into a side buffer, draws the model there
//! over the copy, tested against the scene's own depth, and blends the
//! buffer back where the model marked it: `picture + (model - picture) *
//! FIX`. It does so after its screen effects, and drawn like that the model
//! missed everything that works on the scene's own picture and depth: in a
//! PC tick (`pc_frame`) the depth it was tested against (the picture has its
//! own: pillars lost pieces), and always ray tracing, motion vectors and
//! frames between ticks.
//!
//! Here the model is drawn into the picture itself, solid, like any other,
//! and what was behind it is mixed back in afterwards by the same share: the
//! picture and its depth are kept just before the model, and the pixels it
//! covers are those whose depth it changed. With something running after the
//! last 3D item (ray tracing, sky, embers) the model moves up to the rest of
//! the 3D, so that runs at the same point of the frame whether or not a
//! pillar stands near the camera, and lights the pillar too. What was kept
//! from behind it has no such light then, so a model that is more than half
//! gone stays where it was: there the scenery behind counts for more. The
//! tracer still gets it with the rest of the 3D, for its shadow.

use std::collections::BTreeMap;

use sor_gs::draw::{Command, Draw, DrawKind, NativeCtx};
use sor_gs::LocalMemory;
use sor_native::Item;

use crate::{tkey, Batch, Renderer, DEPTH_FORMAT, TARGET_FORMAT};

const SHADER: &str = r#"
// x: how much of what was behind comes back.
@group(0) @binding(0) var<uniform> u: vec4<f32>;
@group(0) @binding(1) var behind: texture_2d<f32>;
@group(0) @binding(2) var before: texture_depth_2d;
@group(0) @binding(3) var after: texture_depth_2d;
@group(0) @binding(4) var now: texture_depth_2d;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    let d = textureLoad(after, p, 0);
    // Not this model's pixel, or something else was drawn over it since.
    if (d == textureLoad(before, p, 0) || d != textureLoad(now, p, 0)) {
        discard;
    }
    return vec4<f32>(textureLoad(behind, p, 0).rgb, u.x);
}
"#;

/// What to do with a fading model (how solid it is: 0..1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Fade {
    /// Drawn with the 3D, or where the game had it.
    Drawn(f32),
    /// Drawn after what runs on the finished 3D, which got it by `Traced`.
    Late(f32),
    /// Only handed to the tracer.
    Traced,
}

/// A tick's fading models by command index.
pub(crate) type Fades = BTreeMap<usize, Fade>;

/// The model at `i` is the last before what was behind is mixed back in.
pub(crate) fn ends(fades: &Fades, i: usize) -> bool {
    let late = |f: &Fade| matches!(f, Fade::Late(_));
    fades.get(&i).is_some_and(|f| fades.get(&(i + 1)).is_none_or(|next| late(next) && !late(f)))
}

#[derive(Default)]
pub(crate) struct NearFade {
    pipeline: Option<gpu::RenderPipeline>,
    /// The picture before the first fading model.
    behind: Option<gpu::Texture>,
    /// The depth before each one.
    depths: Vec<gpu::Texture>,
    /// How solid each one drawn so far this frame is.
    drawn: Vec<f32>,
    /// The one being drawn now.
    pub(crate) now: Option<Fade>,
}

/// How solid a model has to be to join the 3D (see the module's notes). At
/// a half both ways are off by the same amount, so the change doesn't show.
const MOVES_UP: f32 = 0.5;

/// `SOR_NEAR_FADE=0`: the game's own steps (to compare).
fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_NEAR_FADE").map_or(true, |v| v.trim() != "0"))
}

fn target(d: &Draw) -> u32 {
    tkey(d.state.frame.fbp(), d.state.frame.fbw())
}

fn source(d: &Draw) -> u32 {
    tkey(d.state.tex0.tbp0() / 32, d.state.tex0.tbw().max(1))
}

/// A sprite that copies the picture aside.
fn copies_aside(d: &Draw) -> bool {
    let st = &d.state;
    d.kind == DrawKind::Sprites && st.tme && !st.abe && st.tex0.tbp0() % 32 == 0 && source(d) != target(d)
}

/// A sprite that blends such a copy back, and by how much:
/// `(Cs - Cd) * FIX + Cd` where the copy's alpha is not 0.
fn blends_back(d: &Draw) -> Option<f32> {
    let st = &d.state;
    let a = st.alpha;
    let ok = d.kind == DrawKind::Sprites && st.tme && st.abe && (a.a(), a.b(), a.c(), a.d()) == (0, 1, 2, 1) && st.test.ate() && st.test.aref() == 0;
    ok.then(|| (a.fix() as f32 / 128.0).min(1.0))
}

/// Where the fade's steps stand in `cmds` from `at` on: the copies, the
/// models over them, and the sprites that blend them back.
struct Steps {
    models: std::ops::Range<usize>,
    end: usize,
    solid: f32,
}

fn steps(cmds: &[Command], at: usize, is_model: &dyn Fn(&Command) -> bool) -> Option<Steps> {
    let Command::Draw(first) = &cmds[at] else { return None };
    if !copies_aside(first) {
        return None;
    }
    let (picture, side) = (source(first), target(first));
    let run = |from: usize, ok: &dyn Fn(&Command) -> bool| from + cmds[from..].iter().take_while(|c| ok(c)).count();
    let m0 = run(at, &|c| matches!(c, Command::Draw(d) if copies_aside(d) && (source(d), target(d)) == (picture, side)));
    let m1 = run(m0, &|c| is_model(c) && matches!(c, Command::Native { ctx, .. } if tkey(ctx.frame.fbp(), ctx.frame.fbw()) == side));
    let back = |c: &Command| match c {
        Command::Draw(d) if (source(d), target(d)) == (side, picture) => blends_back(d),
        _ => None,
    };
    let solid = back(cmds.get(m1).filter(|_| m1 > m0)?)?;
    Some(Steps { models: m0..m1, end: run(m1, &|c| back(c) == Some(solid)), solid })
}

/// `cmds` with every fade's model drawn into the picture instead, right after
/// the last 3D item of the picture before it (`early`) or where it was, and
/// which commands those are. `None`: no fade in it.
fn rewrite(cmds: &[Command], early: bool, is_model: &dyn Fn(&Command) -> bool, is_scene: &dyn Fn(&Command) -> bool) -> Option<(Vec<Command>, Fades)> {
    let mut out: Vec<Command> = Vec::new();
    let mut fades = Fades::new();
    // Up to where `cmds` is in `out`.
    let mut done = 0;
    // Where the next model goes when it moves up.
    let mut last_3d = None;
    let mut i = 0;
    while i < cmds.len() {
        let Some(s) = steps(cmds, i, is_model) else {
            match &cmds[i] {
                Command::VSync { .. } => last_3d = None,
                c if is_scene(c) => last_3d = Some(out.len() + (i - done) + 1),
                _ => {}
            }
            i += 1;
            continue;
        };
        out.extend_from_slice(&cmds[done..i]);
        let Command::Draw(back) = &cmds[s.models.end] else { unreachable!("`steps` found a sprite there") };
        let in_picture = |c: &Command| {
            let mut c = c.clone();
            if let Command::Native { ctx, .. } = &mut c {
                ctx.frame = back.state.frame;
            }
            c
        };
        let up = last_3d.filter(|_| early && s.solid >= MOVES_UP);
        let mut at = up.unwrap_or(out.len());
        let mut fade = Fade::Drawn(s.solid);
        if let Some(scene_end) = last_3d.filter(|_| early && up.is_none()) {
            fade = Fade::Late(s.solid);
            let mut to = scene_end;
            for c in &cmds[s.models.clone()] {
                out.insert(to, in_picture(c));
                fades.insert(to, Fade::Traced);
                to += 1;
            }
            last_3d = Some(to);
            at = out.len();
        }
        for c in &cmds[s.models.clone()] {
            out.insert(at, in_picture(c));
            fades.insert(at, fade);
            at += 1;
        }
        if up.is_some() {
            last_3d = Some(at);
        }
        done = s.end;
        i = s.end;
    }
    if fades.is_empty() {
        return None;
    }
    out.extend_from_slice(&cmds[done..]);
    Some((out, fades))
}

impl Renderer {
    /// The fades of a frame's commands drawn as part of the scene (see the
    /// module's notes).
    pub(crate) fn near_fades(&self, cmds: &[Command]) -> Option<(Vec<Command>, Fades)> {
        if !on() {
            return None;
        }
        let models = |c: &Command| matches!(self.pc_item(c), Some(Item::Models(_) | Item::Model(_)));
        let first = cmds.iter().position(|c| matches!(c, Command::Draw(d) if blends_back(d).is_some()))?;
        // The picture the models blend back into: its 3D is what they join.
        let Command::Draw(d) = &cmds[first] else { return None };
        let picture = target(d);
        let scene = |c: &Command| {
            matches!(self.pc_item(c), Some(Item::Models(_) | Item::Model(_) | Item::Stage(_) | Item::Water(_)))
                && matches!(c, Command::Native { ctx, .. } if tkey(ctx.frame.fbp(), ctx.frame.fbw()) == picture)
        };
        rewrite(cmds, !self.rt_points(cmds, &Fades::new()).is_empty(), &models, &scene)
    }

    /// Draws a native item, which may be a fading model.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_native_faded(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, c: &Command, fade: Option<Fade>, mem: &LocalMemory) {
        let Command::Native { frame, anchor, ctx } = c else { return };
        match fade {
            Some(Fade::Drawn(solid) | Fade::Late(solid)) => self.near_fade_before(enc, b, solid, ctx, mem),
            // The other kind of model is not traced.
            Some(Fade::Traced) if !matches!(self.pc_item(c), Some(Item::Models(_))) => return,
            _ => {}
        }
        self.near_fade.now = fade;
        self.draw_native(enc, b, *frame, *anchor, ctx, mem);
        self.near_fade.now = None;
    }

    /// Before a fading model: keeps what it will cover.
    fn near_fade_before(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, solid: f32, ctx: &NativeCtx, mem: &LocalMemory) {
        let p = self.scene_prep(enc, b, ctx, mem);
        self.flush(enc, b);
        self.rhi_flush(enc);
        let (t, d) = (&self.targets[&p.key].tex, &self.depths[&p.zkey]._tex);
        let kept = |held: Option<gpu::Texture>, like: &gpu::Texture, format, label| {
            held.filter(|h| h.size() == like.size()).unwrap_or_else(|| {
                self.device.create_texture(&gpu::TextureDescriptor {
                    label: Some(label),
                    size: like.size(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: gpu::TextureDimension::D2,
                    format,
                    usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
            })
        };
        let n = self.near_fade.drawn.len();
        if n == 0 {
            let to = kept(self.near_fade.behind.take(), t, TARGET_FORMAT, "behind a fading model");
            enc.copy_texture_to_texture(t.as_image_copy(), to.as_image_copy(), t.size());
            self.near_fade.behind = Some(to);
        }
        let to = kept(self.near_fade.depths.get(n).cloned(), d, DEPTH_FORMAT, "depth behind a fading model");
        enc.copy_texture_to_texture(d.as_image_copy(), to.as_image_copy(), d.size());
        self.near_fade.depths.truncate(n);
        self.near_fade.depths.push(to);
        self.near_fade.drawn.push(solid);
        self.work[1] += 2;
    }

    /// After the last fading model and what runs after the 3D: mixes what
    /// was behind them back in.
    pub(crate) fn near_fade_after(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, ctx: &NativeCtx, mem: &LocalMemory) {
        if self.near_fade.drawn.is_empty() {
            return;
        }
        let p = self.scene_prep(enc, b, ctx, mem);
        self.flush(enc, b);
        self.rhi_flush(enc);
        let drawn = std::mem::take(&mut self.near_fade.drawn);
        let (t, d) = (&self.targets[&p.key], &self.depths[&p.zkey]);
        let Some(behind) = self.near_fade.behind.as_ref().filter(|h| h.size() == t.tex.size()) else { return };
        let pipe = self.near_fade.pipeline.get_or_insert_with(|| {
            let module = self.device.create_shader_module(gpu::ShaderModuleDescriptor { label: Some("near fade"), source: gpu::ShaderSource::Wgsl(SHADER.into()) });
            self.device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some("near fade"),
                layout: None,
                vertex: gpu::VertexState { module: &module, entry_point: Some("vs"), buffers: &[], compilation_options: Default::default() },
                fragment: Some(gpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    // The picture's alpha stays the model's tag, as the
                    // game's blend leaves it.
                    targets: &[Some(gpu::ColorTargetState { format: TARGET_FORMAT, blend: Some(gpu::BlendState::ALPHA_BLENDING), write_mask: gpu::ColorWrites::COLOR })],
                    compilation_options: Default::default(),
                }),
                primitive: gpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: gpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        let view = |t: &gpu::Texture| t.create_view(&Default::default());
        let (behind, now) = (view(behind), view(&d._tex));
        for (k, solid) in drawn.iter().enumerate().filter(|(_, s)| **s < 1.0) {
            let after = self.near_fade.depths.get(k + 1).map_or_else(|| now.clone(), view);
            let before = view(&self.near_fade.depths[k]);
            let u: Vec<u8> = [1.0 - solid, 0.0, 0.0, 0.0].iter().flat_map(|v: &f32| v.to_le_bytes()).collect();
            let ubuf = gpu::util::DeviceExt::create_buffer_init(
                &self.device,
                &gpu::util::BufferInitDescriptor { label: Some("near fade"), contents: &u, usage: gpu::BufferUsages::UNIFORM },
            );
            let bind = self.device.create_bind_group(&gpu::BindGroupDescriptor {
                label: Some("near fade"),
                layout: &pipe.get_bind_group_layout(0),
                entries: &[
                    gpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                    gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&behind) },
                    gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(&before) },
                    gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&after) },
                    gpu::BindGroupEntry { binding: 4, resource: gpu::BindingResource::TextureView(&now) },
                ],
            });
            let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("near fade"),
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
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
            self.work[0] += 1;
        }
        self.fb_copy = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_gs::draw::DrawState;
    use sor_gs::regs::{Alpha, Frame, Test, Tex0};

    const PICTURE: u64 = 0;
    const SIDE: u64 = 0x78;

    fn frame(fbp: u64) -> Frame {
        Frame(fbp | 10 << 16)
    }

    fn sprite(from: u64, to: u64, blend: Option<u64>) -> Command {
        let mut state = DrawState { frame: frame(to), tme: true, tex0: Tex0(from * 32 | 10 << 14), ..Default::default() };
        if let Some(fix) = blend {
            // (Cs - Cd) * FIX + Cd, where the texel's alpha is above 0.
            state.abe = true;
            state.alpha = Alpha(1 << 2 | 2 << 4 | 1 << 6 | fix << 32);
            state.test = Test(1 | 6 << 1);
        }
        Command::Draw(Draw { state, vertices: Vec::new(), kind: DrawKind::Sprites, texture: None, palette: None, path: 3 })
    }

    fn item(anchor: u32, fbp: u64) -> Command {
        Command::Native { frame: 0, anchor, ctx: Box::new(NativeCtx { frame: frame(fbp), ..Default::default() }) }
    }

    /// Level 1, glow, then two pillars (10, 11) fading by different shares,
    /// then the HUD.
    fn tick() -> Vec<Command> {
        let copy = || sprite(PICTURE, SIDE, None);
        let back = |fix| sprite(SIDE, PICTURE, Some(fix));
        let glow = sprite(0x100, PICTURE, None);
        vec![item(1, PICTURE), glow, copy(), copy(), item(10, SIDE), back(0x40), back(0x40), copy(), item(11, SIDE), back(0x60), item(90, PICTURE)]
    }

    fn anchors(cmds: &[Command]) -> Vec<u32> {
        cmds.iter()
            .map(|c| match c {
                Command::Native { anchor, ctx, .. } => {
                    assert_eq!(ctx.frame, frame(PICTURE), "item {anchor} is not in the picture");
                    *anchor
                }
                _ => 0,
            })
            .collect()
    }

    fn run(cmds: &[Command], early: bool) -> Option<(Vec<Command>, Fades)> {
        let is = |c: &Command, r: std::ops::Range<u32>| matches!(c, Command::Native { anchor, .. } if r.contains(anchor));
        rewrite(cmds, early, &|c| is(c, 10..20), &|c| is(c, 1..10))
    }

    #[test]
    fn a_fading_model_is_drawn_into_the_picture() {
        let (out, fades) = run(&tick(), false).unwrap();
        assert_eq!(anchors(&out), [1, 0, 10, 11, 90]);
        assert_eq!(fades.into_iter().collect::<Vec<_>>(), [(2, Fade::Drawn(0.5)), (3, Fade::Drawn(0.75))]);
    }

    #[test]
    fn it_moves_up_to_the_scene_when_something_runs_after_that() {
        let (out, fades) = run(&tick(), true).unwrap();
        assert_eq!(anchors(&out), [1, 10, 11, 0, 90]);
        assert_eq!(fades.into_iter().collect::<Vec<_>>(), [(1, Fade::Drawn(0.5)), (2, Fade::Drawn(0.75))]);
    }

    #[test]
    fn a_model_that_is_nearly_gone_stays_behind_the_light() {
        let cmds = [item(1, PICTURE), sprite(0x100, PICTURE, None), sprite(PICTURE, SIDE, None), item(10, SIDE), sprite(SIDE, PICTURE, Some(0x20)), item(90, PICTURE)];
        let (out, fades) = run(&cmds, true).unwrap();
        assert_eq!(anchors(&out), [1, 10, 0, 10, 90]);
        assert!(ends(&fades, 1) && ends(&fades, 3));
        assert_eq!(fades.into_iter().collect::<Vec<_>>(), [(1, Fade::Traced), (3, Fade::Late(0.25))]);
    }

    #[test]
    fn other_copies_stay_as_they_are() {
        // No model over the copy, or a copy that is never blended back.
        let effect = [sprite(PICTURE, SIDE, None), sprite(SIDE, PICTURE, Some(0x40))];
        assert!(run(&effect, true).is_none());
        let unused = [sprite(PICTURE, SIDE, None), item(10, SIDE), item(90, PICTURE)];
        assert!(run(&unused, true).is_none());
    }
}
