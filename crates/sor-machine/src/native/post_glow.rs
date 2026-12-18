//! Guest-side values for the native directional glow 7, light scattering
//! 12, light glare 13 and lens flare 14 (`PostDraw::extra`; the passes are
//! in `sor-render` `post_glow.rs` and `post_glare.rs`).
//!
//! Glare and flare move every frame: their per-frame update
//! (`update_light_glare` 0x2d3a50, `update_lens_flare` 0x2d1830) projects
//! the light and writes the results into marked places of the effect's
//! module (`screfc_pkt_add`: `pBase + mark[mark_pt++] * 16`). Those
//! values are read back here, in the order the update wrote them, so the
//! native pass draws from exactly what the game computed:
//!
//! Light scattering 12 is described at [`scattering`]. For glare and flare,
//! `extra` = `[2, u1, v1, u2, v2, z, ta1, nclut, clut * nclut, prims, (kind, n, (rgba, xy) * n) * prims]`
//! - `u1, v1, u2, v2`: the occlusion box (12.4 GS pixels, no offset);
//! - `z`: the light's depth (GS z units), tested GEQUAL against the depth
//!   buffer over the box;
//! - `ta1`: what a visible sample counts (255, or 255 * how much the
//!   light faces the camera for the flare);
//! - `clut`: the 256-entry cover CLUT (RGBA) the module uploads, in index
//!   order (0 if not found): the table the module was built with, which
//!   in snapshots from before the trans_clut alignment fix is not the one
//!   `make_clut` gives now;
//! - prims: 5 = triangle fan (the glare), 4 = triangle strip (each lens
//!   flare); `xy` = GS XYZ x | y << 16 (12.4, with the 0x7000/0x7900
//!   offset), `rgba` = vertex colour.

use sor_sim::guest::Guest;

/// The effects that take values from [`extra`], a bit per `SCREFC_ID_*`.
pub const IDS: u32 = 1 << LIGHT_SCATTERING | 1 << LIGHT_GLARE | 1 << LENS_FLARE;

const LIGHT_SCATTERING: u8 = 12;
const LIGHT_GLARE: u8 = 13;
const LENS_FLARE: u8 = 14;

/// `SCREFC_HDR::pModule`; `SCREFC_MODULE::pBase`, `mark_pt`, `mark[]`.
const HDR_MODULE: u32 = 0xc;
const MODULE_BASE: u32 = 0x8;
const MODULE_MARK_PT: u32 = 0xe;
const MODULE_MARK: u32 = 0x10;
const MARK_MAX: u32 = 504;
const MODULE_SIZE: u32 = 0xc;

/// `PostDraw::extra` for effect `id` (`this`: the `classSCREFC`, `wk`:
/// the effect's work), read after `apply_effect`.
pub fn extra(g: &mut dyn Guest, _this: u32, wk: u32, id: u8) -> Vec<u32> {
    // attr 0x800: the update found the light off screen or hidden.
    if g.read_u16(wk.wrapping_add(4)) & 0x800 != 0 {
        return Vec::new();
    }
    let Some(marks) = Marks::read(g, wk) else { return Vec::new() };
    match id {
        LIGHT_SCATTERING => scattering(g, wk, &marks),
        LIGHT_GLARE => glare(g, wk, &marks),
        LENS_FLARE => flare(g, wk, &marks),
        _ => None,
    }
    .unwrap_or_default()
}

/// The module's marks the update wrote this frame (guest addresses).
struct Marks(Vec<u32>);

impl Marks {
    fn read(g: &mut dyn Guest, wk: u32) -> Option<Self> {
        let module = g.read_u32(wk.wrapping_add(HDR_MODULE)) & 0x0fff_ffff;
        if module == 0 {
            return None;
        }
        let base = g.read_u32(module.wrapping_add(MODULE_BASE)) & 0x0fff_ffff;
        let n = g.read_u16(module.wrapping_add(MODULE_MARK_PT)) as u32;
        if base == 0 || n == 0 || n > MARK_MAX {
            return None;
        }
        let at = (0..n)
            .map(|k| base.wrapping_add(g.read_u16(module.wrapping_add(MODULE_MARK + 2 * k)) as u32 * 16))
            .collect();
        Some(Marks(at))
    }

    /// The data word written at mark `k`.
    fn data(&self, g: &mut dyn Guest, k: usize) -> Option<u64> {
        Some(g.read_u64(*self.0.get(k)?))
    }
}

/// The common head: box (UV marks `uv`, `uv + 1`), z (mark 2), ta1.
fn head(g: &mut dyn Guest, m: &Marks, uv: usize, ta1: u32) -> Option<Vec<u32>> {
    let a = m.data(g, uv)?;
    let b = m.data(g, uv + 1)?;
    let z = (m.data(g, 2)? >> 32) as u32;
    Some(vec![
        2,
        (a & 0xffff) as u32,
        (a >> 16 & 0xffff) as u32,
        (b & 0xffff) as u32,
        (b >> 16 & 0xffff) as u32,
        z,
        ta1,
    ])
}

