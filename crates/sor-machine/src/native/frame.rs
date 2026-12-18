//! The two whole-frame GS sprites the game draws each frame, as native
//! items (`Item::Frame`), so no frame needs the GS draw path for them:
//!
//! - the display copy: `classSYSTEM::draw_to_disp` (0x1e79d0) builds a GIF
//!   packet at `0x4f5c00 + m0a * 0x280` (one of two) that copies frame
//!   buffer 0 into the display buffer (FBP 0x38) with alpha masked, then
//!   puts the drawing environment back, and starts it on DMA channel 2;
//! - the frame clear: a fixed VIF1 `DIRECT` packet at 0x4ec860 / 0x4ec960
//!   (one per buffer, built once by the libgraph double-buffer setup) that
//!   fills frame buffer 0 and its depth buffer with zero, sent right after.
//!
//! Both items are built when `draw_to_disp` returns; the clear claims both
//! of its packets (one is sent per frame). Only the sprite becomes native:
//! the packets still go through the GS with drawing off, so the registers
//! they set are what the game expects. A packet that does not look exactly
//! as expected stays on the GS path.

use std::ops::Range;

use sor_native::items::{FrameOp, FrameOpKind};
use sor_native::Item;
use sor_sim::guest::Guest;

use super::{fx, Built, Seen};

/// `classSYSTEM::draw_to_disp`.
pub const DRAW_TO_DISP: u32 = 0x1e79d0;
/// Its packets, `0x280` bytes each, by `classSYSTEM::m0a`.
const DISP_PKT: u32 = 0x4f5c00;
/// The clear packets (DMA tag addresses).
const CLEAR_PKTS: [u32; 2] = [0x4ec860, 0x4ec960];

/// GS registers by A+D address.
const PRIM: u8 = 0x00;
const RGBAQ: u8 = 0x01;
const UV: u8 = 0x03;
const XYZ2: u8 = 0x05;
const TEX0_1: u8 = 0x06;
const TEX1_1: u8 = 0x14;
const XYZ3: u8 = 0x0d;
const XYOFFSET_1: u8 = 0x18;
const FRAME_1: u8 = 0x4c;

/// What one A+D list draws: the register state when its one sprite is
/// kicked (the first `XYZ2` after an `XYZ3`).
#[derive(Default, Debug)]
struct Sprite {
    prim: u64,
    rgbaq: u64,
    tex0: u64,
    tex1: Option<u64>,
    frame: Option<u64>,
    xyoffset: Option<u64>,
    uv: [u64; 2],
    xyz: [u64; 2],
    kicked: bool,
    /// Every register written other than vertices, in order.
    regs: Vec<(u8, u64)>,
    /// How many of `regs` precede the sprite.
    regs_before: usize,
}

/// Reads an A+D list (`nloop` qwords at `at`) up to its first sprite.
/// `prim` is the GIF tag's `PRE` value, if any. `None` for anything but
/// A+D writes, or a second primitive.
fn read_ad(g: &mut dyn Guest, at: u32, nloop: u32, prim: Option<u64>) -> Option<Sprite> {
    let mut s = Sprite { prim: prim.unwrap_or(0), ..Sprite::default() };
    if let Some(p) = prim {
        s.regs.push((PRIM, p));
    }
    let mut corners = 0usize;
    for i in 0..nloop {
        let q = at + i * 16;
        let data = g.read_u32(q) as u64 | (g.read_u32(q + 4) as u64) << 32;
        let reg = g.read_u8(q + 8);
        if !matches!(reg, XYZ2 | XYZ3 | 0x04 | 0x0c) {
            s.regs.push((reg, data));
        }
        if s.kicked {
            // Registers after the sprite: anything drawing is not ours.
            if matches!(reg, XYZ2 | XYZ3 | 0x04 | 0x0c) {
                return None;
            }
            continue;
        }
        match reg {
            PRIM => s.prim = data,
            RGBAQ => s.rgbaq = data,
            UV => {
                if corners < 2 {
                    s.uv[corners] = data;
                }
            }
            TEX0_1 => s.tex0 = data,
            TEX1_1 => s.tex1 = Some(data),
            FRAME_1 => s.frame = Some(data),
            XYOFFSET_1 => s.xyoffset = Some(data),
            XYZ3 if corners == 0 => {
                s.xyz[0] = data;
                corners = 1;
            }
            XYZ2 if corners == 1 => {
                s.xyz[1] = data;
                s.kicked = true;
                s.regs_before = s.regs.len();
            }
            0x04 | 0x0c | XYZ2 | XYZ3 => return None,
            _ => {}
        }
    }
    s.kicked.then_some(s)
}

