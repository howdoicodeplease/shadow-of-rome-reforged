//! `c_screfc`: the screen-effect system (`classSCREFC`): CLUT builders,
//! per-effect updates and the begin/end frame hooks.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Returns a module's two work buffers (`p0`, `p1`) to the free stacks at
/// +0x7400 (count +0x7800) and +0x7600 (count +0x7804) and clears them.
fn free_module(g: &mut dyn Guest, this: u32, pp: u32) {
    let x = g.read_u32(pp);
    if x != 0 {
        let n = g.read_u32(this.wrapping_add(0x7800));
        g.write_u32(this.wrapping_add(0x7800), n.wrapping_add(1));
        g.write_u32((n << 2).wrapping_add(this).wrapping_add(0x7400), x);
    }
    let y = g.read_u32(pp.wrapping_add(4));
    if y != 0 {
        let n = g.read_u32(this.wrapping_add(0x7804));
        g.write_u32(this.wrapping_add(0x7804), n.wrapping_add(1));
        g.write_u32((n << 2).wrapping_add(this).wrapping_add(0x7600), y);
    }
    g.write_u32(pp, 0);
    g.write_u32(pp.wrapping_add(4), 0);
}

/// `classSCREFC::remove(SCREFC_HDR*)` at 0x2e60e0.
///
/// Frees an effect slot: returns its two work buffers (pointed to by the
/// header's +0xc) to the free stacks at +0x7400 (count +0x7800) and +0x7600
/// (count +0x7804), clears the exclusive-effect byte (+0x7845) if the header
/// had flag 0x8000, and clears the header's id, flags and buffer pointer.
pub fn screfc_remove(g: &mut dyn Guest, this: u32, hdr: u32) {
    let pp = g.read_u32(hdr.wrapping_add(0xc));
    if pp != 0 {
        free_module(g, this, pp);
    }
    if g.read_u16(hdr.wrapping_add(4)) & 0x8000 != 0 {
        g.write_u8(this.wrapping_add(0x7845), 0);
    }
    g.write_u32(hdr.wrapping_add(0xc), 0);
    g.write_u8(hdr, 0);
    g.write_u16(hdr.wrapping_add(4), 0);
}

