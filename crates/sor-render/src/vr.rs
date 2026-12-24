//! VR (an OpenXR headset, `reforged` vr.rs + `sor-vr`): the PC frame drawn
//! once per eye from the headset's eyes, at the headset's rate.
//!
//! Nothing new is drawn and the game is never touched. A VR frame is two
//! in-between frames of the kept tick (`pc_frame`, the same redraw the
//! high-fps frames use), each with one more camera move on top of the
//! interpolation, as photo mode's free camera does (`access::photo_move`):
//!
//! - The game's scene camera `W` (world -> GS screen) is split into a view
//!   (eye, right, down, forward) and its projection. The base view keeps
//!   the game camera's position and heading; its pitch and roll are
//!   dropped (the head supplies them), unless `follow_pitch`.
//! - The headset's eye pose (OpenXR, metres, relative to where the head
//!   was when VR started or was last recentred) moves the base view, in
//!   game units (`units_per_metre`).
//! - The eye's own field of view (asymmetric, from the runtime) replaces
//!   the game's: it is mapped onto the part of the picture that is shown,
//!   so the presented picture is exactly that eye's view. Depth keeps the
//!   game's mapping, so every depth test and effect reads as before.
//! - Every native 3D item is drawn with `W_eye W^-1` times its own matrix
//!   (`Wc` moved to match), like photo mode; screen-space effects stay.
//!
//! The HUD is left out of the eye pictures and written once per frame,
//! with its coverage as alpha, into its own texture for a flat panel in
//! front of the player. A tick the PC frame cannot draw again (menus,
//! movies, the frames that fall back to the original path) is shown whole
//! on that panel as a big screen instead.

use std::time::Instant;

use crate::access::{camera_axes, invert, mul, FreeCamera, Mat4};
use crate::Renderer;

/// One eye, as the headset reports it for the frame shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VrEye {
    /// Rotation (x, y, z, w) and position (metres) in the play space
    /// (OpenXR: x right, y up, z back).
    pub orientation: [f32; 4],
    pub position: [f32; 3],
    /// Field of view: angles left, right, up, down (radians; left and
    /// down are negative).
    pub fov: [f32; 4],
}

impl Default for VrEye {
    fn default() -> Self {
        VrEye { orientation: [0.0, 0.0, 0.0, 1.0], position: [0.0; 3], fov: [-0.8, 0.8, 0.8, -0.8] }
    }
}

/// What a VR frame draws from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VrView {
    pub eyes: [VrEye; 2],
    /// Game units per metre (world scale).
    pub units_per_metre: f32,
    /// Keep the game camera's pitch and roll (off: level, the head turns).
    pub follow_pitch: bool,
    /// Foveated rendering: the eyes drawn twice, the whole field at a lower
    /// resolution and a sharp inset where you look. `None`: once, whole.
    pub fovea: Option<VrFovea>,
}

/// Where the sharp inset of foveated rendering goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VrFovea {
    /// Its centre, as tangents from the head's forward (x right, y up):
    /// the eye gaze, or 0, 0 (fixed foveation).
    pub centre: [f32; 2],
    /// Its size as a share of the eye's field, per axis.
    pub size: f32,
    /// The whole field's resolution as a share of the eye image's.
    pub outer: f32,
}

/// Where a VR frame goes: the eyes' images and the HUD panel's, all in
/// `COLOR_ATTACHMENT_OPTIMAL` (OpenXR's layout between acquire and
/// release); each is written whole.
pub struct VrTargets {
    pub eyes: [gpu::Texture; 2],
    pub panel: gpu::Texture,
}

/// What a VR frame showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VrShown {
    /// Both eyes drawn; `hud`: the panel holds the HUD (alpha = coverage).
    Stereo { hud: bool },
    /// The flat picture on the panel (a menu, a movie, a fallback tick).
    Screen,
    /// Nothing to show yet.
    Nothing,
}

/// Per-frame VR state inside the renderer.
#[derive(Default)]
pub(crate) struct VrState {
    /// While an eye is drawn: the eye and its settings.
    pub(crate) eye: Option<(VrEye, f32, bool)>,
    /// The shown picture's rectangle in PC picture pixels (x, y, w, h).
    region: [f32; 4],
    /// The camera moves (Ws, Wc) of the eye being drawn, from the first
    /// part drawn.
    moves: Option<(Mat4, Mat4)>,
    /// Leave the HUD out of the presented picture.
    pub(crate) hide_hud: bool,
    /// Write the HUD layer into this target during the next present.
    pub(crate) hud_to: Option<gpu::Texture>,
    pub(crate) hud_written: bool,
    /// The last present's picture rectangle in its output (x, y, w, h).
    pub(crate) last_vp: Option<[f32; 4]>,
    /// When the newest tick was kept (alpha of a VR frame).
    kept_at: Option<Instant>,
    /// See [`VrAhead`].
    pub(crate) ahead: VrAheadSlot,
    /// Headset frames drawn with it.
    pub ahead_frames: u64,
    /// VR is on (`set_vr`): the newest flat picture is kept for the
    /// screen panel.
    on: bool,
    pub(crate) last_flat: Option<(gpu::Texture, [f32; 4])>,
    pub(crate) pipes: Option<Pipes>,
    game_fov: Option<[f32; 4]>,
    /// Frames drawn in stereo / on the screen panel.
    pub stereo: u64,
    pub screen: u64,
    /// The 3D resolution share VR wants (`Settings::render_ratio`; set
    /// from the eye images' size and foveation).
    pub(crate) ratio: Option<f32>,
    /// Split screen: each player's view (see [`SplitView`]); empty = off.
    pub(crate) split: Vec<SplitView>,
    /// While a split view is drawn: its move from the game camera (world
    /// units) and its picture's width over height, as a share of the
    /// whole picture's.
    split_now: Option<([f32; 3], [f32; 3], f32)>,
    /// Inside `split_frame` (its redraws are plain ones).
    split_busy: bool,
    split_out: Option<gpu::Texture>,
    split_hud: Option<gpu::Texture>,
    /// Pictures drawn split.
    pub split_frames: u64,
}

/// What goes with a [`crate::Heading`] for a headset frame.
pub struct Around {
    /// The effect list the way starts from and the one it goes to.
    pub fx: (std::sync::Arc<sor_native::live_fx::Fx>, std::sync::Arc<sor_native::live_fx::Fx>),
    pub hud: crate::LiveHud,
    /// See [`Renderer::set_live_cloth`].
    pub cloth: f64,
}

/// Where the game is heading between its steps, for the headset: it draws
/// at its own rate, on its own thread, so it works out itself which moment
/// each of its frames shows.
pub struct VrAhead {
    /// When the last step's own moment is on show.
    pub start: Instant,
    /// Everything's place at a share of the way to the next step, and the
    /// effect lists and HUD around it. Called once per headset frame.
    pub at: Box<dyn FnMut(f32) -> (crate::Heading, Option<Around>) + Send>,
}

/// The newest steps' ways, oldest first: a frame shows the last one that
/// has started. Empty: the headset moves between the last two game frames,
/// as without the game run ahead.
pub type VrAheadSlot = std::sync::Arc<std::sync::Mutex<Vec<VrAhead>>>;

/// The parts of the screen for `n` split views (shares of the picture:
/// x, y, width, height): 2 side by side, 3 or 4 in quarters (the 3rd
/// player gets the bottom left, the bottom right stays dark).
pub fn split_rects(n: usize) -> Vec<[f32; 4]> {
    match n {
        0 | 1 => vec![[0.0, 0.0, 1.0, 1.0]],
        2 => vec![[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]],
        _ => [[0.0, 0.0, 0.5, 0.5], [0.5, 0.0, 0.5, 0.5], [0.0, 0.5, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]].into_iter().take(n.min(4)).collect(),
    }
}