/// The sprite's rectangle in GS pixels (x0, y0, x1, y1), from its corner
/// vertices and `XYOFFSET`.
fn rect(s: &Sprite, xyoffset: u64) -> Option<[u32; 4]> {
    let (ox, oy) = ((xyoffset & 0xffff) as i64, (xyoffset >> 32 & 0xffff) as i64);
    // The GS covers pixel p when p*16 lies in [v0, v1): first and end pixel
    // are both rounded up (a half-line XYOFFSET such as 0x7908 still starts
    // at line 0). Parts left of / above the frame are clipped.
    let up = |d: i64| -> i64 { (d + 15).div_euclid(16).max(0) };
    let px = |v: u64| -> (i64, i64) { (up((v & 0xffff) as i64 - ox), up((v >> 16 & 0xffff) as i64 - oy)) };
    let (x0, y0) = px(s.xyz[0]);
    let (x1, y1) = px(s.xyz[1]);
    (x0 < x1 && y0 < y1 && x1 <= 2048 && y1 <= 2048).then_some([x0 as u32, y0 as u32, x1 as u32, y1 as u32])
}

/// After `draw_to_disp(this)` returned.
pub fn draw_to_disp(g: &mut dyn Guest, int: &[u64], _seen: &Seen) -> Option<Built> {
    if std::env::var("SOR_NATIVE_FRAME").is_ok_and(|v| v == "0") {
        return None;
    }
    let this = *int.first()? as u32;
    let top = DISP_PKT.wrapping_add(u32::from(g.read_u8(this.wrapping_add(0xa))) * 0x280);
    // Clears first: they are claimed whether or not the copy is ours.
    let clears: Vec<Built> = CLEAR_PKTS.iter().filter_map(|&at| clear(g, at)).collect();
    fx::push_more(clears);
    if std::env::var("SOR_NATIVE_FRAME").is_ok_and(|v| v == "clear") {
        return None;
    }
    copy(g, top)
}

