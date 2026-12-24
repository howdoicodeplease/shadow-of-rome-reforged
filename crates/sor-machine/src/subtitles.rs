//! Subtitle size and background (F1 > Game > Subtitle size / Subtitle
//! background).
//!
//! Every subtitle the game shows, in movies and in cutscenes, is text of
//! `classMESSAGE` drawn without a message window: `classMESSAGE::disp`
//! (0x215880) walks the laid-out characters (`FONT_PRIM_INFO`, 0x18 bytes
//! each) and builds one sprite per character with `disp_char_sub`
//! (0x215120), whose `flag` argument carries the character's scale in
//! eighths (x in bits 0-3, y in bits 4-7). Dialogue in a message window
//! (`mStatus` bit 2) is left alone: its frame is a fixed picture the text
//! has to fit.
//!
//! Size: for a windowless message the hook works out the text's box
//! before `disp` runs, then scales each character sprite (its scale
//! nibbles) and moves it away from the box's anchor by the same factor:
//! the bottom middle for text in the lower half of the screen, the top
//! middle otherwise, so subtitles grow upwards from where they were.
//! Text that would leave the screen is scaled less.
//!
//! Background: after `disp`, one translucent black tile (`TILE_WH`, the
//! primitive the game's own fades and letterbox use) is entered in the
//! same ordering table level. The table is a last-in-first-out list, so
//! it is drawn before the characters, under them, and it fades with the
//! text.
//!
//! Both only change the draw packets; nothing the game logic reads. At
//! the defaults (100%, no background) the hooks do nothing.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use crate::hooks::{Call, CallHook, HookCx};
use sor_sim::guest::Guest;

/// `classMESSAGE::disp(this)`.
pub const DISP: u32 = 0x215880;
/// `classMESSAGE::disp_char_sub(this, prim, tex, flag, alpha, u, v, w, h, x, y, z)`.
pub const CHAR: u32 = 0x215120;
/// `classMESSAGE::button_disp(this, x, y, z, pad, ..)`.
pub const BUTTON: u32 = 0x216150;
/// `classMESSAGE::move(this)`, once a frame (test: `SOR_SUBS_FORCE`).
const MOVE: u32 = 0x218dd0;

const PRIM_ALLOC: u32 = 0x001e_8f00;
const PRIM_WORK: u32 = 0x004e_a140;
const PRIM_ENTRY: u32 = 0x0013_78e0;
const DRAW_LIST: u32 = 0x004f_0800;
/// The ordering-table level message characters go to.
const LEVEL: u64 = 4;

// classMESSAGE members.
const M_FONT: u32 = 0x4c60;
const M_DATA: u32 = 0x4c64;
const M_ALPHA: u32 = 0x4f00;
const M_STATUS: u32 = 0x4f02;
const M_FONT_NUM: u32 = 0x4f14;
const M_WIN_OFS_X: u32 = 0x4f4e;
const M_WIN_OFS_Y: u32 = 0x4f50;
/// How far button icons are moved off the word after them (message units).
const ICON_GAP: u16 = 3;
/// `mStatus` bit: the message has a window.
const STATUS_WINDOW: u8 = 4;

/// Screen in the game's message coordinates (PAL): x 0..512, y 0..512
/// (y in half lines: the frame is 256 lines).
const SCREEN_W: i32 = 512;
const SCREEN_H: i32 = 512;
/// Room two lines of subtitles take (message units).
const TWO_LINES: i32 = 44;
/// Margin text keeps from the screen's edges when it grows.
const MARGIN: i32 = 16;

/// Background choices: none, light, dark, solid (PS2 alpha, 0x80 = 1).
pub const BACKGROUND_ALPHA: [u32; 4] = [0, 0x48, 0x68, 0x80];

/// Size in percent (100 = the game's) and background (index into
/// [`BACKGROUND_ALPHA`]), set by the host.
#[derive(Clone)]
pub struct Handle(Arc<AtomicU32>);

impl Default for Handle {
    fn default() -> Self {
        Handle(Arc::new(AtomicU32::new(100)))
    }
}

impl Handle {
    pub fn set(&self, percent: u32, background: u8) {
        let p = percent.clamp(50, 200);
        self.0
            .store(p | (u32::from(background.min(3)) << 16), Ordering::Relaxed);
    }
    pub fn get(&self) -> (u32, u8) {
        let v = self.0.load(Ordering::Relaxed);
        (v & 0xffff, (v >> 16) as u8)
    }
    fn active(&self) -> bool {
        self.get() != (100, 0)
    }
}

/// The game's handle (the settings set it every frame).
pub fn global() -> &'static Handle {
    static H: std::sync::OnceLock<Handle> = std::sync::OnceLock::new();
    H.get_or_init(Handle::default)
}

