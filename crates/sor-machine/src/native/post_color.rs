//! Guest-side values for the native gradation fog 5, random noise 11,
//! colour correction 16 and heat haze 17 (`PostDraw::extra`; the passes are
//! in `sor-render` `post_color.rs`).
//!
//! The tables are worked out here, with the game's own integer and PS2
//! float rules, because the game only builds them when an effect's module
//! is (re)made, and keeps them in the scratchpad or on its stack:
//! - fog 5: the colour table by depth level (`screfc_gradation_fog`
//!   0x2c04c0), 256 words as the game uploads them.
//! - colour correction 16: the colour table by green (`make_clut` 0x2b9070),
//!   256 words (none when the effect has fewer than two keys).
//! - heat haze 17: the alpha table by depth level (256 words), then the
//!   mesh `update_heat_haze` (0x2cd950) wrote into the module this frame:
//!   a count, then per vertex `s`, `t` (float bits), `x`, `y` (GS 12.4,
//!   offset included) and `z`.
//! - random noise 11: the 64x32 noise texture the module uploads (2048
//!   words), then a tile count and per tile the texture offset `u`, `v`
//!   `update_random_noise` (0x2c5350) wrote this frame.
//! - gamma 21: the table the module uploads (256 words, read back from the
//!   module so the game's own `powf` made it), then the channels its
//!   passes write (bit 0 red, 1 green, 2 blue).

use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

/// The effects that take values from [`extra`], a bit per `SCREFC_ID_*`.
pub const IDS: u32 = 1 << 5 | 1 << 11 | 1 << 16 | 1 << 17 | 1 << 21;

/// `classSCREFC::mEnv` (`za_level` first) and `mFrame`.
const MENV: u32 = 0x78b4;
const MFRAME: u32 = 0x7848;
/// `SCREFC_HDR::pModule`; `SCREFC_MODULE::size`, `mark`.
const HDR_MODULE: u32 = 0xc;
const MODULE_SIZE: u32 = 0xc;
const MODULE_MARK: u32 = 0x10;
/// Camera near and far (`zbuf_to_z`).
const NEAR: u32 = 0x4e4820;
const FAR: u32 = 0x4e4824;