/// Split views from players' positions (`(slot, now, one tick before)`,
/// the first one followed by the game's camera), laid out by
/// `split_rects`.
pub fn split_views(players: &[(u8, [f32; 3], [f32; 3])]) -> Vec<SplitView> {
    let Some(&(_, follow, follow_old)) = players.first() else { return Vec::new() };
    players
        .iter()
        .zip(split_rects(players.len()))
        .map(|(&(_, pos, pos_old), rect)| SplitView { pos, pos_old, follow, follow_old, rect })
        .collect()
}

/// One player's part of a split screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitView {
    /// This view's player (world units, x y z) now and one tick earlier
    /// (in-betweens move from one to the other).
    pub pos: [f32; 3],
    pub pos_old: [f32; 3],
    /// The player the game's camera follows, now and one tick earlier.
    /// Each view is the game's camera moved by `pos - follow`, the player
    /// pulled in towards the middle of their part if the game's camera
    /// had them near its edge.
    pub follow: [f32; 3],
    pub follow_old: [f32; 3],
    /// Where it goes on the screen, as shares of the picture (x, y, w, h).
    pub rect: [f32; 4],
}

impl Renderer {
    /// VR on or off (keeps the newest flat picture for the panel).
    pub fn set_vr(&mut self, on: bool) {
        self.vr.on = on;
        if !on {
            self.vr.last_flat = None;
            self.vr.ratio = None;
        }
    }

    /// The 3D resolution share VR asks for, while it is on.
    pub(crate) fn vr_ratio(&self) -> Option<f32> {
        self.vr.ratio.filter(|_| self.vr.on)
    }

    /// Notes a presented picture: outside an eye, the newest flat one.
    pub(crate) fn vr_presented(&mut self, pic: &Option<gpu::Texture>) {
        if self.vr.on && self.vr.eye.is_none() {
            if let (Some(p), Some(vp)) = (pic, self.vr.last_vp) {
                self.vr.last_flat = Some((p.clone(), vp));
            }
        }
    }

    /// VR frames drawn in stereo and on the screen panel.
    pub fn vr_counts(&self) -> (u64, u64) {
        (self.vr.stereo, self.vr.screen)
    }

    /// Notes a kept tick (VR frames interpolate from it).
    pub(crate) fn vr_kept(&mut self) {
        self.vr.kept_at = Some(Instant::now());
    }

    /// Whether a VR eye is being drawn.
    pub(crate) fn vr_eye(&self) -> bool {
        self.vr.eye.is_some()
    }

    /// While a VR eye is drawn, the kept tick's GS-path draws are left out
    /// (`pc_replay`; `SOR_VR_GS_DRAWS=1` keeps them, for comparing).
    pub(crate) fn vr_drops_gs_draws(&self) -> bool {
        self.vr.eye.is_some() && sor_fast::env::var_os("SOR_VR_GS_DRAWS").is_none()
    }

    /// The field of view (left, right, up, down) of the game's own camera
    /// over the shown picture, as last seen while drawing an eye (tests,
    /// logs).
    pub fn vr_game_fov(&self) -> Option<[f32; 4]> {
        self.vr.game_fov
    }

    /// Draws one VR frame of the kept tick into `targets` and submits it.
    pub fn vr_frame(&mut self, view: &VrView, targets: &VrTargets) -> VrShown {
        use rhi_vk::ash::vk::ImageLayout as L;
        if self.vr.pipes.is_none() {
            self.vr.pipes = Some(Pipes::new(&self.device));
        }
        let since = |t: Instant| (t.elapsed().as_secs_f32() / (1.0 / 60.0)).clamp(0.0, 1.0);
        let mut alpha = self.vr.kept_at.map_or(1.0, since);
        let region = if self.pc_can_replay() { self.vr_region() } else { None };
        let Some(region) = region else {
            // The newest flat picture, whole, on the panel (a menu, a
            // movie, a tick the PC frame could not draw again).
            let Some((pic, vp)) = self.vr.last_flat.clone() else { return VrShown::Nothing };
            let mut enc = self.device.create_command_encoder(&Default::default());
            enc.vk_layout(&targets.panel, L::COLOR_ATTACHMENT_OPTIMAL, L::GENERAL);
            self.vr_blit(&mut enc, &pic, vp, &targets.panel);
            enc.vk_layout(&targets.panel, L::GENERAL, L::COLOR_ATTACHMENT_OPTIMAL);
            // The eyes are released too: keep them valid (black).
            for e in &targets.eyes {
                enc.vk_layout(e, L::COLOR_ATTACHMENT_OPTIMAL, L::GENERAL);
                clear(&mut enc, e);
                enc.vk_layout(e, L::GENERAL, L::COLOR_ATTACHMENT_OPTIMAL);
            }
            self.queue.submit([enc.finish()]);
            self.vr.screen += 1;
            return VrShown::Screen;
        };
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.vk_layout(&targets.panel, L::COLOR_ATTACHMENT_OPTIMAL, L::GENERAL);
        clear(&mut enc, &targets.panel);
        self.queue.submit([enc.finish()]);
        self.vr.hud_written = false;
        self.vr_want_ratio(view, targets.eyes[0].height());
        // The game run ahead to this headset frame's own moment, once for
        // both eyes.
        let ahead = self.vr.ahead.clone();
        if self.replay.cam_drawn.is_some() {
            let mut ways = ahead.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            let i = ways.iter().rposition(|w| w.start <= now).unwrap_or(0);
            let newest = i + 1 == ways.len();
            if let Some(h) = ways.get_mut(i) {
                let a = since(h.start);
                let (heading, around) = (h.at)(a);
                // What the heading does not name moves between the kept
                // frame's last two states, and that frame is the newest
                // step's.
                alpha = if newest { a } else { 0.0 };
                self.set_heading(Some(heading));
                if let Some(w) = around {
                    self.set_live_fx(Some(w.fx), Some(a));
                    self.set_live_hud(Some(w.hud));
                    self.set_live_cloth(Some(w.cloth));
                }
                self.vr.ahead_frames += 1;
            }
        }
        for (i, eye) in view.eyes.iter().enumerate() {
            let t = &targets.eyes[i];
            let mut enc = self.device.create_command_encoder(&Default::default());
            enc.vk_layout(t, L::COLOR_ATTACHMENT_OPTIMAL, L::GENERAL);
            self.queue.submit([enc.finish()]);
            self.vr_draw_eye(eye, view, region, alpha, t, (i == 0).then(|| targets.panel.clone()));
            let mut enc = self.device.create_command_encoder(&Default::default());
            enc.vk_layout(t, L::GENERAL, L::COLOR_ATTACHMENT_OPTIMAL);
            self.queue.submit([enc.finish()]);
        }
        self.set_heading(None);
        self.set_live_fx(None, None);
        self.set_live_hud(None);
        self.set_live_cloth(None);
        let hud = self.vr.hud_written;
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.vk_layout(&targets.panel, L::GENERAL, L::COLOR_ATTACHMENT_OPTIMAL);
        self.queue.submit([enc.finish()]);
        self.vr.eye = None;
        self.vr.moves = None;
        self.vr.hide_hud = false;
        self.vr.hud_to = None;
        self.vr.stereo += 1;
        VrShown::Stereo { hud }
    }

    /// The 3D resolution share for the eyes: one picture pixel per eye
    /// pixel down the shown rectangle, times the foveation's outer share.
    fn vr_want_ratio(&mut self, view: &VrView, eye_h: u32) {
        let Some((ow, oh)) = self.settings.output else { return };
        let rect = self.settings.picture_rect(ow, oh);
        let k = view.fovea.map_or(1.0, |f| f.outer);
        self.vr.ratio = Some((eye_h as f32 * k / rect[3].max(1.0)).clamp(0.2, 1.0));
    }