/// The display copy at `top`: a DMA `cnt` tag, VIF `FLUSHA`/`DIRECT`, then
/// one A+D GIF tag (sprite in `PRE`).
fn copy(g: &mut dyn Guest, top: u32) -> Option<Built> {
    let tag = g.read_u32(top.wrapping_add(0x10)) as u64 | (g.read_u32(top.wrapping_add(0x14)) as u64) << 32;
    let regs = g.read_u32(top.wrapping_add(0x18));
    let (nloop, pre, flg, nreg) = ((tag & 0x7fff) as u32, tag >> 46 & 1, tag >> 58 & 3, tag >> 60);
    if flg != 0 || nreg != 1 || regs & 0xf != 0xe || nloop == 0 || nloop > 0x26 {
        return None;
    }
    let s = read_ad(g, top.wrapping_add(0x20), nloop, (pre != 0).then_some(tag >> 47 & 0x7ff))?;
    // A textured sprite (UV, context 1) without blending, fog or AA, colour
    // 0x80 modulate: a 1:1 copy.
    let (frame, xyoffset) = (s.frame?, s.xyoffset?);
    if s.prim & 0x7 != 6 || s.prim & 0x10 == 0 || s.prim & 0x100 == 0 || s.prim & 0x2e0 != 0 {
        return None;
    }
    if s.rgbaq & 0xff_ffff != 0x80_8080 || (s.tex0 >> 35 & 3) != 0 {
        return None;
    }
    let r = rect(&s, xyoffset)?;
    // Texel (u0, v0) lands on the rectangle's first pixel; a 1:1 copy
    // spans the same size in texels (UV are 1/16 texel, the GS samples at
    // pixel centres, so +0.5 texel corners are exact).
    let (u0, v0) = ((s.uv[0] & 0x3fff) as i64, (s.uv[0] >> 16 & 0x3fff) as i64);
    let (u1, v1) = ((s.uv[1] & 0x3fff) as i64, (s.uv[1] >> 16 & 0x3fff) as i64);
    let (w, h) = ((r[2] - r[0]) as i64 * 16, (r[3] - r[1]) as i64 * 16);
    // The game ends at +9/16 (0x2009 for 512 pixels): one 1/16 texel of
    // drift over the whole span never reaches the next texel.
    let near = |d: i64, n: i64| d == n || d == n + 1;
    let one_to_one = near(u1 - u0, w) && near(v1 - v0, h) && u0 & 15 == 8 && v0 & 15 == 8;
    // Otherwise a scaled copy (menus and movies: 224 lines onto 256),
    // point sampled (TEX1 is left at 0 by the packet: nearest).
    let stretch = if one_to_one {
        None
    } else {
        if s.tex1.is_some_and(|t| t & 0x1e0 != 0 || t & 1 != 0) || u1 <= u0 || v1 <= v0 {
            return None;
        }
        let (ox, oy) = ((xyoffset & 0xffff) as i32, (xyoffset >> 32 & 0xffff) as i32);
        let p = |v: u64| ((v & 0xffff) as i32 - ox, (v >> 16 & 0xffff) as i32 - oy);
        let (a, b) = (p(s.xyz[0]), p(s.xyz[1]));
        Some(sor_native::items::CopyStretch { x: [a.0, b.0], y: [a.1, b.1], u: [u0 as i32, u1 as i32], v: [v0 as i32, v1 as i32] })
    };
    let tbp0 = (s.tex0 & 0x3fff) as u32;
    if tbp0 % 32 != 0 {
        return None;
    }
    let item = Item::Frame(FrameOp {
        kind: FrameOpKind::Copy {
            fbp: tbp0 / 32,
            fbw: (s.tex0 >> 14 & 0x3f) as u32,
            psm: (s.tex0 >> 20 & 0x3f) as u8,
            src: [(u0 >> 4) as u32, (v0 >> 4) as u32],
            stretch,
        },
        rect: r,
        fbmsk: (frame >> 32) as u32,
        regs_before: s.regs_before as u32,
        regs: s.regs,
        inner: false,
    });
    Some(Built { item, claims: vec![top..top + 0x280], meshes: Vec::new() })
}