/// Installs the hooks; the host changes the settings through `shared`.
pub fn install(m: &mut crate::Machine, shared: Handle) {
    let set = m
        .hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(Subtitles {
        shared,
        cur: None,
        moves: 0,
    }));
}

/// The message being drawn: how its characters move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    /// Anchor the text grows away from.
    pub ax: f32,
    pub ay: f32,
    /// Scale factor (1 = as the game).
    pub s: f32,
    /// Text box before scaling: x0, y0, x1, y1.
    pub bbox: [i32; 4],
    /// Lowest character z.
    pub z: u32,
}

impl Plan {
    /// The plan for a text box `bbox` at `percent` size.
    ///
    /// Text types in a character at a time, so the box grows while the
    /// line is written; the anchor must not move with it. Text grows from
    /// the middle of the screen sideways and from its top line down: the
    /// left edge (centred and left-aligned lines both have theirs from the
    /// first character) and the top are known at once. The size is capped
    /// so a line as far from the middle as this one's farthest edge, and
    /// two lines of text, stay on screen.
    pub fn new(bbox: [i32; 4], percent: u32, z: u32) -> Plan {
        let [x0, y0, x1, y1] = bbox;
        let mid = SCREEN_W / 2;
        let half = (mid - x0).max(x1 - mid).max(8) as f32;
        let h = ((y1 - y0).max(TWO_LINES)) as f32;
        let mut s = percent as f32 / 100.0;
        s = s
            .min((mid - MARGIN) as f32 / half)
            .min((SCREEN_H - MARGIN - y0) as f32 / h);
        s = s.max(percent.min(100) as f32 / 100.0);
        Plan {
            ax: mid as f32,
            ay: y0 as f32,
            s,
            bbox,
            z,
        }
    }

    /// Where a point of the original layout goes.
    pub fn map(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.ax + (x - self.ax) * self.s,
            self.ay + (y - self.ay) * self.s,
        )
    }

    /// The scaled text box.
    pub fn scaled_box(&self) -> [f32; 4] {
        let [x0, y0, x1, y1] = self.bbox;
        let (a, b) = self.map(x0 as f32, y0 as f32);
        let (c, d) = self.map(x1 as f32, y1 as f32);
        [a, b, c, d]
    }
}

/// A scale nibble (eighths) times `s`, kept 1..15.
pub fn scale_nibble(n: u32, s: f32) -> u32 {
    if n == 0 {
        return 0;
    }
    ((n as f32 * s).round() as u32).clamp(1, 15)
}

/// `flag` with both scale nibbles times `s`.
pub fn scale_flag(flag: u32, s: f32) -> u32 {
    let nx = scale_nibble(flag & 0xf, s);
    let ny = scale_nibble((flag >> 4) & 0xf, s);
    (flag & !0xff) | nx | (ny << 4)
}

/// `SOR_SUBS_TRACE=1`: prints every message `disp` (tests).
fn trace() -> bool {
    static T: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *T.get_or_init(|| std::env::var_os("SOR_SUBS_TRACE").is_some())
}

struct Subtitles {
    shared: Handle,
    /// Set while a windowless message's `disp` runs.
    cur: Option<Plan>,
    /// `classMESSAGE::move` calls seen (test forcing).
    moves: u32,
}

/// `SOR_SUBS_FORCE=CALL:MSG[:TYPE]` (tests): at that `classMESSAGE::move`
/// call, clears the message and shows message MSG the way movies show
/// subtitles (`set(this, MSG, 255, 0)`), so a scene without a cutscene
/// shows a windowless line.
fn force() -> Option<(u32, u32, u32)> {
    static F: std::sync::OnceLock<Option<(u32, u32, u32)>> = std::sync::OnceLock::new();
    *F.get_or_init(|| {
        let v = std::env::var("SOR_SUBS_FORCE").ok()?;
        let n: Vec<u32> = v.split(':').filter_map(|x| x.trim().parse().ok()).collect();
        Some((*n.first()?, *n.get(1)?, n.get(2).copied().unwrap_or(255)))
    })
}