pub fn screfc_remove_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_remove(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

/// `div` with the R5900's divide-by-zero result (LO = -1 for a
/// non-negative dividend, else 1).
fn div_w(a: i32, b: i32) -> i32 {
    sor_ps2::int::div_i32(a, b).unwrap_or(if a >= 0 { -1 } else { 1 })
}

/// `divu` with the R5900's divide-by-zero result (LO = all ones).
fn divu_w(a: u32, b: u32) -> u32 {
    a.checked_div(b).unwrap_or(u32::MAX)
}

/// The packet module pointer (`pModule`, +0x7840).
const MODULE: u32 = 0x7840;
/// Exclusive-effect byte (+0x7845).
const EXCLUSIVE: u32 = 0x7845;

/// `classSCREFC::pkt_set` (inlined): writes a GS register/data pair into the
/// next marked slot of the packet module (`pBase + mark[mark_pt++] * 16`).
/// `reload` re-reads `pModule` before fetching `pBase`, as some callers do.
fn pkt_set(g: &mut dyn Guest, this: u32, data: u64, reg: u64, reload: bool) {
    let m = g.read_u32(this.wrapping_add(MODULE));
    let pt = g.read_u16(m.wrapping_add(14));
    g.write_u16(m.wrapping_add(14), pt.wrapping_add(1));
    let mark = g.read_u16((u32::from(pt) << 1).wrapping_add(m).wrapping_add(16));
    let m2 = if reload {
        g.read_u32(this.wrapping_add(MODULE))
    } else {
        m
    };
    let base = g.read_u32(m2.wrapping_add(8));
    let p = base.wrapping_add(u32::from(mark) << 4);
    g.write_u64(p, data);
    g.write_u64(p.wrapping_add(8), reg);
}

/// Longest key scan a CLUT builder can make in the original without leaving
/// the 32 MiB of main RAM (and trapping there). The key tables are at most
/// 16 entries; this only bounds the port on garbage counts.
const CLUT_SCAN_MAX: u64 = 0x0200_0000;

/// Key search shared by the CLUT builders. For entry `i` the original scans
/// keys from 0 for the first `j` with `key[j] >= i`. Since `i` only grows,
/// every key before the previous hit is still below `i`, so the scan resumes
/// from that hit; keys a CLUT store has since overwritten (when the CLUT
/// overlaps the key table) are re-checked first.
struct ClutKeys {
    keys: u32,
    num: u64,
    /// Keys `[0, j)` are known to be below the current `i`, except `dirty`.
    j: u64,
    dirty: Vec<u64>,
}

impl ClutKeys {
    fn new(keys: u32, num: u64) -> Self {
        ClutKeys {
            keys,
            num,
            j: 0,
            dirty: Vec::new(),
        }
    }

    /// Notes a 4-byte CLUT store at `addr`: keys it overwrote among those
    /// already passed over must be checked again.
    fn stored(&mut self, addr: u32) {
        for b in 0..4u32 {
            let off = u64::from(addr.wrapping_add(b).wrapping_sub(self.keys));
            if off < self.j {
                self.dirty.push(off);
            }
        }
    }

    /// `(prev, j, rate)` for entry `i`, with `rate` in 1/128ths between
    /// `key[prev]` and `key[j]`, or `None` past the last key.
    fn find(&mut self, g: &mut dyn Guest, i: i32) -> Option<(u32, u32, i32)> {
        self.dirty.sort_unstable();
        self.dirty.dedup();
        let dirty = std::mem::take(&mut self.dirty);
        for d in dirty {
            if i32::from(g.read_u8(self.keys.wrapping_add(d as u32))) >= i {
                self.j = d;
                break;
            }
        }
        while self.j < self.num && self.j < CLUT_SCAN_MAX {
            let j = self.j as u32;
            let kj = i32::from(g.read_u8(self.keys.wrapping_add(j)));
            if kj >= i {
                let prev = if j == 0 { 0 } else { j - 1 };
                let kp = i32::from(g.read_u8(self.keys.wrapping_add(prev)));
                let rate = if i == kp {
                    0
                } else {
                    div_w(i.wrapping_sub(kp) << 7, kj.wrapping_sub(kp))
                };
                return Some((prev, j, rate));
            }
            self.j += 1;
        }
        None
    }
}

/// `classSCREFC::make_clut(unsigned int*, unsigned int*, unsigned char*,
/// unsigned int)` at 0x2b9260.
///
/// Builds a 256-entry colour CLUT by interpolating the `color_num` key
/// colours `color` (0xBBGGRR) at key indices `color_t`. Entries past the
/// last key are mid grey (0x80 each); alpha is always 0x80.
pub fn screfc_make_clut_2b9260(
    g: &mut dyn Guest,
    _this: u32,
    clut: u32,
    color: u32,
    color_t: u32,
    color_num: u64,
) {
    if color_num < 2 {
        return;
    }
    let mut keys = ClutKeys::new(color_t, color_num);
    let mut out = clut;
    for i in 0..256i32 {
        let (mut tr, mut tg, mut tb) = (0x80u32, 0x80u32, 0x80u32);
        if let Some((prev, j, rate)) = keys.find(g, i) {
            let cp = g.read_u32(color.wrapping_add(prev << 2));
            let cj = g.read_u32(color.wrapping_add(j << 2));
            let lerp = |sh: u32| {
                let a = (cp >> sh) & 0xff;
                let b = (cj >> sh) & 0xff;
                let d = b.wrapping_sub(a) as i32;
                a.wrapping_add((rate.wrapping_mul(d) as u32) >> 7)
            };
            tr = lerp(0);
            tg = lerp(8);
            tb = lerp(16);
        }
        let v = (tb << 16)
            .wrapping_add(tr.wrapping_add(tg << 8))
            .wrapping_add(0x8000_0000);
        g.write_u32(out, v);
        keys.stored(out);
        out = out.wrapping_add(4);
    }
}

pub fn screfc_make_clut_2b9260_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_make_clut_2b9260(g, i[0] as u32, i[1] as u32, i[2] as u32, i[3] as u32, i[4]);
    (0, Ps2F32::ZERO)
}

/// `classSCREFC::make_clut(unsigned int*, unsigned char*, unsigned char*,
/// unsigned int)` at 0x2b9390.
///
/// Builds a 256-entry grey CLUT (same value in all four bytes) by
/// interpolating the `alpha_num` key levels `alpha` at key indices
/// `alpha_t`; entries past the last key are 0.
pub fn screfc_make_clut_2b9390(
    g: &mut dyn Guest,
    _this: u32,
    clut: u32,
    alpha: u32,
    alpha_t: u32,
    alpha_num: u64,
) {
    if alpha_num < 2 {
        return;
    }
    let mut keys = ClutKeys::new(alpha_t, alpha_num);
    let mut out = clut;
    for i in 0..256i32 {
        let mut a: u32 = 0;
        if let Some((prev, j, rate)) = keys.find(g, i) {
            let ap = u32::from(g.read_u8(alpha.wrapping_add(prev)));
            let aj = u32::from(g.read_u8(alpha.wrapping_add(j)));
            let d = aj.wrapping_sub(ap) as i32;
            a = ap.wrapping_add((rate.wrapping_mul(d) >> 7) as u32);
        }
        let v = (a << 24).wrapping_add((a << 16).wrapping_add(a.wrapping_add(a << 8)));
        g.write_u32(out, v);
        keys.stored(out);
        out = out.wrapping_add(4);
    }
}