/// The clear packet at `at`: a DMA tag whose VIF words are `DIRECT n`,
/// then one A+D GIF tag with an untextured flat sprite.
fn clear(g: &mut dyn Guest, at: u32) -> Option<Built> {
    let direct = g.read_u32(at.wrapping_add(0xc));
    if direct >> 24 != 0x50 {
        return None;
    }
    let qwc = direct & 0xffff;
    let tag = g.read_u32(at.wrapping_add(0x10)) as u64 | (g.read_u32(at.wrapping_add(0x14)) as u64) << 32;
    let regs = g.read_u32(at.wrapping_add(0x18));
    let (nloop, pre, flg, nreg) = ((tag & 0x7fff) as u32, tag >> 46 & 1, tag >> 58 & 3, tag >> 60);
    if flg != 0 || nreg != 1 || regs & 0xf != 0xe || nloop == 0 || nloop + 1 > qwc {
        return None;
    }
    let s = read_ad(g, at.wrapping_add(0x20), nloop, (pre != 0).then_some(tag >> 47 & 0x7ff))?;
    // An untextured flat sprite without blending, fog or AA.
    if s.prim & 0x7 != 6 || s.prim & 0x2f0 != 0 {
        return None;
    }
    let (frame, xyoffset) = (s.frame?, s.xyoffset?);
    let r = rect(&s, xyoffset)?;
    let c = s.rgbaq.to_le_bytes();
    let item = Item::Frame(FrameOp {
        kind: FrameOpKind::Clear { rgba: [c[0], c[1], c[2], c[3]], z: (s.xyz[1] >> 32) as u32 },
        rect: r,
        fbmsk: (frame >> 32) as u32,
        regs_before: s.regs_before as u32,
        regs: s.regs,
        inner: false,
    });
    Some(Built { item, claims: vec![at..at + 16], meshes: Vec::new() })
}

/// One sprite of an A+D chunk ([`ad_chunk`]) with the context-1 state it
/// was kicked with.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct AdSprite {
    pub prim: u64,
    pub rgbaq: u64,
    pub tex0: u64,
    pub test: u64,
    pub frame: u64,
    pub zbuf: u64,
    pub xyoffset: u64,
    pub scissor: u64,
    /// UV with each corner (the last UV written before it).
    pub uv: [u64; 2],
    pub xyz: [u64; 2],
}

impl AdSprite {
    /// The pixels it covers (x0, y0, x1, y1, end exclusive): the corners
    /// less XYOFFSET, rounded up as the GS does, inside SCISSOR.
    pub fn rect(&self) -> Option<[u32; 4]> {
        let o = self.xyoffset;
        let (ox, oy) = ((o & 0xffff) as i64, (o >> 32 & 0xffff) as i64);
        let up = |d: i64| -> i64 { (d + 15).div_euclid(16).max(0) };
        let sc = self.scissor;
        let (a, b) = (self.xyz[0], self.xyz[1]);
        let x0 = up((a & 0xffff) as i64 - ox).max((sc & 0x7ff) as i64);
        let y0 = up((a >> 16 & 0xffff) as i64 - oy).max((sc >> 32 & 0x7ff) as i64);
        let x1 = up((b & 0xffff) as i64 - ox).min((sc >> 16 & 0x7ff) as i64 + 1);
        let y1 = up((b >> 16 & 0xffff) as i64 - oy).min((sc >> 48 & 0x7ff) as i64 + 1);
        (x0 < x1 && y0 < y1).then_some([x0 as u32, y0 as u32, x1 as u32, y1 as u32])
    }
}

/// A `cnt` DMA chunk that only sends A+D lists to the GS (`DIRECT`), each
/// primitive a sprite: every register write other than vertices in order,
/// the sprites, and how many writes came before the first one.
pub(super) struct AdChunk {
    pub regs: Vec<(u8, u64)>,
    pub sprites: Vec<AdSprite>,
    pub regs_before: usize,
    /// The chunk's bytes, tag included.
    pub range: Range<u32>,
}