    /// Draws one eye into `t` (GENERAL layout): the whole field, then with
    /// foveation the sharp inset over it, feathered at its edges.
    fn vr_draw_eye(&mut self, eye: &VrEye, view: &VrView, region: [f32; 4], alpha: f32, t: &gpu::Texture, hud_to: Option<gpu::Texture>) {
        let pass = |r: &mut Renderer, e: VrEye, hud_to: Option<gpu::Texture>| {
            r.vr.eye = Some((e, view.units_per_metre, view.follow_pitch));
            r.vr.region = region;
            r.vr.moves = None;
            r.vr.hide_hud = true;
            r.vr.hud_to = hud_to;
            let pic = r.replay(alpha);
            r.vr.hud_to = None;
            pic.map(|p| {
                let vp = r.vr.last_vp.unwrap_or([0.0, 0.0, p.width() as f32, p.height() as f32]);
                (p, vp)
            })
        };
        let mut enc = self.device.create_command_encoder(&Default::default());
        match pass(self, *eye, hud_to) {
            Some((p, vp)) => self.vr_blit(&mut enc, &p, vp, t),
            None => clear(&mut enc, t),
        }
        self.queue.submit([enc.finish()]);
        let Some(f) = view.fovea else { return };
        let (inset, rect) = fovea_inset(eye, &f, t.width() as f32, t.height() as f32);
        if let Some((p, vp)) = pass(self, inset, None) {
            let mut enc = self.device.create_command_encoder(&Default::default());
            self.vr_inset(&mut enc, &p, vp, t, rect);
            self.queue.submit([enc.finish()]);
        }
    }

