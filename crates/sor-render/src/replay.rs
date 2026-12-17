//! Frames between game ticks: the newest tick's frame drawn again with the
//! native items moved to a time between the previous tick and the newest
//! (ADR 0002; the math is `sor_native::interp`).
//!
//! The app hands each drawn frame's command list over with
//! [`Renderer::keep_frame`]; [`Renderer::replay`] then runs it again with
//! `alpha` in 0..1:
//!
//! - **Native items** (characters, levels, and the camera of everything
//!   native) are drawn from interpolated copies: joints lerped per
//!   `PartKey` between the previous real frame and this one, and the
//!   screen and clip matrices moved by the camera's rigid move between the
//!   two frames' screen matrices (`interp::ws_between`). Nothing in the
//!   game is touched: the simulation stays bit-exact.
//! - **Everything on the GS path** (HUD, menus, what is not native yet)
//!   is drawn again as it was. Memory writes are uploads of the same
//!   bytes, so running them again changes nothing.
//! - **The display copy.** This game shows the previous frame: each frame
//!   starts with a whole-screen copy of the frame buffer into the buffer
//!   that is displayed. A replay first puts every target and depth buffer
//!   the frame draws into back as it was before the frame
//!   (`before_frame`), runs the frame as it ran (copy included), then runs
//!   the copy once more at the end and presents: the in-between picture is
//!   the frame being drawn, between the previous tick (alpha 0, the
//!   picture the game shows now) and the newest (alpha 1, the picture the
//!   game shows next tick). The shown buffer is put back after presenting.
//!
//! Checked in the arena with scene-test (`SOR_SCENE_REPLAY=0.3,0.7,1
//! SOR_SCENE_REPLAY_HOLD=1`): the alpha-1 replay of frame N is pixel-
//! identical to the normal run's picture at N+1, effects on and off, and
//! the game's RAM is unchanged.

use std::collections::HashMap;

use sor_gs::draw::Command;
use sor_gs::mem::LocalMemory;
use sor_gs::regs::PrivRegs;
use sor_native::interp;
use sor_native::items::{Mat4, PartKey};

use crate::Renderer;

/// A drawn frame kept for replays.
pub(crate) struct Kept {
    cmds: Vec<Command>,
    mem: LocalMemory,
    regs: PrivRegs,
    /// `cmds` with native 2D lists turned into their draws (as `execute`
    /// does), when there are any: the display copy may be one of them.
    expanded: Option<Vec<Command>>,
    /// Index of the display copy in the expanded list and the buffer it
    /// copies from.
    copy: Option<(usize, u32)>,
}

/// Per-part matrices of one real frame: joints, Ws, Wc.
pub(crate) type Parts = HashMap<PartKey, (Vec<Mat4>, Mat4, Mat4)>;

#[derive(Default)]
pub(crate) struct ReplayState {
    pub kept: Option<Kept>,
    /// Set while a replay runs: how far between the ticks it draws.
    pub alpha: Option<f32>,
    /// During a replay: the displayed buffer whose first whole-screen copy
    /// is left out (taken when it is skipped).
    pub skip: Option<u32>,
    /// Matrices of the frame before the newest, and of the newest.
    pub prev: Parts,
    pub cur: Parts,
    /// Replays drawn and those that could not move the camera.
    pub replays: u64,
    pub still_camera: u64,
    /// Holds the displayed buffer while a replay's display copy is shown.
    saved: Option<gpu::Texture>,
    /// The targets the kept frame draws into, as they were before it ran:
    /// each replay starts from these (the game's own feedback passes read
    /// last frame's buffers, so drawing a frame twice is not the same as
    /// once).
    before: Saved,
    /// The same targets as the real frame left them: put back after each
    /// replay, so the next real frame reads what it would have without
    /// in-between frames (flare occlusion, glow feedback, afterimages read
    /// last frame's buffers; an in-between picture left there showed as
    /// stray flare ghosts once real frames were shown, Dec 17 2026).
    after: Saved,
    /// The targets (keys) the kept frame draws into.
    keys: Vec<u32>,
    /// The real frame's motion vectors (anti-aliasing), put back with
    /// `after`.
    after_motion: crate::taa::MotionSaved,
}

/// Copies of targets and depth buffers with their bookkeeping.
#[derive(Default)]
pub(crate) struct Saved {
    targets: HashMap<u32, gpu::Texture>,
    /// Every depth buffer (draws test against last run's).
    depths: HashMap<u32, gpu::Texture>,
    /// (wrote16, unclamped, dirty) per target, the low-resolution marks,
    /// and fresh depths. Targets and depth buffers made since are dropped
    /// when these are put back.
    flags: HashMap<u32, (bool, bool, [u32; 4])>,
    lowres: HashMap<u32, (u8, [u32; 4])>,
    fresh: Vec<u32>,
}

