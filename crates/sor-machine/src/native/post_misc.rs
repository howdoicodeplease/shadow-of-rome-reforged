//! Guest-side values for the native water 18, procedural mist 19, cross
//! fade 20 and thermography 23 (`PostDraw::extra`; the passes are in
//! `sor-render` `post_misc.rs`).
//!
//! Per-frame values are read back from the marked places of the effect's
//! module (`pBase + mark[k] * 16`), where the game's build or per-frame
//! update wrote them, so the native pass draws from exactly what the game
//! computed:
//!
//! - mist 19 (`screfc_procedural_mist` 0x2c7060, update 0x2c6910):
//!   `[256 clut words (or none), 2048 noise words, octaves, (s0, t0, s1,
//!   t1) * octaves, (rgbaq, uv0, xyz0, uv1, xyz1) * 2]`. The CLUT is
//!   `make_clut` 0x2b9070 of the effect's colour and alpha keys; the noise
//!   is the 64x32 texture the module uploads; `s, t` (float bits) are each
//!   octave's texture corners this frame; then the two zooming layers: the
//!   vertex colour (alpha = layer weight) and the sprite's UV and XYZ
//!   corners (GS 12.4 words, offset 0x7000/0x7900 included).
//! - water 18: see [`water`] (the effect keeps no module: its draws are
//!   read from the frame's packet).
//! - cross fade 20: see [`cross_fade`].
//! - thermography 23: see [`thermography`].

use sor_sim::guest::Guest;

/// The effects that take values from [`extra`], a bit per `SCREFC_ID_*`.
pub const IDS: u32 = 1 << WATER | 1 << MIST | 1 << CROSS_FADE | 1 << THERMOGRAPHY;

const WATER: u8 = 18;
const MIST: u8 = 19;
const CROSS_FADE: u8 = 20;
const THERMOGRAPHY: u8 = 23;

/// `SCREFC_HDR::pModule`; `SCREFC_MODULE::pBase`, `size`, `mark[]`.
const HDR_MODULE: u32 = 0xc;
const MODULE_BASE: u32 = 0x8;
const MODULE_SIZE: u32 = 0xc;
const MODULE_MARK: u32 = 0x10;
const MARK_MAX: u32 = 504;
/// `classSCREFC::mEnv` (`za_level`, debug x2, scissor t, b, r, l).
const MENV: u32 = 0x78b4;

/// `PostDraw::extra` for effect `id` (`this`: the `classSCREFC`, `wk`:
/// the effect's work), read after `apply_effect`.
/// `direct`: where the draws went in the frame's packet when the effect
/// keeps no module (attr 0x1000; it then marks nothing).
pub fn extra(g: &mut dyn Guest, this: u32, wk: u32, id: u8, direct: Option<(u32, u32)>) -> Vec<u32> {
    let m = match (Module::read(g, wk), direct) {
        (Some(m), _) => m,
        (None, Some((start, end))) => Module { module: 0, base: start, size: (end - start) / 16 },
        _ => return Vec::new(),
    };
    match id {
        MIST => mist(g, this, wk, &m),
        WATER => water(g, wk, &m),
        CROSS_FADE => cross_fade(g, &m),
        THERMOGRAPHY => thermography(g, this, wk, &m),
        _ => None,
    }
    .unwrap_or_default()
}

/// The effect's module as the frame uses it: `pBase` and its size.
struct Module {
    module: u32,
    base: u32,
    size: u32,
}

impl Module {
    fn read(g: &mut dyn Guest, wk: u32) -> Option<Self> {
        let module = g.read_u32(wk + HDR_MODULE);
        if module == 0 {
            return None;
        }
        let base = g.read_u32(module + MODULE_BASE) & 0x0fff_ffff;
        let size = g.read_u16(module + MODULE_SIZE) as u32;
        (base != 0 && size != 0).then_some(Self { module, base, size })
    }

    /// Guest address of qword `q` of the module.
    fn q(&self, q: u32) -> u32 {
        self.base + q * 16
    }

