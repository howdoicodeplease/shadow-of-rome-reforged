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

use sor_fast::HashMap;

use sor_gs::draw::Command;
use sor_gs::mem::LocalMemory;
use sor_gs::regs::PrivRegs;
use sor_native::interp;
use sor_native::items::{Joints, Mat4, PartKey};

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
pub(crate) type Parts = HashMap<PartKey, (Joints, Mat4, Mat4)>;

/// An in-between frame's joints one tick back from the moment drawn (for
/// motion vectors): blended here, or the tick before's for the GPU to
/// blend (`sor_native_rhi::Prep::set_motion_from`).
enum BackJoints {
    Cpu(Joints),
    Gpu(Joints),
}

/// Blended poses of the in-between picture being drawn, each made once and
/// shared by every part that has it, as the game's own poses are
/// ([`Joints`]): by the two poses blended and how far.
#[derive(Default)]
pub(crate) struct Blended(HashMap<(usize, usize, u32), Held>);

/// The two poses are held, so their ids stay theirs.
struct Held {
    _of: (Joints, Joints),
    pose: Joints,
}

impl Blended {
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    /// As [`interp::lerp_shared`].
    fn lerp(&mut self, a: &Joints, b: &Joints, t: f32) -> Joints {
        if a.id() == b.id() || a.len() != b.len() || t >= 1.0 {
            return b.clone();
        }
        let make = || Held { _of: (a.clone(), b.clone()), pose: interp::lerp_shared(a, b, t) };
        self.0.entry((a.id(), b.id(), t.to_bits())).or_insert_with(make).pose.clone()
    }
}

/// Where the game is between its steps (`sor_machine::live`): what its last
/// step `n` ended with, and what is to be seen at `n + alpha`. While set, a replay at `alpha` draws the moment `n + alpha`.
///
/// The kept frame's items are a step older than `n` (the game sends a
/// frame's packets while it works on the next), so models and the camera
/// are not moved from where the items have them but placed anew. What the
/// heading does not name moves between the last two frames' items.
#[derive(Clone, Default)]
pub struct Heading {
    /// Joints by model address (`PartKey::instance`) after step `n`, and at
    /// the moment drawn.
    pub from: HashMap<u32, std::sync::Arc<[Mat4]>>,
    pub now: HashMap<u32, std::sync::Arc<[Mat4]>>,
    /// The scene camera (Ws, Wc) after step `n`, and at the moment drawn.
    pub cam_from: (Mat4, Mat4),
    pub cam_now: (Mat4, Mat4),
    /// For motion vectors, a step long: the joints and camera after step
    /// `n - 1`, and the share of the way drawn. `None`: the kept frame's
    /// items are taken for step `n - 1`, and the replay's `alpha`.
    pub was: Option<Was>,
    /// The moment drawn in steps, where these pictures follow one another
    /// with none of the game frames' own between ([`Renderer::set_unseen`]).
    pub moment: Option<f64>,
}

/// See [`Heading::was`].
#[derive(Clone)]
pub struct Was {
    pub joints: HashMap<u32, std::sync::Arc<[Mat4]>>,
    pub cam: (Mat4, Mat4),
    pub share: f32,
}

#[derive(Default)]
pub(crate) struct ReplayState {
    /// See [`Heading`].
    pub heading: Option<Heading>,
    /// See [`Renderer::set_unseen`].
    pub unseen: bool,
    /// An unseen game frame went without ray tracing (`Renderer::unseen_light`):
    /// the next game frame's in-betweens may not blend from its skins.
    pub rt_skipped: bool,
    /// No picture of the newest unseen game frame was traced yet: the next
    /// one traces its bounced light as the game frame would have.
    pub rt_fresh: bool,
    /// The scene camera (Ws, Wc) the kept frame's items were made with
    /// ([`Renderer::set_drawn_camera`]).
    pub cam_drawn: Option<(Mat4, Mat4)>,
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
    /// See [`Blended`].
    pub(crate) blended: Blended,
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
    /// Game frames in a row that needed no copies (`before_frame`).
    no_copies: u32,
}

