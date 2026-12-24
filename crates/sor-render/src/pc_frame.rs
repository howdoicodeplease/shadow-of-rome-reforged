//! The PC frame (display.ini `renderer = pc`, `SOR_PC_FRAME=1`): the 3D of
//! each game tick drawn into a picture of its own instead of into the PS2
//! frame buffer it was meant for. (For now the picture keeps the GS
//! buffer's 512-line height, see `pc_ensure`; the screen-height version
//! needs x/y clipping in the stage shader.)
//!
//! The game draws its 3D into a back buffer, copies that buffer into the
//! displayed one at the start of the next tick (so the screen shows the
//! previous tick) and lays the HUD over it. On the PS2 path every target is
//! a GS-memory-shaped buffer (512 lines or more at the output scale), and a
//! frame between two ticks re-runs the whole tick after copying every
//! buffer aside and back.
//!
//! Here, in a tick whose 3D is all native items (models, levels, planar
//! shadows, particles, see [`Renderer::pc_check`]):
//!
//! - the items aimed at the back buffer go to a PC picture (two slots: the
//!   one being drawn and the one shown), cleared with the game's frame
//!   clear, with its own depth buffer; ray tracing, lighting and the rest
//!   find it by its target key like any buffer;
//! - the display copy swaps the slots, and `present` shows the slot in
//!   place of the displayed buffer, with the HUD layer as before;
//! - a frame between ticks ([`Renderer::pc_replay`]) draws only those
//!   items again, moved to the moment shown (camera and joints, as
//!   `replay_item` does), into a third slot, and presents it with the
//!   tick's HUD layer: no buffer is copied aside or put back, nothing else
//!   runs again, and nothing the next tick reads is touched.
//!
//! With anti-aliasing on, or a stretching display copy (the cell), the
//! game's display copy runs with the picture in the back buffer's place
//! (`pc_aa_copy_begin`), so TAA/DLSS/the upscalers resolve the picture
//! itself (screen-sized, not the GS-shaped buffers); frames between ticks
//! run that copy again (`SOR_PC_AA=0`: anti-aliased ticks the original way).
//!
//! Any tick that draws something else into the back buffer (a PS2-path
//! draw, a drawn post effect, water that reads the frame, a movie) is drawn
//! the original way; `fallbacks` counts those, by
//! reason, for the stats line. The game itself is never touched.

use std::collections::BTreeMap;
use sor_fast::HashMap;
use std::sync::Arc;
use sor_gs::draw::{Command, NativeCtx};
use sor_native::items::{FrameOpKind, Item};

use crate::{tkey, Batch, Depth, Renderer, Target, DEPTH_FORMAT};

/// `SOR_PC_READS=1`: GS draws that copy the picture aside (and draw the
/// copy back) keep the tick on the PC path, reading the PC picture. Off
/// by default: the game's PS2 colour tricks on that copy (channel
/// shuffles read through 8-bit palettes) do not survive the PC picture
/// (arena colour correction on the GS path lost its grade in a cloud test).
fn pc_reads_old() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    !*ON.get_or_init(|| std::env::var("SOR_PC_READS").is_ok_and(|v| v == "1"))
}

/// A draw that reads a buffer as plain colour: 32/24-bit texels, no
/// palette. Reading the PC picture in its place gives the same picture
/// (only sharper), alpha included (the arena's copy aside takes it,
/// TCC 1); palette tricks (channel shuffles through 8-bit reads, see
/// `pc_reads_old`) do not.
fn plain_read(d: &sor_gs::draw::Draw) -> bool {
    use sor_gs::regs::psm;
    matches!(d.state.tex0.psm(), psm::CT32 | psm::CT24)
}

/// Target keys of the PC picture's slots (`tkey` keys have FBW <= 63 in
/// bits 16-21, so these never collide; the low 16 bits are no GS page, so
/// lookups by page never find them): 0 and 1 for ticks, 2 for frames
/// between ticks.
pub(crate) const PC_KEY: u32 = 0xfff0_f000;
/// Depth key of the PC picture (`ensure_depth` keys have the width in bits
/// 16+, never 0).
pub(crate) const PC_ZKEY: u32 = 0x0000_f00d;

/// Where the picture sits: the back buffer the 3D is drawn into, the
/// displayed buffer it is copied to, and the copy's rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    /// `tkey` of the back buffer and of the displayed buffer.
    pub scene: u32,
    pub shown: u32,
    /// Back-buffer pixel minus picture pixel (copy source minus
    /// destination), in GS pixels.
    pub shift: [f32; 2],
    /// Picture size in GS pixels: the copy's destination right and bottom
    /// edges (the picture keeps the displayed buffer's coordinates).
    pub size: [u32; 2],
    /// Source size over destination size of the copy (the cell stretches
    /// 224 lines to 256; 1 when 1:1).
    pub stretch: [f32; 2],
}

/// Scene items of the last PC tick, for frames between ticks.
pub(crate) struct KeptScene {
    /// The tick's native 3D items and draws into the picture, with a flag:
    /// for items, whether ray tracing and lighting run after it; for
    /// draws, whether it is an effect-list draw (index in `efx_at`).
    pub items: Vec<(Command, bool)>,
    pub efx_at: Vec<usize>,
    pub clear: Clear,
    /// A stretching display copy (the cell): run again from the frame
    /// between ticks, so the picture is stretched exactly as the game's
    /// copy does (the HUD layer is not stretched).
    pub copy: Option<sor_gs::draw::Draw>,
    /// The tick's native display copy (see `PcFrame::frame_copy`).
    pub frame_copy: Option<Command>,
    /// Draws in `items` (by position) drawn with a wide picture's piece
    /// (`Renderer::scan_wide_art`): without it a frame between ticks shows
    /// the 4:3 picture stretched.
    pub art: HashMap<usize, Arc<sor_gs::tex::Replacement>>,
    /// `PcFrame::fade_items`.
    pub fades: crate::near_fade::Fades,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(crate) struct Clear {
    /// Target units (`native_frame`): RGB / 255, A / 128.
    pub colour: [f32; 4],
    /// Depth32Float value, when the clear writes depth.
    pub depth: Option<f32>,
    /// No clear this tick: the slot starts from the last tick's picture
    /// (the PS2 back buffer still held it; the loading bar is drawn over
    /// the last picture like this), and frames between ticks show the
    /// tick's picture as it is instead of drawing it again.
    pub seed: bool,
}

#[derive(Default)]
pub(crate) struct PcFrame {
    /// Asked for (setting or `SOR_PC_FRAME`).
    pub on: bool,
    pub layout: Option<Layout>,
    /// This tick's 3D goes into the picture.
    pub active: bool,
    /// The tick before this one did (what the display copy shows).
    pub prev_active: bool,
    /// Slot being drawn (0/1).
    pub slot: u32,
    /// Slot `present` shows in place of the displayed buffer.
    pub shown: Option<u32>,
    /// During a frame between ticks: the slot drawn into (2).
    pub replay_slot: Option<u32>,
    /// This tick's clear and items (kept for frames between ticks).
    pub clear: Option<Clear>,
    pub items: Vec<(Command, bool)>,
    pub kept: Option<KeptScene>,
    /// Command indices of the effect-list draws in `items` (same order).
    pub efx_at: Vec<usize>,
    /// The tick's stretching display copy (see `KeptScene::copy`).
    pub copy: Option<sor_gs::draw::Draw>,
    /// This tick's stretching display copy read the PC picture: the
    /// displayed buffer holds it, as the game's copy left it.
    pub copied: bool,
    /// The tick's native display copy (`Item::Frame` copy), run again by a
    /// frame between ticks when anti-aliasing resolves the picture there.
    pub frame_copy: Option<Command>,
    /// The picture stands in the back buffer's place for the display copy.
    pub aa_swapped: bool,
    /// The picture stands in the back buffer's place for a draw that reads
    /// it (`pc_reads_swap`).
    pub reads_swapped: bool,
    /// This tick's display copy has run (`pc_on_copy`). Until then the
    /// tick draws into the slot the copy will make current (`pc_draw_slot`).
    pub tick_copied: bool,
    /// This tick's wide pictures' pieces by command index (set before
    /// `pc_begin`), and by position in `items` (`pc_check`).
    pub art_scan: HashMap<usize, Arc<sor_gs::tex::Replacement>>,
    pub art_items: HashMap<usize, Arc<sor_gs::tex::Replacement>>,
    /// Models in `items` (by position) that fade out near the camera, and
    /// how solid they are (`near_fade`).
    pub fade_items: crate::near_fade::Fades,
    /// Command indices of GS draws into other buffers that read the back
    /// buffer (the game copying the frame aside, e.g. for a later effect):
    /// in a PC tick they read the picture (`pc_reads_swap`).
    pub reads_at: sor_fast::HashSet<usize>,
    /// Those of `reads_at` that come before the tick's clear: they read
    /// the last tick's picture (on the PS2 the back buffer still held it).
    pub reads_prev: sor_fast::HashSet<usize>,
    /// Stats: ticks drawn the PC way, ticks drawn the original way (by
    /// reason), frames between ticks.
    pub ticks: u64,
    pub fallbacks: std::collections::BTreeMap<&'static str, u64>,
    pub replays: u64,
    /// Stats: GS draws drawn with the GS emulation shader inside PC ticks
    /// (the display copy not counted). Audit item 2: must stay 0.
    pub gs_draws: u64,
    /// Display copies done on the picture itself (`pc_direct_copy`).
    pub direct_copies: u64,
    /// GS back-buffer clears skipped in PC ticks (`pc_direct_clear`).
    pub direct_clears: u64,
    /// `pc_slot_report` reports per (frame, label).
    pub dbg_count: HashMap<(u64, String), u32>,
    /// The internal scale each picture slot was made at: a change of
    /// scale (a settings change) keeps the pictures, shown scaled, until
    /// the next tick draws them again (else the screen went black under
    /// the settings menu, where the game does not draw).
    pub scales: BTreeMap<u32, [f32; 2]>,
    /// This tick has no clear: its slot still has to be started from the
    /// last tick's picture (`pc_seed`).
    pub seed_pending: bool,
}

/// `SOR_PC_SEED=0`: a tick with no clear (or with draws into the back
/// buffer before it) goes the original way, as before Dec 22.
fn pc_seed_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_PC_SEED").map_or(true, |v| v.trim() != "0"))
}

/// `SOR_PC_FRAME=1|0` overrides the setting.
pub(crate) fn env_override() -> Option<bool> {
    use std::sync::OnceLock;
    static V: OnceLock<Option<bool>> = OnceLock::new();
    *V.get_or_init(|| match std::env::var("SOR_PC_FRAME").ok()?.trim() {
        "1" | "on" | "pc" => Some(true),
        "0" | "off" | "original" => Some(false),
        _ => None,
    })
}