impl Renderer {
    /// Called at the start of each real (not replayed) frame: the newest
    /// frame's part matrices become the previous ones.
    pub(crate) fn replay_new_frame(&mut self) {
        if self.replay.alpha.is_none() {
            self.replay.prev = std::mem::take(&mut self.replay.cur);
        }
    }

    /// Keeps a drawn frame's commands, memory and display registers for
    /// [`Renderer::replay`] (the previous one is dropped).
    /// Called before a real frame that will be kept runs: copies aside the
    /// targets it draws into (see `ReplayState::before`).
    pub fn before_frame(&mut self, cmds: &[Command]) {
        let expanded = self.expand_native_ui(cmds);
        let mut keys: Vec<u32> = expanded
            .as_deref()
            .unwrap_or(cmds)
            .iter()
            .filter_map(|c| match c {
                Command::Draw(d) => Some(crate::tkey(d.state.frame.fbp(), d.state.frame.fbw())),
                Command::Native { ctx, .. } => Some(crate::tkey(ctx.frame.fbp(), ctx.frame.fbw())),
                _ => None,
            })
            .collect();
        keys.sort_unstable();
        keys.dedup();
        let old = std::mem::take(&mut self.replay.before);
        self.replay.before = self.save_state(&keys, old);
        self.replay.keys = keys;
    }

    /// Copies the targets `keys` and every depth buffer aside, reusing the
    /// textures of `old` where they fit.
    fn save_state(&mut self, keys: &[u32], mut old: Saved) -> Saved {
        let mut out = Saved {
            flags: self.targets.iter().map(|(&k, t)| (k, (t.wrote16, t.unclamped, t.dirty))).collect(),
            lowres: self.lowres.clone(),
            fresh: self.fresh_depth.clone(),
            ..Default::default()
        };
        let mut enc = self.device.create_command_encoder(&Default::default());
        for k in keys {
            let Some(t) = self.targets.get(k) else { continue };
            let saved = match old.targets.remove(k) {
                Some(s) if same(&s, &t.tex) => s,
                _ => copy_like(&self.device, &t.tex),
            };
            enc.copy_texture_to_texture(t.tex.as_image_copy(), saved.as_image_copy(), t.tex.size());
            out.targets.insert(*k, saved);
        }
        for (&k, d) in &self.depths {
            let saved = match old.depths.remove(&k) {
                Some(s) if same(&s, &d._tex) => s,
                _ => copy_like(&self.device, &d._tex),
            };
            enc.copy_texture_to_texture(d._tex.as_image_copy(), saved.as_image_copy(), d._tex.size());
            out.depths.insert(k, saved);
        }
        self.queue.submit([enc.finish()]);
        out
    }

    /// Puts the targets back as `before_frame` found them.
    fn restore_before(&mut self) {
        let saved = std::mem::take(&mut self.replay.before);
        self.restore_state(&saved);
        self.replay.before = saved;
    }

    /// Puts the targets back as the real frame left them.
    fn restore_after(&mut self) {
        let saved = std::mem::take(&mut self.replay.after);
        self.restore_state(&saved);
        self.replay.after = saved;
        let motion = std::mem::take(&mut self.replay.after_motion);
        self.taa_motion_restore(&motion);
        self.replay.after_motion = motion;
    }

    fn restore_state(&mut self, saved: &Saved) {
        let flags = &saved.flags;
        self.targets.retain(|k, _| flags.contains_key(k));
        for (k, t) in self.targets.iter_mut() {
            (t.wrote16, t.unclamped, t.dirty) = flags[k];
        }
        let depths = &saved.depths;
        self.depths.retain(|k, _| depths.contains_key(k));
        self.lowres = saved.lowres.clone();
        self.fresh_depth = saved.fresh.clone();
        let mut enc = self.device.create_command_encoder(&Default::default());
        for (k, t) in &saved.targets {
            if let Some(cur) = self.targets.get(k) {
                if same(t, &cur.tex) {
                    enc.copy_texture_to_texture(t.as_image_copy(), cur.tex.as_image_copy(), t.size());
                }
            }
        }
        for (k, t) in &saved.depths {
            if let Some(d) = self.depths.get(k) {
                if same(t, &d._tex) {
                    enc.copy_texture_to_texture(t.as_image_copy(), d._tex.as_image_copy(), t.size());
                }
            }
        }
        self.queue.submit([enc.finish()]);
    }

