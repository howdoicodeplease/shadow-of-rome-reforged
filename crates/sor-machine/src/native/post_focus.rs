//! Guest-side values for the native focus 4, star glare 8, bloom glow 15
//! and after image 22 (`PostDraw::extra`; the passes are in `sor-render`
//! `post_focus.rs`, which says what each value means).
//!
//! Focus and bloom glow keep their module while their parameters hash the
//! same (`apply_effect`), so what they draw is what the module was built
//! with: the tables are read back from the module's own CLUT uploads
//! (`trans_clut`), and the focus scope's fan from the module's packet. A
//! focus that follows a target therefore keeps the depth it had when the
//! module was built, as on the PS2.

use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;
use sor_sim::rt;

/// The effects that take values from [`extra`], a bit per `SCREFC_ID_*`.
pub const IDS: u32 = 1 << FOCUS | 1 << STAR_GLARE | 1 << BLOOM_GLOW | 1 << AFTER_IMAGE;

const FOCUS: u8 = 4;
const STAR_GLARE: u8 = 8;
const BLOOM_GLOW: u8 = 15;
const AFTER_IMAGE: u8 = 22;

/// `SCREFC_HDR::pModule`; `SCREFC_MODULE::pBase`, `size`.
const HDR_MODULE: u32 = 0xc;
const MODULE_BASE: u32 = 0x8;
const MODULE_SIZE: u32 = 0xc;
/// `classSCREFC::za_cache`: the depth levels are the cached copy
/// (`zbuffer24_to_cache`), not the depth buffer's own bytes.
const ZA_CACHE: u32 = 0x7844;

/// `PostDraw::extra` for effect `id` (`this`: the `classSCREFC`, `wk`:
/// the effect's work), read after `apply_effect`.
pub fn extra(g: &mut dyn Guest, this: u32, wk: u32, id: u8) -> Vec<u32> {
    match id {
        FOCUS => focus(g, this, wk),
        BLOOM_GLOW => bloom_glow(g, wk),
        STAR_GLARE => star_glare(g, wk),
        AFTER_IMAGE => after_image(g, wk),
        _ => None,
    }
    .unwrap_or_default()
}

/// A module's quadwords (`pBase`, `size`), as (low, high) u64 pairs.
fn module_qwords(g: &mut dyn Guest, wk: u32) -> Vec<(u64, u64)> {
    let module = g.read_u32(wk.wrapping_add(HDR_MODULE)) & 0x0fff_ffff;
    if module == 0 {
        return Vec::new();
    }
    let base = g.read_u32(module.wrapping_add(MODULE_BASE)) & 0x0fff_ffff;
    let size = (g.read_u16(module.wrapping_add(MODULE_SIZE)) as u32).min(0x4000);
    if base == 0 {
        return Vec::new();
    }
    (0..size).map(|q| (g.read_u64(base + q * 16), g.read_u64(base + q * 16 + 8))).collect()
}

/// A `trans_clut` IMAGE transfer's GIF tag (64 quadwords).
fn is_clut_tag(lo: u64) -> bool {
    lo & 0x7fff == 64 && (lo >> 58) & 3 == 2
}

/// The alphas of the CLUT whose IMAGE transfer's GIF tag is quadword `q`,
/// in index order (`trans_clut` 0x2b9920 uploads quadword `i` of the table
/// at `i ^ (n | n << 1)`, `n = (i ^ i >> 1) & 2`).
fn clut_alphas(qw: &[(u64, u64)], q: usize) -> Option<Vec<u32>> {
    let data = qw.get(q + 1..q + 65)?;
    let mut out = vec![0u32; 256];
    for (i, &(lo, hi)) in data.iter().enumerate() {
        let i = i as u32;
        let n = (i ^ (i >> 1)) & 2;
        let t = (i ^ (n | n << 1)) as usize;
        let words = [lo as u32, (lo >> 32) as u32, hi as u32, (hi >> 32) as u32];
        for (k, w) in words.iter().enumerate() {
            out[t * 4 + k] = w >> 24;
        }
    }
    Some(out)
}

/// Every CLUT the module uploads, in order.
fn module_cluts(g: &mut dyn Guest, wk: u32) -> Vec<Vec<u32>> {
    let qw = module_qwords(g, wk);
    let mut out = Vec::new();
    let mut q = 0;
    while q < qw.len() {
        if is_clut_tag(qw[q].0) {
            if let Some(c) = clut_alphas(&qw, q) {
                out.push(c);
            }
            q += 65;
        } else {
            q += 1;
        }
    }
    out
}

/// Focus (`screfc_focus` 0x2c1870):
/// `[1, power, color, scope, za_cache, depth CLUT alpha * 256, n, (x, y) * n]`
/// with the scope's fan (centre first, then the rim) in half-size GS
/// pixels as f32 bits (n = 0 without a scope).
fn focus(g: &mut dyn Guest, this: u32, wk: u32) -> Option<Vec<u32>> {
    let power = g.read_u32(wk + 0x24).min(64);
    let color = g.read_u32(wk + 0x28);
    let scope = g.read_u32(wk + 0x38);
    let detail = g.read_u32(wk + 0x20);
    let za_cache = u32::from(g.read_u8(this.wrapping_add(ZA_CACHE)));
    let cluts = module_cluts(g, wk);
    let depth = cluts.first()?.clone();
    let mut out = vec![1, power, color, u32::from(scope != 0), za_cache];
    out.extend(depth);
    if scope != 0 {
        // The fan in the module: PRIM 0x21d (triangle fan, Gouraud,
        // textured, context 2), then the centre's XYZ3 and the rim's XYZ2s
        // until the TEXFLUSH that ends it.
        let qw = module_qwords(g, wk);
        let start = qw.iter().position(|&(lo, hi)| hi == 0 && lo == 0x21d)?;
        let fan: Vec<u64> = qw[start + 1..]
            .iter()
            .take_while(|&&(_, hi)| hi != 0x3f)
            .filter(|&&(_, hi)| hi == 0x0d || hi == 0x05)
            .map(|&(lo, _)| lo)
            .collect();
        let n = fan.len();
        if n < 3 || n != detail as usize + 2 {
            return None;
        }
        out.push(n as u32);
        for xyz in fan {
            let x = ((xyz & 0xffff) as f32 - 0x7000 as f32) / 16.0;
            let y = ((xyz >> 16 & 0xffff) as f32 - 0x7900 as f32) / 16.0;
            out.extend([x.to_bits(), y.to_bits()]);
        }
    } else {
        out.push(0);
    }
    Some(out)
}