    /// The composited eye images for tests (`vr_frame` without OpenXR):
    /// `size` per eye.
    pub fn vr_frame_for_test(&mut self, view: &VrView, alpha: f32, size: (u32, u32)) -> Option<[gpu::Texture; 2]> {
        if self.vr.pipes.is_none() {
            self.vr.pipes = Some(Pipes::new(&self.device));
        }
        if !self.pc_can_replay() {
            return None;
        }
        let region = self.vr_region()?;
        let make = |d: &gpu::Device| {
            d.create_texture(&gpu::TextureDescriptor {
                label: Some("vr test eye"),
                size: gpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: gpu::TextureFormat::Rgba8Unorm,
                usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let out = [make(&self.device), make(&self.device)];
        for (i, eye) in view.eyes.iter().enumerate() {
            self.vr_draw_eye(eye, view, region, alpha, &out[i], None);
        }
        self.vr.eye = None;
        self.vr.moves = None;
        self.vr.hide_hud = false;
        Some(out)
    }

    /// The same as `vr_frame` for tests: both eyes drawn into textures of
    /// their own (returned as presented pictures), no OpenXR images.
    pub fn vr_eyes_for_test(&mut self, view: &VrView, alpha: f32) -> Option<[gpu::Texture; 2]> {
        if !self.pc_can_replay() {
            return None;
        }
        let region = self.vr_region()?;
        let mut out = Vec::new();
        for eye in &view.eyes {
            self.vr.eye = Some((*eye, view.units_per_metre, view.follow_pitch));
            self.vr.region = region;
            self.vr.moves = None;
            self.vr.hide_hud = true;
            let pic = self.replay(alpha);
            self.vr.eye = None;
            self.vr.hide_hud = false;
            out.push(pic?);
        }
        let b = out.pop()?;
        let a = out.pop()?;
        Some([a, b])
    }

    /// The shown picture's rectangle in PC picture pixels: the display
    /// circuit's rectangle, scaled by a stretching copy (see
    /// `pc_frame::Layout`).
    pub(crate) fn vr_region(&self) -> Option<[f32; 4]> {
        let l = self.pc.layout?;
        let regs = &self.replay.kept.as_ref()?.regs;
        let main = if regs.en(0) { 0 } else if regs.en(1) { 1 } else { return None };
        let c = regs.circuit(main);
        let k = l.stretch;
        Some([c.dbx as f32 * k[0], c.dby as f32 * k[1], c.width.max(1) as f32 * k[0], c.height.max(1) as f32 * k[1]])
    }

    /// Moves a native 3D item (drawn at `ctx`) to the eye being drawn
    /// (none: as it is). The renderer then applies its own view change
    /// (`native_scene` widen: aspect and FOV setting, and `XYOFFSET`), so
    /// the eye's move is worked out on the final camera and conjugated
    /// back through that change.
    pub(crate) fn vr_move(&mut self, item: sor_native::Item, ctx: &sor_gs::draw::NativeCtx) -> sor_native::Item {
        use sor_native::Item;
        let Some((eye, upm, pitch)) = self.vr.eye else { return item };
        if self.vr.moves.is_none() {
            let cam = match &item {
                Item::Models(s) => s.draws.first().map(|d| d.camera),
                Item::Model(d) => Some(d.camera),
                Item::Stage(s) => s.draws.first().map(|d| d.camera),
                _ => None,
            };
            if let Some(c) = cam {
                let (kx, ky) = self.view_scale();
                let (kw, kc) = (widen_matrix(kx, ky), [[kx, 0.0, 0.0, 0.0], [0.0, ky, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]);
                let ws = mul(&kw, &c.ws);
                let wc = mul(&kc, &c.wc);
                let shift = self.pc.layout.map_or([0.0; 2], |l| l.shift);
                let r = self.vr.region;
                let region = [r[0] + ctx.offset[0] + shift[0], r[1] + ctx.offset[1] + shift[1], r[2], r[3]];
                self.vr.game_fov = game_fov(&ws, region);
                let mut eye = eye;
                if let (Some((pos, follow, k)), Some(g), Some((ge, r, d, f))) = (self.vr.split_now, self.vr.game_fov, game_axes(&ws)) {
                    // The game's own camera, moved to this player and
                    // cropped to its part of the screen (the height kept).
                    let [l, rr, u, dd] = g.map(f32::tan);
                    eye.fov = [(l * k).atan(), (rr * k).atan(), u.atan(), dd.atan()];
                    eye.position = split_eye(ge, r, d, f, pos, follow, [l * k, rr * k]);
                }
                self.vr.moves = eye_moves(&ws, &wc, region, &eye, upm, pitch).and_then(|(ls, lc)| {
                    Some((mul(&mul(&invert(&kw)?, &ls), &kw), mul(&mul(&invert(&kc)?, &lc), &kc)))
                });
                if sor_fast::env::var_os("SOR_VR_DEBUG").is_some() {
                    eprintln!("vr: ws {:?} offset {:?} shift {shift:?} k ({kx}, {ky}) region {:?} game fov {:?}", ws, ctx.offset, region, self.vr.game_fov.map(|g| g.map(f32::to_degrees)));
                }
            }
        }
        let Some((ls, lc)) = self.vr.moves else { return item };
        let mv = |c: &mut sor_native::items::Camera| {
            c.ws = mul(&ls, &c.ws);
            c.wc = mul(&lc, &c.wc);
        };
        match item {
            Item::Models(mut s) => {
                s.draws.iter_mut().for_each(|d| mv(&mut d.camera));
                Item::Models(s)
            }
            Item::Model(mut d) => {
                mv(&mut d.camera);
                Item::Model(d)
            }
            Item::Stage(mut s) => {
                s.draws.iter_mut().for_each(|d| mv(&mut d.camera));
                Item::Stage(s)
            }
            Item::Fx(mut s) => {
                for d in &mut s.draws {
                    if !matches!(d, sor_native::fx::FxDraw::Screen(_)) {
                        mv(d.camera_mut());
                    }
                    if let (sor_native::fx::FxDraw::Particles(p), None) = (d, self.vr.split_now) {
                        p.billboard = facing(&p.billboard, &p.camera.ws, p.mode);
                    }
                }
                Item::Fx(s)
            }
            Item::Shadows(mut s) => {
                s.casters.iter_mut().for_each(|c| {
                    mv(&mut c.draw.camera);
                    if let Some(cam) = c.scene.as_mut() {
                        mv(cam);
                    }
                });
                Item::Shadows(s)
            }
            // Effects that blend in the last picture or place things where
            // the game's camera saw them (lens flare) would show the other
            // eye's or the flat view: left out, as in photo mode.
            Item::Post(mut p) if crate::access::ghosting_effect(&p.effect) => {
                p.draw = false;
                Item::Post(p)
            }
            other => other,
        }
    }

    /// Whether one player's view of a split screen is being drawn.
    pub(crate) fn split_view(&self) -> bool {
        self.vr.split_now.is_some()
    }

    /// Whether the view being drawn hands the HUD on: for the whole split
    /// picture, or for the headset's panel.
    pub(crate) fn view_shows_hud(&self) -> bool {
        self.vr_eye() && self.vr.hud_to.is_some()
    }

    /// The game's world-to-screen matrix `ws` as the split view or the eye
    /// being drawn has it, once its first model has said where that is.
    pub(crate) fn aside_ws(&self, ws: &Mat4) -> Option<Mat4> {
        self.vr.moves.filter(|_| self.vr_eye()).map(|(ls, _)| mul(&ls, ws))
    }

    /// Split screen views for the pictures from now on (empty: off).
    pub fn set_split(&mut self, views: Vec<SplitView>) {
        self.vr.split = views;
    }

    /// Where the headset's frames look for the game run ahead.
    pub fn set_vr_ahead(&mut self, slot: VrAheadSlot) {
        self.vr.ahead = slot;
    }

    /// [`Self::set_split`], handing back the views it had.
    pub fn replace_split(&mut self, views: Vec<SplitView>) -> Vec<SplitView> {
        std::mem::replace(&mut self.vr.split, views)
    }

    /// Pictures drawn split so far.
    pub fn split_frames(&self) -> u64 {
        self.vr.split_frames
    }

    /// Whether the next pictures are drawn split.
    pub(crate) fn split_wanted(&self) -> bool {
        self.vr.split.len() > 1 && !self.vr.split_busy && self.vr.eye.is_none() && !self.vr.on && self.pc_can_replay() && self.replay.kept.is_some()
    }

    /// The kept tick drawn once per player into their part of one picture
    /// (at `alpha` between the last two ticks), the HUD laid over the whole.
    /// `None` when it cannot be (a menu, a movie, a tick the PC frame
    /// cannot draw again): the plain picture is shown then.
    pub(crate) fn split_frame(&mut self, alpha: f32) -> Option<gpu::Texture> {
        let region = self.vr_region()?;
        if self.vr.pipes.is_none() {
            self.vr.pipes = Some(Pipes::new(&self.device));
        }
        self.vr.split_busy = true;
        self.vr.hud_written = false;
        let views = self.vr.split.clone();
        let mut out: Option<gpu::Texture> = None;
        let mut hud: Option<gpu::Texture> = None;
        let mut screen = [0.0f32; 4];
        for (i, v) in views.iter().enumerate() {
            // Width over height of this part, over the whole picture's.
            let k = v.rect[2] / v.rect[3].max(0.01);
            self.vr.eye = Some((VrEye::default(), 1.0, true));
            let lerp = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * alpha) };
            self.vr.split_now = Some((lerp(v.pos_old, v.pos), lerp(v.follow_old, v.follow), k));
            self.vr.region = region;
            self.vr.moves = None;
            self.vr.hide_hud = true;
            self.vr.hud_to = if i == 0 { hud.clone() } else { None };
            let pic = self.replay(alpha);
            self.vr.hud_to = None;
            let Some(p) = pic else { continue };
            let vp = self.vr.last_vp.unwrap_or([0.0, 0.0, p.width() as f32, p.height() as f32]);
            if out.is_none() {
                // The same size and kind as the presented picture.
                let make = |d: &gpu::Device, label: &'static str| {
                    d.create_texture(&gpu::TextureDescriptor {
                        label: Some(label),
                        size: gpu::Extent3d { width: p.width(), height: p.height(), depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: gpu::TextureDimension::D2,
                        format: p.format(),
                        usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    })
                };
                let fits = |t: &Option<gpu::Texture>| t.as_ref().is_some_and(|t| t.width() == p.width() && t.height() == p.height() && t.format() == p.format());
                if !fits(&self.vr.split_out) {
                    self.vr.split_out = Some(make(&self.device, "split screen"));
                    self.vr.split_hud = Some(make(&self.device, "split screen hud"));
                }
                out = self.vr.split_out.clone();
                hud = self.vr.split_hud.clone();
                screen = vp;
                let mut enc = self.device.create_command_encoder(&Default::default());
                if let (Some(o), Some(h)) = (&out, &hud) {
                    clear(&mut enc, o);
                    clear(&mut enc, h);
                }
                self.queue.submit([enc.finish()]);
                if i == 0 {
                    // The first view again, now with the HUD written.
                    self.vr.moves = None;
                    self.vr.hud_to = hud.clone();
                    let again = self.replay(alpha);
                    self.vr.hud_to = None;
                    if let Some(a) = again {
                        self.split_put(&a, vp, out.as_ref(), v.rect, screen);
                    }
                    continue;
                }
            }
            self.split_put(&p, vp, out.as_ref(), v.rect, screen);
        }
        self.vr.eye = None;
        self.vr.split_now = None;
        self.vr.moves = None;
        self.vr.hide_hud = false;
        self.vr.split_busy = false;
        let out = out?;
        if self.vr.hud_written {
            if let Some(h) = &hud {
                let mut enc = self.device.create_command_encoder(&Default::default());
                let u = [0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0];
                if let Some(pp) = self.vr.pipes.as_mut() {
                    pp.draw_in(&self.device, &self.queue, &mut enc, Shader::Over, &[h.create_view(&Default::default())], &u, &out, Some(screen));
                }
                self.queue.submit([enc.finish()]);
            }
        }
        self.vr.last_vp = Some(screen);
        self.vr.split_frames += 1;
        Some(out)
    }

    /// Puts one split view (`vp` of `src`) into its part `rect` (shares)
    /// of the picture at `screen` (pixels) in `out`, a thin line kept dark
    /// between parts.
    fn split_put(&mut self, src: &gpu::Texture, vp: [f32; 4], out: Option<&gpu::Texture>, rect: [f32; 4], screen: [f32; 4]) {
        let Some(out) = out else { return };
        let gap = (screen[3] * 0.003).max(1.0);
        let mut px = [screen[0] + rect[0] * screen[2], screen[1] + rect[1] * screen[3], rect[2] * screen[2], rect[3] * screen[3]];
        if rect[0] > 0.0 {
            px[0] += gap;
            px[2] -= gap;
        }
        if rect[0] + rect[2] < 0.999 {
            px[2] -= gap;
        }
        if rect[1] > 0.0 {
            px[1] += gap;
            px[3] -= gap;
        }
        if rect[1] + rect[3] < 0.999 {
            px[3] -= gap;
        }
        let (sw, sh) = (src.width() as f32, src.height() as f32);
        let u = [vp[0] / sw, vp[1] / sh, vp[2] / sw, vp[3] / sh, 0.0, 0.0, 0.0, 0.0];
        let mut enc = self.device.create_command_encoder(&Default::default());
        if let Some(pp) = self.vr.pipes.as_mut() {
            pp.draw_in(&self.device, &self.queue, &mut enc, Shader::Blit, &[src.create_view(&Default::default())], &u, out, Some(px));
        }
        self.queue.submit([enc.finish()]);
    }

    /// Draws `vp` of `src` into `rect` (pixels) of `dst` over what is
    /// there, fading out towards its edges.
    fn vr_inset(&mut self, enc: &mut gpu::CommandEncoder, src: &gpu::Texture, vp: [f32; 4], dst: &gpu::Texture, rect: [f32; 4]) {
        let Some(p) = self.vr.pipes.as_mut() else { return };
        let (w, h) = (src.width() as f32, src.height() as f32);
        let u = [vp[0] / w, vp[1] / h, vp[2] / w, vp[3] / h, if dst.format().is_srgb() { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0];
        p.draw_in(&self.device, &self.queue, enc, Shader::Inset, &[src.create_view(&Default::default())], &u, dst, Some(rect));
    }

    /// Copies `vp` of `src` (a presented picture) over the whole of `dst`.
    fn vr_blit(&mut self, enc: &mut gpu::CommandEncoder, src: &gpu::Texture, vp: [f32; 4], dst: &gpu::Texture) {
        let Some(p) = self.vr.pipes.as_mut() else { return };
        let (w, h) = (src.width() as f32, src.height() as f32);
        let u = [vp[0] / w, vp[1] / h, vp[2] / w, vp[3] / h, if dst.format().is_srgb() { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0];
        p.draw(&self.device, &self.queue, enc, Shader::Blit, &[src.create_view(&Default::default())], &u, dst);
    }
}

/// Writes the HUD layer (colour `c`, scene weight `k`, floor, ceiling;
/// `rect` = the picture's rectangle in the layer, as present reads it)
/// into `dst`, premultiplied, alpha = the HUD's coverage.
pub(crate) fn hud_pass(
    device: &gpu::Device,
    queue: &gpu::Queue,
    pipes: &mut Option<Pipes>,
    enc: &mut gpu::CommandEncoder,
    layers: [&gpu::TextureView; 3],
    rect: [f32; 4],
    dst: &gpu::Texture,
) {
    let Some(p) = pipes.as_mut() else { return };
    let u = [rect[0], rect[1], rect[2], rect[3], if dst.format().is_srgb() { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0];
    p.draw(device, queue, enc, Shader::Hud, &[layers[0].clone(), layers[1].clone(), layers[2].clone()], &u, dst);
}

/// The inset eye of foveated rendering (its field the `size` share of the
/// eye's, centred on the gaze and kept inside the field) and where it lands
/// in a `w` x `h` eye image (x, y, w, h in pixels).
fn fovea_inset(eye: &VrEye, f: &VrFovea, w: f32, h: f32) -> (VrEye, [f32; 4]) {
    let [l, r, u, d] = eye.fov.map(f32::tan);
    let s = f.size.clamp(0.1, 1.0);
    let (hw, hh) = ((r - l) * s / 2.0, (u - d) * s / 2.0);
    let cx = f.centre[0].clamp(l + hw, r - hw);
    let cy = f.centre[1].clamp(d + hh, u - hh);
    let fov = [(cx - hw).atan(), (cx + hw).atan(), (cy + hh).atan(), (cy - hh).atan()];
    let rect = [(cx - hw - l) / (r - l) * w, (u - (cy + hh)) / (u - d) * h, 2.0 * hw / (r - l) * w, 2.0 * hh / (u - d) * h];
    (VrEye { fov, ..*eye }, rect)
}

fn clear(enc: &mut gpu::CommandEncoder, t: &gpu::Texture) {
    let view = t.create_view(&Default::default());
    let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
        label: Some("vr clear"),
        color_attachments: &[Some(gpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: gpu::Operations { load: gpu::LoadOp::Clear(gpu::Color::TRANSPARENT), store: gpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}

// ---------------------------------------------------------------------------
// The eye's camera
// ---------------------------------------------------------------------------

/// The renderer's view change (`native_scene` widen) as a matrix on
/// screen coordinates: x' = kx x + (1 - kx) 2048 w, likewise y.
fn widen_matrix(kx: f32, ky: f32) -> Mat4 {
    const C: f32 = 2048.0;
    [[kx, 0.0, 0.0, 0.0], [0.0, ky, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [(1.0 - kx) * C, (1.0 - ky) * C, 0.0, 1.0]]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn norm(a: [f32; 3]) -> Option<[f32; 3]> {
    let l = dot(a, a).sqrt();
    (l > 1e-6).then(|| scale(a, 1.0 / l))
}

/// World -> camera (x right, y down, z forward) for axes `r`, `d`, `f`
/// (rows) at `eye`, column-major.
fn view_matrix(r: [f32; 3], d: [f32; 3], f: [f32; 3], eye: [f32; 3]) -> Mat4 {
    [
        [r[0], d[0], f[0], 0.0],
        [r[1], d[1], f[1], 0.0],
        [r[2], d[2], f[2], 0.0],
        [-dot(r, eye), -dot(d, eye), -dot(f, eye), 1.0],
    ]
}

/// The particles' axes `b` (rows, in the world) turned to face the eye of
/// `ws`. The particle program divides all corners by one's depth, so cards
/// that still face the game's camera came out stretched and out of place.
/// Those the program can turn (`mode` 2 and up) stay upright when the head
/// leans; the others are upright on the screen.
fn facing(b: &Mat4, ws: &Mat4, mode: u8) -> Mat4 {
    let row = |i: usize| [b[i][0], b[i][1], b[i][2]];
    let col = |c: usize| [ws[0][c], ws[1][c], ws[2][c]];
    let flat = |v: [f32; 3], f: [f32; 3]| norm(sub(v, scale(f, dot(v, f))));
    let Some(f) = norm(col(3)) else { return *b };
    let side = if mode >= 2 { row(0) } else { scale(col(0), dot(col(0), row(0)).signum()) };
    let Some(x) = flat(side, f) else { return *b };
    let y = cross(f, x);
    let y = if dot(y, row(1)) < 0.0 { scale(y, -1.0) } else { y };
    let z = scale(f, dot(f, row(2)).signum());
    let mut out = *b;
    for (o, v) in out.iter_mut().zip([x, y, z]) {
        o[..3].copy_from_slice(&v);
    }
    out
}

/// The game camera's axes: eye, right, down (screen), forward.
fn game_axes(ws: &Mat4) -> Option<([f32; 3], [f32; 3], [f32; 3], [f32; 3])> {
    let (eye, f, r) = camera_axes(ws)?;
    let yv = [ws[0][1], ws[1][1], ws[2][1]];
    let d = norm(sub(sub(yv, scale(f, dot(yv, f))), scale(r, dot(yv, r))))?;
    Some((eye, r, d, f))
}

/// A split view's eye, as a VR eye position (right, up, back from the
/// game camera at `ge` with axes `r` `d` `f`): the camera moved by `pos -
/// follow`, keeping how the game frames the followed player, except that
/// a player the game had off to the side (a wide fixed camera) is pulled
/// in near the middle of the part (`tans`: its left and right edge
/// slopes).
fn split_eye(ge: [f32; 3], r: [f32; 3], d: [f32; 3], f: [f32; 3], pos: [f32; 3], follow: [f32; 3], tans: [f32; 2]) -> [f32; 3] {
    let o = sub(follow, ge);
    let (mut or, od, of) = (dot(o, r), dot(o, d), dot(o, f));
    if of > 1.0 {
        let (lo, hi) = (tans[0].min(tans[1]) * of * 0.15, tans[0].max(tans[1]) * of * 0.15);
        or = or.clamp(lo, hi);
    }
    // Where this view's eye is: the player minus the kept offset.
    let at = sub(pos, [r[0] * or + d[0] * od + f[0] * of, r[1] * or + d[1] * od + f[1] * of, r[2] * or + d[2] * od + f[2] * of]);
    let m = sub(at, ge);
    if sor_fast::env::var_os("SOR_SPLIT_DEBUG").is_some() {
        let p = sub(pos, ge);
        eprintln!(
            "split eye: game eye {ge:?} followed at r {:.1} d {:.1} f {:.1} (kept r {or:.1}); player at r {:.1} d {:.1} f {:.1}; tans {tans:?}",
            dot(o, r), od, of, dot(p, r), dot(p, d), dot(p, f)
        );
    }
    [dot(m, r), -dot(m, d), -dot(m, f)]
}

/// The base view the head moves: the game camera's position and heading,
/// level (or its full orientation with `follow_pitch`).
fn base_axes(ws: &Mat4, follow_pitch: bool) -> Option<([f32; 3], [f32; 3], [f32; 3], [f32; 3])> {
    let (eye, r, d, f) = game_axes(ws)?;
    if follow_pitch {
        return Some((eye, r, d, f));
    }
    let fc = FreeCamera::from_screen(ws)?;
    let Some(fl) = norm(sub(f, scale(fc.up, dot(f, fc.up)))) else {
        // Looking straight up or down: no heading to keep.
        return Some((eye, r, d, f));
    };
    let Some(rl) = norm(sub(fc.right, scale(fl, dot(fc.right, fl)))) else {
        return Some((eye, r, d, f));
    };
    // Screen down: across right and forward, on the game's side.
    let mut dl = cross(fl, rl);
    if dot(dl, d) < 0.0 {
        dl = scale(dl, -1.0);
    }
    Some((eye, rl, dl, fl))
}

/// Rotation matrix (3x3, columns) of a unit quaternion (x, y, z, w).
fn quat3(q: [f32; 4]) -> [[f32; 3]; 3] {
    let [x, y, z, w] = q;
    let n = (x * x + y * y + z * z + w * w).sqrt().max(1e-12);
    let (x, y, z, w) = (x / n, y / n, z / n, w / n);
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)],
        [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)],
        [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

/// The eye's world -> GS screen matrix: the eye's view from the base view
/// moved by the head, its field of view over `region` (GS primitive
/// coordinates of the shown picture), and the game's depth mapping.
pub fn eye_screen(ws: &Mat4, region: [f32; 4], eye: &VrEye, units_per_metre: f32, follow_pitch: bool) -> Option<Mat4> {
    // The game's projection in its own camera space: w = k z + cw (depth
    // along forward), z = a z + b (the GS depth it writes).
    let (ge, gr, gd, gf) = game_axes(ws)?;
    let cg = mul(ws, &invert(&view_matrix(gr, gd, gf, ge))?);
    let (k, cw, a, b) = (cg[2][3], cg[3][3], cg[2][2], cg[3][2]);
    if !k.is_finite() || k.abs() < 1e-12 {
        return None;
    }
    let (be, br, bd, bf) = base_axes(ws, follow_pitch)?;
    let vb = view_matrix(br, bd, bf, be);
    // The eye in the base camera's space (x right, y down, z forward) from
    // OpenXR's (x right, y up, z back): flip y and z.
    let rx = quat3(eye.orientation);
    let flip = [1.0f32, -1.0, -1.0];
    let rc: [[f32; 3]; 3] = std::array::from_fn(|c| std::array::from_fn(|r| flip[r] * rx[c][r] * flip[c]));
    let p = [eye.position[0], -eye.position[1], -eye.position[2]].map(|v| v * units_per_metre);
    // Eye from base: x_e = Rc^T (x - p).
    let rt: [[f32; 3]; 3] = std::array::from_fn(|c| std::array::from_fn(|r| rc[r][c]));
    let t: [f32; 3] = std::array::from_fn(|r| -(0..3).map(|c| rt[c][r] * p[c]).sum::<f32>());
    let e: Mat4 = [
        [rt[0][0], rt[0][1], rt[0][2], 0.0],
        [rt[1][0], rt[1][1], rt[1][2], 0.0],
        [rt[2][0], rt[2][1], rt[2][2], 0.0],
        [t[0], t[1], t[2], 1.0],
    ];
    // The eye's field of view over the shown picture.
    let [x0, y0, w, h] = region;
    let (tl, tr) = (eye.fov[0].tan(), eye.fov[1].tan());
    let (tt, tb) = (-eye.fov[2].tan(), -eye.fov[3].tan());
    if (tr - tl).abs() < 1e-6 || (tb - tt).abs() < 1e-6 {
        return None;
    }
    let sx = w / (tr - tl);
    let sy = h / (tb - tt);
    let pe: Mat4 = [
        [k * sx, 0.0, 0.0, 0.0],
        [0.0, k * sy, 0.0, 0.0],
        [k * (x0 - sx * tl), k * (y0 - sy * tt), a, k],
        // (w = k z + cw: exact on the eye's axis; the game's cw is 0.)
        [cw * (x0 - sx * tl), cw * (y0 - sy * tt), b, cw],
    ];
    Some(mul(&mul(&pe, &e), &vb))
}

/// The camera moves (Ws, Wc) that draw a part seen through `ws`/`wc` from
/// the eye instead: `W_eye W^-1` and the clip matrix's match.
pub fn eye_moves(ws: &Mat4, wc: &Mat4, region: [f32; 4], eye: &VrEye, units_per_metre: f32, follow_pitch: bool) -> Option<(Mat4, Mat4)> {
    let we = eye_screen(ws, region, eye, units_per_metre, follow_pitch)?;
    let is = invert(ws)?;
    let ls = mul(&we, &is);
    // Wc = A Ws (the guard band follows the screen): Wc_eye = A W_eye.
    let lc = mul(&mul(&mul(wc, &is), &we), &invert(wc)?);
    Some((ls, lc))
}

/// The field of view (angles left, right, up, down) the game's own camera
/// shows over `region`, for tests and the "same as flat" check.
pub fn game_fov(ws: &Mat4, region: [f32; 4]) -> Option<[f32; 4]> {
    let (ge, gr, gd, gf) = game_axes(ws)?;
    let cg = mul(ws, &invert(&view_matrix(gr, gd, gf, ge))?);
    let k = cg[2][3];
    // x_screen = (cg_x . (x, y, z)) / (k z): for the edge columns at y = 0.
    let sx = cg[0][0] / k;
    let ox = cg[2][0] / k;
    let sy = cg[1][1] / k;
    let oy = cg[2][1] / k;
    let [x0, y0, w, h] = region;
    Some([
        ((x0 - ox) / sx).atan(),
        ((x0 + w - ox) / sx).atan(),
        (-(y0 - oy) / sy).atan(),
        (-(y0 + h - oy) / sy).atan(),
    ])
}

// ---------------------------------------------------------------------------
// Copies into the headset's images
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Shader {
    Blit,
    Hud,
    /// The foveation inset: as Blit, alpha fading out at its edges.
    Inset,
    /// A premultiplied picture laid over (the split screen's HUD).
    Over,
}

const WGSL: &str = r#"
struct U {
    // Blit: the source rectangle (0..1). Hud: the picture's rectangle in
    // the layer (texels).
    r: vec4<f32>,
    // x: 1 = the target is sRGB (write linear light).
    m: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var t0: texture_2d<f32>;
@group(0) @binding(2) var s0: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VOut {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var o: VOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}

fn lin(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(pow((x + 0.055) / 1.055, vec3<f32>(2.4)), x / 12.92, x <= vec3<f32>(0.04045));
}

fn sample(uv: vec2<f32>) -> vec3<f32> {
    let c = textureSampleLevel(t0, s0, u.r.xy + uv * u.r.zw, 0.0);
    var rgb = c.rgb;
    if (u.m.x > 0.5) {
        rgb = lin(rgb);
    }
    return rgb;
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    return vec4<f32>(sample(i.uv), 1.0);
}

@fragment
fn fs_over(i: VOut) -> @location(0) vec4<f32> {
    return textureSampleLevel(t0, s0, u.r.xy + i.uv * u.r.zw, 0.0);
}

@fragment
fn fs_inset(i: VOut) -> @location(0) vec4<f32> {
    let c = vec4<f32>(sample(i.uv), 1.0);
    let e = min(min(i.uv.x, 1.0 - i.uv.x), min(i.uv.y, 1.0 - i.uv.y));
    return vec4<f32>(c.rgb, smoothstep(0.0, 0.15, e));
}
"#;

const HUD_WGSL: &str = r#"
struct U {
    r: vec4<f32>,
    m: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;
// The HUD layer: colour c, scene weight k; the HUD renderer's floor and
// ceiling (see present.wgsl).
@group(0) @binding(1) var ul: texture_2d<f32>;
@group(0) @binding(2) var uf: texture_2d<f32>;
@group(0) @binding(3) var uc: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VOut {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var o: VOut;
    o.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    o.uv = vec2<f32>(x, y);
    return o;
}

fn lin(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    return select(pow((x + 0.055) / 1.055, vec3<f32>(2.4)), x / 12.92, x <= vec3<f32>(0.04045));
}

fn at(t: texture_2d<f32>, q: vec2<i32>) -> vec4<f32> {
    return textureLoad(t, clamp(q, vec2<i32>(0), vec2<i32>(textureDimensions(t)) - 1), 0);
}

@fragment
fn fs(i: VOut) -> @location(0) vec4<f32> {
    let q = vec2<i32>(floor(u.r.xy + i.uv * u.r.zw));
    let l = at(ul, q);
    let fl = at(uf, q).rgb;
    let ce = at(uc, q).rgb;
    // The picture over a black and over a white scene: what the HUD adds,
    // and how much of the scene stays.
    let b = min(ce, max(fl, l.rgb));
    let w = min(ce, max(fl, l.rgb + l.a));
    let a = clamp(1.0 - dot(clamp(w - b, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 3.0)), 0.0, 1.0);
    var rgb = clamp(b, vec3<f32>(0.0), vec3<f32>(1.0));
    if (u.m.x > 0.5 && a > 0.0) {
        rgb = lin(rgb / a) * a;
    }
    return vec4<f32>(rgb, a);
}
"#;

pub(crate) struct Pipes {
    blit: gpu::ShaderModule,
    hud: gpu::ShaderModule,
    sampler: gpu::Sampler,
    made: sor_fast::HashMap<(Shader, gpu::TextureFormat), gpu::RenderPipeline>,
}

impl Pipes {
    pub(crate) fn new(device: &gpu::Device) -> Pipes {
        let blit = device.create_shader_module(gpu::ShaderModuleDescriptor { label: Some("vr blit"), source: gpu::ShaderSource::Wgsl(WGSL.into()) });
        let hud = device.create_shader_module(gpu::ShaderModuleDescriptor { label: Some("vr hud"), source: gpu::ShaderSource::Wgsl(HUD_WGSL.into()) });
        let sampler = device.create_sampler(&gpu::SamplerDescriptor {
            label: Some("vr blit"),
            mag_filter: gpu::FilterMode::Linear,
            min_filter: gpu::FilterMode::Linear,
            ..Default::default()
        });
        Pipes { blit, hud, sampler, made: Default::default() }
    }

    fn pipeline(&mut self, device: &gpu::Device, shader: Shader, format: gpu::TextureFormat) -> &gpu::RenderPipeline {
        let module = match shader {
            Shader::Blit | Shader::Inset | Shader::Over => &self.blit,
            Shader::Hud => &self.hud,
        };
        let (fs, blend) = match shader {
            Shader::Inset => ("fs_inset", Some(gpu::BlendState::ALPHA_BLENDING)),
            Shader::Over => ("fs_over", Some(gpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
            _ => ("fs", None),
        };
        self.made.entry((shader, format)).or_insert_with(|| {
            device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some("vr"),
                layout: None,
                vertex: gpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: gpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: gpu::MultisampleState::default(),
                fragment: Some(gpu::FragmentState {
                    module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(gpu::ColorTargetState { format, blend, write_mask: gpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        device: &gpu::Device,
        queue: &gpu::Queue,
        enc: &mut gpu::CommandEncoder,
        shader: Shader,
        views: &[gpu::TextureView],
        u: &[f32; 8],
        dst: &gpu::Texture,
    ) {
        self.draw_in(device, queue, enc, shader, views, u, dst, None)
    }

    /// As `draw`; with `rect` (pixels) only there, over what `dst` holds.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_in(
        &mut self,
        device: &gpu::Device,
        queue: &gpu::Queue,
        enc: &mut gpu::CommandEncoder,
        shader: Shader,
        views: &[gpu::TextureView],
        u: &[f32; 8],
        dst: &gpu::Texture,
        rect: Option<[f32; 4]>,
    ) {
        let ubuf = device.create_buffer(&gpu::BufferDescriptor {
            label: Some("vr uniforms"),
            size: 32,
            usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&ubuf, 0, bytemuck::cast_slice(u));
        let sampler = self.sampler.clone();
        let pipe = self.pipeline(device, shader, dst.format());
        let layout = pipe.get_bind_group_layout(0);
        let mut entries = vec![gpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() }];
        for (i, v) in views.iter().enumerate() {
            entries.push(gpu::BindGroupEntry { binding: 1 + i as u32, resource: gpu::BindingResource::TextureView(v) });
        }
        if matches!(shader, Shader::Blit | Shader::Inset | Shader::Over) {
            entries.push(gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::Sampler(&sampler) });
        }
        let bind = device.create_bind_group(&gpu::BindGroupDescriptor { label: Some("vr"), layout: &layout, entries: &entries });
        let view = dst.create_view(&Default::default());
        let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("vr copy"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations {
                    load: if rect.is_some() { gpu::LoadOp::Load } else { gpu::LoadOp::Clear(gpu::Color::TRANSPARENT) },
                    store: gpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(r) = rect {
            let (w, h) = (dst.width() as f32, dst.height() as f32);
            let x0 = r[0].clamp(0.0, w);
            let y0 = r[1].clamp(0.0, h);
            pass.set_viewport(r[0], r[1], r[2].max(1.0), r[3].max(1.0), 0.0, 1.0);
            let x1 = (r[0] + r[2]).clamp(0.0, w);
            let y1 = (r[1] + r[3]).clamp(0.0, h);
            pass.set_scissor_rect(x0 as u32, y0 as u32, (x1 - x0).max(1.0) as u32, (y1 - y0).max(1.0) as u32);
        }
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_layouts_cover_the_screen() {
        assert_eq!(split_rects(2), vec![[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]]);
        assert_eq!(split_rects(3).len(), 3);
        assert_eq!(split_rects(4).iter().map(|r| r[2] * r[3]).sum::<f32>(), 1.0);
        let v = split_views(&[(0, [1.0, 0.0, 0.0], [0.0; 3]), (1, [5.0, 0.0, 0.0], [4.0, 0.0, 0.0])]);
        assert_eq!(v[1].follow, [1.0, 0.0, 0.0]);
        assert_eq!(v[1].pos_old, [4.0, 0.0, 0.0]);
    }

    #[test]
    fn split_eye_follows_its_player() {
        // Game camera at the origin looking down +z (right +x, down +y).
        let (ge, r, d, f) = ([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        // Player 1 straight ahead: each view keeps that framing, moved.
        let e = split_eye(ge, r, d, f, [30.0, 0.0, 100.0], [0.0, 0.0, 100.0], [-0.4, 0.4]);
        assert_eq!(e, [30.0, 0.0, 0.0]);
        // Player 1 far to the side of a fixed camera: pulled in to 0.15
        // of the part's half width (0.4 * 100 * 0.15 = 6).
        let e = split_eye(ge, r, d, f, [80.0, 0.0, 100.0], [80.0, 0.0, 100.0], [-0.4, 0.4]);
        assert!((e[0] - 74.0).abs() < 1e-4, "{e:?}");
        // Height kept (eye position up = -down).
        let e = split_eye(ge, r, d, f, [0.0, 10.0, 100.0], [0.0, 0.0, 100.0], [-0.4, 0.4]);
        assert_eq!(e, [0.0, -10.0, 0.0]);
    }

    #[test]
    fn particles_face_the_eye() {
        // The game's camera looks along z, the eye down by 0.3 and leaning.
        let b: Mat4 = [[-1.0, 0.0, 0.0, 0.0], [0.0, -1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let (s, c) = 0.3f32.sin_cos();
        let (f, d) = ([0.0, -s, c], [0.0, c, s]);
        let (rs, rc) = 0.4f32.sin_cos();
        let (r, d) = ([rc, rs * d[1], rs * d[2]], [-rs, rc * d[1], rc * d[2]]);
        let ws = view_matrix(r, d, f, [0.0; 3]);
        let ws: Mat4 = std::array::from_fn(|i| [ws[i][0], ws[i][1], 0.0, ws[i][2]]);
        for mode in [1, 3] {
            let t = facing(&b, &ws, mode);
            let row = |i: usize| [t[i][0], t[i][1], t[i][2]];
            for i in 0..2 {
                assert!(dot(row(i), f).abs() < 1e-5 && (dot(row(i), row(i)) - 1.0).abs() < 1e-5, "{mode} {t:?}");
            }
            assert!(dot(row(0), row(1)).abs() < 1e-5 && t[0][0] < -0.8 && t[1][1] < -0.8);
            // Upright in the world, or on the eye's screen.
            assert!(if mode == 3 { row(0)[1].abs() < 1e-5 } else { dot(row(0), d).abs() < 1e-5 }, "{mode} {t:?}");
        }
        // Where it faces already, it stays.
        let own: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [0.0; 4]];
        assert_eq!(facing(&b, &own, 3), b);
    }

    /// A game-like camera: at `eye`, looking along +z with y down on
    /// screen, focal length `fl` px, screen centre (cx, cy) in primitive
    /// coordinates, GS depth z = a + b / depth.
    fn game_ws(eye: [f32; 3], fl: f32, c: [f32; 2]) -> Mat4 {
        let v = view_matrix([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], eye);
        let p: Mat4 = [[fl, 0.0, 0.0, 0.0], [0.0, fl, 0.0, 0.0], [c[0], c[1], 100.0, 1.0], [0.0, 0.0, 5.0e6, 0.0]];
        mul(&p, &v)
    }

    fn apply(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
        let v: [f32; 4] = std::array::from_fn(|r| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r]);
        [v[0] / v[3], v[1] / v[3], v[2] / v[3]]
    }

    fn close(a: [f32; 3], b: [f32; 3], tol: f32) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() <= tol * (1.0 + b[i].abs()))
    }

    #[test]
    fn same_fov_and_no_head_move_is_the_game_camera() {
        let region = [2048.0 - 320.0, 2048.0 - 224.0, 640.0, 448.0];
        let ws = game_ws([10.0, -50.0, -300.0], 500.0, [2048.0, 2048.0]);
        let fov = game_fov(&ws, region).unwrap();
        let eye = VrEye { fov, ..Default::default() };
        let we = eye_screen(&ws, region, &eye, 100.0, false).unwrap();
        for p in [[0.0, 0.0, 0.0], [100.0, -30.0, 200.0], [-250.0, 80.0, 900.0]] {
            assert!(close(apply(&we, p), apply(&ws, p), 1e-4), "{:?} vs {:?}", apply(&we, p), apply(&ws, p));
        }
    }

    #[test]
    fn head_turn_left_moves_the_picture_right() {
        let region = [1728.0, 1824.0, 640.0, 448.0];
        let ws = game_ws([0.0; 3], 500.0, [2048.0, 2048.0]);
        let fov = game_fov(&ws, region).unwrap();
        // 10 degrees to the left: around +y (up) in OpenXR.
        let a = 10f32.to_radians() / 2.0;
        let eye = VrEye { fov, orientation: [0.0, a.sin(), 0.0, a.cos()], ..Default::default() };
        let we = eye_screen(&ws, region, &eye, 100.0, false).unwrap();
        let p = apply(&we, [0.0, 0.0, 500.0]);
        assert!(p[0] > 2048.0 + 50.0, "{p:?}");
        // Depth unchanged for a point straight ahead of the eye.
        let s = 10f32.to_radians().sin();
        let c = 10f32.to_radians().cos();
        let q = apply(&we, [-500.0 * s, 0.0, 500.0 * c]);
        assert!((q[0] - 2048.0).abs() < 0.5 && (q[2] - apply(&ws, [0.0, 0.0, 500.0])[2]).abs() < 1e-2 * q[2].abs(), "{q:?}");
    }

    #[test]
    fn eye_offset_is_a_sideways_move() {
        let region = [1728.0, 1824.0, 640.0, 448.0];
        let ws = game_ws([0.0; 3], 500.0, [2048.0, 2048.0]);
        let fov = game_fov(&ws, region).unwrap();
        // Right eye 3.2 cm right, 100 units per metre: a point 3.2 units
        // right of the camera is straight ahead of it.
        let eye = VrEye { fov, position: [0.032, 0.0, 0.0], ..Default::default() };
        let we = eye_screen(&ws, region, &eye, 100.0, false).unwrap();
        let p = apply(&we, [3.2, 0.0, 400.0]);
        assert!((p[0] - 2048.0).abs() < 1e-2, "{p:?}");
    }

    #[test]
    fn level_base_drops_the_game_pitch() {
        // Game camera pitched 30 degrees down; the base view looks level.
        let a = 30f32.to_radians();
        let f = [0.0, a.sin(), a.cos()];
        let d = [0.0, a.cos(), -a.sin()];
        let v = view_matrix([1.0, 0.0, 0.0], d, f, [0.0; 3]);
        let p: Mat4 = [[500.0, 0.0, 0.0, 0.0], [0.0, 500.0, 0.0, 0.0], [2048.0, 2048.0, 100.0, 1.0], [0.0, 0.0, 5.0e6, 0.0]];
        let ws = mul(&p, &v);
        let region = [1728.0, 1824.0, 640.0, 448.0];
        let fov = game_fov(&ws, region).unwrap();
        let eye = VrEye { fov, ..Default::default() };
        let we = eye_screen(&ws, region, &eye, 100.0, false).unwrap();
        // A point level ahead sits in the middle of the eye's picture.
        let q = apply(&we, [0.0, 0.0, 500.0]);
        assert!((q[0] - 2048.0).abs() < 0.5 && (q[1] - 2048.0).abs() < 0.5, "{q:?}");
        // With follow_pitch the game's own view.
        let wf = eye_screen(&ws, region, &eye, 100.0, true).unwrap();
        assert!(close(apply(&wf, [0.0, 100.0, 400.0]), apply(&ws, [0.0, 100.0, 400.0]), 1e-4));
    }

    #[test]
    fn fovea_inset_sits_on_the_gaze_inside_the_field() {
        let a = 45f32.to_radians();
        let eye = VrEye { fov: [-a, a, a, -a], ..Default::default() };
        // Centred: the middle 40% of a 1000 px image.
        let (_, r) = fovea_inset(&eye, &VrFovea { centre: [0.0, 0.0], size: 0.4, outer: 0.5 }, 1000.0, 1000.0);
        assert!((r[0] - 300.0).abs() < 0.01 && (r[1] - 300.0).abs() < 0.01 && (r[2] - 400.0).abs() < 0.01);
        // Gaze far right and up: pushed back inside, at the right/top edge.
        let (e, r) = fovea_inset(&eye, &VrFovea { centre: [5.0, 5.0], size: 0.4, outer: 0.5 }, 1000.0, 1000.0);
        assert!((r[0] + r[2] - 1000.0).abs() < 0.01 && r[1].abs() < 0.01);
        assert!((e.fov[1] - a).abs() < 1e-5 && (e.fov[2] - a).abs() < 1e-5);
    }
}