/// Anti-aliasing (TAA, DLSS, FSR...) on the PC picture: its display copy
/// resolves the picture (`pc_aa_copy_begin`). `SOR_PC_AA=0`: ticks with
/// anti-aliasing on are drawn the original way, as before.
/// `SOR_PC_DIRECT=0`: a PC tick's display copy goes the old way (the
/// picture swapped into the GS back buffer and copied into the GS
/// displayed buffer).
pub(crate) fn pc_direct() -> bool {
    use std::sync::OnceLock;
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_PC_DIRECT").map_or(true, |v| v.trim() != "0"))
}

pub(crate) fn pc_aa() -> bool {
    use std::sync::OnceLock;
    static V: OnceLock<bool> = OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_PC_AA").map_or(true, |v| v.trim() != "0"))
}

fn is_3d(item: &Item) -> bool {
    matches!(item, Item::Models(_) | Item::Model(_) | Item::Stage(_) | Item::Shadows(_) | Item::Fx(_))
}

impl Renderer {
    /// Display.ini `renderer = pc`: the 3D drawn into a picture of its own
    /// (see `pc_frame`). Off draws every tick the original way.
    pub fn set_pc_frame(&mut self, on: bool) {
        self.pc.on = on;
    }

    pub fn pc_frame(&self) -> bool {
        env_override().unwrap_or(self.pc.on)
    }