/// Reads the `cnt` chunk whose tag is at `at` ([`AdChunk`]). `None` for
/// any other VIF code than NOP / FLUSH* / DIRECT, packed GIF data other
/// than A+D, or a primitive other than a sprite.
pub(super) fn ad_chunk(g: &mut dyn Guest, at: u32) -> Option<AdChunk> {
    const TEST_1: u8 = 0x47;
    const ZBUF_1: u8 = 0x4e;
    const SCISSOR_1: u8 = 0x40;
    let lo = g.read_u64(at);
    if (lo >> 28) & 7 != 1 {
        return None;
    }
    let qwc = (lo & 0xffff) as u32;
    let end = at.wrapping_add(16 + qwc * 16);
    // VIF words: the tag's upper two, then the chunk's.
    let mut words: Vec<u32> = vec![g.read_u32(at + 12), g.read_u32(at + 8)];
    let mut st = AdSprite::default();
    let mut out = AdChunk { regs: Vec::new(), sprites: Vec::new(), regs_before: 0, range: at..end };
    let mut first: Option<u64> = None;
    let mut uv0 = 0u64;
    let mut q = at + 16;
    loop {
        let Some(w) = words.pop() else {
            if q >= end {
                break;
            }
            words = (0..4).rev().map(|i| g.read_u32(q + i * 4)).collect();
            q += 16;
            continue;
        };
        match w >> 24 & 0x7f {
            0x00 | 0x10 | 0x11 | 0x13 => {}
            0x50 => {
                // DIRECT: qword-aligned data right after this word.
                if !words.is_empty() {
                    return None;
                }
                let stop = q + (w & 0xffff) * 16;
                if stop > end {
                    return None;
                }
                while q < stop {
                    let tag = g.read_u64(q);
                    let desc = g.read_u64(q + 8);
                    let (nloop, flg, nreg) = ((tag & 0x7fff) as u32, tag >> 58 & 3, tag >> 60);
                    if flg != 0 || nreg != 1 || desc & 0xf != 0xe || q + 16 + nloop * 16 > stop {
                        return None;
                    }
                    if tag >> 46 & 1 != 0 {
                        st.prim = tag >> 47 & 0x7ff;
                        out.regs.push((PRIM, st.prim));
                    }
                    for i in 0..nloop {
                        let a = q + 16 + i * 16;
                        let data = g.read_u64(a);
                        let reg = g.read_u8(a + 8);
                        match reg {
                            XYZ3 => {
                                if st.prim & 7 != 6 || first.is_some() {
                                    return None;
                                }
                                first = Some(data);
                                uv0 = st.uv[1];
                            }
                            XYZ2 => {
                                if st.prim & 7 != 6 {
                                    return None;
                                }
                                match first.take() {
                                    // XYZ2 twice: the first sets the corner.
                                    None => {
                                        first = Some(data);
                                        uv0 = st.uv[1];
                                    }
                                    Some(c0) => {
                                        let mut s = st;
                                        s.xyz = [c0, data];
                                        s.uv = [uv0, st.uv[1]];
                                        if out.sprites.is_empty() {
                                            out.regs_before = out.regs.len();
                                        }
                                        out.sprites.push(s);
                                    }
                                }
                            }
                            0x02 | 0x04 | 0x0c => return None,
                            _ => {
                                match reg {
                                    PRIM => {
                                        st.prim = data;
                                        if first.is_some() {
                                            return None;
                                        }
                                    }
                                    RGBAQ => st.rgbaq = data,
                                    UV => st.uv[1] = data,
                                    TEX0_1 => st.tex0 = data,
                                    TEST_1 => st.test = data,
                                    FRAME_1 => st.frame = data,
                                    ZBUF_1 => st.zbuf = data,
                                    XYOFFSET_1 => st.xyoffset = data,
                                    SCISSOR_1 => st.scissor = data,
                                    _ => {}
                                }
                                out.regs.push((reg, data));
                            }
                        }
                    }
                    q += 16 + nloop * 16;
                }
            }
            _ => return None,
        }
    }
    (first.is_none() && !out.sprites.is_empty()).then_some(out)
}

/// The union of side-by-side strips with the same lines (or one sprite).
pub(super) fn strips_union(rects: impl Iterator<Item = [u32; 4]>) -> Option<[u32; 4]> {
    let mut v: Vec<[u32; 4]> = rects.collect();
    v.sort_unstable_by_key(|r| r[0]);
    let mut u = *v.first()?;
    for r in &v[1..] {
        if r[1] != u[1] || r[3] != u[3] || r[0] != u[2] {
            return None;
        }
        u[2] = r[2];
    }
    Some(u)
}