/// `PostDraw::extra` for effect `id` (`this`: the `classSCREFC`, `wk`:
/// the effect's work), read after `apply_effect`.
pub fn extra(g: &mut dyn Guest, this: u32, wk: u32, id: u8) -> Vec<u32> {
    match id {
        5 => fog_table(g, this, wk),
        16 => {
            // SCREFC_COLOR_CORRECTION: color +0x14, color_t +0x54,
            // color_num +0x64, alpha +0x68, alpha_t +0x78, alpha_num +0x88.
            let (cnum, anum) = (g.read_u32(wk + 0x64), g.read_u32(wk + 0x88));
            make_clut(g, wk + 0x14, wk + 0x54, cnum, wk + 0x68, wk + 0x78, anum)
        }
        17 => {
            let mut out = haze_table(g, this, wk);
            out.extend(haze_mesh(g, this, wk));
            out
        }
        11 => noise(g, this, wk),
        21 => gamma(g, wk).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// `zbuf_to_z` of the fog and haze: the view depth of depth level `idx`.
fn zbuf_to_z(g: &mut dyn Guest, idx: u8) -> Ps2F32 {
    let z = (((idx as i32) ^ 255) << 8 | 255) as u32;
    let zmax = Ps2F32::from_bits(0x4b7fffff);
    let zmin = Ps2F32::from_bits(0x3f800000);
    let n = Ps2F32::from_bits(g.read_u32(NEAR));
    let f = Ps2F32::from_bits(g.read_u32(FAR));
    let d = f - n;
    let b = (-(zmin.mul_sub(f, zmax * n))) / d;
    let a = (n * (f * (zmax - zmin))) / d;
    a / (sor_sim::rt::f32_from_u32(z) - b)
}

/// `z_rate`: 0..255 across `s`..`e` (not clamped).
fn z_rate(z: Ps2F32, s: Ps2F32, e: Ps2F32) -> i32 {
    (Ps2F32::from_bits(0x437f0000) * ((z - s) / (e - s))).to_i32()
}

/// A colour key's channel interpolation, the game's way (unsigned, so a
/// falling channel wraps exactly as on the PS2).
fn lerp_u(c0: u32, c1: u32, shift: u32, d: i32) -> u32 {
    let a = (c0 >> shift) & 255;
    let b = (c1 >> shift) & 255;
    a.wrapping_add((d as u32).wrapping_mul(b.wrapping_sub(a)) >> 7)
}

/// Where `t` falls among the keys `keys[0..num]`: the key before, the key
/// and the 0..128 weight between them, or None past the last key.
fn key(g: &mut dyn Guest, keys: u32, num: u32, t: i32) -> Option<(u32, u32, i32)> {
    for j in 0..num.min(16) {
        let kj = g.read_u8(keys + j) as i32;
        if t <= kj {
            let k = j.saturating_sub(1);
            let kk = g.read_u8(keys + k) as i32;
            let d = if t == kk { 0 } else { ((t - kk) << 7).wrapping_div(kj - kk) };
            return Some((k, j, d));
        }
    }
    None
}

/// The gradation fog's colour table (SCREFC_GRADATION_FOG: start_z +0x10,
/// end_z +0x14, color +0x18, color_t +0x58, color_num +0x68, alpha +0x6c,
/// alpha_t +0x7c, alpha_num +0x8c).
fn fog_table(g: &mut dyn Guest, this: u32, wk: u32) -> Vec<u32> {
    let levels = (g.read_u32(this + MENV) << 5).min(256);
    let (s, e) = (Ps2F32::from_bits(g.read_u32(wk + 0x10)), Ps2F32::from_bits(g.read_u32(wk + 0x14)));
    let (cnum, anum) = (g.read_u32(wk + 0x68), g.read_u32(wk + 0x8c));
    let mut out = vec![0u32; 256];
    for i in 0..levels {
        let z = zbuf_to_z(g, i as u8);
        let t = z_rate(z, s, e).clamp(0, 255);
        let (mut tr, mut tg, mut tb, mut ta) = (128u32, 128u32, 128u32, 128u32);
        if let Some((k, j, d)) = key(g, wk + 0x58, cnum, t) {
            let (c0, c1) = (g.read_u32(wk + 0x18 + k * 4), g.read_u32(wk + 0x18 + j * 4));
            tr = lerp_u(c0, c1, 0, d);
            tg = lerp_u(c0, c1, 8, d);
            tb = lerp_u(c0, c1, 16, d);
        }
        if let Some((k, j, d)) = key(g, wk + 0x7c, anum, t) {
            let (a0, a1) = (g.read_u8(wk + 0x6c + k) as i32, g.read_u8(wk + 0x6c + j) as i32);
            ta = a0.wrapping_add(d.wrapping_mul(a1 - a0) >> 7) as u32;
        }
        out[i as usize] = (ta << 24).wrapping_add((tb << 16).wrapping_add(tr.wrapping_add(tg << 8)));
    }
    out
}

/// `make_clut` 0x2b9070: colour and alpha keys over 0..255 (nothing when
/// either has fewer than two keys: the game then leaves the old table).
fn make_clut(g: &mut dyn Guest, col: u32, col_t: u32, cnum: u32, alpha: u32, alpha_t: u32, anum: u32) -> Vec<u32> {
    if anum < 2 || cnum < 2 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(256);
    for i in 0..256i32 {
        let (mut tr, mut tg, mut tb, mut ta) = (128u32, 128u32, 128u32, 0u32);
        if let Some((k, j, d)) = key(g, col_t, cnum, i) {
            let (c0, c1) = (g.read_u32(col + k * 4), g.read_u32(col + j * 4));
            tr = lerp_u(c0, c1, 0, d);
            tg = lerp_u(c0, c1, 8, d);
            tb = lerp_u(c0, c1, 16, d);
        }
        if let Some((k, j, d)) = key(g, alpha_t, anum, i) {
            let (a0, a1) = (g.read_u8(alpha + k) as i32, g.read_u8(alpha + j) as i32);
            ta = a0.wrapping_add(d.wrapping_mul(a1 - a0) >> 7) as u32;
        }
        out.push(tr.wrapping_add(tg << 8).wrapping_add(tb << 16).wrapping_add(ta << 24));
    }
    out
}

/// The heat haze's alpha table by depth level (SCREFC_HEAT_HAZE: start_z
/// +0x24, end_z +0x28, alpha +0x2c, alpha_t +0x3c, alpha_num +0x4c).
fn haze_table(g: &mut dyn Guest, this: u32, wk: u32) -> Vec<u32> {
    let levels = (g.read_u32(this + MENV) << 5).min(256);
    let (s, e) = (Ps2F32::from_bits(g.read_u32(wk + 0x24)), Ps2F32::from_bits(g.read_u32(wk + 0x28)));
    let anum = g.read_u32(wk + 0x4c);
    let mut out = vec![0u32; 256];
    for i in 0..levels {
        let z = zbuf_to_z(g, i as u8);
        let t = z_rate(z, s, e).clamp(0, 255);
        let mut ta = 128u32;
        if let Some((k, j, d)) = key(g, wk + 0x3c, anum, t) {
            let (a0, a1) = (g.read_u8(wk + 0x2c + k) as i32, g.read_u8(wk + 0x2c + j) as i32);
            ta = a0.wrapping_add(d.wrapping_mul(a1 - a0) >> 7) as u32;
        }
        out[i as usize] = ta << 24;
    }
    out
}

/// The effect's module and the buffer of it the frame packet calls this
/// frame (`pData[mFrame]`), or zeros.
fn module_base(g: &mut dyn Guest, this: u32, wk: u32) -> (u32, u32) {
    let module = g.read_u32(wk + HDR_MODULE);
    if module == 0 {
        return (0, 0);
    }
    let frame = g.read_u32(this + MFRAME) & 1;
    (module, g.read_u32(module + frame * 4) & 0x0fff_ffff)
}

/// The heat haze mesh as `update_heat_haze` wrote it into the module: rows
/// of a triangle strip (two vertices per column, then two that join the
/// next row), from the module's first mark (SCREFC_HEAT_HAZE: detail_h
/// +0x50, detail_v +0x54).
fn haze_mesh(g: &mut dyn Guest, this: u32, wk: u32) -> Vec<u32> {
    let (module, base) = module_base(g, this, wk);
    if base == 0 {
        return vec![0];
    }
    let th = 1i32 << g.read_u32(wk + 0x50).min(9);
    let tv = 1i32 << g.read_u32(wk + 0x54).min(9);
    let rows = (224 + tv) / tv + 1;
    let cols = (0x200 + th) / th + 1;
    let n = (rows * (cols * 2 + 2)) as u32;
    let mut p = base + g.read_u16(module + MODULE_MARK) as u32 * 16;
    let mut out = Vec::with_capacity(1 + n as usize * 5);
    out.push(n);
    for _ in 0..n {
        let xy = g.read_u32(p + 8);
        out.push(g.read_u32(p));
        out.push(g.read_u32(p + 4));
        out.push(xy & 0xffff);
        out.push(xy >> 16);
        out.push(g.read_u32(p + 12));
        p += 16;
    }
    out
}

/// The random noise's texture and this frame's tile offsets
/// (SCREFC_RANDOM_NOISE: scale_x +0x24, scale_y +0x28).
fn noise(g: &mut dyn Guest, this: u32, wk: u32) -> Vec<u32> {
    let (module, base) = module_base(g, this, wk);
    if base == 0 {
        return Vec::new();
    }
    // The upload: TRXDIR (A+D register 0x53), then an IMAGE tag of 0x200
    // quadwords: the 64x32 texture.
    let size = g.read_u16(module + MODULE_SIZE) as u32;
    let mut texels = None;
    for q in 0..size.saturating_sub(0x201) {
        let a = base + q * 16;
        if g.read_u32(a + 8) == 0x53 && g.read_u32(a + 12) == 0 {
            let (lo, hi) = (g.read_u32(a + 16), g.read_u32(a + 20));
            if lo & 0x7fff == 0x200 && (hi >> 26) & 3 == 2 {
                texels = Some(a + 32);
                break;
            }
        }
    }
    let Some(texels) = texels else {
        return Vec::new();
    };
    let sw = g.read_u32(wk + 0x24).wrapping_shl(6) / 100;
    let sh = g.read_u32(wk + 0x28).wrapping_shl(5) / 100;
    if sw == 0 || sh == 0 {
        return Vec::new();
    }
    let mut out: Vec<u32> = (0..2048).map(|i| g.read_u32(texels + i * 4)).collect();
    let tiles = (0x200u32.div_ceil(sw) * 224u32.div_ceil(sh)).min(252);
    out.push(tiles);
    for t in 0..tiles {
        // Two marks a tile: the two UV writes of its first sprite.
        let mark = g.read_u16(module + MODULE_MARK + t * 4) as u32;
        let uv = g.read_u32(base + mark * 16);
        out.push((uv & 0xffff).wrapping_sub(8) >> 4);
        out.push((uv >> 16).wrapping_sub(8) >> 4);
    }
    out
}

/// Gamma correct (`screfc_gamma_correct` 0x2bdb70): per channel, the
/// channel is moved into the alpha byte (`rgb_to_alpha` 0x2bd0e0) and drawn
/// back as an 8-bit index through the table (`trans_alpha` 0x2bba90) with
/// only that channel open in FRAME_2's mask. All three passes use the
/// same table (entry `i` = r | g << 8 | b << 16 | i << 24).
fn gamma(g: &mut dyn Guest, wk: u32) -> Option<Vec<u32>> {
    use super::post_glow::{clut_at, is_clut_tag, module_qwords};
    let qw = module_qwords(g, wk);
    let mut table: Option<Vec<u32>> = None;
    let mut clut: Option<Vec<u32>> = None;
    let mut open = 0u32;
    let mut q = 0;
    while q < qw.len() {
        let (lo, hi) = qw[q];
        if is_clut_tag(lo) {
            clut = clut_at(&qw, q);
            q += 65;
            continue;
        }
        // FRAME_2 (A+D register 0x4d) of the 512-wide frame at page 0.
        if hi == 0x4d && lo as u32 == 0x8_0000 {
            let c = clut.clone()?;
            if table.as_ref().is_some_and(|t| *t != c) {
                return None;
            }
            table = Some(c);
            let mask = (lo >> 32) as u32;
            for k in 0..3 {
                if (mask >> (8 * k)) & 0xff == 0 {
                    open |= 1 << k;
                }
            }
        }
        q += 1;
    }
    let mut out = table?;
    out.push(open);
    Some(out)
}