    /// Qword index of mark `k`.
    fn mark(&self, g: &mut dyn Guest, k: u32) -> Option<u32> {
        if k >= MARK_MAX || self.module == 0 {
            return None;
        }
        let q = g.read_u16(self.module + MODULE_MARK + k * 2) as u32;
        (q < self.size).then_some(q)
    }

    /// The low word of qword `q` (an A+D data word, low half).
    fn lo(&self, g: &mut dyn Guest, q: u32) -> u32 {
        g.read_u32(self.q(q))
    }

    /// The first IMAGE upload of `qwc` quadwords after a TRXDIR write: the
    /// address of its data.
    fn upload(&self, g: &mut dyn Guest, qwc: u32) -> Option<u32> {
        for q in 0..self.size.saturating_sub(qwc + 1) {
            let a = self.q(q);
            if g.read_u32(a + 8) == 0x53 && g.read_u32(a + 12) == 0 {
                let (lo, hi) = (g.read_u32(a + 16), g.read_u32(a + 20));
                if lo & 0x7fff == qwc && (hi >> 26) & 3 == 2 {
                    return Some(a + 32);
                }
            }
        }
        None
    }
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

/// `make_clut` 0x2b9070: colour and alpha keys over 0..255 (None when
/// either has fewer than two keys: the game then leaves the old table).
fn make_clut(g: &mut dyn Guest, col: u32, col_t: u32, cnum: u32, alpha: u32, alpha_t: u32, anum: u32) -> Option<Vec<u32>> {
    if anum < 2 || cnum < 2 {
        return None;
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
    Some(out)
}

/// Procedural mist (SCREFC_PROCEDURAL_MIST: color +0x14, color_t +0x54,
/// color_num +0x64, alpha +0x68, alpha_t +0x78, alpha_num +0x88, octaves
/// +0x98, detail +0xa8).
fn mist(g: &mut dyn Guest, this: u32, wk: u32, m: &Module) -> Option<Vec<u32>> {
    let (cnum, anum) = (g.read_u32(wk + 0x64), g.read_u32(wk + 0x88));
    let mut out = make_clut(g, wk + 0x14, wk + 0x54, cnum, wk + 0x68, wk + 0x78, anum)?;
    let noise = m.upload(g, 0x200)?;
    out.extend((0..2048).map(|i| g.read_u32(noise + i * 4)));
    let octaves = g.read_u32(wk + 0x98).min(16);
    let w = 128u32 << g.read_u32(wk + 0xa8).min(2);
    let strips = (g.read_u32(this + MENV + 0x14) >> 6).min(16);
    if strips == 0 {
        return None;
    }
    out.push(octaves);
    let mut k = 0;
    for _ in 0..octaves {
        // Two ST writes a strip (each the sprite's corners); strip 0's.
        let (a, b) = (m.mark(g, k)?, m.mark(g, k + 1)?);
        for q in [a, b] {
            out.push(m.lo(g, q));
            out.push(g.read_u32(m.q(q) + 4));
        }
        k += 2 * (w >> 6);
    }
    for _ in 0..2 {
        // The layer's RGBAQ, then per strip XYZ3 and XYZ2 (each after its
        // UV write).
        let c = m.mark(g, k)?;
        let x0 = m.mark(g, k + 1)?;
        let x1 = m.mark(g, k + 2)?;
        out.push(m.lo(g, c));
        out.push(m.lo(g, x0 - 1));
        out.push(m.lo(g, x0));
        out.push(m.lo(g, x1 - 1));
        out.push(m.lo(g, x1));
        k += 1 + 2 * strips;
    }
    Some(out)
}

/// Water (SCREFC_WATER: object_id[10] +0x60, water_id +0x6c).
///
/// `[256 mask words, n, (xy, z) * n, v, (s, t, xy, z) * v]`: the mask is
/// the object-id table the distortion is drawn through (`make_clut`
/// 0x2b9470 of `object_id`, alpha bit 7 flipped: a pixel whose frame
/// alpha looks up 0 is drawn), then the water plane's polygon clipped to
/// the view (its pixels in front of the scene get the water's object id),
/// then the distortion mesh (a triangle strip, REGLIST ST + XYZ2). `xy` =
/// GS XYZ x | y << 16 (12.4, with the 0x7000/0x7900 offset), `s, t` float
/// bits.
fn water(g: &mut dyn Guest, wk: u32, m: &Module) -> Option<Vec<u32>> {
    let id = |g: &mut dyn Guest, k: u32| (g.read_u8(wk + 0x60 + k) as u32) << 24;
    let mut out = vec![0u32; 256];
    let fill = id(g, 6);
    for o in out.iter_mut().take(129) {
        *o = fill;
    }
    for k in 0..8 {
        out[248 + k] = id(g, k as u32);
    }
    let (i8, i9) = (id(g, 8), id(g, 9));
    for i in 60..=118 {
        out[i | 0x80] = i8;
    }
    for i in 1..=59 {
        out[i | 0x80] = i9;
    }
    for o in out.iter_mut() {
        *o ^= 0x8000_0000;
    }
    // The plane: PRIM 773 (fan), RGBAQ, then XYZ2 per vertex (A+D).
    let mut plane = Vec::new();
    if g.read_u32(wk + 0x6c) != 0 {
        let mut q = 0;
        while q + 2 < m.size {
            let a = m.q(q);
            if g.read_u32(a + 8) == 0 && g.read_u32(a) == 773 && g.read_u32(a + 24) == 1 {
                let mut k = q + 2;
                while k < m.size && g.read_u32(m.q(k) + 8) == 5 && plane.len() < 64 {
                    plane.push((m.lo(g, k), g.read_u32(m.q(k) + 4)));
                    k += 1;
                }
                break;
            }
            q += 1;
        }
    }
    out.push(plane.len() as u32);
    for (xy, z) in plane {
        out.push(xy);
        out.push(z);
    }
    // The mesh: a REGLIST GIF tag (FLG 1, NREG 2, REGS ST, XYZ2), NLOOP
    // vertices of one qword each.
    let mut mesh = None;
    for q in 0..m.size {
        let a = m.q(q);
        let hi = g.read_u32(a + 4);
        if (hi >> 26) & 3 == 1 && hi >> 28 == 2 && g.read_u32(a + 8) == 0x52 {
            let n = g.read_u32(a) & 0x7fff;
            mesh = Some((q + 1, n.min(m.size - q - 1).min(8192)));
            break;
        }
    }
    let (q0, n) = mesh?;
    out.push(n);
    for k in 0..n {
        let a = m.q(q0 + k);
        out.push(g.read_u32(a));
        out.push(g.read_u32(a + 4));
        out.push(g.read_u32(a + 8));
        out.push(g.read_u32(a + 12));
    }
    Some(out)
}

/// Cross fade: `[fix]`, the blend weight `update_cross_fade` (0x2bded0)
/// wrote at the module's mark this frame (rate * alpha, 0 while no
/// capture is ready).
fn cross_fade(g: &mut dyn Guest, m: &Module) -> Option<Vec<u32>> {
    let q = m.mark(g, 0)?;
    Some(vec![g.read_u32(m.q(q) + 4)])
}

/// Thermography: `[stage]`, the game's debug word 0x4b1d9c that
/// `screfc_thermography` (0x2daeb0) stops at. Nothing in the game writes
/// it (bss, 0), and at 0 the module only fills a work buffer (depth table
/// into the alpha of page 136, at half size) that no later pass reads:
/// nothing reaches the picture. The later stages (the false-colour heat
/// picture, feedback blur and noise) are unreachable in the retail game.
fn thermography(g: &mut dyn Guest, _this: u32, _wk: u32, _m: &Module) -> Option<Vec<u32>> {
    Some(vec![g.read_u32(0x4b_1d9c)])
}