/// A module's quadwords (`pBase`, `size`), as (low, high) u64 pairs.
pub(super) fn module_qwords(g: &mut dyn Guest, wk: u32) -> Vec<(u64, u64)> {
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

/// The CLUT of a `trans_clut` IMAGE transfer whose GIF tag is quadword `q`.
pub(super) fn clut_at(qw: &[(u64, u64)], q: usize) -> Option<Vec<u32>> {
    let data = qw.get(q + 1..q + 65)?;
    let mut out = vec![0u32; 256];
    for (i, &(lo, hi)) in data.iter().enumerate() {
        let i = i as u32;
        let n = (i ^ (i >> 1)) & 2;
        let t = (i ^ (n | n << 1)) as usize;
        out[t * 4..t * 4 + 4].copy_from_slice(&[lo as u32, (lo >> 32) as u32, hi as u32, (hi >> 32) as u32]);
    }
    Some(out)
}

pub(super) fn is_clut_tag(lo: u64) -> bool {
    lo & 0x7fff == 64 && (lo >> 58) & 3 == 2
}

/// Light scattering (`screfc_light_scattering` 0x2c36f0): per colour
/// channel the frame is scaled by a table of the depth level
/// (extinction, `ALPHA` 0x89 with that channel's FRAME mask open; equal
/// channels share a pass), then a grid of 8 x 7 cells adds the sky's
/// scattered colour (vertex colours, rewritten each frame by
/// `update_light_scattering` 0x2c3070 at the module's marks) modulated by a
/// last table of the depth level (`128 - extinction`).
///
/// `extra` = `[3, passes, (frame mask, clut[256]) * passes, 224 * (r, g, b, a)]`;
/// the last pass (mask 0xff000000) is the in-scatter one.
fn scattering(g: &mut dyn Guest, wk: u32, m: &Marks) -> Option<Vec<u32>> {
    const CELLS: usize = 8 * 7 * 4;
    if m.0.len() != CELLS {
        return None;
    }
    let qw = module_qwords(g, wk);
    let mut passes: Vec<(u32, Vec<u32>)> = Vec::new();
    let mut clut: Option<Vec<u32>> = None;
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
            passes.push(((lo >> 32) as u32, clut.clone()?));
        }
        q += 1;
    }
    if passes.len() < 2 || passes.len() > 4 || passes.last()?.0 != 0xff00_0000 {
        return None;
    }
    let mut out = vec![3, passes.len() as u32];
    for (mask, c) in &passes {
        out.push(*mask);
        out.extend(c);
    }
    for &at in &m.0 {
        out.extend((0..4).map(|k| g.read_u32(at + 4 * k) & 0xff));
    }
    Some(out)
}

/// The cover CLUT the module uploads (`trans_clut` 0x2b9920: a 16x16 CT32
/// IMAGE transfer of 64 quadwords, quadword `i` holding the table's
/// quadword `i ^ (n | n << 1)`, `n = (i ^ i >> 1) & 2`), in index order.
fn module_clut(g: &mut dyn Guest, wk: u32) -> Vec<u32> {
    let qw = module_qwords(g, wk);
    (0..qw.len()).find(|&q| is_clut_tag(qw[q].0)).and_then(|q| clut_at(&qw, q)).unwrap_or_default()
}

/// `head` plus the module's cover CLUT.
fn head_clut(g: &mut dyn Guest, wk: u32, m: &Marks, uv: usize, ta1: u32) -> Option<Vec<u32>> {
    let mut out = head(g, m, uv, ta1)?;
    let clut = module_clut(g, wk);
    out.push(clut.len() as u32);
    out.extend(clut);
    Some(out)
}

/// Light glare: marks 0-3 the occlusion sprites, 4-5 their UVs, 6 the fan
/// centre, then `detail + 1` rim points.
fn glare(g: &mut dyn Guest, wk: u32, m: &Marks) -> Option<Vec<u32>> {
    let detail = g.read_u32(wk.wrapping_add(0x5c));
    if detail == 0 || detail > 256 || m.0.len() < 8 + detail as usize {
        return None;
    }
    let (cin, cout) = (g.read_u32(wk.wrapping_add(0x20)), g.read_u32(wk.wrapping_add(0x24)));
    let mut out = head_clut(g, wk, m, 4, 0xff)?;
    out.extend([1, 5, detail + 2]);
    for k in 0..detail as usize + 2 {
        let xy = m.data(g, 6 + k)? as u32;
        out.extend([if k == 0 { cin } else { cout }, xy]);
    }
    Some(out)
}

/// Lens flare: marks 0-3 the occlusion sprites, 4 TEXA (TA1 = 255 * how
/// much the light faces the camera), 5-6 the UVs; then per flare its TEST
/// (ALWAYS = drawn) and the start of its ring strip, whose vertices the
/// update rewrote in place (colour at +0, XYZ2 at +8, 16 bytes each).
fn flare(g: &mut dyn Guest, wk: u32, m: &Marks) -> Option<Vec<u32>> {
    let ta1 = ((m.data(g, 4)? >> 32) & 0xff) as u32;
    let mut out = head_clut(g, wk, m, 5, ta1)?;
    let num = g.read_u32(wk.wrapping_add(0x38)).min(32);
    let prims_at = out.len();
    out.push(0);
    let mut prims = 0;
    let mut k_mark = 7;
    for k in 0..num {
        let map = wk.wrapping_add(0x3c + 4 * k);
        let shape = g.read_u8(map.wrapping_add(2)) as u32;
        if shape >= 10 {
            return None;
        }
        let test = m.data(g, k_mark)? as u32;
        let start = *m.0.get(k_mark + 1)?;
        k_mark += 2;
        if test != 0x30000 {
            continue;
        }
        let ps = wk.wrapping_add(0xbc + shape * 0x18);
        let detail = g.read_u8(ps.wrapping_add(0x14)) as u32;
        let rings = (0..3)
            .filter(|&j| g.read_u8(ps.wrapping_add(0x10 + j)) != g.read_u8(ps.wrapping_add(0x11 + j)))
            .count() as u32;
        let n = rings * 2 * (detail + 1);
        if n == 0 || detail == 0 {
            continue;
        }
        out.extend([4, n]);
        for v in 0..n {
            let at = start.wrapping_add(16 * v);
            out.extend([g.read_u32(at), g.read_u32(at.wrapping_add(8))]);
        }
        prims += 1;
    }
    out[prims_at] = prims;
    Some(out)
}
