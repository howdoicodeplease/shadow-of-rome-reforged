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
    pub(crate) regs: PrivRegs,
    /// `cmds` with native 2D lists turned into their draws (as `execute`
    /// does), when there are any: the display copy may be one of them.
    expanded: Option<Vec<Command>>,
    /// Index of the display copy in the expanded list and the buffer it
    /// copies from.
    copy: Option<(usize, u32)>,
}

/// Per-part matrices of one real frame: joints, Ws, Wc.
pub(crate) type Parts = HashMap<PartKey, (std::sync::Arc<[Mat4]>, Mat4, Mat4)>;

/// An in-between frame's joints one tick back from the moment drawn (for
/// motion vectors): blended here, or the tick before's for the GPU to
/// blend (`sor_native_rhi::Prep::set_motion_from`).
enum BackJoints {
    Cpu(Vec<Mat4>),
    Gpu(std::sync::Arc<[Mat4]>),
}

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
    /// Planar shadow casters' joints, by part, of the frame before the
    /// newest and of the newest (casters are drawn with the scene camera
    /// times their flattening, so only their joints are kept).
    shadow_prev: HashMap<PartKey, sor_native::items::Joints>,
    shadow_cur: HashMap<PartKey, sor_native::items::Joints>,
    /// During a replay: the scene camera's move from the newest frame to
    /// the moment drawn (Ws, Wc), from the first model drawn; shadow
    /// casters get the same move.
    pub(crate) cam_move: Option<(Mat4, Mat4, Mat4)>,
    /// Replays drawn and those that could not move the camera.
    pub replays: u64,
    pub still_camera: u64,
    /// Holds the displayed buffer while a replay's display copy is shown.
    pub(crate) saved: Option<gpu::Texture>,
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

fn replay_motion_wide() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_REPLAY_MOTION_WIDE").map_or(true, |v| v.trim() != "0"))
}

impl Renderer {
    /// Called at the start of each real (not replayed) frame: the newest
    /// frame's part matrices become the previous ones.
    pub(crate) fn replay_new_frame(&mut self) {
        if self.replay.alpha.is_none() {
            self.replay.prev = std::mem::take(&mut self.replay.cur);
            self.replay.shadow_prev = std::mem::take(&mut self.replay.shadow_cur);
            self.taa.ticks += 1;
        }
    }

    /// Keeps a drawn frame's commands, memory and display registers for
    /// [`Renderer::replay`] (the previous one is dropped).
    /// Called before a real frame that will be kept runs: copies aside the
    /// targets it draws into (see `ReplayState::before`).
    pub fn before_frame(&mut self, cmds: &[Command]) {
        let (expanded, fades) = self.drawn_list(cmds);
        // A tick drawn the PC way is drawn again without touching any
        // buffer (`pc_frame`): nothing to copy aside.
        if self.pc_frame() {
            let list = expanded.as_deref().unwrap_or(cmds);
            let hud = if self.ui.on { crate::ui_layer::split(list, &self.ui.displayed, &|c| self.native_mark(c)) } else { Vec::new() };
            let rt = self.rt_points(list, &fades);
            if self.pc_check(list, &hud, &rt, None, &fades).is_ok() {
                self.replay.keys.clear();
                return;
            }
        }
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
        self.vr_kept();
        let main = if regs.en(0) { 0 } else { 1 };
        let shown = regs.circuit(main).fbp;
        let (expanded, _) = self.drawn_list(&cmds);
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
        if copy.is_some() && !self.pc_can_replay() {
            // The real frame's result, put back after each replay.
            let keys = self.replay.keys.clone();
            let old = std::mem::take(&mut self.replay.after);
            self.replay.after = self.save_state(&keys, old);
        }
        if let Some(old) = self.replay.kept.replace(Kept { cmds, mem, regs, expanded, copy }) {
            self.give_back_mem(Box::new(old.mem));
        }
        self.pc_slot_report("keep");
    }

    /// Whether a kept frame can be replayed (one with a display copy).
    pub fn can_replay(&self) -> bool {
        if self.pc_can_replay() {
            return self.replay.kept.is_some();
        }
        self.replay.kept.as_ref().is_some_and(|k| k.copy.is_some())
    }

    /// Presents the kept frame as it was drawn (for a frame that can't be
    /// replayed).
    pub fn present_kept(&mut self) -> Option<gpu::Texture> {
        let kept = self.replay.kept.take()?;
        let pic = self.present(&kept.regs, &kept.mem);
        self.replay.kept = Some(kept);
        // Split screen: the tick once per player instead.
        if self.split_wanted() {
            if let Some(s) = self.split_frame(1.0) {
                return Some(s);
            }
        }
        pic
    }