pub fn screfc_make_clut_2b9390_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_make_clut_2b9390(g, i[0] as u32, i[1] as u32, i[2] as u32, i[3] as u32, i[4]);
    (0, Ps2F32::ZERO)
}

/// `classSCREFC::calc_2n(int)` at 0x2b97e0.
///
/// The exponent `n` of the smallest power of two `2^n >= v` for
/// 2 <= v <= 4096 (texture size to TW/TH); 0 for anything else.
pub fn screfc_calc_2n(_g: &mut dyn Guest, _this: u32, v: i64) -> u32 {
    if v < 2 {
        return 0;
    }
    for n in 1..=12u32 {
        if v < (1i64 << n) + 1 {
            return n;
        }
    }
    0
}

pub fn screfc_calc_2n_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = screfc_calc_2n(g, i[0] as u32, i[1] as i64);
    (u64::from(r), Ps2F32::ZERO)
}

/// `classSCREFC::update_after_image(SCREFC_AFTER_IMAGE*)` at 0x2d8a10.
///
/// Per-frame after-image (motion trail) update: claims the exclusive effect
/// byte, writes TEST_2 (reg 0x48: 0x10000 on the first frame, 0x30000
/// after) and the sprite PRIM (reg 0: 790 when the header has flag 0x10,
/// else 854), then counts the frame (+0x54, wrapping to 2, not 0).
pub fn screfc_update_after_image(g: &mut dyn Guest, this: u32, wk: u32) {
    g.write_u8(this.wrapping_add(EXCLUSIVE), 1);
    let data = if g.read_u32(wk.wrapping_add(0x54)) != 0 {
        0x3_0000
    } else {
        0x1_0000
    };
    pkt_set(g, this, data, 0x48, false);
    let test = if g.read_u16(wk.wrapping_add(4)) & 0x10 != 0 {
        790
    } else {
        854
    };
    pkt_set(g, this, test, 0, false);
    let c = g.read_u32(wk.wrapping_add(0x54));
    g.write_u32(wk.wrapping_add(0x54), c.wrapping_add(1));
    if g.read_u32(wk.wrapping_add(0x54)) == 0 {
        g.write_u32(wk.wrapping_add(0x54), 2);
    }
}