/// The box around a message's characters (message coordinates), and the
/// lowest character z; `None` with no character.
fn text_box(g: &mut dyn Guest, this: u32) -> Option<([i32; 4], u32)> {
    let n = g.read_u16(this + M_FONT_NUM) as i16 as i32;
    if n <= 0 || n > 4096 {
        return None;
    }
    let wx = g.read_u16(this + M_WIN_OFS_X) as i16 as i32;
    let wy = g.read_u16(this + M_WIN_OFS_Y) as i16 as i32;
    let mut p = g.read_u32(this + M_FONT);
    let mut b = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    let mut z = u32::MAX;
    for _ in 0..n {
        let size = g.read_u8(p + 5);
        if size & 0x80 == 0 {
            let attr = g.read_u32(p);
            let list = g.read_u8(p + 6) as u32;
            let ti = this + M_DATA + list * 0x34 + 0x10;
            let pitch = g.read_u16(ti + 0x10) as i16 as i32;
            let height = g.read_u16(ti + 0x12) as i32;
            let w0 = pitch * (size & 15) as i32;
            let sw = (w0 * (attr & 0xf) as i32) >> 3;
            let sh = (height * ((attr >> 4) & 0xf) as i32) >> 3;
            let x = (g.read_u16(p + 0x14) as i32 + wx + g.read_u16(p + 0xc) as i32) & 0xffff;
            let y = (g.read_u16(p + 0x16) as i32 + wy + g.read_u16(p + 0xe) as i32) & 0xffff;
            let (x, y) = (x as i16 as i32, y as i16 as i32);
            if sw > 0 && sh > 0 {
                b = [b[0].min(x), b[1].min(y), b[2].max(x + sw), b[3].max(y + sh)];
                z = z.min(g.read_u32(p + 0x10));
            }
        }
        p = p.wrapping_add(0x18);
    }
    (b[0] < b[2]).then_some((b, z))
}

/// Enters a translucent black tile over `r` (message coordinates).
fn background(g: &mut dyn Guest, r: [f32; 4], alpha: u32, z: u32) {
    if alpha == 0 {
        return;
    }
    let (pad_x, pad_y) = (10.0, 6.0);
    let x0 = (r[0] - pad_x).max(0.0).round() as u32;
    let y0 = (r[1] - pad_y).max(0.0).round() as u32;
    let x1 = (r[2] + pad_x).min(SCREEN_W as f32).round() as u32;
    let y1 = (r[3] + pad_y).min(SCREEN_H as f32).round() as u32;
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let p = g.call(PRIM_ALLOC, &[PRIM_WORK as u64, 32], &[]).0 as u32;
    if p == 0 {
        return;
    }
    let a = alpha.min(0x80);
    // TILE_WH: tag, attribute (as the game's fades), colour, fix alpha,
    // corner (12.4 x, y in eighths, both offset to the drawing area), z,
    // then width and height (12.4).
    g.write_u32(p, 0x8000_0000);
    g.write_u32(p + 4, 0x1818_0246 | 0x32000);
    g.write_u32(p + 8, a << 24);
    g.write_u8(p + 0xf, a as u8);
    let xy = ((x0 << 4) + 0x7000) & 0xffff | ((((y0 << 3) + 0x7900) & 0xffff) << 16);
    g.write_u32(p + 0x10, xy);
    g.write_u32(p + 0x14, z);
    g.write_u32(
        p + 0x18,
        (((x1 - x0) << 4) & 0xffff) | ((((y1 - y0) << 4) & 0xffff) << 16),
    );
    g.call(PRIM_ENTRY, &[DRAW_LIST as u64, p as u64, LEVEL], &[]);
}

impl CallHook for Subtitles {
    fn name(&self) -> &str {
        "subtitles"
    }