/// Bloom glow (`screfc_bloom_glow` 0x2de220):
/// `[1, feedback, detail, color, level CLUT alpha * 256, object CLUT alpha * 256]`.
fn bloom_glow(g: &mut dyn Guest, wk: u32) -> Option<Vec<u32>> {
    let color = g.read_u32(wk + 0x10);
    let feedback = g.read_u32(wk + 0x3c).min(64);
    let detail = g.read_u32(wk + 0x40);
    let cluts = module_cluts(g, wk);
    if cluts.len() < 2 {
        return None;
    }
    let mut out = vec![1, feedback, detail, color];
    out.extend(&cluts[0]);
    out.extend(&cluts[1]);
    Some(out)
}

/// After image (`screfc_after_image` 0x2d8b40):
/// `[1, count, c_rate, p_rate, power, attr, alpha CLUT alpha * 256,
/// object-id CLUT alpha * 256]`. `count` is the frames drawn since the
/// module was built (`update_after_image` 0x2d8a10: none accumulate the
/// trail on the first); `attr` bit 4 replaces instead of adding the trail.
fn after_image(g: &mut dyn Guest, wk: u32) -> Option<Vec<u32>> {
    let cluts = module_cluts(g, wk);
    if cluts.len() < 2 {
        return None;
    }
    let mut out = vec![
        1,
        g.read_u32(wk + 0x54),
        g.read_u32(wk + 0x48),
        g.read_u32(wk + 0x44),
        g.read_u8(wk + 0x4d) as u32,
        g.read_u16(wk + 4) as u32,
    ];
    out.extend(&cluts[0]);
    out.extend(&cluts[1]);
    Some(out)
}

/// The game's sine table (4096 entries per turn) that `sinf`/`cosf` in
/// the effect code read: index `f2i(651.8986 * r)`, cosine a quarter on.
const SIN_TABLE: u32 = 0x53e840;

fn table_index(r: Ps2F32) -> i32 {
    // `f2i`: the float added to 1.5 * 2^23, its bits read as an integer.
    (Ps2F32::from_bits(0x4b40_0000) + Ps2F32::from_bits(0x4422_f983) * r).to_bits() as i32
}

fn sinf(g: &mut dyn Guest, r: Ps2F32) -> Ps2F32 {
    Ps2F32::from_bits(g.read_u32(SIN_TABLE + ((table_index(r) & 0xfff) as u32) * 4))
}

fn cosf(g: &mut dyn Guest, r: Ps2F32) -> Ps2F32 {
    Ps2F32::from_bits(g.read_u32(SIN_TABLE + ((table_index(r).wrapping_add(0x400) & 0xfff) as u32) * 4))
}

/// Star glare (`screfc_star_glare` 0x2e0d70):
/// `[1, detail, color, feedback, dir_num, level CLUT alpha * 256,
/// object CLUT alpha * 256, (dx, dy) * dir_num, fix * feedback]`: per
/// direction the streak step (12.4 GS units, doubled each step), per step
/// the FIX its shifted copy is added with (`128 * attenuate ^ 2^i`).
fn star_glare(g: &mut dyn Guest, wk: u32) -> Option<Vec<u32>> {
    let color = g.read_u32(wk + 0x10);
    let dir_num = g.read_u32(wk + 0x3c);
    let dir_offset = g.read_u32(wk + 0x40);
    let scale = g.read_u32(wk + 0x44);
    let feedback = g.read_u32(wk + 0x48).min(16);
    let detail = g.read_u32(wk + 0x4c);
    let attenuate = Ps2F32::from_bits(g.read_u32(wk + 0x50));
    if dir_num == 0 || dir_num > 64 {
        return None;
    }
    let cluts = module_cluts(g, wk);
    if cluts.len() < 2 {
        return None;
    }
    let mut out = vec![1, detail, color, feedback, dir_num];
    out.extend(&cluts[0]);
    out.extend(&cluts[1]);
    let two = Ps2F32::from_bits(0x4000_0000);
    let pi = Ps2F32::from_bits(0x4049_0fdb);
    let mut a = (two * (pi * rt::f32_from_u32(dir_offset))) / Ps2F32::from_bits(0x43b4_0000);
    let aa = Ps2F32::from_bits(0x40c9_0fdb) / rt::f32_from_u32(dir_num);
    let sc = rt::f32_from_u32(scale);
    for _ in 0..dir_num {
        let dx = (sc * cosf(g, a)).to_i32();
        let dy = ((two * (sc * sinf(g, a))) / two).to_i32() >> ((detail ^ 1) & 31);
        out.extend([dx as u32, dy as u32]);
        a = a + aa;
    }
    let att = attenuate.to_f64() as f32;
    for i in 0..feedback {
        let p = Ps2F32::from_f32_bits(att.powf((1u32 << i) as f32));
        out.push(rt::u32_from_f32(Ps2F32::from_bits(0x4300_0000) * p) & 0xff);
    }
    Some(out)
}