    /// Draws the kept frame again at `alpha` (0 = the previous tick, 1 =
    /// the newest) and returns the picture, as `present` does. `None` when
    /// nothing is kept or the frame has no display copy to leave out.
    pub fn replay(&mut self, alpha: f32) -> Option<gpu::Texture> {
        if self.split_wanted() {
            if let Some(s) = self.split_frame(alpha) {
                return Some(s);
            }
        }
        // The PC frame draws only the tick's 3D again (`pc_frame`).
        if self.pc_can_replay() {
            let kept = self.replay.kept.take()?;
            let pic = self.pc_replay(alpha, &kept.mem, &kept.regs);
            self.replay.kept = Some(kept);
            return pic;
        }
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
        self.replay.cam_move = None;
        // Motion vectors and anti-aliasing state of an in-between frame
        // (`taa`): one tick of motion back from the pose drawn; the real
        // frame's jitter and motion are kept for its own display copy.
        let taa_saved = self.taa_replay_begin();
        // From the targets as they were before the frame: the frame runs
        // as it did, display copy included (it carries the previous
        // picture, which the frame may read).
        self.restore_before();
        self.scene.motion_replay_begin();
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
        self.scene.motion_replay_end();
        self.taa_replay_end(taa_saved);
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
    pub(crate) fn save_target(&mut self, key: u32) -> Option<gpu::Texture> {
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
    pub(crate) fn restore_target(&mut self, key: u32, saved: &gpu::Texture) {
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
                        // Also of parts out of the picture: one that comes
                        // into view moves from its last pose, like the rest.
                        self.replay.cur.insert(d.part.seen(), (std::sync::Arc::from(&d.joints[..]), d.camera.ws, d.camera.wc));
                    }
                }
                Item::Model(d) => {
                    self.replay.cur.insert(d.part, (std::sync::Arc::from(&d.joints[..]), d.camera.ws, d.camera.wc));
                }
                Item::Stage(s) => {
                    for d in &s.draws {
                        self.replay.cur.insert(d.part, (std::sync::Arc::from(&[][..]), d.camera.ws, d.camera.wc));
                    }
                }
                Item::Shadows(s) => {
                    for c in &s.casters {
                        self.replay.shadow_cur.insert(c.draw.part, c.draw.joints.clone());
                    }
                }
                _ => {}
            }
            return item;
        };
        let prev = &self.replay.prev;
        let mut still = false;
        // The GPU blends the joints of parts the Vulkan path draws (with
        // ray tracing off: the tracer takes the blended poses from here).
        let gpu_lerp = !self.rt_enabled() && self.scene.rhi.as_mut().is_some_and(|r| r.prep().gpu_joint_lerp());
        // Motion vectors of an in-between frame point one tick back from
        // the pose drawn (alpha - 1 between the two real frames), so they
        // have the same length as a real frame's; the anti-aliasing scales
        // them by the time since the picture before (`taa`).
        let mut motion: Vec<(PartKey, BackJoints, Mat4)> = Vec::new();
        // The camera's move to the moment drawn and one tick before it
        // (Ws, Wc, Ws one tick back), from the first part that moves
        // rigidly; parts that change shape between ticks (growing blood
        // pools) or have no last pose follow the camera with it.
        let mut first_move: Option<(Mat4, Mat4, Mat4)> = self.replay.cam_move;
        type Moved = (Option<Mat4>, Option<Mat4>, Option<Mat4>);
        let mut memo: Option<((Mat4, Mat4, Mat4, Mat4), Moved)> = None;
        let mut cam = |part: &PartKey, c: &mut sor_native::items::Camera, joints: Option<&[Mat4]>, gpu: bool, motion: &mut Vec<(PartKey, BackJoints, Mat4)>, first: &mut Option<(Mat4, Mat4, Mat4)>| -> Option<Vec<Mat4>> {
            let Some((j0, ws0, wc0)) = prev.get(part) else {
                if let Some((mws, mwc, mback)) = *first {
                    motion.push((*part, BackJoints::Cpu(joints.map_or_else(Vec::new, |j| j.to_vec())), interp::mul(&mback, &c.ws)));
                    c.ws = interp::mul(&mws, &c.ws);
                    c.wc = interp::mul(&mwc, &c.wc);
                }
                return None;
            };
            // The parts of one model mostly share their matrices: the
            // in-between ones are worked out once per distinct pair.
            let key = (*ws0, *wc0, c.ws, c.wc);
            let moved = match memo.as_ref() {
                Some((k, r)) if *k == key => *r,
                _ => {
                    let r = (interp::ws_between(ws0, &c.ws, alpha), interp::ws_between(wc0, &c.wc, alpha), interp::ws_between(ws0, &c.ws, alpha - 1.0));
                    memo = Some((key, r));
                    r
                }
            };
            // GPU blending: the newest joints stay, the tick before's go
            // with them (same count: a changed set is not blended).
            let gpu = gpu && joints.is_some_and(|j| j.len() == j0.len() && !j.is_empty());
            let (jt, jb) = if gpu {
                (None, BackJoints::Gpu(std::sync::Arc::clone(j0)))
            } else {
                (joints.map(|j| interp::lerp_joints(j0, j, alpha)), BackJoints::Cpu(joints.map_or_else(Vec::new, |j| interp::lerp_joints(j0, j, alpha - 1.0))))
            };
            match moved {
                (Some(ws), Some(wc), Some(back)) => {
                    if first.is_none() {
                        if let (Some(a), Some(b)) = (interp::inverse(&c.ws), interp::inverse(&c.wc)) {
                            *first = Some((interp::mul(&ws, &a), interp::mul(&wc, &b), interp::mul(&back, &a)));
                        }
                    }
                    motion.push((*part, jb, back));
                    c.ws = ws;
                    c.wc = wc;
                }
                _ => match *first {
                    Some((mws, mwc, mback)) => {
                        motion.push((*part, jb, interp::mul(&mback, &c.ws)));
                        c.ws = interp::mul(&mws, &c.ws);
                        c.wc = interp::mul(&mwc, &c.wc);
                    }
                    None => {
                        still = true;
                        // No motion entry to hand the GPU the blend: blend here.
                        if gpu {
                            return joints.map(|j| interp::lerp_joints(j0, j, alpha));
                        }
                    }
                },
            }
            jt
        };
        let item = match item {
            Item::Models(mut s) => {
                // A set the wgpu backend draws too (`draw_models`) is blended here.
                let gpu = gpu_lerp && s.draws.iter().all(sor_native_rhi::supports_model);
                for d in &mut s.draws {
                    if let Some(j) = cam(&d.part.seen(), &mut d.camera, Some(&d.joints), gpu, &mut motion, &mut first_move) {
                        d.joints = j.into();
                    }
                }
                Item::Models(s)
            }
            Item::Model(mut d) => {
                let gpu = gpu_lerp && sor_native_rhi::supports_model(&d);
                if let Some(j) = cam(&d.part, &mut d.camera, Some(&d.joints), gpu, &mut motion, &mut first_move) {
                    d.joints = j.into();
                }
                Item::Model(d)
            }
            Item::Stage(mut s) => {
                for d in &mut s.draws {
                    cam(&d.part, &mut d.camera, None, false, &mut motion, &mut first_move);
                }
                Item::Stage(s)
            }
            Item::Fx(mut s) => {
                // World-space effects (blood decals, particles) follow the
                // camera to the moment drawn; screen-space ones were
                // projected by the game and stay.
                if let Some((mws, mwc, _)) = first_move {
                    for d in &mut s.draws {
                        if matches!(d, sor_native::fx::FxDraw::Strip(_) | sor_native::fx::FxDraw::Particles(_)) {
                            let c = d.camera_mut();
                            c.ws = interp::mul(&mws, &c.ws);
                            c.wc = interp::mul(&mwc, &c.wc);
                        }
                    }
                }
                Item::Fx(s)
            }
            Item::Shadows(mut s) => {
                // Casters: the scene camera's move (taken from the models)
                // and their joints in between, so shadows stay under the
                // in-between characters.
                if let Some((mws, mwc, _)) = self.replay.cam_move {
                    for c in &mut s.casters {
                        c.draw.camera.ws = interp::mul(&mws, &c.draw.camera.ws);
                        c.draw.camera.wc = interp::mul(&mwc, &c.draw.camera.wc);
                        if let Some(j0) = self.replay.shadow_prev.get(&c.draw.part) {
                            c.draw.joints = interp::lerp_joints(j0, &c.draw.joints, alpha).into();
                        }
                    }
                }
                Item::Shadows(s)
            }
            other => other,
        };
        // Photo mode's free camera (`access`): every 3D item moved the same.
        let item = crate::access::photo_move(item);
        self.replay.cam_move = first_move;
        // The items get the wide picture's squeeze and the FOV setting later
        // (`native_scene::Prep::view`); the poses one tick back get them
        // here. Without it an in-between frame's motion vectors on a wide
        // picture pointed up to a sixth of the screen off.
        // SOR_REPLAY_MOTION_WIDE=0: as before, to compare.
        let (kx, ky) = if replay_motion_wide() { self.view_scale() } else { (1.0, 1.0) };
        for (part, joints, mut ws) in motion {
            if kx != 1.0 || ky != 1.0 {
                crate::native_scene::widen(&mut [[0.0; 4]; 4], &mut ws, kx, ky);
            }
            match joints {
                BackJoints::Cpu(joints) => {
                    if let Some(r) = self.scene.rhi.as_mut() {
                        r.prep().set_motion_prev(part, joints.clone(), ws);
                    }
                    if let Some(be) = self.scene.backend.as_mut() {
                        be.set_motion_prev(part, joints, ws);
                    }
                }
                // Only the Vulkan path draws these parts.
                BackJoints::Gpu(prev) => {
                    if let Some(r) = self.scene.rhi.as_mut() {
                        r.prep().set_motion_from(part, prev, ws, alpha);
                    }
                }
            }
        }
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