    pub fn keep_frame(&mut self, cmds: Vec<Command>, mem: LocalMemory, regs: PrivRegs) {
        let main = if regs.en(0) { 0 } else { 1 };
        let shown = regs.circuit(main).fbp;
        let expanded = self.expand_native_ui(&cmds);
        // No in-between frames of a movie: nothing in it moves between
        // ticks, and drawing it again re-uploads its picture.
        let movie = self.movie.is_some();
        let copy = if movie { None } else { expanded.as_deref().unwrap_or(&cmds).iter().enumerate().find_map(|(i, c)| match c {
            Command::Draw(d) if d.state.frame.fbp() == shown => {
                crate::ui_layer::copy_source(d).map(|src| (i, src))
            }
            // The copy as a native frame operation (frame:native).
            Command::Native { frame, anchor, ctx } if ctx.frame.fbp() == shown => {
                match self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| &e.item) {
                    Some(sor_native::Item::Frame(op)) => match op.kind {
                        sor_native::items::FrameOpKind::Copy { fbp, .. } => Some((i, fbp)),
                        _ => None,
                    },
                    _ => None,
                }
            }
            _ => None,
        }) };
        if std::env::var_os("SOR_REPLAY_DEBUG").is_some() {
            let list = expanded.as_deref().unwrap_or(&cmds);
            eprintln!("keep_frame: shown fbp {shown:#x}, {} cmds ({} expanded), copy {copy:?}", cmds.len(), list.len());
            for (i, c) in list.iter().enumerate().take(8) {
                if let Command::Native { frame, anchor, .. } = c {
                    let item = self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| format!("{:?}", e.item).chars().take(80).collect::<String>());
                    eprintln!("  {i}: native {frame}/{anchor} {item:?}");
                }
                if let Command::Draw(d) = c {
                    eprintln!("  {i}: draw fbp {:#x} kind {:?} n{} tme {} copy_source {:?}", d.state.frame.fbp(), d.kind, d.vertices.len(), d.state.tme, crate::ui_layer::copy_source(d));
                }
            }
        }
        if copy.is_some() {
            // The real frame's result, put back after each replay.
            let keys = self.replay.keys.clone();
            let old = std::mem::take(&mut self.replay.after);
            self.replay.after = self.save_state(&keys, old);
            let old = std::mem::take(&mut self.replay.after_motion);
            self.replay.after_motion = self.taa_motion_save(old);
        }
        self.replay.kept = Some(Kept { cmds, mem, regs, expanded, copy });
    }

    /// Whether a kept frame can be replayed (one with a display copy).
    pub fn can_replay(&self) -> bool {
        self.replay.kept.as_ref().is_some_and(|k| k.copy.is_some())
    }

    /// Presents the kept frame as it was drawn (for a frame that can't be
    /// replayed).
    pub fn present_kept(&mut self) -> Option<gpu::Texture> {
        let kept = self.replay.kept.take()?;
        let pic = self.present(&kept.regs, &kept.mem);
        self.replay.kept = Some(kept);
        pic
    }

    /// Draws the kept frame again at `alpha` (0 = the previous tick, 1 =
    /// the newest) and returns the picture, as `present` does. `None` when
    /// nothing is kept or the frame has no display copy to leave out.
    pub fn replay(&mut self, alpha: f32) -> Option<gpu::Texture> {
        let kept = self.replay.kept.take()?;
        let Some((copy_at, _)) = kept.copy else {
            self.replay.kept = Some(kept);
            return None;
        };
        let displayed = self.ui.displayed.clone();
        // The HUD layers as the real frame left them: the replay's display
        // copy moves them between targets (without this the next real
        // frame's copy found no layer to carry and the HUD vanished).
        let layers = self.ui.assignment();
        let stopped = self.ui.stopped;
        self.replay.alpha = Some(alpha.clamp(0.0, 1.0));
        // From the targets as they were before the frame: the frame runs
        // as it did, display copy included (it carries the previous
        // picture, which the frame may read).
        self.restore_before();
        self.taa.replay_copies = 0;
        if let Some(be) = self.scene.backend.as_mut() {
            be.replay_begin();
        }
        self.execute(&kept.cmds, &kept.mem);
        // The display copy last, so the shown buffer holds this frame
        // (made the way the game makes it: its copy may filter). The game
        // reads the shown buffer as the previous picture (afterimages,
        // flares), so it is put back after presenting: every replay of
        // this frame, and the next real one, see the picture before.
        let list = kept.expanded.as_deref().unwrap_or(&kept.cmds);
        let shown = match &list[copy_at] {
            Command::Draw(d) => Some(crate::tkey(d.state.frame.fbp(), d.state.frame.fbw())),
            Command::Native { ctx, .. } => Some(crate::tkey(ctx.frame.fbp(), ctx.frame.fbw())),
            _ => None,
        };
        let saved = shown.and_then(|k| self.save_target(k));
        let copy = [list[copy_at].clone()];
        self.execute(&copy, &kept.mem);
        let pic = self.present(&kept.regs, &kept.mem);
        if let (Some(k), Some(t)) = (shown, saved) {
            self.restore_target(k, &t);
            self.replay.saved = Some(t);
        }
        // Every target and depth buffer as the real frame left them.
        self.restore_after();
        if let Some(be) = self.scene.backend.as_mut() {
            be.replay_end();
        }
        self.replay.alpha = None;
        self.replay.skip = None;
        self.ui.displayed = displayed;
        self.ui.reassign(&layers);
        self.ui.stopped = stopped;
        self.replay.replays += 1;
        self.replay.kept = Some(kept);
        pic
    }

    /// Copies target `key` aside (into a texture kept between replays).
    fn save_target(&mut self, key: u32) -> Option<gpu::Texture> {
        let t = self.targets.get(&key)?;
        let size = t.tex.size();
        let saved = match self.replay.saved.take() {
            Some(s) if same(&s, &t.tex) => s,
            _ => copy_like(&self.device, &t.tex),
        };
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_texture(t.tex.as_image_copy(), saved.as_image_copy(), size);
        self.queue.submit([enc.finish()]);
        Some(saved)
    }

    /// Puts back what `save_target` copied (when the target kept its size).
    fn restore_target(&mut self, key: u32, saved: &gpu::Texture) {
        let Some(t) = self.targets.get(&key) else { return };
        if !same(saved, &t.tex) {
            return;
        }
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_texture(saved.as_image_copy(), t.tex.as_image_copy(), saved.size());
        self.queue.submit([enc.finish()]);
    }

    /// Whether `d` is the display copy a running replay leaves out (true
    /// once per replay).
    pub(crate) fn replay_skips(&mut self, d: &sor_gs::draw::Draw) -> bool {
        match self.replay.skip {
            Some(shown) if d.state.frame.fbp() == shown && crate::ui_layer::copy_source(d).is_some() => {
                self.replay.skip = None;
                true
            }
            _ => false,
        }
    }

    /// A native item as it is drawn: in a real frame its parts' matrices
    /// are noted for the next replays; in a replay, an interpolated copy.
    pub(crate) fn replay_item(&mut self, item: sor_native::Item) -> sor_native::Item {
        use sor_native::Item;
        let Some(alpha) = self.replay.alpha else {
            match &item {
                Item::Models(s) => {
                    for d in &s.draws {
                        self.replay.cur.insert(d.part, (d.joints.clone(), d.camera.ws, d.camera.wc));
                    }
                }
                Item::Model(d) => {
                    self.replay.cur.insert(d.part, (d.joints.clone(), d.camera.ws, d.camera.wc));
                }
                Item::Stage(s) => {
                    for d in &s.draws {
                        self.replay.cur.insert(d.part, (Vec::new(), d.camera.ws, d.camera.wc));
                    }
                }
                _ => {}
            }
            return item;
        };
        let prev = &self.replay.prev;
        let mut still = false;
        let mut cam = |part: &PartKey, c: &mut sor_native::items::Camera| {
            let Some((_, ws0, wc0)) = prev.get(part) else { return };
            match (interp::ws_between(ws0, &c.ws, alpha), interp::ws_between(wc0, &c.wc, alpha)) {
                (Some(ws), Some(wc)) => {
                    c.ws = ws;
                    c.wc = wc;
                }
                _ => still = true,
            }
        };
        let item = match item {
            Item::Models(mut s) => {
                for d in &mut s.draws {
                    cam(&d.part, &mut d.camera);
                    if let Some((j0, _, _)) = prev.get(&d.part) {
                        d.joints = interp::lerp_joints(j0, &d.joints, alpha);
                    }
                }
                Item::Models(s)
            }
            Item::Model(mut d) => {
                cam(&d.part, &mut d.camera);
                if let Some((j0, _, _)) = prev.get(&d.part) {
                    d.joints = interp::lerp_joints(j0, &d.joints, alpha);
                }
                Item::Model(d)
            }
            Item::Stage(mut s) => {
                for d in &mut s.draws {
                    cam(&d.part, &mut d.camera);
                }
                Item::Stage(s)
            }
            other => other,
        };
        if still {
            self.replay.still_camera += 1;
        }
        item
    }
}

/// Whether `a` can take a copy of `b`.
fn same(a: &gpu::Texture, b: &gpu::Texture) -> bool {
    a.size() == b.size() && a.format() == b.format() && a.sample_count() == b.sample_count() && a.mip_level_count() == b.mip_level_count()
}

/// A texture to copy `t` into.
fn copy_like(device: &gpu::Device, t: &gpu::Texture) -> gpu::Texture {
    device.create_texture(&gpu::TextureDescriptor {
        label: Some("replay saved target"),
        size: t.size(),
        mip_level_count: t.mip_level_count(),
        sample_count: t.sample_count(),
        dimension: gpu::TextureDimension::D2,
        format: t.format(),
        usage: gpu::TextureUsages::COPY_DST | gpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}