    fn addrs(&self) -> Vec<u32> {
        let mut v = vec![DISP, CHAR, BUTTON];
        if force().is_some() {
            v.push(MOVE);
        }
        v
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        match call.addr {
            MOVE => {
                self.moves += 1;
                if let Some((at, msg, kind)) = force() {
                    if self.moves == at {
                        let this = call.int.first().copied().unwrap_or(0);
                        let g = cx.guest();
                        // `SOR_SUBS_FILE=PATH`: a message file (`MSG1`) in
                        // place of the list, over the one loaded.
                        if let Some(d) = std::env::var_os("SOR_SUBS_FILE").and_then(|p| std::fs::read(p).ok()) {
                            let list = g.read_u32(this as u32 + M_DATA + kind * 0x34 + 4);
                            let at = g.read_u32(list).wrapping_sub(0x40);
                            for (k, b) in d.iter().enumerate() {
                                g.write_u8(at + k as u32, *b);
                            }
                            g.call(crate::pctext::SET_DATA, &[this, u64::from(at), d.len() as u64, u64::from(kind)], &[]);
                        }
                        g.call(0x218eb0, &[this], &[]);
                        // No window (mWindow_flag bit 2), as subtitles;
                        // `SOR_SUBS_WINDOW=1`: in the message window.
                        let wf = g.read_u8(this as u32 + 0x4f01);
                        let window = std::env::var_os("SOR_SUBS_WINDOW").is_some();
                        g.write_u8(this as u32 + 0x4f01, if window { wf | 4 } else { wf & !4 });
                        g.call(0x218760, &[this, msg as u64, kind as u64, 0], &[]);
                        eprintln!("SUBS forced message {msg} type {kind} at move {at}");
                    }
                }
            }
            DISP => {
                self.cur = None;
                if !self.shared.active() {
                    return;
                }
                let this = call.int.first().copied().unwrap_or(0) as u32;
                let g = cx.guest();
                let window = this == 0 || g.read_u8(this + M_STATUS) & STATUS_WINDOW != 0;
                if trace() {
                    let r = |g: &mut dyn Guest, o: u32| g.read_u16(this + o) as i16;
                    let pos = [
                        r(g, 0x4f3c),
                        r(g, 0x4f3e),
                        r(g, 0x4f40),
                        r(g, 0x4f42),
                        r(g, 0x4f1e),
                        r(g, 0x4f48),
                    ];
                    eprintln!(
                        "SUBS disp {this:#x} window={window} box={:?} pos={pos:?}",
                        text_box(g, this)
                    );
                }
                if window {
                    return;
                }
                if let Some((bbox, z)) = text_box(g, this) {
                    self.cur = Some(Plan::new(bbox, self.shared.get().0, z));
                }
            }
            CHAR => {
                let Some(p) = self.cur else { return };
                if call.caller != DISP || call.int.len() < 12 || p.s == 1.0 {
                    return;
                }
                let flag = call.int[3] as u32;
                call.int[3] = scale_flag(flag, p.s) as u64;
                let x = call.int[9] as u16 as i16 as f32;
                let y = call.int[10] as u16 as i16 as f32;
                let (nx, ny) = p.map(x, y);
                call.int[9] = (nx.round() as i32 as u16) as u64;
                call.int[10] = (ny.round() as i32 as u16) as u64;
            }
            BUTTON => {
                // The game's text follows its round icon with no space; a
                // key's picture fills the icon's whole width, so all are
                // moved off the word a little.
                if call.caller == DISP && call.int.len() >= 3 && crate::pcterms::in_use() {
                    call.int[1] = u64::from((call.int[1] as u16).wrapping_sub(ICON_GAP));
                }
                let Some(p) = self.cur else { return };
                if call.caller != DISP || call.int.len() < 3 || p.s == 1.0 {
                    return;
                }
                let x = call.int[1] as u16 as i16 as f32;
                let y = call.int[2] as u16 as i16 as f32;
                let (nx, ny) = p.map(x, y);
                call.int[1] = (nx.round() as i32 as u16) as u64;
                call.int[2] = (ny.round() as i32 as u16) as u64;
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr != DISP {
            return;
        }
        let Some(p) = self.cur.take() else { return };
        let bg = self.shared.get().1;
        let base = BACKGROUND_ALPHA[bg.min(3) as usize];
        if base == 0 {
            return;
        }
        let this = call.int.first().copied().unwrap_or(0) as u32;
        let g = cx.guest();
        // Fades with the text (mAlpha, 0x80 = fully shown).
        let fade = g.read_u8(this + M_ALPHA) as u32;
        let alpha = base * fade.min(0x80) / 0x80;
        background(g, p.scaled_box(), alpha, p.z.saturating_sub(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_scale_in_eighths() {
        assert_eq!(scale_flag(0x1234_5688, 1.5), 0x1234_56cc);
        assert_eq!(scale_flag(0x88, 1.0), 0x88);
        assert_eq!(scale_flag(0x88, 2.0), 0xff);
        assert_eq!(scale_flag(0x80, 1.5), 0xc0);
    }

    #[test]
    fn text_grows_from_the_middle_and_its_top() {
        let p = Plan::new([156, 380, 356, 420], 150, 0xffff00);
        assert_eq!(p.s, 1.5);
        let b = p.scaled_box();
        assert_eq!((b[0], b[1], b[2], b[3]), (106.0, 380.0, 406.0, 440.0));
    }

    #[test]
    fn typing_does_not_move_the_anchor() {
        // A left-aligned line being typed: the first characters stay put.
        let a = Plan::new([48, 346, 90, 366], 150, 0);
        let b = Plan::new([48, 346, 300, 366], 150, 0);
        assert_eq!((a.s, a.ax, a.ay), (b.s, b.ax, b.ay));
        assert_eq!(a.map(48.0, 346.0), b.map(48.0, 346.0));
    }

    #[test]
    fn wide_text_stays_on_screen() {
        let p = Plan::new([20, 400, 492, 420], 175, 0);
        let b = p.scaled_box();
        assert!(
            b[0] >= MARGIN as f32 - 0.5 && b[2] <= (SCREEN_W - MARGIN) as f32 + 0.5,
            "{b:?}"
        );
        assert!(p.s >= 1.0);
        let q = Plan::new([200, 470, 300, 490], 175, 0);
        assert!(
            q.scaled_box()[3] <= (SCREEN_H - MARGIN) as f32 + 0.5,
            "{:?}",
            q.scaled_box()
        );
    }

    #[test]
    fn defaults_do_nothing() {
        let h = Handle::default();
        assert!(!h.active());
        h.set(150, 0);
        assert!(h.active());
        h.set(100, 2);
        assert_eq!(h.get(), (100, 2));
    }
}