pub fn screfc_update_after_image_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_update_after_image(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

/// The screen-effect random generator state (u32 at 0x4ec270).
const RAND_STATE: u32 = 0x004e_c270;

/// `RAND_STEP()`: rotate the state left by one, add 1, xor 0x873ca9e5.
fn rand_step(g: &mut dyn Guest) -> u32 {
    let r = g.read_u32(RAND_STATE);
    let r = (r << 1).wrapping_add(r >> 31).wrapping_add(1) ^ 0x873c_a9e5;
    g.write_u32(RAND_STATE, r);
    r
}

/// `classSCREFC::update_thermography(SCREFC_THERMOGRAPHY*)` at 0x2dad50.
///
/// Unless the effect is frozen (header flag 0x10), jitters the 4x4 grid of
/// thermography sprites: for each cell, two random texel offsets become the
/// UV (reg 3) of the cell's two sprite corners.
pub fn screfc_update_thermography(g: &mut dyn Guest, this: u32, wk: u32) {
    if g.read_u16(wk.wrapping_add(4)) & 0x10 != 0 {
        return;
    }
    for _y in 0..4 {
        for _x in 0..4 {
            let u = rand_step(g) & 0x3f;
            let v = rand_step(g) & 0x1f;
            let uv0 = u64::from((u << 4) + 8) | (u64::from((v << 4) + 8) << 16);
            let uv1 = u64::from(((u + 64) << 4) + 9) | (u64::from(((v + 32) << 4) + 9) << 16);
            pkt_set(g, this, uv0, 3, true);
            pkt_set(g, this, uv1, 3, true);
        }
    }
}

pub fn screfc_update_thermography_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_update_thermography(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

/// Open GIF packet state: `regs` (u64 +0x7820), `nreg` (+0x7828), `flg`
/// (+0x782c), tag pointer (+0x7830), write cursor (+0x783c).
const PKT_REGS: u32 = 0x7820;
const PKT_NREG: u32 = 0x7828;
const PKT_FLG: u32 = 0x782c;
const PKT_TAG: u32 = 0x7830;
const PKT_CUR: u32 = 0x783c;

/// `classSCREFC::pkt_open(flg, nreg, regs)` (inlined): unless a packet with
/// the same format is already open, closes the open one (writing its GIF tag
/// with the loop count from the bytes written) and opens a new tag at the
/// cursor.
fn pkt_open(g: &mut dyn Guest, this: u32, flg: u32, nreg: u32, regs: u64) {
    let cur_flg = g.read_u32(this.wrapping_add(PKT_FLG));
    if cur_flg == flg
        && g.read_u32(this.wrapping_add(PKT_NREG)) == nreg
        && g.read_u64(this.wrapping_add(PKT_REGS)) == regs
    {
        return;
    }
    if g.read_u64(this.wrapping_add(PKT_REGS)) != 0 {
        let tag = g.read_u32(this.wrapping_add(PKT_TAG));
        let cur = g.read_u32(this.wrapping_add(PKT_CUR));
        let mut qwc = ((cur.wrapping_sub(tag) as i32) / 16).wrapping_sub(1) as u32;
        if cur_flg == 1 {
            qwc <<= 1;
        }
        let n = g.read_u32(this.wrapping_add(PKT_NREG));
        let mut nloop = if n != 0 { divu_w(qwc, n) } else { qwc >> 4 };
        if cur_flg == 2 {
            nloop = qwc;
        }
        let giftag = (u64::from(cur_flg) << 58) | u64::from(nloop) | (u64::from(n) << 60);
        g.write_u64(tag, giftag);
        let r = g.read_u64(this.wrapping_add(PKT_REGS));
        let tag = g.read_u32(this.wrapping_add(PKT_TAG));
        g.write_u64(tag.wrapping_add(8), r);
        g.write_u32(this.wrapping_add(PKT_FLG), 0);
        g.write_u32(this.wrapping_add(PKT_NREG), 0);
        g.write_u64(this.wrapping_add(PKT_REGS), 0);
    }
    let p = g.read_u32(this.wrapping_add(PKT_CUR));
    g.write_u32(this.wrapping_add(PKT_CUR), p.wrapping_add(16));
    g.write_u32(this.wrapping_add(PKT_TAG), p);
    g.write_u32(this.wrapping_add(PKT_FLG), flg);
    g.write_u32(this.wrapping_add(PKT_NREG), nreg);
    g.write_u64(this.wrapping_add(PKT_REGS), regs);
}

/// `classSCREFC::pkt_ad(data, reg)` (inlined): appends an A+D pair.
fn pkt_ad(g: &mut dyn Guest, this: u32, data: u64, reg: u64) {
    let p = g.read_u32(this.wrapping_add(PKT_CUR));
    g.write_u64(p, data);
    let p = g.read_u32(this.wrapping_add(PKT_CUR));
    g.write_u64(p.wrapping_add(8), reg);
    let p = g.read_u32(this.wrapping_add(PKT_CUR));
    g.write_u32(this.wrapping_add(PKT_CUR), p.wrapping_add(16));
}

/// `classSCREFC::begin_effect()` at 0x2e5310.
///
/// Opens an A+D packet (one register, 0xe) and sets the context-2 drawing
/// offset (XYOFFSET_2, reg 0x19) to (0x7000, 0x7900).
pub fn screfc_begin_effect(g: &mut dyn Guest, this: u32) {
    pkt_open(g, this, 0, 1, 14);
    pkt_ad(g, this, (0x7900u64 << 32) | 0x7000, 0x19);
}

pub fn screfc_begin_effect_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_begin_effect(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// MWCC's `unsigned int` to `float`: `cvt.s.w` directly when the value fits
/// in an `int`, else halve it (keeping the low bit sticky), convert and
/// double.
fn u32_to_f32(v: u32) -> Ps2F32 {
    if (v as i32) >= 0 {
        Ps2F32::from_i32(v as i32)
    } else {
        let h = Ps2F32::from_i32(((v >> 1) | (v & 1)) as i32);
        h + h
    }
}

/// MWCC's `float` to `unsigned int`: `trunc.w.s` below 2^31, else subtract
/// 2^31 first and set the top bit.
fn f32_to_u32(f: Ps2F32) -> u32 {
    let two31 = Ps2F32::from_bits(0x4f00_0000);
    if two31.ps2_le(f) {
        ((f - two31).to_i32() as u32) | 0x8000_0000
    } else {
        f.to_i32() as u32
    }
}

/// `classSCREFC::make_clut(unsigned int*, unsigned int*, unsigned char*,
/// unsigned int, unsigned char*, unsigned char*, unsigned int)` at 0x2b9070.
///
/// Builds a 256-entry RGBA CLUT: colour as in [`screfc_make_clut_2b9260`]
/// (mid grey past the last key) and alpha as in [`screfc_make_clut_2b9390`]
/// (0 past the last key), from separate key tables.
#[allow(clippy::too_many_arguments)] // matches the original signature
pub fn screfc_make_clut_2b9070(
    g: &mut dyn Guest,
    _this: u32,
    clut: u32,
    color: u32,
    color_t: u32,
    color_num: u64,
    alpha: u32,
    alpha_t: u32,
    alpha_num: u64,
) {
    if alpha_num < 2 || color_num < 2 {
        return;
    }
    let mut ckeys = ClutKeys::new(color_t, color_num);
    let mut akeys = ClutKeys::new(alpha_t, alpha_num);
    let mut out = clut;
    for i in 0..256i32 {
        let (mut tr, mut tg, mut tb) = (0x80u32, 0x80u32, 0x80u32);
        let mut ta: u32 = 0;
        if let Some((prev, j, rate)) = ckeys.find(g, i) {
            let cp = g.read_u32(color.wrapping_add(prev << 2));
            let cj = g.read_u32(color.wrapping_add(j << 2));
            let lerp = |sh: u32| {
                let a = (cp >> sh) & 0xff;
                let b = (cj >> sh) & 0xff;
                let d = b.wrapping_sub(a) as i32;
                a.wrapping_add((rate.wrapping_mul(d) as u32) >> 7)
            };
            tr = lerp(0);
            tg = lerp(8);
            tb = lerp(16);
        }
        if let Some((prev, j, rate)) = akeys.find(g, i) {
            let ap = u32::from(g.read_u8(alpha.wrapping_add(prev)));
            let aj = u32::from(g.read_u8(alpha.wrapping_add(j)));
            let d = aj.wrapping_sub(ap) as i32;
            ta = ap.wrapping_add((rate.wrapping_mul(d) >> 7) as u32);
        }
        let v = (ta << 24).wrapping_add((tb << 16).wrapping_add(tr.wrapping_add(tg << 8)));
        g.write_u32(out, v);
        ckeys.stored(out);
        akeys.stored(out);
        out = out.wrapping_add(4);
    }
}

pub fn screfc_make_clut_2b9070_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_make_clut_2b9070(
        g,
        i[0] as u32,
        i[1] as u32,
        i[2] as u32,
        i[3] as u32,
        i[4],
        i[5] as u32,
        i[6] as u32,
        i[7],
    );
    (0, Ps2F32::ZERO)
}

/// `classSCREFC::update_cross_fade(SCREFC_CROSS_FADE*)` at 0x2bded0.
///
/// Cross-fade between the previous and current frame. On the start frame
/// (+0x1c) sets the header flags 0x4800 and rate (+0x20) to 1.0. Otherwise
/// clears flag 0x4000, lowers the rate by 1/`frame` (+0x10) unless frozen
/// (flag 0x10), clamps at 0; at 0 sets flag 0x800 (done) and releases the
/// exclusive byte. While fading, writes ALPHA_2 (reg 0x43, 100 = blend
/// mode) with FIX = rate * colour alpha (+0x14 >> 24) when the exclusive
/// byte is held.
pub fn screfc_update_cross_fade(g: &mut dyn Guest, this: u32, wk: u32) {
    let attr = wk.wrapping_add(4);
    let rate = wk.wrapping_add(0x20);
    if g.read_u32(wk.wrapping_add(0x1c)) != 0 {
        g.write_u32(wk.wrapping_add(0x1c), 0);
        let a = g.read_u16(attr);
        g.write_u16(attr, a | 0x4800);
        g.write_f32(rate, Ps2F32::ONE);
        return;
    }
    let a = g.read_u16(attr);
    if a & 0x4000 != 0 {
        g.write_u16(attr, a & 0xbfff);
    }
    if g.read_u16(attr) & 0x10 == 0 {
        let frames = u32_to_f32(g.read_u32(wk.wrapping_add(0x10)));
        let r = g.read_f32(rate);
        let step = Ps2F32::ONE / frames;
        g.write_f32(rate, r - step);
    }
    if g.read_f32(rate).ps2_lt(Ps2F32::ZERO) {
        g.write_f32(rate, Ps2F32::ZERO);
    }
    if Ps2F32::ZERO.ps2_eq(g.read_f32(rate)) {
        let a = g.read_u16(attr);
        g.write_u16(attr, a | 0x800);
        g.write_u8(this.wrapping_add(EXCLUSIVE), 0);
        return;
    }
    let a = g.read_u16(attr);
    g.write_u16(attr, a & 0xf7ff);
    if g.read_u8(this.wrapping_add(EXCLUSIVE)) != 0 {
        let alpha = u32_to_f32(g.read_u32(wk.wrapping_add(0x14)) >> 24);
        let fix = f32_to_u32(g.read_f32(rate) * alpha);
        pkt_set(g, this, (u64::from(fix) << 32) | 100, 67, false);
    } else {
        pkt_set(g, this, 100, 67, false);
    }
}

pub fn screfc_update_cross_fade_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_update_cross_fade(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

/// Global debug/system flags word (0x4ea16c); bit 30 freezes screen noise.
const SYS_FLAGS: u32 = 0x004e_a16c;

/// `classSCREFC::update_random_noise(SCREFC_RANDOM_NOISE*)` at 0x2c5350.
///
/// Film-grain style noise: unless frozen (system flag bit 30 or header flag
/// 0x10), counts frames (+0x88) and every `wait` (+0x10) frames draws a new
/// seed (+0x8c); reseeds the generator from it, so the pattern holds between
/// reseeds. Then jitters the UVs (reg 3) of a sprite grid whose cell size is
/// `scale_x`% of 64 by `scale_y`% of 32 texels (+0x24/+0x28) over 512x224.
/// With a zero cell size the original never leaves the grid loop; the port
/// stops instead.
pub fn screfc_update_random_noise(g: &mut dyn Guest, this: u32, wk: u32) {
    if g.read_u32(SYS_FLAGS) & 0x4000_0000 != 0 {
        return;
    }
    if g.read_u16(wk.wrapping_add(4)) & 0x10 != 0 {
        return;
    }
    let count = g.read_u32(wk.wrapping_add(0x88)).wrapping_add(1);
    g.write_u32(wk.wrapping_add(0x88), count);
    if g.read_u32(wk.wrapping_add(0x10)) < count {
        g.write_u32(wk.wrapping_add(0x88), 0);
        let seed = rand_step(g);
        g.write_u32(wk.wrapping_add(0x8c), seed);
    }
    let seed = g.read_u32(wk.wrapping_add(0x8c));
    let next = (seed << 1).wrapping_add(seed >> 31).wrapping_add(1) ^ 0x873c_a9e5;
    g.write_u32(RAND_STATE, next);
    let step_x = (g.read_u32(wk.wrapping_add(0x28)) << 5) / 100;
    let step_y = (g.read_u32(wk.wrapping_add(0x24)) << 6) / 100;
    if step_x == 0 || step_y == 0 {
        return;
    }
    let mut y: u32 = 0;
    loop {
        let mut x: u32 = 0;
        loop {
            x = x.wrapping_add(step_x);
            let u = rand_step(g) & 0x3f;
            let v = rand_step(g) & 0x1f;
            let uv0 = u64::from((u << 4) + 8) | (u64::from((v << 4) + 8) << 16);
            let uv1 = u64::from(((u + 64) << 4) + 9) | (u64::from(((v + 32) << 4) + 9) << 16);
            pkt_set(g, this, uv0, 3, true);
            pkt_set(g, this, uv1, 3, true);
            if x >= 224 {
                break;
            }
        }
        y = y.wrapping_add(step_y);
        if y >= 512 {
            break;
        }
    }
}

pub fn screfc_update_random_noise_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_update_random_noise(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

/// Pointer to the system GS environment (0x4ec27c): FRAME_1 at +0x20,
/// XYOFFSET_1 at +0x40.
const GS_ENV: u32 = 0x004e_c27c;

/// `classSCREFC::end_effect()` at 0x2e5070.
///
/// Restores the context-2 drawing state after the screen effects, in one
/// A+D packet: XYOFFSET_2 and FRAME_2 from the system GS environment,
/// CLAMP_2 0, ZBUF_2 0x310000b0, TEST_2 0x5020b, FBA_2 0, SCISSOR_2
/// (0..0x1ff, 0..0xdf), COLCLAMP 1 and TEX1_2 0x61.
pub fn screfc_end_effect(g: &mut dyn Guest, this: u32) {
    pkt_open(g, this, 0, 1, 14);
    let env = g.read_u32(GS_ENV);
    let xyoffset = g.read_u64(env.wrapping_add(0x40));
    pkt_ad(g, this, xyoffset, 0x19);
    pkt_ad(g, this, 0, 0x09);
    pkt_ad(g, this, 0x3100_00b0, 0x4f);
    pkt_ad(g, this, 0x5_020b, 0x48);
    pkt_ad(g, this, 0, 0x4b);
    let env = g.read_u32(GS_ENV);
    let frame = g.read_u64(env.wrapping_add(0x20));
    pkt_ad(g, this, frame, 0x4d);
    pkt_ad(g, this, (0x1ffu64 << 16) | (0xdfu64 << 48), 0x41);
    pkt_ad(g, this, 1, 0x46);
    pkt_ad(g, this, 0x61, 0x15);
}

pub fn screfc_end_effect_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_end_effect(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classSCREFC::rb_to_alpha()` at 0x2bcdb0.
///
/// Opens a REGLIST packet (regs 0x53d3: UV, XYZ2, UV, XYZ2... 4 per loop) and emits a 16x8 grid of 8x2-pixel sprites at (1792, 1936) that
/// sample the frame buffer's red/blue bytes (UVs offset by 4 texels on odd
/// rows) so they can be written into the alpha channel.
pub fn screfc_rb_to_alpha(g: &mut dyn Guest, this: u32) {
    pkt_open(g, this, 1, 4, 0x53d3);
    for y in 0..16u32 {
        let v0 = u64::from((4 * y) * 16 + 8) << 16;
        let y0 = u64::from((1936 + 2 * y) * 16) << 16;
        let v1 = u64::from((2 + 4 * y) * 16 + 8) << 16;
        let y1 = u64::from((1938 + 2 * y) * 16) << 16;
        let shift = if y & 1 != 0 { 4 } else { 0 };
        for x in 0..8u32 {
            let u0 = u64::from((16 * x + shift) * 16 + 8);
            let u1 = u64::from((16 * x + 8 + shift) * 16 + 8);
            let x0 = u64::from((1792 + 8 * x) * 16);
            let x1 = u64::from((1800 + 8 * x) * 16);
            pkt_ad(g, this, u0 | v0, x0 | y0);
            pkt_ad(g, this, u1 | v1, x1 | y1);
        }
    }
}

pub fn screfc_rb_to_alpha_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_rb_to_alpha(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classSCREFC::make_clut(unsigned int*, unsigned char*)` at 0x2b9470.
///
/// Builds the object-id CLUT used by the object-id effects: every entry is
/// one of the ten ids in `object_id` placed in the alpha byte. Entries
/// 0..=128 get id 6, 248..=255 get ids 0..=7, 188..=246 id 8 and 129..=187
/// id 9. Each id is re-read before each store, as the original does.
pub fn screfc_make_clut_2b9470(g: &mut dyn Guest, _this: u32, clut: u32, object_id: u32) {
    let put = |g: &mut dyn Guest, n: u32, id: u32| {
        let v = u32::from(g.read_u8(object_id.wrapping_add(id))) << 24;
        g.write_u32(clut.wrapping_add(n << 2), v);
    };
    for n in 0..=128 {
        put(g, n, 6);
    }
    for k in 0..8 {
        put(g, 248 + k, k);
    }
    for n in 60..=118 {
        put(g, n | 0x80, 8);
    }
    for n in 1..=59 {
        put(g, n | 0x80, 9);
    }
}

pub fn screfc_make_clut_2b9470_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_make_clut_2b9470(g, i[0] as u32, i[1] as u32, i[2] as u32);
    (0, Ps2F32::ZERO)
}

/// Global camera near clip (f32 at 0x4e4820), fog colour (0x4e4810) and fog
/// level (f32 at 0x4e4818).
const CLIP_NEAR: u32 = 0x004e_4820;
const FOG_COLOR: u32 = 0x004e_4810;
const FOG_LEVEL: u32 = 0x004e_4818;

/// `classSCREFC::screfc_base(SCREFC_BASE*)` at 0x2e2640.
///
/// Applies the base screen settings: near clip, fog colour/level, debug
/// display/mode (+0x78b8/+0x78bc), and the cinemascope flag (+0x40, set when
/// system flag 0x20000 is on and 0x10000 off). Then hashes the settings
/// (sum of each data word rotated right by its index) against the stored
/// hash (+0x8); on a change, sets the letterbox lines (+0x78c0/+0x78c4: 32
/// and 192 with cinemascope, else 0 and 224) and frees the modules of every
/// active effect slot and of the five shared modules (+0x7808).
pub fn screfc_screfc_base(g: &mut dyn Guest, this: u32, wk: u32) {
    // lwc1/swc1 pairs copy the raw bits.
    let v = g.read_u32(wk.wrapping_add(0x10));
    g.write_u32(CLIP_NEAR, v);
    let v = g.read_u32(wk.wrapping_add(0x24));
    g.write_u32(FOG_COLOR, v);
    let v = g.read_u32(wk.wrapping_add(0x28));
    g.write_u32(FOG_LEVEL, v);
    let v = g.read_u32(wk.wrapping_add(0x38));
    g.write_u32(this.wrapping_add(0x78b8), v);
    let v = g.read_u32(wk.wrapping_add(0x3c));
    g.write_u32(this.wrapping_add(0x78bc), v);
    let flags = g.read_u32(SYS_FLAGS);
    let cinesco = u32::from(flags & 0x2_0000 != 0 && flags & 0x1_0000 == 0);
    g.write_u32(wk.wrapping_add(0x40), cinesco);
    let size = u32::from(g.read_u16(wk.wrapping_add(6)));
    let mut sum: u32 = 0;
    for n in 0..size {
        let w = g.read_u32(wk.wrapping_add(0x10).wrapping_add(n << 2));
        sum = sum.wrapping_add(w.rotate_right(n & 31));
    }
    if g.read_u32(wk.wrapping_add(8)) == sum {
        return;
    }
    if g.read_u32(wk.wrapping_add(0x40)) != 0 {
        g.write_u32(this.wrapping_add(0x78c0), 32);
        g.write_u32(this.wrapping_add(0x78c4), 192);
    } else {
        g.write_u32(this.wrapping_add(0x78c0), 0);
        g.write_u32(this.wrapping_add(0x78c4), 224);
    }
    for k in 0..16u32 {
        let hdr = this.wrapping_add(k << 9);
        if g.read_u8(hdr) != 0 {
            let pp = g.read_u32(hdr.wrapping_add(0xc));
            if pp != 0 {
                free_module(g, this, pp);
            }
            g.write_u32(hdr.wrapping_add(0xc), 0);
        }
    }
    for j in 0..5u32 {
        let slot = this.wrapping_add(0x7808 + 4 * j);
        let pp = g.read_u32(slot);
        if pp != 0 {
            free_module(g, this, pp);
        }
        g.write_u32(slot, 0);
    }
}

pub fn screfc_screfc_base_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_screfc_base(g, i[0] as u32, i[1] as u32);
    (0, Ps2F32::ZERO)
}

/// `classSCREFC::trans_clut(unsigned int adr, unsigned int* clut)` at
/// 0x2b9920.
///
/// Uploads a 256-entry CLUT to GS memory at block `adr`: A+D setup of
/// BITBLTBUF (PSMCT32, width 4), TRXPOS, TRXREG (16x16) and TRXDIR, then an
/// IMAGE packet of the 64 quadwords in CSM1 order (entries 8..15 and 16..23
/// of every 32 swapped), then TEXFLUSH.
pub fn screfc_trans_clut(g: &mut dyn Guest, this: u32, adr: u32, clut: u32) {
    pkt_open(g, this, 0, 1, 0xe);
    pkt_ad(g, this, (u64::from(adr) << 32) | (4u64 << 48), 0x50);
    pkt_ad(g, this, 0, 0x51);
    pkt_ad(g, this, 16 | (16u64 << 32), 0x52);
    pkt_ad(g, this, 0, 0x53);
    pkt_open(g, this, 2, 1, 1);
    for i in 0..64u32 {
        let n = (i ^ (i >> 1)) & 2;
        let src = clut.wrapping_add((i ^ (n | (n << 1))) << 4);
        let q = g.read_u128(src & !0xf);
        let p = g.read_u32(this.wrapping_add(PKT_CUR));
        g.write_u128(p & !0xf, q);
        let p = g.read_u32(this.wrapping_add(PKT_CUR));
        g.write_u32(this.wrapping_add(PKT_CUR), p.wrapping_add(16));
    }
    pkt_open(g, this, 0, 1, 0xe);
    pkt_ad(g, this, 0, 0x3f);
}

pub fn screfc_trans_clut_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    screfc_trans_clut(g, i[0] as u32, i[1] as u32, i[2] as u32);
    (0, Ps2F32::ZERO)
}