    pub(crate) fn pc_item(&self, c: &Command) -> Option<&Item> {
        let Command::Native { frame, anchor, .. } = c else { return None };
        self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| &e.item)
    }

    /// The target key an item at `ctx` draws into (planar shadows: context
    /// 1's frame, as `draw_shadows` takes it).
    fn pc_item_key(item: &Item, ctx: &NativeCtx) -> u32 {
        match item {
            Item::Shadows(_) | Item::Post(_) => {
                let f = ctx.env.ctx[0].frame;
                tkey(f.fbp(), f.fbw())
            }
            _ => tkey(ctx.frame.fbp(), ctx.frame.fbw()),
        }
    }

    /// Whether the tick in `cmds` (native 2D lists already expanded) can be
    /// drawn the PC way, with `hud` marking the HUD's draws: learns the
    /// layout from its display copy, and on success returns the clear and
    /// the 3D items (each with whether ray tracing runs after it, from
    /// `rt_points`). `Err` names why not.
    pub(crate) fn pc_check(&mut self, cmds: &[Command], hud: &[bool], rt_points: &[usize], plan: Option<&crate::wide::Plan>, fades: &crate::near_fade::Fades) -> Result<(Clear, Vec<(Command, bool)>), &'static str> {
        self.pc.art_items.clear();
        self.pc.reads_at.clear();
        self.pc.reads_prev.clear();
        self.pc.fade_items.clear();
        // Test switch: SOR_PC_FALLBACK_EVERY=N draws every Nth frame the
        // original way (fallback ticks after PC ticks).
        static EVERY: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
        let every = *EVERY.get_or_init(|| std::env::var("SOR_PC_FALLBACK_EVERY").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0));
        if every > 0 && self.frame % every == 0 {
            return Err("forced (SOR_PC_FALLBACK_EVERY)");
        }
        // Buffers this tick filled with a plain copy of the picture
        // (`plain_read`): reading them back is reading the picture.
        let mut plain_copies: Vec<u32> = Vec::new();
        if !self.pc_frame() {
            return Err("off");
        }
        if self.movie.is_some() {
            return Err("movie");
        }
        if self.taa.mode != crate::taa::AntiAliasing::Off && !pc_aa() {
            return Err("anti-aliasing");
        }
        if !self.ui.on {
            return Err("hud not on its layer");
        }
        // The display copy names the back buffer and the shown one.
        for c in cmds {
            if let (Some(Item::Frame(op)), Command::Native { ctx, .. }) = (self.pc_item(c), c) {
                if op.inner {
                    continue;
                }
                if let FrameOpKind::Copy { fbp, fbw, src, stretch, .. } = op.kind {
                    let r = op.rect;
                    if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() {
                        eprintln!("pc: copy {fbp:#x}/{fbw} src {src:?} -> {:#x} rect {r:?}", ctx.frame.fbp());
                    }
                    if r[2] - r[0] >= 256 && r[3] - r[1] >= 128 && r[0] == 0 && r[1] == 0 {
                        self.pc.frame_copy = Some(c.clone());
                        self.pc.layout = Some(Layout {
                            scene: tkey(fbp, fbw),
                            shown: tkey(ctx.frame.fbp(), ctx.frame.fbw()),
                            shift: [src[0] as f32 - r[0] as f32, src[1] as f32 - r[1] as f32],
                            // A stretching copy (the cell: 224 lines onto
                            // 256): the picture is the source's size.
                            size: match stretch {
                                Some(st) => {
                                    let [[_, kx], [_, ky]] = st.affine();
                                    [(f64::from(r[2]) * kx).round() as u32, (f64::from(r[3]) * ky).round() as u32]
                                }
                                None => [r[2], r[3]],
                            },
                            stretch: stretch.map_or([1.0, 1.0], |st| {
                                let [[_, kx], [_, ky]] = st.affine();
                                [kx as f32, ky as f32]
                            }),
                        });
                    }
                }
            }
        }
        for c in cmds {
            if let Command::Draw(d) = c {
                if let Some(l) = Self::pc_gs_copy_layout(d) {
                    // Only a copy into the buffer on screen (others are the
                    // game's own passes, e.g. a post effect's copy back).
                    if self.ui.displayed.is_empty() || self.ui.displayed.contains(&l.shown) {
                        self.pc.layout = Some(l);
                    }
                }
            }
        }
        let Some(l) = self.pc.layout else {
            if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() && self.frame % 60 == 0 {
                for c in cmds.iter().take(6) {
                    match c {
                        Command::Draw(d) => eprintln!("pc: no layout; draw fbp {:#x} tme {} tbp {:#x} n {} copy_source {:?}", d.state.frame.fbp(), d.state.tme, d.state.tex0.tbp0(), d.vertices.len(), crate::ui_layer::copy_source(d)),
                        Command::Native { ctx, .. } => eprintln!("pc: no layout; native fbp {:#x} {:?}", ctx.frame.fbp(), self.pc_item(c).map(|it| format!("{it:?}").chars().take(80).collect::<String>())),
                        _ => {}
                    }
                }
            }
            return Err("no display copy yet");
        };
        self.pc.efx_at.clear();
        let mut clear = None;
        let mut items = Vec::new();
        // The last tick was drawn the PC way (its picture is in a slot): a
        // tick without a clear can start from it (`Clear::seed`).
        let seedable = pc_seed_on() && self.pc.kept.is_some();
        // Draws into the picture taken before any clear (dropped if a
        // clear comes after them: on the PS2 it wiped them).
        let mut before_clear = false;
        for (i, c) in cmds.iter().enumerate() {
            match c {
                Command::Draw(d) => {
                    let k = tkey(d.state.frame.fbp(), d.state.frame.fbw());
                    // What `execute` leaves out or changes (effects off or
                    // weaker, the wide picture's maps) is kept that way for
                    // frames between ticks.
                    use crate::effects;
                    if self.settings.effects != effects::Effects::ALL_ON && effects::classify(d).is_some_and(|e| !self.settings.effects.on(e)) {
                        continue;
                    }
                    let mut d = std::borrow::Cow::Borrowed(d);
                    if !self.settings.effects.on(effects::Effect::Haze) {
                        let Some(x) = crate::wide::without_haze(&d, self.display.0 as f32, self.efx.idx.contains(&i)) else { continue };
                        if let std::borrow::Cow::Owned(x) = x {
                            d = std::borrow::Cow::Owned(x);
                        }
                    }
                    if let Some(e) = effects::classify(&d).filter(|&e| self.settings.effect_strength[e as usize] != 1.0) {
                        d = std::borrow::Cow::Owned(effects::with_strength(&d, e, self.settings.effect_strength[e as usize]));
                    }
                    if let Some(maps) = plan.and_then(|p| p.get(&i)) {
                        d = std::borrow::Cow::Owned(crate::wide::apply(&d, maps));
                    }
                    let c = &Command::Draw(d.clone().into_owned());
                    let d: &sor_gs::draw::Draw = &d;
                    let route = hud.get(i).copied().unwrap_or(false);
                    // The game's frame clear drawn as a GS sprite (when it
                    // did not become a native `Item::Frame` clear): taken
                    // as the picture's clear, not drawn the PS2 way.
                    if k == l.scene && !route && clear.is_none() {
                        if let Some(c) = Self::pc_clear_draw(d, l) {
                            clear = Some(c);
                            if before_clear {
                                before_clear = false;
                                items.clear();
                                self.pc.efx_at.clear();
                                self.pc.art_items.clear();
                            }
                            continue;
                        }
                    }
                    // Native combat effects go to the picture too (as the
                    // fx item they become, `native_efx`).
                    if k == l.scene && !route && self.efx.idx.contains(&i) && self.efx_native(d, route) {
                        if clear.is_none() && seedable {
                            before_clear = true;
                        } else if clear.is_none() {
                            if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() {
                                eprintln!("pc: draw {i} into the picture before the clear: tme {} tbp {:#x} abe {} n {} kind {:?} fst {} prim {:?} efx {}", d.state.tme, d.state.tex0.tbp0(), d.state.abe, d.vertices.len(), d.kind, d.state.fst, d.vertices.iter().map(|v| (v.x, v.y, v.z, v.rgba)).collect::<Vec<_>>(), self.efx.idx.contains(&i));
                                eprintln!("pc:   frame {:#x} fbmsk {:#x} zbuf {:#x} test {:#x} alpha {:#x} scissor {:?} prev {:?}", d.state.frame.0, d.state.frame.fbmsk(), d.state.zbuf.0, d.state.test.0, d.state.alpha.0, d.state.scissor, cmds.get(i.wrapping_sub(1)).map(|c| matches!(c, Command::Native{..})));
                            }
                            return Err("3d before the clear");
                        }
                        items.push((c.clone(), true));
                        self.pc.efx_at.push(i);
                        continue;
                    }
                    // Other 3D-layer draws (screen-space sprites tested
                    // against the scene's depth): drawn the GS way into the
                    // picture, which keeps the back buffer's coordinates
                    // when the copy does not move it.
                    // A draw sampling another buffer the game drew (its
                    // copy of the frame made aside, blended back) is drawn
                    // the same way; one reading the back or shown buffer
                    // is not (only with `SOR_PC_READS=1`).
                    let reads_own = |p: u32| d.state.tex0.tbp0() / 32 == p & 0xffff;
                    let other_target = !reads_own(l.scene) && !reads_own(l.shown)
                        && (!pc_reads_old() || (plain_read(d) && plain_copies.iter().any(|&p| d.state.tex0.tbp0() / 32 == p & 0xffff && d.state.tex0.tbw() == (p >> 16) & 0x3f)));
                    if k == l.scene && !route && l.shift == [0.0, 0.0] && (!self.samples_target(d) || other_target) {
                        if clear.is_none() && seedable {
                            before_clear = true;
                        } else if clear.is_none() {
                            if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() {
                                eprintln!("pc: draw {i} into the picture before the clear: tme {} tbp {:#x} abe {} n {} kind {:?} fst {} prim {:?} efx {}", d.state.tme, d.state.tex0.tbp0(), d.state.abe, d.vertices.len(), d.kind, d.state.fst, d.vertices.iter().map(|v| (v.x, v.y, v.z, v.rgba)).collect::<Vec<_>>(), self.efx.idx.contains(&i));
                                eprintln!("pc:   frame {:#x} fbmsk {:#x} zbuf {:#x} test {:#x} alpha {:#x} scissor {:?} prev {:?}", d.state.frame.0, d.state.frame.fbmsk(), d.state.zbuf.0, d.state.test.0, d.state.alpha.0, d.state.scissor, cmds.get(i.wrapping_sub(1)).map(|c| matches!(c, Command::Native{..})));
                            }
                            return Err("3d before the clear");
                        }
                        if let Some(a) = self.pc.art_scan.get(&i) {
                            self.pc.art_items.insert(items.len(), a.clone());
                        }
                        items.push((c.clone(), false));
                        continue;
                    }
                    // The display copy drawn the GS way.
                    if Self::pc_gs_copy_layout(d) == Some(l) {
                        if l.stretch != [1.0, 1.0] {
                            self.pc.copy = Some(d.clone());
                        }
                        continue;
                    }
                    // A draw anywhere that reads the back buffer as a
                    // texture (an effect chain's copy) would read it
                    // without the 3D.
                    if d.state.tme && d.state.tex0.tbp0() / 32 == (l.scene & 0xffff) && d.state.tex0.tbp0() % 32 == 0 {
                        // Into another buffer (the frame copied aside): it
                        // reads the picture instead (only with
                        // `SOR_PC_READS=1`, see `pc_reads_old`).
                        // A plain copy (`plain_read`) is always taken that way:
                        // the arena copies the frame aside like this in the
                        // real game (Dec 21, 171 ticks of 2274 dropped back).
                        if k != l.scene && k != l.shown && !route && l.shift == [0.0, 0.0] && (!pc_reads_old() || plain_read(d)) {
                            self.pc.reads_at.insert(i);
                            if clear.is_none() {
                                self.pc.reads_prev.insert(i);
                            }
                            if plain_read(d) {
                                plain_copies.push(k);
                            } else {
                                plain_copies.retain(|&p| p != k);
                            }
                            continue;
                        }
                        if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() {
                            eprintln!("pc: draw {i} into {k:#x} reads the picture: fbmsk {:#x} plain {} tex0 {:#x} psm {} abe {} alpha {:#x} n {} kind {:?} fst {} fx {:?} hud {} v {:?}", d.state.frame.fbmsk(), plain_read(d), d.state.tex0.0, d.state.frame.psm(), d.state.abe, d.state.alpha.0, d.vertices.len(), d.kind, d.state.fst, crate::effects::classify(d), route, d.vertices.iter().take(4).map(|v| (v.x, v.y, v.s, v.t, v.rgba)).collect::<Vec<_>>());
                        }
                        return Err("ps2-path draw reads the picture");
                    }
                    // Only the displayed buffer's alpha written (the game
                    // resetting destination alpha): it changes nothing the
                    // PC picture shows; it runs on that buffer as before.
                    if k == l.shown && k != l.scene && d.state.frame.fbmsk() & 0x00ff_ffff == 0x00ff_ffff {
                        continue;
                    }
                    if (k == l.scene || k == l.shown) && !route {
                        if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() {
                            eprintln!("pc: draw {i}/{} into {k:#x} not hud (hud len {}, ui on {}): tme {} abe {} n {} kind {:?} efx {}", cmds.len(), hud.len(), self.ui.on, d.state.tme, d.state.abe, d.vertices.len(), d.kind, self.efx.idx.contains(&i));
                            let v0 = d.vertices.first();
                            eprintln!("pc:   frame reg {:#x} fbmsk {:#x} rgba {:?} xy1 {:?}", d.state.frame.0, d.state.frame.fbmsk(), d.vertices.first().map(|v| v.rgba), d.vertices.last().map(|v| (v.x, v.y)));
                            eprintln!("pc:   fst {} tex0 {:#x} zbuf {:#x} test {:#x} alpha {:#x} v0 {:?} world {} scene_layer {} prev {:?}", d.state.fst, d.state.tex0.0, d.state.zbuf.0, d.state.test.0, d.state.alpha.0, v0.map(|v| (v.x, v.y, v.z)), crate::wide::is_world(d), crate::wide::scene_layer(d), cmds.get(i.wrapping_sub(1)).map(|c| match c { Command::Native{..} => self.pc_item(c).map(|it| format!("{:?}", std::mem::discriminant(it))).unwrap_or_default(), Command::Draw(_) => "draw".into(), _ => "other".into() }));
                        }
                        return Err("ps2-path draw into the picture");
                    }
                }
                Command::MemWrite { rect, .. } => {
                    if rect.bp == (l.scene & 0xffff) * 32 {
                        return Err("picture written by the cpu");
                    }
                }
                Command::Native { ctx, .. } => {
                    let Some(item) = self.pc_item(c) else { continue };
                    let k = Self::pc_item_key(item, ctx);
                    if k != l.scene {
                        continue;
                    }
                    match item {
                        Item::Frame(op) => match op.kind {
                            FrameOpKind::Clear { rgba, z } => {
                                if op.rect[0] > 0 || op.rect[1] > 0 || op.rect[2] < l.size[0] || op.rect[3] < l.size[1] {
                                    if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() {
                                        eprintln!("pc: partial clear {:?} layout {l:?}", op.rect);
                                    }
                                    return Err("partial clear");
                                }
                                let zbits = match ctx.zbuf.psm() {
                                    sor_gs::regs::psm::Z32 => 32.0f32,
                                    sor_gs::regs::psm::Z24 => 24.0,
                                    _ => 16.0,
                                };
                                let max = (2f64.powf(zbits as f64) - 1.0) as f32;
                                clear = Some(Clear {
                                    colour: [rgba[0] as f32 / 255.0, rgba[1] as f32 / 255.0, rgba[2] as f32 / 255.0, rgba[3] as f32 / 128.0],
                                    depth: (!ctx.zbuf.zmsk()).then(|| (z as f32).min(max) / 2f32.powf(zbits)),
                                    seed: false,
                                });
                                if before_clear {
                                    before_clear = false;
                                    items.clear();
                                    self.pc.efx_at.clear();
                                    self.pc.art_items.clear();
                                }
                            }
                            FrameOpKind::Copy { .. } => return Err("copy into the picture"),
                        },
                        // Screen effects run on the picture (again in
                        // frames between ticks). The anti-flicker pass
                        // reads the displayed buffer: not yet.
                        Item::Post(p) if p.draw && p.u32(4) & 0x800 == 0 => {
                            // Anti-flicker reads the picture shown (see
                            // `pc_display_swap`): only when it is 1:1.
                            if p.id() == 6 && l.stretch != [1.0, 1.0] {
                                return Err("post effect anti-flicker");
                            }
                            // Edge detect stays on the PC path (Dec 21: no
                            // black picture with it on NVIDIA DX12 or lavapipe;
                            // `SOR_PC_EDGE=0` drops those ticks back as before).
                            if p.id() == 2 && sor_fast::env::var("SOR_PC_EDGE").is_ok_and(|v| v == "0") {
                                return Err("post effect edge detect");
                            }
                            // SOR_PC_NOT_POST=2,6: those effects keep the tick
                            // on the original path (bisecting).
                            if sor_fast::env::var("SOR_PC_NOT_POST").is_ok_and(|v| v.split(',').any(|x| x.trim().parse() == Ok(p.id()))) {
                                return Err("post effect (SOR_PC_NOT_POST)");
                            }
                            if l.shift != [0.0, 0.0] {
                                return Err("post effect on a moved picture");
                            }
                            if clear.is_none() {
                                return Err("3d before the clear");
                            }
                            items.push((c.clone(), false));
                        }
                        Item::Post(_) | Item::Ui(_) | Item::Hud(_) => {}
                        // Water draws into the picture like the rest of the
                        // 3D; what it samples (the frame copied aside, the
                        // mirrored stage) is a buffer drawn earlier this tick
                        // (plain copies read the picture, see `reads_at`).
                        Item::Water(_) => {
                            if clear.is_none() {
                                return Err("3d before the clear");
                            }
                            // Where the sea is the last 3D of the tick, ray
                            // tracing, sky, embers and mist run after it: the
                            // frames between ticks were drawn without them.
                            // SOR_PC_WATER_RT=0: as before, to compare.
                            let rt = rt_points.binary_search(&i).is_ok() && sor_fast::env::var("SOR_PC_WATER_RT").map_or(true, |v| v.trim() != "0");
                            items.push((c.clone(), rt));
                        }
                        Item::Movie(_) | Item::Sprites(_) => return Err("2d item"),
                        it if is_3d(it) => {
                            if clear.is_none() {
                                if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() {
                                    eprintln!("pc: 3d item {i} before the clear: {:?}", format!("{it:?}").chars().take(100).collect::<String>());
                                    for (j, c) in cmds.iter().enumerate().take(i + 1) {
                                        let what = match c {
                                            Command::Draw(d) => format!("draw fbp {:#x} tme {} tbp {:#x} n {} kind {:?}", d.state.frame.fbp(), d.state.tme, d.state.tex0.tbp0(), d.vertices.len(), d.kind),
                                            Command::Native { ctx, .. } => format!("native fbp {:#x} {:?}", ctx.frame.fbp(), self.pc_item(c).map(|it| format!("{it:?}").chars().take(70).collect::<String>())),
                                            Command::MemWrite { rect, .. } => format!("memwrite {:#x}", rect.bp),
                                            _ => "other".into(),
                                        };
                                        eprintln!("pc:   {j}: {what}");
                                    }
                                }
                                return Err("3d before the clear");
                            }
                            if let Some(&solid) = fades.get(&i) {
                                self.pc.fade_items.insert(items.len(), solid);
                            }
                            items.push((c.clone(), rt_points.binary_search(&i).is_ok()));
                        }
                        _ => return Err("other item"),
                    }
                }
                _ => {}
            }
        }
        if sor_fast::env::var_os("SOR_PC_LIST").is_some() && self.frame % 60 == 0 {
            for (i, c) in cmds.iter().enumerate() {
                let what = match c {
                    Command::Draw(d) => format!("draw fbp {:#x} hud {} efx {} tme {} abe {} alpha {:#x} test {:#x} n {} kind {:?} fx {:?}", d.state.frame.fbp(), hud.get(i).copied().unwrap_or(false), self.efx.idx.contains(&i), d.state.tme, d.state.abe, d.state.alpha.0, d.state.test.0, d.vertices.len(), d.kind, crate::effects::classify(d)),
                    Command::Native { ctx, .. } => format!("native fbp {:#x} {:?}", ctx.frame.fbp(), self.pc_item(c).map(|it| format!("{:?}", it).chars().take(60).collect::<String>())),
                    Command::MemWrite { rect, .. } => format!("memwrite {:#x}", rect.bp),
                    _ => "other".into(),
                };
                eprintln!("pclist {} {i}: {what}", self.frame);
            }
        }
        match clear {
            Some(c) => Ok((c, items)),
            // Only screen-space draws (3D items before a clear returned
            // above): the slot starts from the last tick's picture.
            None if seedable => Ok((Clear { seed: true, ..Clear::default() }, items)),
            None => Err("no clear"),
        }
    }

    /// A GS draw that is a whole-picture clear: untextured, unblended,
    /// unfogged, one colour, every channel written, depth always passing
    /// (or off), covering the picture from its top-left corner. Its colour
    /// and depth as a [`Clear`].
    pub(crate) fn pc_clear_draw(d: &sor_gs::draw::Draw, l: Layout) -> Option<Clear> {
        let st = &d.state;
        if st.tme || st.abe || st.fge || st.frame.fbmsk() != 0 || d.vertices.len() < 2 {
            return None;
        }
        if st.test.zte() && st.test.ztst() != 1 {
            return None;
        }
        let v0 = d.vertices[0];
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for v in &d.vertices {
            if v.rgba != v0.rgba || v.z != v0.z {
                return None;
            }
            (x0, y0, x1, y1) = (x0.min(v.x), y0.min(v.y), x1.max(v.x), y1.max(v.y));
        }
        if x0 > 0.01 || y0 > 0.01 || x1 + 0.01 < l.size[0] as f32 || y1 + 0.01 < l.size[1] as f32 {
            return None;
        }
        let zbits = match st.zbuf.psm() {
            sor_gs::regs::psm::Z32 => 32.0f64,
            sor_gs::regs::psm::Z24 => 24.0,
            _ => 16.0,
        };
        let max = 2f64.powf(zbits) - 1.0;
        let writes_z = st.test.zte() && !st.zbuf.zmsk();
        Some(Clear {
            colour: [v0.rgba[0] as f32 / 255.0, v0.rgba[1] as f32 / 255.0, v0.rgba[2] as f32 / 255.0, v0.rgba[3] as f32 / 128.0],
            depth: writes_z.then(|| ((v0.z as f64).min(max) / 2f64.powf(zbits)) as f32),
            seed: false,
        })
    }

    /// The layout a whole-screen copy drawn on the GS path makes (a 1:1
    /// sprite from one frame buffer into another at the same place).
    pub(crate) fn pc_gs_copy_layout(d: &sor_gs::draw::Draw) -> Option<Layout> {
        let src = crate::ui_layer::copy_source(d)?;
        let st = &d.state;
        if !st.fst || d.vertices.len() < 2 {
            return None;
        }
        // From the top-left corner on both sides (texels may sit at
        // pixel centres: half a texel), possibly stretched.
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, 0f32, 0f32);
        let (mut s0, mut t0, mut s1, mut t1) = (f32::MAX, f32::MAX, 0f32, 0f32);
        for v in &d.vertices {
            (x0, y0, x1, y1) = (x0.min(v.x), y0.min(v.y), x1.max(v.x), y1.max(v.y));
            (s0, t0, s1, t1) = (s0.min(v.s), t0.min(v.t), s1.max(v.s), t1.max(v.t));
        }
        if x0.abs() > 0.01 || y0.abs() > 0.01 || s0.abs() > 0.75 || t0.abs() > 0.75 {
            return None;
        }
        let (w, h) = (x1.round() as u32, y1.round() as u32);
        let (sw, sh) = ((s1 - s0).round() as u32, (t1 - t0).round() as u32);
        if w < 256 || h < 128 || sw < 256 || sh < 128 {
            return None;
        }
        Some(Layout {
            scene: tkey(src, st.tex0.tbw().max(1)),
            shown: tkey(st.frame.fbp(), st.frame.fbw()),
            shift: [0.0, 0.0],
            size: [sw, sh],
            stretch: [sw as f32 / w as f32, sh as f32 / h as f32],
        })
    }

    /// The display copy: the slot drawn becomes the one shown (if the tick
    /// that drew it was drawn the PC way) and the other is drawn next.
    pub(crate) fn pc_on_copy(&mut self) {
        if self.replay.alpha.is_some() {
            return;
        }
        // A second copy in one tick changes nothing (the slots were
        // swapped by the first).
        if self.pc.tick_copied && !pc_precopy_old() {
            return;
        }
        self.pc.tick_copied = true;
        self.pc.shown = self.pc.prev_active.then_some(self.pc.slot);
        self.pc.slot ^= 1;
        if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() && (100..110).contains(&self.frame) {
            eprintln!("pc: copy at frame {} shown {:?} prev {} active {}", self.frame, self.pc.shown, self.pc.prev_active, self.pc.active);
        }
    }

    /// Around a stretching display copy (`KeptScene::copy`): puts PC
    /// picture `slot` where the copy reads the back buffer (and back).
    /// False when the picture and the back buffer differ in size (the
    /// picture is then shown by `pc_present_begin`, scaled).
    pub(crate) fn pc_copy_swap(&mut self, slot: u32) -> bool {
        let Some(l) = self.pc.layout else { return false };
        let key = PC_KEY + slot;
        // A stretching copy's picture has its own density (`pc_density`):
        // the copy reads each target at its own, so only the width must agree.
        let own = self.pc_density(&l) != self.settings.scale;
        let same = match (self.targets.get(&key), self.targets.get(&l.scene)) {
            (Some(a), Some(b)) if own => a.width == b.width && a.tex.width() == b.tex.width(),
            // Same width and scale; the picture may be shorter (screen
            // height, `pc_ensure`): the copy reads only the lines on screen.
            // Pixel sizes are rounded per target (4K: 224 lines x 9.64 =
            // 2159, 512 x 9.64 = 4936), so the scales agree to within that
            // rounding, not exactly.
            (Some(a), Some(b)) => {
                let cross = |x: &crate::Target, y: &crate::Target| i64::from(x.tex.height()) * i64::from(y.height);
                a.width == b.width && a.tex.width() == b.tex.width() && (cross(a, b) - cross(b, a)).abs() <= i64::from(a.height + b.height) / 2 + 1
            }
            _ => false,
        };
        if !same {
            return false;
        }
        let a = self.targets.remove(&key).expect("checked");
        let b = self.targets.remove(&l.scene).expect("checked");
        self.targets.insert(l.scene, a);
        self.targets.insert(key, b);
        true
    }

    /// Texels per GS pixel of the PC picture for layout `l`: the global
    /// density, or for a stretching display copy the density of the
    /// buffer it is copied to (the copy then reads the picture 1:1).
    pub(crate) fn pc_density(&self, l: &Layout) -> [f32; 2] {
        let s = self.settings.scale;
        if l.stretch == [1.0, 1.0] || pc_stretch_old() {
            return s;
        }
        [0, 1].map(|i| if l.stretch[i] > 0.0 { s[i] / l.stretch[i] } else { s[i] })
    }

    /// The internal scale changes (`rescale`): the picture slots are kept
    /// (taken out here, put back by [`pc_rescaled`]).
    pub(crate) fn pc_take_slots(&mut self) -> Vec<(u32, crate::Target)> {
        let keys: Vec<u32> = self.targets.keys().copied().filter(|&k| k >= PC_KEY).collect();
        keys.into_iter().filter_map(|k| self.targets.remove(&k).map(|t| (k, t))).collect()
    }

    pub(crate) fn pc_rescaled(&mut self, slots: Vec<(u32, crate::Target)>) {
        for (k, t) in slots {
            self.targets.insert(k, t);
        }
        // The displayed buffer the game's stretching copy filled is gone:
        // show the picture itself until the next tick.
        self.pc.copied = false;
    }

    /// At the start of a real tick: decides whether it is drawn the PC way.
    pub(crate) fn pc_begin(&mut self, cmds: &[Command], hud: &[bool], rt_points: &[usize], plan: &crate::wide::Plan, fades: &crate::near_fade::Fades) {
        if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() && (100..110).contains(&self.frame) {
            eprintln!("pc: begin frame {} ({} cmds, {} vsyncs)", self.frame, cmds.len(), cmds.iter().filter(|c| matches!(c, Command::VSync { .. })).count());
            for (i, c) in cmds.iter().enumerate() {
                if let Command::Draw(d) = c {
                    if crate::ui_layer::copy_source(d).is_some() {
                        let v: Vec<_> = d.vertices.iter().map(|v| (v.x, v.y, v.s, v.t)).collect();
                        eprintln!("pc:   {i} copy draw fbp {:#x} from {:?} tbw {} fst {} verts {v:?} layout {:?} displayed {:?}", d.state.frame.fbp(), crate::ui_layer::copy_source(d), d.state.tex0.tbw(), d.state.fst, Self::pc_gs_copy_layout(d), self.ui.displayed);
                    }
                }
            }
        }
        self.pc.prev_active = self.pc.active;
        self.pc.active = false;
        self.pc.items.clear();
        self.pc.clear = None;
        self.pc.copy = None;
        self.pc.frame_copy = None;
        self.pc.copied = false;
        self.pc.tick_copied = false;
        self.pc.seed_pending = false;
        match self.pc_check(cmds, hud, rt_points, Some(plan), fades) {
            Ok((clear, items)) => {
                self.pc.active = true;
                self.pc.seed_pending = clear.seed;
                self.pc.clear = Some(clear);
                self.pc.kept = Some(KeptScene { items: items.clone(), clear, efx_at: self.pc.efx_at.clone(), copy: self.pc.copy.clone(), frame_copy: self.pc.frame_copy.clone(), art: self.pc.art_items.clone(), fades: self.pc.fade_items.clone() });
                self.pc.items = items;
                self.pc.ticks += 1;
            }
            Err(why) => {
                self.pc.kept = None;
                if why != "off" {
                    *self.pc.fallbacks.entry(why).or_default() += 1;
                }
            }
        }
        // For bug reports (`pc_frame_text`): why ticks went the original way.
        if (self.pc.ticks + self.pc.fallbacks.values().sum::<u64>()) % 30 == 0 {
            *PC_TEXT.lock().unwrap_or_else(|e| e.into_inner()) = self.pc_stats();
        }
    }

    /// Makes sure picture slot `slot` and the depth buffer exist at the
    /// layout's size.
    pub(crate) fn pc_ensure(&mut self, slot: u32) -> (u32, u32) {
        let l = self.pc.layout.expect("layout");
        let (w, h) = (l.size[0], l.size[1]);
        // The screen's height: level geometry is clipped to a band around
        // the picture in the shader (stage.wgsl `band`, on for targets
        // under 512 lines), so the rasterizer never clips points far past
        // it (that garbled near-camera floor textures on lavapipe).
        // `SOR_PC_SCREEN_HEIGHT=N` (N > 1): at least N lines (tests).
        //
        // Default since Dec 20: the screen's height. Dec 19 to 20 it was
        // the GS path's 512-line size (`SOR_PC_FULL_HEIGHT=1` or
        // `SOR_PC_SCREEN_HEIGHT=0` = that way), because the picture regrown
        // to that size at `present` came out black on NVIDIA; that black was
        // the native post swap bug (fixed in E: 6194199), and `present` no
        // longer regrows a screen-high picture (`pc_regrow_shown`). At 4K
        // the 512-line size made the picture and every buffer sized from it
        // (ray tracing, post copies, UI layer) 4937 rows for a 2160-row
        // screen: about 1 GB more video memory, and traced rows nobody sees.
        let h = match sor_fast::env::var("SOR_PC_SCREEN_HEIGHT").ok().and_then(|v| v.parse::<u32>().ok()) {
            Some(n) if n > 1 => h.max(n),
            _ if pc_full_height() => h.next_power_of_two().max(512),
            _ => h,
        };
        let key = PC_KEY + slot;
        let frame = self.frame;
        // Texels per GS pixel. A stretching display copy (the cell: 224
        // lines onto 256) gets the picture drawn at the density of the
        // buffer it is copied to, so the copy reads it 1:1: the room is
        // drawn at the screen's full height, not drawn 224 lines tall and
        // stretched (that repeated one screen row in 8 at 4K, 1 in 16 with
        // DLSS Performance). SOR_PC_STRETCH_OLD=1: the global density.
        let scale = self.pc_density(&l);
        let max = self.device.limits().max_texture_dimension_2d;
        let (pw, ph) = (((w as f32 * scale[0]).round() as u32).clamp(1, max), ((h as f32 * scale[1]).round() as u32).clamp(1, max));
        if !self.targets.get(&key).is_some_and(|t| t.width == w && t.height == h) || self.pc.scales.get(&key) != Some(&scale) {
            self.pc.scales.insert(key, scale);
            let tex = self.new_color_px(pw, ph, "pc picture");
            let view = tex.create_view(&Default::default());
            self.targets.insert(
                key,
                Target { tex, view, _fbw: w.div_ceil(64), width: w, height: h, wrote16: false, unclamped: false, dirty: [0, 0, 0, 0], last_used: frame },
            );
        }
        if let Some(t) = self.targets.get_mut(&key) {
            t.last_used = frame;
        }
        if !self.depths.get(&PC_ZKEY).is_some_and(|d| d.width == w && d.height == h && d._tex.width() == pw && d._tex.height() == ph) {
            let tex = self.device.create_texture(&gpu::TextureDescriptor {
                label: Some("pc depth"),
                size: gpu::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: gpu::TextureUsages::RENDER_ATTACHMENT
                    | gpu::TextureUsages::COPY_SRC
                    | gpu::TextureUsages::COPY_DST
                    | gpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = tex.create_view(&Default::default());
            self.depths.insert(PC_ZKEY, Depth { _tex: tex, psm: sor_gs::regs::psm::Z32, view, width: w, height: h, last_used: frame });
        }
        if let Some(d) = self.depths.get_mut(&PC_ZKEY) {
            d.last_used = frame;
        }
        (key, PC_ZKEY)
    }

    /// The slot items draw into now, if an item into `key` goes to the
    /// picture.
    pub(crate) fn pc_target_for(&self, key: u32) -> Option<u32> {
        let l = self.pc.layout?;
        if key != l.scene {
            return None;
        }
        match (self.replay.alpha, self.pc.replay_slot) {
            (Some(_), Some(s)) => Some(s),
            (None, _) if self.pc.active => Some(self.pc_draw_slot()),
            _ => None,
        }
    }

    /// The slot this tick draws into. Before the tick's display copy has
    /// run, that is the slot the copy will make current, not `slot`: that
    /// one holds the last tick's picture, which the copy makes the one
    /// shown. (In the game, draws into the back buffer before the copy
    /// went into the picture about to be shown and blacked it out: the
    /// HUD over black on every game frame. `SOR_PC_PRECOPY_OLD=1`: the old
    /// way.)
    /// Around a draw in [`PcFrame::reads_at`]: puts the picture being
    /// drawn in the back buffer's place (and back again after the draw),
    /// so a copy of the frame made aside reads the PC picture. Returns the
    /// slot swapped, `None` when not this tick or the sizes disagree.
    pub(crate) fn pc_reads_swap(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, i: usize) -> Option<u32> {
        if !self.pc.active || self.replay.alpha.is_some() || !self.pc.reads_at.contains(&i) {
            return None;
        }
        // Before the clear the back buffer still held the last tick's
        // picture: that slot until this tick's display copy.
        let slot = if self.pc.reads_prev.contains(&i) && !self.pc.tick_copied { self.pc.slot } else { self.pc_draw_slot() };
        self.flush(enc, b);
        let ok = self.pc_copy_swap(slot);
        self.pc.reads_swapped = ok;
        if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() {
            let l = self.pc.layout;
            let sz = |k: u32| self.targets.get(&k).map(|t| (t.width, t.height, t.tex.width(), t.tex.height()));
            eprintln!("pc: reads swap draw {i} slot {slot} ok {ok} slot tex {:?} scene tex {:?}", sz(PC_KEY + slot), l.and_then(|l| sz(l.scene)));
        }
        ok.then_some(slot)
    }

    pub(crate) fn pc_draw_slot(&self) -> u32 {
        if self.pc.tick_copied || pc_precopy_old() {
            self.pc.slot
        } else {
            self.pc.slot ^ 1
        }
    }

    /// For `scene_prep`: the picture's (target key, depth key, GS size,
    /// back-buffer shift) when an item drawn at `ctx` into `key` goes to
    /// the picture.
    pub(crate) fn pc_prep(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, key: u32) -> Option<(u32, u32, u32, u32, [f32; 2])> {
        let slot = self.pc_target_for(key)?;
        self.flush(enc, b);
        self.pc_seed(enc);
        let (k, z) = self.pc_ensure(slot);
        let l = self.pc.layout?;
        let (w, h) = { let t = &self.targets[&k]; (t.width, t.height) };
        Some((k, z, w, h, l.shift))
    }

    /// A tick with no clear (`Clear::seed`): copies the last tick's picture
    /// into the slot this tick draws, once, before the first draw into it
    /// (or before the display copy, when nothing is drawn). The depth
    /// buffer is shared by the slots and still holds the last tick's.
    pub(crate) fn pc_seed(&mut self, enc: &mut gpu::CommandEncoder) {
        if !self.pc.seed_pending || self.replay.alpha.is_some() || self.pc.layout.is_none() {
            return;
        }
        self.pc.seed_pending = false;
        let dst = self.pc_draw_slot();
        self.pc_copy_slot(enc, dst ^ 1, dst);
    }

    /// The first tick drawn the original way after PC ticks: the GS
    /// displayed buffer was not drawn in those (`pc_direct_copy`), so the
    /// game's effects that read it (anti-flicker) would see a picture from
    /// before them. It gets the picture shown last.
    pub(crate) fn pc_seed_shown(&mut self, enc: &mut gpu::CommandEncoder) {
        if self.pc.active || !self.pc.prev_active || !pc_direct() || self.replay.alpha.is_some() {
            return;
        }
        let (Some(l), Some(slot)) = (self.pc.layout, self.pc.shown) else { return };
        let key = PC_KEY + slot;
        let made = self.pc.scales.get(&key).copied().unwrap_or(self.settings.scale);
        if made != self.settings.scale {
            return;
        }
        let Some(s) = self.targets.get(&key) else { return };
        // The displayed buffer, and the back buffer: it was not cleared in
        // the PC ticks (`pc_direct_clear`), so a tick that draws without
        // clearing it starts from the last picture, as a PC tick does
        // (`pc_seed`).
        for k in [l.shown, l.scene] {
            let Some(d) = self.targets.get(&k).filter(|d| d.tex.width() == s.tex.width()) else { continue };
            let h = s.tex.height().min(d.tex.height());
            enc.copy_texture_to_texture(s.tex.as_image_copy(), d.tex.as_image_copy(), gpu::Extent3d { width: d.tex.width(), height: h, depth_or_array_layers: 1 });
            self.work[1] += 1;
        }
    }

    /// Copies picture slot `src` into slot `dst` (made if missing); skipped
    /// when `src` is missing or its size differs.
    fn pc_copy_slot(&mut self, enc: &mut gpu::CommandEncoder, src: u32, dst: u32) {
        let (dk, _) = self.pc_ensure(dst);
        let Some(s) = self.targets.get(&(PC_KEY + src)) else { return };
        let d = &self.targets[&dk];
        if (s.tex.width(), s.tex.height()) != (d.tex.width(), d.tex.height()) {
            return;
        }
        fn at(tex: &gpu::Texture) -> gpu::TexelCopyTextureInfo<'_> {
            gpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: gpu::Origin3d::ZERO, aspect: gpu::TextureAspect::All }
        }
        enc.copy_texture_to_texture(at(&s.tex), at(&d.tex), gpu::Extent3d { width: d.tex.width(), height: d.tex.height(), depth_or_array_layers: 1 });
        self.work[1] += 1;
    }

    /// Clears picture slot `slot` (colour and depth).
    fn pc_clear(&mut self, enc: &mut gpu::CommandEncoder, slot: u32, c: Clear) {
        let (k, z) = self.pc_ensure(slot);
        self.fresh_depth.retain(|&d| d != z);
        let t = &self.targets[&k];
        let d = &self.depths[&z];
        let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("pc clear"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: &t.view,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations {
                    load: gpu::LoadOp::Clear(gpu::Color { r: c.colour[0] as f64, g: c.colour[1] as f64, b: c.colour[2] as f64, a: c.colour[3] as f64 }),
                    store: gpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(gpu::RenderPassDepthStencilAttachment {
                view: &d.view,
                depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Clear(c.depth.unwrap_or(0.0)), store: gpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.work[0] += 1;
    }

    /// For `draw_frame_op` in a real tick: the display copy swaps the
    /// slots; the frame clear of the back buffer clears the slot drawn.
    pub(crate) fn pc_frame_op(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, op: &sor_native::items::FrameOp, ctx: &NativeCtx) {
        if self.replay.alpha.is_some() {
            return;
        }
        let Some(l) = self.pc.layout else { return };
        let key = tkey(ctx.frame.fbp(), ctx.frame.fbw());
        match op.kind {
            FrameOpKind::Copy { fbp, fbw, .. } if tkey(fbp, fbw) == l.scene && key == l.shown => {
                // A tick with no clear and nothing drawn before the copy:
                // the slot it makes current must hold the last picture.
                if self.pc.seed_pending {
                    self.flush(enc, b);
                    self.rhi_flush(enc);
                    self.pc_seed(enc);
                }
                self.pc_on_copy()
            }
            FrameOpKind::Clear { .. } if key == l.scene && self.pc.active => {
                self.flush(enc, b);
                self.rhi_flush(enc);
                let c = self.pc.clear.unwrap_or_default();
                let slot = self.pc_draw_slot();
                self.pc_clear(enc, slot, c);
                self.taa_real_depth_drawn();
            }
            _ => {}
        }
    }

    /// The display copy `op` of a picture drawn the PC way, without the GS
    /// buffers: nothing is copied into the GS displayed buffer; `present`
    /// shows the picture's slot itself (`pc_present_begin`). With
    /// anti-aliasing the slot is resolved (TAA, or DLSS/FSR/XeSS into the
    /// upscaler's output) in place. Before, the picture was swapped into
    /// the 512-line back buffer, clamped and copied into the 512-line
    /// displayed buffer. A stretching copy (the cell) keeps the old route.
    /// True when the copy was done.
    pub(crate) fn pc_direct_copy(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, op: &sor_native::items::FrameOp, ctx: &NativeCtx) -> bool {
        let FrameOpKind::Copy { fbp, fbw, src, stretch, .. } = op.kind else { return false };
        if !pc_direct() || stretch.is_some() || self.pc.copy.is_some() {
            return false;
        }
        let Some(l) = self.pc.layout else { return false };
        if tkey(fbp, fbw) != l.scene || tkey(ctx.frame.fbp(), ctx.frame.fbw()) != l.shown {
            return false;
        }
        let replay = self.replay.alpha.is_some();
        let slot = if replay { self.pc.replay_slot } else { self.pc.shown };
        let Some(slot) = slot else { return false };
        let key = PC_KEY + slot;
        if !self.targets.contains_key(&key) {
            return false;
        }
        self.flush(enc, b);
        self.rhi_flush(enc);
        // The HUD layer goes with a whole-buffer copy, as in
        // `draw_frame_op_inner`.
        let r = op.rect;
        let w = ctx.frame.fbw().max(1) * 64;
        let whole = r[0] <= w / 20 && r[2] * 20 >= w * 19 && r[1] <= 8;
        // An in-between redraws the tick's 3D under the HUD the tick shows:
        // the layers stay as they are (moving them here put the next tick's
        // layer, or none, on the picture, and nothing moved them back).
        if whole && !replay && !self.ui.layers.is_empty() {
            if let Some(lay) = self.ui.layers.remove(&l.scene) {
                let size = self.targets.get(&l.shown).or_else(|| self.targets.get(&l.scene)).map(|t| t.tex.size());
                if size.is_none_or(|s| lay.fits(s)) {
                    self.ui.drop_layer(l.shown);
                    self.ui.layers.insert(l.shown, lay);
                } else {
                    self.ui.spare = Some(lay);
                }
            }
        }
        // An in-between's first copy (nothing redrawn yet) has nothing new
        // to resolve.
        if self.taa.active() && pc_aa() && !(replay && !self.taa.replay_drawn) {
            let region = crate::upscale::CopyRegion { dst: l.shown, rect: [r[0], r[1], r[2], r[3]], src: [src[0], src[1]] };
            if let Some(v) = self.taa_resolve(enc, key, Some(region)) {
                let t = &self.targets[&key].tex;
                let (a, d) = (v.texture().size(), t.size());
                if a.width == d.width && a.height == d.height {
                    enc.copy_texture_to_texture(v.texture().as_image_copy(), t.as_image_copy(), d);
                }
            }
        }
        if let Some(t) = self.targets.get_mut(&key) {
            t.last_used = self.frame;
        }
        self.pc.copied = false;
        self.pc.direct_copies += 1;
        self.frame_native.drawn += 1;
        true
    }

    /// The frame clear of the GS back buffer in a tick drawn the PC way:
    /// `pc_frame_op` cleared the picture's slot; the back buffer itself is
    /// not drawn in such a tick, so clearing it (a whole 512-line buffer
    /// and its depth) is skipped. The HUD layer goes as in
    /// `draw_frame_op_inner`. The first tick drawn the original way after
    /// PC ticks gets the last picture there (`pc_seed_shown`).
    pub(crate) fn pc_direct_clear(&mut self, op: &sor_native::items::FrameOp, ctx: &NativeCtx) -> bool {
        if !matches!(op.kind, FrameOpKind::Clear { .. }) || !pc_direct() || !self.pc.active || self.replay.alpha.is_some() {
            return false;
        }
        let Some(l) = self.pc.layout else { return false };
        if tkey(ctx.frame.fbp(), ctx.frame.fbw()) != l.scene {
            return false;
        }
        let r = op.rect;
        let w = ctx.frame.fbw().max(1) * 64;
        if r[0] <= w / 20 && r[2] * 20 >= w * 19 && r[1] <= 8 {
            self.ui.drop_layer(l.scene);
        }
        self.pc.direct_clears += 1;
        true
    }

    /// Before the native display copy `op`: with anti-aliasing on, puts the
    /// PC picture shown next (a tick's, or slot 2 in a frame between ticks)
    /// and its motion vectors in the back buffer's place, so the copy
    /// resolves it (TAA/DLSS/upscalers, `taa_resolve`) into the displayed
    /// buffer, which `present` then shows as it is. Returns the slot to
    /// put back with [`pc_aa_copy_end`].
    pub(crate) fn pc_aa_copy_begin(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, op: &sor_native::items::FrameOp, ctx: &NativeCtx) -> Option<u32> {
        let FrameOpKind::Copy { fbp, fbw, stretch, .. } = op.kind else { return None };
        // A stretching copy (the cell) also stretches the picture itself,
        // point sampled as the game's copy does.
        if !(self.taa.active() && pc_aa()) && stretch.is_none() {
            return None;
        }
        let l = self.pc.layout?;
        if tkey(fbp, fbw) != l.scene || tkey(ctx.frame.fbp(), ctx.frame.fbw()) != l.shown {
            return None;
        }
        let replay = self.replay.alpha.is_some();
        let slot = if replay {
            self.pc.replay_slot?
        } else {
            // `pc_on_copy` (just now) made the slot drawn last tick the one
            // shown, when that tick was drawn the PC way; a stretching copy
            // (the cell) is the GS path's.
            if self.pc.copy.is_some() {
                return None;
            }
            self.pc.shown?
        };
        self.flush(enc, b);
        self.rhi_flush(enc);
        if !self.pc_copy_swap(slot) {
            return None;
        }
        self.taa_motion_swap(PC_KEY + slot, l.scene, replay);
        self.pc.aa_swapped = true;
        if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() && self.frame % 30 == 0 {
            eprintln!("pc aa: frame {} slot {slot} replay {replay} motion keys {:?}", self.frame, self.taa_motion_keys());
        }
        Some(slot)
    }

    /// After the display copy (see [`pc_aa_copy_begin`]).
    pub(crate) fn pc_aa_copy_end(&mut self, enc: &mut gpu::CommandEncoder, b: &mut Batch, slot: Option<u32>) {
        let (Some(slot), Some(l)) = (slot, self.pc.layout) else { return };
        self.flush(enc, b);
        self.rhi_flush(enc);
        self.pc.aa_swapped = false;
        self.pc_copy_swap(slot);
        self.taa_motion_swap(PC_KEY + slot, l.scene, self.replay.alpha.is_some());
        // The displayed buffer holds the resolved picture.
        self.pc.copied = true;
    }

    /// Shows the picture in place of the displayed buffer for `present`
    /// (and, in a frame between ticks, the tick's own HUD layer in place
    /// of the displayed one). Returns what to put back.
    pub(crate) fn pc_present_begin(&mut self, regs: &sor_gs::regs::PrivRegs) -> Option<PcSwap> {
        let l = self.pc.layout?;
        if sor_fast::env::var_os("SOR_PC_DEBUG").is_some() && (100..110).contains(&self.frame) {
            let main = if regs.en(0) { 0 } else { 1 };
            let c = regs.circuit(main);
            eprintln!("pc: present frame {} layout {l:?} shown {:?} replay {:?} circuit fbp {:#x} fbw {} dbx {} dby {} {}x{} active {} prev {}", self.frame, self.pc.shown, self.pc.replay_slot, c.fbp, c.fbw, c.dbx, c.dby, c.width, c.height, self.pc.active, self.pc.prev_active);
        }
        // The game's stretching copy already put the picture on screen.
        if self.pc.copied {
            return None;
        }
        let slot = match self.pc.replay_slot {
            Some(s) => s,
            None => self.pc.shown?,
        };
        let main = if regs.en(0) { 0 } else if regs.en(1) { 1 } else { return None };
        let c = regs.circuit(main);
        let key = PC_KEY + slot;
        let fits = self.targets.get(&key).is_some_and(|t| {
            (c.dbx + c.width) as f32 * l.stretch[0] <= t.width as f32 + 0.5 && (c.dby + c.height) as f32 * l.stretch[1] <= t.height as f32 + 0.5
        });
        if tkey(c.fbp, c.fbw) != l.shown || !fits {
            *self.pc.fallbacks.entry("picture does not cover the display").or_default() += 1;
            return None;
        }
        let pic = self.targets.remove(&key)?;
        // The shown buffer may be missing (all targets dropped by a rescale):
        // the picture stands in alone and goes back after.
        let had_old = match self.targets.insert(l.shown, pic) {
            Some(old) => {
                self.targets.insert(key, old);
                true
            }
            None => false,
        };
        let made = self.pc.scales.get(&key).copied().unwrap_or(self.settings.scale);
        let k = [0, 1].map(|i| l.stretch[i] * made[i] / self.settings.scale[i]);
        if k != [1.0, 1.0] {
            self.pc_present_k = Some((l.shown, k));
        }
        let layer = self.pc.replay_slot.is_some();
        if layer {
            let tick = self.ui.layers.remove(&l.scene);
            let shown = self.ui.layers.remove(&l.shown);
            if let Some(t) = tick {
                self.ui.layers.insert(l.shown, t);
            }
            if let Some(s) = shown {
                self.ui.layers.insert(l.scene, s);
            }
        }
        Some(PcSwap { key, shown: l.shown, scene: l.scene, layer, had_old })
    }

    pub(crate) fn pc_present_end(&mut self, s: Option<PcSwap>) {
        self.pc_present_k = None;
        let Some(s) = s else { return };
        if !s.had_old {
            if let Some(pic) = self.targets.remove(&s.shown) {
                self.targets.insert(s.key, pic);
            }
        } else if let (Some(a), Some(b)) = (self.targets.remove(&s.shown), self.targets.remove(&s.key)) {
            self.targets.insert(s.key, a);
            self.targets.insert(s.shown, b);
        }
        if s.layer {
            let tick = self.ui.layers.remove(&s.shown);
            let shown = self.ui.layers.remove(&s.scene);
            if let Some(t) = tick {
                self.ui.layers.insert(s.scene, t);
            }
            if let Some(x) = shown {
                self.ui.layers.insert(s.shown, x);
            }
        }
    }

    /// For a screen effect that reads the displayed buffer (anti-flicker):
    /// puts the picture shown in its place (when the tick before was drawn
    /// the PC way); call again with the result to put it back.
    pub(crate) fn pc_display_swap(&mut self, back: Option<(u32, u32)>) -> Option<(u32, u32)> {
        if let Some((a, b)) = back {
            // The displayed buffer may not exist (`pc_direct_copy` does not
            // draw it): the picture then went there alone and comes back.
            match (self.targets.remove(&a), self.targets.remove(&b)) {
                (Some(x), Some(y)) => {
                    self.targets.insert(a, y);
                    self.targets.insert(b, x);
                }
                (Some(x), None) => {
                    self.targets.insert(b, x);
                }
                (None, Some(y)) => {
                    self.targets.insert(b, y);
                }
                (None, None) => {}
            }
            return None;
        }
        let l = self.pc.layout?;
        let slot = self.pc.shown?;
        let key = PC_KEY + slot;
        let y = self.targets.remove(&key)?;
        if let Some(x) = self.targets.remove(&l.shown) {
            self.targets.insert(key, x);
        } else if !pc_direct() {
            self.targets.insert(key, y);
            return None;
        }
        self.targets.insert(l.shown, y);
        Some((l.shown, key))
    }

    /// Whether the kept tick can be drawn again the PC way.
    pub(crate) fn pc_can_replay(&self) -> bool {
        self.pc.kept.is_some() && self.pc.layout.is_some() && self.pc_frame()
    }

    /// A frame between ticks the PC way (see the module doc): the kept
    /// tick's 3D items at `alpha` into slot 2, presented with the tick's
    /// HUD layer.
    pub(crate) fn pc_replay(&mut self, alpha: f32, mem: &sor_gs::LocalMemory, regs: &sor_gs::regs::PrivRegs) -> Option<gpu::Texture> {
        let kept = self.pc.kept.take()?;
        self.live_hud.open = false;
        self.replay.alpha = Some(alpha.clamp(0.0, 1.0));
        self.replay.cam_move = None;
        self.replay.blended.clear();
        self.pc.replay_slot = Some(2);
        // The real frame's jitter and motion stay for its own display
        // copy; this frame gets its own DLSS sample (`taa`).
        let taa_saved = self.taa_replay_begin();
        // The next real tick may carry this frame number: its first 3D item
        // must still start a new anti-aliasing frame (`taa_frame_parts`).
        let taa_started = self.taa.started;
        self.scene.motion_replay_begin();
        let mut b = Batch::default();
        let mut enc = self.device.create_command_encoder(&Default::default());
        // The real picture is resolved (DLSS) after this frame redraws the
        // depth buffer: keep its depth.
        if let Some(z) = self.depths.contains_key(&PC_ZKEY).then_some(PC_ZKEY) {
            self.taa_save_real_depth(&mut enc, z);
        }
        // A tick with no clear (`Clear::seed`) is shown as it was drawn: its
        // draws went over the last picture, and drawing them again would
        // draw them twice.
        if kept.clear.seed {
            let tick_slot = self.pc_draw_slot();
            self.pc_copy_slot(&mut enc, tick_slot, 2);
        } else {
            self.pc_clear(&mut enc, 2, kept.clear);
        }
        if sor_fast::env::var_os("SOR_PC_LIST").is_some() && self.pc.replays % 50 == 0 {
            for (c, f) in &kept.items {
                let what = match c {
                    Command::Native { .. } => self.pc_item(c).map(|it| format!("{:?}", it).chars().take(40).collect::<String>()).unwrap_or("missing".into()),
                    Command::Draw(d) => format!("draw n{}", d.vertices.len()),
                    _ => "other".into(),
                };
                eprintln!("pcreplay {} {f} {what}", self.frame);
            }
        }
        let mut efx = kept.efx_at.iter();
        // The effect list at this moment (`live_fx`), asked for at its
        // first draw.
        self.live_fx_begin();
        let mut moved = None;
        self.gmark(&mut enc, "pc clear");
        for (n, (c, rt)) in kept.items.iter().enumerate().filter(|_| !kept.clear.seed) {
            if self.gprof.is_some() {
                let l = self.gprof_label(c);
                self.gmark(&mut enc, l);
            }
            match c {
                Command::Native { ctx, .. } => {
                    self.efx_flush(&mut enc, &mut b, mem);
                    self.draw_native_faded(&mut enc, &mut b, c, kept.fades.get(&n).copied(), mem);
                    if *rt {
                        self.gmark(&mut enc, "3d before rt");
                        self.rt_run(&mut enc, &mut b);
                        self.gmark(&mut enc, "ray tracing");
                        self.gpu_start(&mut enc);
                        self.sky_run(&mut enc, &mut b);
                        self.gmark(&mut enc, "sky");
                        self.world_fx_run(&mut enc, &mut b);
                        self.gmark(&mut enc, "world fx");
                        self.candles_run(&mut enc, &mut b, ctx, mem);
                        self.embers_run(&mut enc, &mut b, ctx, mem);
                        self.atmos_run(&mut enc, &mut b);
                        self.gmark(&mut enc, "atmosphere");
                        self.gpu_start(&mut enc);
                    }
                    if crate::near_fade::ends(&kept.fades, n) {
                        self.near_fade_after(&mut enc, &mut b, ctx, mem);
                    }
                }
                // Effect-list draws (flag set): screen-space already,
                // drawn as they were (`efx.idx` still holds this tick's
                // list); other draws the GS way.
                // A VR eye (`vr`): draws the game projected itself (the
                // effect list's screen-space sparks and slashes, plain GS
                // draws) cannot move to the eye: left out rather than shown
                // where the flat view had them.
                // A split view can place the list itself (`live_fx`).
                Command::Draw(_) if self.vr_drops_gs_draws() => {
                    if *rt && efx.next().is_some() && moved.is_none() {
                        moved = Some(self.live_fx_aside() && self.live_fx_draw(&mut enc, &mut b, mem));
                    }
                }
                Command::Draw(d) if *rt => {
                    if let Some(&i) = efx.next() {
                        let done = match moved {
                            Some(m) => m,
                            None => self.live_fx_draw(&mut enc, &mut b, mem),
                        };
                        moved = Some(done);
                        if !done {
                            self.efx_draw(&mut enc, &mut b, i, d, false, mem);
                        }
                    }
                }
                Command::Draw(d) => {
                    self.efx_flush(&mut enc, &mut b, mem);
                    self.art_now = kept.art.get(&n).cloned();
                    self.draw(&mut enc, &mut b, d, mem);
                    self.art_now = None;
                }
                _ => {}
            }
        }
        self.efx_flush(&mut enc, &mut b, mem);
        self.flush(&mut enc, &mut b);
        self.rhi_flush(&mut enc);
        self.gmark(&mut enc, "pc items end");
        self.gpu_start(&mut enc);
        // The HUD at this moment (`live_hud`), in place of the tick's until
        // the picture is shown. (Split screen: the view that hands the HUD
        // on.)
        let hud_key = self.pc.layout.map(|l| l.scene).filter(|_| !kept.clear.seed && (!self.vr_drops_gs_draws() || self.view_shows_hud()));
        let tick_hud = hud_key.and_then(|k| self.live_hud_replay(&mut enc, &mut b, k, mem));
        // A stretching display copy runs again from this picture (the
        // displayed buffer and HUD layers are put back after presenting).
        let tick_copied = self.pc.copied;
        let mut undo = None;
        // With anti-aliasing, the tick's native display copy runs again and
        // resolves this picture (`pc_aa_copy_begin`); the displayed buffer
        // and HUD layers are put back after presenting.
        let stretching = self.pc.layout.is_some_and(|l| l.stretch != [1.0, 1.0]);
        if let (None, Some(Command::Native { frame, anchor, ctx }), Some(l), true) = (&kept.copy, &kept.frame_copy, self.pc.layout, (self.taa.active() && pc_aa()) || stretching) {
            // A direct copy (`pc_direct_copy`) leaves the displayed buffer
            // alone: nothing to keep.
            let saved = if pc_direct() && !stretching { None } else { self.save_target(l.shown) };
            let layers = self.ui.assignment();
            self.pc.copied = false;
            self.draw_native(&mut enc, &mut b, *frame, *anchor, ctx, mem);
            self.flush(&mut enc, &mut b);
            self.rhi_flush(&mut enc);
            if self.pc.copied {
                undo = Some((l.shown, saved, layers));
            } else if let Some(t) = saved {
                self.restore_target(l.shown, &t);
                self.ui.reassign(&layers);
            }
        }
        if let (Some(cd), Some(l)) = (&kept.copy, self.pc.layout) {
            if self.pc_copy_swap(2) {
                let saved = self.save_target(l.shown);
                let layers = self.ui.assignment();
                self.draw(&mut enc, &mut b, cd, mem);
                self.flush(&mut enc, &mut b);
                self.pc_copy_swap(2);
                undo = Some((l.shown, saved, layers));
            }
        }
        self.submit(enc, &mut b);
        self.pc.copied = undo.is_some();
        let copied = tick_copied;
        self.pc_slot_report("replay-drawn");
        let pic = self.present(regs, mem);
        self.pc.copied = copied;
        if let Some((key, saved, layers)) = undo {
            if let Some(t) = saved {
                self.restore_target(key, &t);
                self.replay.saved = Some(t);
            }
            self.ui.reassign(&layers);
        }
        if let Some(k) = hud_key {
            self.live_hud_end(k, tick_hud);
        }
        self.scene.motion_replay_end();
        self.taa_replay_end(taa_saved);
        self.taa.started = taa_started;
        self.pc.replay_slot = None;
        self.replay.alpha = None;
        self.pc.replays += 1;
        self.replay.replays += 1;
        self.pc.kept = Some(kept);
        pic
    }

    /// The stats line's part.
    pub(crate) fn pc_stats(&self) -> String {
        let fb: Vec<String> = self.pc.fallbacks.iter().map(|(k, n)| format!("{k} {n}")).collect();
        format!(
            "pc frame: {} ticks, {} between, original: {}; gs-path draws in pc ticks {}; direct display copies {}, back-buffer clears skipped {}\n{}",
            self.pc.ticks,
            self.pc.replays,
            if fb.is_empty() { "-".into() } else { fb.join(", ") },
            self.pc.gs_draws,
            self.pc.direct_copies,
            self.pc.direct_clears,
            self.buffer_census()
        )
    }

    /// Audit item 8: the colour and depth buffers used in the last second,
    /// by shape. PS2-shaped: named by a GS memory address (not the PC
    /// picture or its depth) and taller than the picture (the GS path's
    /// 512-line buffers). `SOR_TARGET_WHY=1` names what asks for them.
    pub(crate) fn buffer_census(&self) -> String {
        let recent = |last: u64| last + 60 >= self.frame;
        let screen_h = self.pc.layout.map_or(448, |l| l.size[1]);
        let [sx, sy] = self.settings.scale;
        let mut pc = 0;
        let mut ps2 = Vec::new();
        for (&k, t) in &self.targets {
            if !recent(t.last_used) {
                continue;
            }
            if k >= PC_KEY {
                pc += 1;
            } else if t.height > screen_h {
                ps2.push(format!("colour {:#x}/{} {}x{}", k & 0xffff, k >> 16, t.width, t.height));
            } else {
                pc += 1;
            }
        }
        for (&k, d) in &self.depths {
            if !recent(d.last_used) {
                continue;
            }
            if k == PC_ZKEY || d.height <= screen_h {
                pc += 1;
            } else {
                ps2.push(format!("depth {:#x}/{} {}x{}", k & 0xffff, k >> 16, d.width, d.height));
            }
        }
        ps2.sort();
        // The picture's own pixels (one per screen pixel at 100% scale);
        // the GS units it is drawn in map onto them by `sx` x `sy`.
        let pic = self.pc.layout.map(|l| self.px(l.size[0], l.size[1]));
        format!(
            "buffers: {} screen-shaped, {} PS2-shaped{}; picture {} ({sx:.2} x {sy:.2} px per GS unit)",
            pc,
            ps2.len(),
            if ps2.is_empty() { String::new() } else { format!(" ({})", ps2.join(", ")) },
            pic.map_or("-".into(), |(w, h)| format!("{w}x{h} px"))
        )
    }
}

static PC_TEXT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// The PC renderer's tick counts and the reasons ticks were drawn the
/// original way, for bug reports. Empty before the first ticks.
pub fn pc_frame_text() -> String {
    PC_TEXT.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// What `pc_present_begin` swapped.
pub(crate) struct PcSwap {
    key: u32,
    shown: u32,
    scene: u32,
    layer: bool,
    had_old: bool,
}

impl Renderer {
    /// `SOR_PRESENT_DEBUG=1` (frames `present_debug` picks): where the PC
    /// picture slots are blank or NaN, for `at`. Per slot: on-screen rows
    /// NaN/inf, black (rgb 0 and alpha 0) and lit fractions, then the
    /// rows below. Reads back on the CPU (slow; debug only).
    pub(crate) fn pc_slot_report(&mut self, at: &str) {
        if !crate::present_debug(self.frame) {
            return;
        }
        // At most 4 reports of one label per frame (in-betweens repeat).
        let n = self.pc.dbg_count.entry((self.frame, at.to_string())).or_default();
        *n += 1;
        if *n > 4 {
            return;
        }
        if self.pc.dbg_count.len() > 64 {
            let f = self.frame;
            self.pc.dbg_count.retain(|k, _| k.0 == f);
        }
        let Some(l) = self.pc.layout else { return };
        let mut parts = Vec::new();
        for i in 0..3u32 {
            let Some(t) = self.targets.get(&(PC_KEY + i)) else {
                parts.push(format!("{i}:none"));
                continue;
            };
            let rows = ((l.size[1] as f32 * t.tex.height() as f32 / t.height.max(1) as f32).round() as u32).min(t.tex.height());
            let (w, h, fmt) = (t.tex.width(), t.tex.height(), t.tex.format());
            let raw = self.read_raw(&t.tex);
            let bpp = if fmt == gpu::TextureFormat::Rgba16Float { 8 } else { 4 };
            let row = (w * bpp).div_ceil(256) * 256;
            let mut c = [[0u64; 4]; 2];
            for y in 0..h {
                let r = (y >= rows) as usize;
                let line = &raw[(y * row) as usize..(y * row + w * bpp) as usize];
                for px in line.chunks_exact(bpp as usize) {
                    let v: [f32; 4] = if bpp == 8 {
                        std::array::from_fn(|k| crate::f16_to_f32_pub(u16::from_le_bytes([px[k * 2], px[k * 2 + 1]])))
                    } else {
                        std::array::from_fn(|k| px[k] as f32 / 255.0)
                    };
                    c[r][3] += 1;
                    if v.iter().any(|x| !x.is_finite()) {
                        c[r][0] += 1;
                    } else if v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0 && v[3] == 0.0 {
                        c[r][1] += 1;
                    } else if v[0] > 0.0 || v[1] > 0.0 || v[2] > 0.0 {
                        c[r][2] += 1;
                    }
                }
            }
            let f = |x: u64, n: u64| x as f32 / n.max(1) as f32;
            parts.push(format!(
                "{i}:{w}x{h} rows {rows} top nan {:.3} zero {:.3} lit {:.3} | below nan {:.3} zero {:.3} lit {:.3}",
                f(c[0][0], c[0][3]), f(c[0][1], c[0][3]), f(c[0][2], c[0][3]),
                f(c[1][0], c[1][3]), f(c[1][1], c[1][3]), f(c[1][2], c[1][3])
            ));
        }
        eprintln!(
            "pc-slots frame {} at {at} replay {:?} slot {} shown {:?} active {} | {}",
            self.frame, self.replay.alpha, self.pc.slot, self.pc.shown, self.pc.active, parts.join(" || ")
        );
    }
}

fn pc_precopy_old() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_PC_PRECOPY_OLD").is_ok_and(|v| v == "1"))
}

impl Renderer {
    /// `SOR_PRESENT_DEBUG=1` + `SOR_PC_TRACE=1`: lit fraction of a 32x32
    /// patch in the middle of each tick slot's on-screen area (rgb > 0,
    /// finite), read back now (the caller submitted first).
    pub(crate) fn pc_probe(&self) -> [f32; 2] {
        let mut out = [-1.0f32; 2];
        let Some(l) = self.pc.layout else { return out };
        for i in 0..2u32 {
            let Some(t) = self.targets.get(&(PC_KEY + i)) else { continue };
            let rows = ((l.size[1] as f32 * t.tex.height() as f32 / t.height.max(1) as f32) as u32).min(t.tex.height());
            let (x, y) = ((t.tex.width() / 2).saturating_sub(16), (rows / 2).saturating_sub(16));
            let half = t.tex.format() == gpu::TextureFormat::Rgba16Float;
            let bpp = if half { 8 } else { 4 };
            let buf = self.device.create_buffer(&gpu::BufferDescriptor { label: Some("pc probe"), size: 256 * 32, usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            let mut enc = self.device.create_command_encoder(&Default::default());
            let mut src = t.tex.as_image_copy();
            src.origin = gpu::Origin3d { x, y, z: 0 };
            enc.copy_texture_to_buffer(src, gpu::TexelCopyBufferInfo { buffer: &buf, layout: gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: Some(32) } }, gpu::Extent3d { width: 32, height: 32, depth_or_array_layers: 1 });
            self.queue.submit([enc.finish()]);
            buf.slice(..).map_async(gpu::MapMode::Read, |_| {});
            let _ = self.device.poll(gpu::PollType::wait_indefinitely());
            let Ok(d) = buf.get_mapped_range(..) else { continue };
            let mut lit = 0;
            for r in 0..32usize {
                for px in d[r * 256..r * 256 + 32 * bpp].chunks_exact(bpp) {
                    let v: [f32; 3] = if half {
                        std::array::from_fn(|k| crate::f16_to_f32_pub(u16::from_le_bytes([px[k * 2], px[k * 2 + 1]])))
                    } else {
                        std::array::from_fn(|k| px[k] as f32)
                    };
                    if v.iter().all(|x| x.is_finite()) && v.iter().any(|&x| x > 0.0) {
                        lit += 1;
                    }
                }
            }
            out[i as usize] = lit as f32 / 1024.0;
        }
        out
    }
}

pub(crate) fn pc_trace_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_PC_TRACE").is_ok_and(|v| v == "1"))
}

/// `SOR_PC_FULL_HEIGHT=1` (or the older `SOR_PC_SCREEN_HEIGHT=0`): PC
/// pictures at the GS path's 512-line size (Dec 19 to Dec 20 default).
/// `SOR_PC_STRETCH_OLD=1`: a stretching display copy's picture drawn at
/// the global density and stretched by the copy (before Dec 21).
pub(crate) fn pc_stretch_old() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_PC_STRETCH_OLD").is_ok_and(|v| v == "1"))
}

pub(crate) fn pc_full_height() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("SOR_PC_FULL_HEIGHT").is_ok_and(|v| v == "1")
            || sor_fast::env::var("SOR_PC_SCREEN_HEIGHT").is_ok_and(|v| v.trim() == "0")
    })
}