/// See [`Renderer::replay_drop_idle`]: 5 s of play.
const COPIES_KEEP: u32 = 300;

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
                self.replay_drop_idle();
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
        self.replay.no_copies = 0;
        let old = std::mem::take(&mut self.replay.before);
        self.replay.before = self.save_state(&keys, old);
        self.replay.keys = keys;
    }

    /// In place of [`Self::before_frame`] for a frame that won't be drawn
    /// again (in-between frames are off).
    pub fn no_replay_frame(&mut self) {
        self.replay_drop_idle();
    }

    /// Frees the copies once [`COPIES_KEEP`] game frames in a row were drawn
    /// the PC way: the loading screen and the first frames of an area leave
    /// some at the full screen size (840 MB at 4K), which stayed for good.
    /// `SOR_REPLAY_COPIES_KEEP=1`: keep them (the old way).
    fn replay_drop_idle(&mut self) {
        static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        self.replay.no_copies = self.replay.no_copies.saturating_add(1);
        if self.replay.no_copies != COPIES_KEEP || *OLD.get_or_init(|| std::env::var("SOR_REPLAY_COPIES_KEEP").is_ok_and(|v| v.trim() == "1")) {
            return;
        }
        self.replay.before = Saved::default();
        self.replay.after = Saved::default();
        self.replay.saved = None;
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
        // Nothing was copied (freed, or never made): everything stays.
        if saved.flags.is_empty() {
            return;
        }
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
        self.live_hud.open = false;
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
        if sor_fast::env::var_os("SOR_REPLAY_DEBUG").is_some() {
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
        if self.replay.heading.is_some() && self.replay.cam_drawn.is_none() {
            return None;
        }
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
        self.replay.blended.clear();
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
    /// Keeps where a game frame's item has its parts, for the in-between
    /// pictures after it.
    pub(crate) fn note_item(&mut self, item: &sor_native::Item) {
        use sor_native::Item;
        {
            match item {
                Item::Models(s) => {
                    for d in &s.draws {
                        // Also of parts out of the picture: one that comes
                        // into view moves from its last pose, like the rest.
                        self.replay.cur.insert(d.part.seen(), (d.joints.clone(), d.camera.ws, d.camera.wc));
                    }
                }
                Item::Model(d) => {
                    self.replay.cur.insert(d.part, (d.joints.clone(), d.camera.ws, d.camera.wc));
                }
                Item::Stage(s) => {
                    for d in &s.draws {
                        self.replay.cur.insert(d.part, (Joints::none(), d.camera.ws, d.camera.wc));
                    }
                }
                Item::Shadows(s) => {
                    for c in &s.casters {
                        self.replay.shadow_cur.insert(c.draw.part, c.draw.joints.clone());
                    }
                }
                _ => {}
            }
        }
    }

    /// Something reads how the parts of this picture moved.
    fn motion_wanted(&self) -> bool {
        self.rt_enabled() || self.taa_wgpu()
    }

    /// An in-between picture's copy of `item`: its parts at the moment drawn.
    pub(crate) fn replay_item(&mut self, item: sor_native::Item) -> sor_native::Item {
        use sor_native::Item;
        let Some(alpha) = self.replay.alpha else { return item };
        if self.replay.heading.is_some() && self.replay.cam_drawn.is_some() {
            let mut item = self.heading_item(item, alpha);
            if let Item::Fx(s) = &mut item {
                self.live_fx_particles(s);
            }
            self.live_cloth_item(&mut item, alpha);
            return item;
        }
        let mut blended = std::mem::take(&mut self.replay.blended);
        let prev = &self.replay.prev;
        // As in `heading_item`.
        let moved = self.motion_wanted();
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
        let mut cam = |part: &PartKey, c: &mut sor_native::items::Camera, joints: Option<&Joints>, gpu: bool, motion: &mut Vec<(PartKey, BackJoints, Mat4)>, first: &mut Option<(Mat4, Mat4, Mat4)>| -> Option<Joints> {
            let Some((j0, ws0, wc0)) = prev.get(part) else {
                if let Some((mws, mwc, mback)) = *first {
                    motion.push((*part, BackJoints::Cpu(joints.map_or_else(Joints::none, Joints::clone)), interp::mul(&mback, &c.ws)));
                    c.ws = interp::mul(&mws, &c.ws);
                    c.wc = interp::mul(&mwc, &c.wc);
                }
                return None;
            };
            // The parts of one model mostly share their matrices: the
            // in-between ones are worked out once per distinct pair.
            let key = (*ws0, *wc0, c.ws, c.wc);
            let placed = match memo.as_ref() {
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
                (None, BackJoints::Gpu(j0.clone()))
            } else {
                let now = joints.map(|j| blended.lerp(j0, j, alpha));
                let back = if moved { joints.map(|j| blended.lerp(j0, j, alpha - 1.0)) } else { now.clone() };
                (now, BackJoints::Cpu(back.unwrap_or_else(Joints::none)))
            };
            match placed {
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
                            return joints.map(|j| blended.lerp(j0, j, alpha));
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
                        d.joints = j;
                    }
                }
                Item::Models(s)
            }
            Item::Model(mut d) => {
                let gpu = gpu_lerp && sor_native_rhi::supports_model(&d);
                if let Some(j) = cam(&d.part, &mut d.camera, Some(&d.joints), gpu, &mut motion, &mut first_move) {
                    d.joints = j;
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
                            c.draw.joints = blended.lerp(j0, &c.draw.joints, alpha);
                        }
                    }
                }
                Item::Shadows(s)
            }
            other => other,
        };
        self.replay.cam_move = first_move;
        self.replay.blended = blended;
        let mut item = item;
        if let Item::Fx(s) = &mut item {
            self.live_fx_particles(s);
        }
        // Photo mode's free camera (`access`): every 3D item moved the same.
        let item = crate::access::photo_move(item);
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

    /// Sets where the game is for the replays to come (`None`: they go
    /// between the last two frames again). Belongs to the kept frame: set
    /// it again after each [`Renderer::keep_frame`].
    pub fn set_heading(&mut self, to: Option<Heading>) {
        self.replay.heading = to;
    }

    /// Whether the game frames to come are only kept, for pictures with a
    /// [`Heading`]: they show a moment one or two steps older and stay out
    /// of the anti-aliasing's history.
    pub fn set_unseen(&mut self, on: bool) {
        if self.replay.unseen != on {
            self.replay.unseen = on;
            self.taa.reset = true;
        }
    }

    /// Instead of presenting a frame that is only kept
    /// ([`Renderer::set_unseen`]): its GPU time ends here, or it would count
    /// as the next picture's and the game frames' would never be known.
    pub fn end_unseen(&mut self) {
        self.gprof_end(false);
    }

    /// The scene camera (Ws, Wc) of the frame just handed to
    /// [`Renderer::keep_frame`]: a [`Heading`] needs it.
    pub fn set_drawn_camera(&mut self, cam: Option<(Mat4, Mat4)>) {
        self.replay.cam_drawn = cam;
    }

    /// [`Renderer::replay_item`] with a [`Heading`]: the kept item as it is
    /// at `n + alpha`. Its motion vectors go back to `n + alpha - 1`.
    fn heading_item(&mut self, item: sor_native::Item, alpha: f32) -> sor_native::Item {
        use sor_native::items::Camera;
        use sor_native::Item;
        let (Some(h), Some(cam_drawn)) = (self.replay.heading.as_ref(), self.replay.cam_drawn) else { return item };
        // Nobody asks how things moved without anti-aliasing, motion blur or
        // ray tracing: no poses a step back then.
        let moved = self.motion_wanted();
        // The scene camera now and a step before.
        let (ws, wc) = h.cam_now;
        let (back_ws, back_a) = h.was.as_ref().map_or((&cam_drawn.0, alpha), |w| (&w.cam.0, w.share));
        let ws_back = interp::ws_between(back_ws, &h.cam_from.0, back_a).unwrap_or(h.cam_from.0);
        let undrawn = (interp::inverse(&cam_drawn.0).unwrap_or(interp::IDENTITY), interp::inverse(&cam_drawn.1).unwrap_or(interp::IDENTITY));
        // An item's matrix is its own (a shadow's flattening, a mirror)
        // times the camera it was drawn with: only the camera is swapped.
        let swap = |m: &Mat4, drawn: &Mat4, undrawn: &Mat4, cam: &Mat4| if m == drawn { *cam } else { interp::mul(&interp::mul(m, undrawn), cam) };
        let go = |c: &mut Camera| {
            c.ws = swap(&c.ws, &cam_drawn.0, &undrawn.0, &ws);
            c.wc = swap(&c.wc, &cam_drawn.1, &undrawn.1, &wc);
        };
        let same = |a: &[Mat4], b: &[Mat4]| !a.is_empty() && a.len() == b.len();
        // Joints now and a step before.
        let pose = |instance: u32, was: Option<&Joints>, drawn: &Joints| -> (Joints, Joints) {
            // Bit 31 marks a second set of the same model (shadows, floor
            // reflections).
            let instance = instance & 0x7fff_ffff;
            match h.from.get(&instance).filter(|f| same(f, drawn)) {
                Some(f) => {
                    let now = h.now.get(&instance).filter(|t| same(t, drawn)).unwrap_or(f);
                    let back = match &h.was {
                        // New since: it stood still as far as is known.
                        Some(w) => w.joints.get(&instance).filter(|w| same(w, drawn)).map_or(&f[..], |w| &w[..]),
                        None => drawn,
                    };
                    let now: Joints = now.to_vec().into();
                    let back = if moved { interp::lerp_joints(back, f, back_a).into() } else { now.clone() };
                    (now, back)
                }
                None => match was.filter(|w| same(w, drawn)) {
                    Some(w) => {
                        let now = interp::lerp_shared(w, drawn, alpha);
                        let back = if moved { interp::lerp_shared(w, drawn, alpha - 1.0) } else { now.clone() };
                        (now, back)
                    }
                    None => (drawn.clone(), drawn.clone()),
                },
            }
        };
        // Worked out once for all parts of a model that share a pose (the
        // poses it comes from are held, so their ids stay theirs).
        type Poses = HashMap<(u32, Option<usize>, usize), ((Option<Joints>, Joints), (Joints, Joints))>;
        let mut poses = Poses::default();
        let mut pose = |instance: u32, was: Option<&Joints>, drawn: &Joints| -> (Joints, Joints) {
            poses.entry((instance, was.map(Joints::id), drawn.id())).or_insert_with(|| ((was.cloned(), drawn.clone()), pose(instance, was, drawn))).1.clone()
        };
        let prev = &self.replay.prev;
        let mut motion: Vec<(PartKey, Joints, Mat4)> = Vec::new();
        let mut part = |pose: &mut dyn FnMut(u32, Option<&Joints>, &Joints) -> (Joints, Joints), key: PartKey, camera: &mut Camera, joints: &mut Joints| {
            let (now, back) = pose(key.instance, prev.get(&key).map(|p| &p.0), joints);
            motion.push((key, back, swap(&camera.ws, &cam_drawn.0, &undrawn.0, &ws_back)));
            *joints = now;
            go(camera);
        };
        let shadow_prev = &self.replay.shadow_prev;
        let item = match item {
            Item::Models(mut s) => {
                for d in &mut s.draws {
                    part(&mut pose, d.part.seen(), &mut d.camera, &mut d.joints);
                }
                Item::Models(s)
            }
            Item::Model(mut d) => {
                part(&mut pose, d.part, &mut d.camera, &mut d.joints);
                Item::Model(d)
            }
            Item::Stage(mut s) => {
                for d in &mut s.draws {
                    part(&mut pose, d.part, &mut d.camera, &mut Joints::none());
                }
                Item::Stage(s)
            }
            Item::Fx(mut s) => {
                for d in &mut s.draws {
                    if matches!(d, sor_native::fx::FxDraw::Strip(_) | sor_native::fx::FxDraw::Particles(_)) {
                        go(d.camera_mut());
                    }
                }
                Item::Fx(s)
            }
            Item::Shadows(mut s) => {
                for c in &mut s.casters {
                    let key = c.draw.part;
                    c.draw.joints = pose(key.instance, shadow_prev.get(&key), &c.draw.joints).0;
                    // Flattened, then seen: made anew from the flattening
                    // itself (taking the old camera out again is off by a
                    // pixel), and the camera the shadow map is laid with.
                    match &mut c.scene {
                        Some(scene) => {
                            (scene.ws, scene.wc) = (ws, wc);
                            c.draw.camera.ws = interp::mul(&c.flatten, &ws);
                            c.draw.camera.wc = interp::mul(&c.flatten, &wc);
                        }
                        None => go(&mut c.draw.camera),
                    }
                }
                Item::Shadows(s)
            }
            Item::Post(mut p) => {
                crate::live_post::place(&mut p, &ws);
                Item::Post(p)
            }
            other => other,
        };
        self.replay.cam_move = Some((interp::mul(&ws, &undrawn.0), interp::mul(&wc, &undrawn.1), interp::mul(&ws_back, &undrawn.0)));
        let item = crate::access::photo_move(item);
        let (kx, ky) = if replay_motion_wide() { self.view_scale() } else { (1.0, 1.0) };
        for (key, joints, mut ws) in motion {
            if kx != 1.0 || ky != 1.0 {
                crate::native_scene::widen(&mut [[0.0; 4]; 4], &mut ws, kx, ky);
            }
            if let Some(r) = self.scene.rhi.as_mut() {
                r.prep().set_motion_prev(key, joints.clone(), ws);
            }
            if let Some(be) = self.scene.backend.as_mut() {
                be.set_motion_prev(key, joints, ws);
            }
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
