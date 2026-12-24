//! PC option: longer draw distance and detailed models further away.
//!
//! The game decides per model, in `classMODEL::parts_disp_set` (0x150030),
//! which level of detail to show from the camera distance: the detailed
//! parts up to `Midd`, a cross-fade, the far parts beyond, nothing past the
//! clip owner's distance. Level geometry parts are dropped by
//! `classSCR::clipping` (0x224d40) when the camera is further than the
//! part's own `mDist`. All of that is drawing only: the results feed the
//! model's part attributes and the draw packets, never game logic.
//!
//! [`DRAW_DISTANCE`] scales those distances (in percent; 100 = the
//! original). At 100 both ports run the translated originals unchanged, so
//! RAM stays bit-exact with both options off.
//!
//! - `parts_disp_set`: its `Midd` and far distances are multiplied by
//!   `prj_rate2 = (0x5232e0 / 0x5232ec)^2` (the projection's zoom), and
//!   nothing else in the call reads 0x5232e0; scaling that value by `k` for
//!   the call (restored right after) scales both distances by `k`. The near
//!   fade (`Near`/`Wipe`, models close to the camera) is not touched.
//! - [`FULL_DETAIL`]: a model whose detailed parts have more vertices than
//!   its far ones never swaps. The game has a flag for that itself
//!   (`mAttribute` 0x400, no far version; cutscenes do the same through
//!   `classSYSTEM::mAttr`), set here for the call. The PS2 swap starts at
//!   720 units (7 m), where a person is still a quarter of the picture's
//!   height; the vertices this adds are a few thousand a scene.
//! - `clipping`: the distance test uses `(mDist + radius) * k`. Its room
//!   masks (`CLIP_GROUP`) are visibility, not distance, and stay as they
//!   are.

#![allow(clippy::all)]

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::gen::GenPort;
use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

/// Draw distance scale in percent (100 = original).
pub static DRAW_DISTANCE: AtomicU32 = AtomicU32::new(100);

/// Models keep their detailed parts at any distance.
pub static FULL_DETAIL: AtomicBool = AtomicBool::new(false);

/// The projection zoom read by `parts_disp_set` (numerator of `prj_rate`).
const PRJ_RATE_NUM: u32 = 0x5232e0;
/// `mAttribute`: the model has no far version.
const NO_FAR: u32 = 0x400;
/// Part attributes: shown near, shown far.
const DETAILED: u32 = 0x100_0000;
const FAR: u32 = 0x200_0000;
/// `CAMERA_WORK::mPos`.
const CAMERA_POS: u32 = 0x4c8b40;

pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x150030,
        name: "parts_disp_set__10classMODELFv",
        run: run_150030,
    },
    GenPort {
        addr: 0x224d40,
        name: "clipping__8classSCRFP15PARTS_CLIP_WORKP13MD_PARTS_WORKUi",
        run: run_224d40,
    },
];

/// The scale, or `None` at the original distance. `SOR_DRAW_DISTANCE`
/// (percent) overrides the setting, for tests.
pub fn scale() -> Option<f32> {
    use std::sync::OnceLock;
    static ENV: OnceLock<Option<u32>> = OnceLock::new();
    let env = *ENV.get_or_init(|| std::env::var("SOR_DRAW_DISTANCE").ok().and_then(|v| v.trim().parse().ok()));
    let pct = env.unwrap_or_else(|| DRAW_DISTANCE.load(Ordering::Relaxed));
    (pct != 100 && pct > 0).then(|| pct.min(10_000) as f32 / 100.0)
}

fn arg(int: &[u64], i: usize) -> u32 {
    int.get(i).copied().unwrap_or(0) as u32
}

fn run_150030(g: &mut dyn Guest, int: &[u64], _float: &[Ps2F32]) -> (u64, Ps2F32) {
    let this = arg(int, 0);
    // The flag is read from the model that carries this one (robes, armour).
    let owner = match g.read_u32(this + 0x120) {
        0 => this,
        o => o,
    };
    let attr = g.read_u32(owner);
    let keep = full_detail() && attr & NO_FAR == 0 && far_is_simpler(g, this);
    if keep {
        g.write_u32(owner, attr | NO_FAR);
    }
    pick_parts(g, this);
    if keep {
        let now = g.read_u32(owner);
        g.write_u32(owner, now & !NO_FAR);
    }
    (0, Ps2F32::ZERO)
}

/// [`FULL_DETAIL`]; `SOR_FULL_DETAIL` (0 or 1) overrides it, for tests.
fn full_detail() -> bool {
    use std::sync::OnceLock;
    static ENV: OnceLock<Option<bool>> = OnceLock::new();
    ENV.get_or_init(|| std::env::var("SOR_FULL_DETAIL").ok().map(|v| v.trim() != "0")).unwrap_or_else(|| FULL_DETAIL.load(Ordering::Relaxed))
}

/// The model's detailed parts have more vertices than its far ones (some
/// models have the same parts in both, a few more in the far one).
fn far_is_simpler(g: &mut dyn Guest, this: u32) -> bool {
    let (parts, num, module) = (g.read_u32(this + 0x7c), g.read_u16(this + 0x68) as u32, g.read_u32(this + 0x78));
    let (mut near, mut far) = (0u32, 0u32);
    for p in 0..num {
        let part = parts + p * 0x180;
        let lod = g.read_u32(part + 4) & (DETAILED | FAR);
        // In both, or in neither: no difference. Unused parts don't count.
        if lod == 0 || lod == DETAILED | FAR || g.read_u8(module + 0x10 + p * 0x50 + 0x18) & 1 == 0 {
            continue;
        }
        let groups = g.read_u32(part + 0x14);
        for i in 0..g.read_u8(part + 1) as u32 {
            let group = g.read_u32(groups + i * 8);
            if group != 0 {
                let n = g.read_u16(group) as u32;
                if lod == DETAILED { near += n } else { far += n }
            }
        }
    }
    near > far
}

fn pick_parts(g: &mut dyn Guest, this: u32) {
    match scale() {
        None => crate::gen::c_model::parts_disp_set_150030(g, this),
        Some(k) => {
            let old = g.read_u32(PRJ_RATE_NUM);
            let v = f32::from_bits(old) * k;
            if v.is_finite() && v != 0.0 {
                g.write_u32(PRJ_RATE_NUM, v.to_bits());
            }
            crate::gen::c_model::parts_disp_set_150030(g, this);
            g.write_u32(PRJ_RATE_NUM, old);
        }
    }
}

fn run_224d40(g: &mut dyn Guest, int: &[u64], _float: &[Ps2F32]) -> (u64, Ps2F32) {
    let (this, clip, parts, no) = (arg(int, 0), arg(int, 1), arg(int, 2), arg(int, 3));
    let r = match scale() {
        None => crate::gen::c_scr::clipping_224d40(g, this, clip, parts, no),
        Some(k) => clipping_scaled(&mut Mem::new(g), clip, parts, no, k),
    };
    (r as u64, Ps2F32::ZERO)
}

/// `classSCR::clipping(pClip, pParts, no)` with the distance cut-off scaled
/// by `k`. 1 = do not draw the part.
fn clipping_scaled(m: &mut Mem<'_>, clip: u32, parts: u32, no: u32, k: f32) -> u8 {
    if m.r_u8(clip) == 0 {
        return 0;
    }
    let bit = 1u32 << (no & 31);
    let word = (no >> 5).wrapping_mul(4);
    if m.r_u32(clip.wrapping_add(0x210).wrapping_add(word)) & bit != 0 {
        let sph = m.r_u32(parts.wrapping_add(0x80));
        let f = (m.r_f32(clip.wrapping_add(0x220).wrapping_add(no.wrapping_mul(4))) + m.r_f32(sph.wrapping_add(0xc)))
            * Ps2F32::from_f32_bits(k);
        let d = [0u32, 4, 8].map(|o| m.r_f32(CAMERA_POS + o) - m.r_f32(sph.wrapping_add(o)));
        if !(d[2].mul_add(d[2], d[0] * d[0] + d[1] * d[1])).ps2_le(f * f) {
            return 1;
        }
    }
    for j in 0..16u32 {
        m.step();
        let grp = clip.wrapping_add(0x10).wrapping_add(j * 0x20);
        let flag = m.r_u8(grp.wrapping_add(0x10)) as u32;
        let check = ((flag >> 7) & (flag & 1)) | (((!flag) >> 7) & 1 & (flag >> 1));
        if check != 0 && m.r_u32(grp.wrapping_add(word)) & bit != 0 {
            return 1;
        }
    }
    0
}

#[allow(dead_code)]
fn _uses(_: u64) -> u64 {
    rt::sx(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Ram(Vec<u8>);

    impl Ram {
        fn rd<const N: usize>(&self, a: u32) -> [u8; N] {
            self.0[a as usize..a as usize + N].try_into().unwrap()
        }
        fn wr(&mut self, a: u32, b: &[u8]) {
            self.0[a as usize..a as usize + b.len()].copy_from_slice(b);
        }
    }

    #[rustfmt::skip]
    impl Guest for Ram {
        fn read_u8(&mut self, a: u32) -> u8 { self.0[a as usize] }
        fn read_u16(&mut self, a: u32) -> u16 { u16::from_le_bytes(self.rd(a)) }
        fn read_u32(&mut self, a: u32) -> u32 { u32::from_le_bytes(self.rd(a)) }
        fn read_u64(&mut self, a: u32) -> u64 { u64::from_le_bytes(self.rd(a)) }
        fn read_u128(&mut self, a: u32) -> u128 { u128::from_le_bytes(self.rd(a)) }
        fn write_u8(&mut self, a: u32, v: u8) { self.wr(a, &[v]) }
        fn write_u16(&mut self, a: u32, v: u16) { self.wr(a, &v.to_le_bytes()) }
        fn write_u32(&mut self, a: u32, v: u32) { self.wr(a, &v.to_le_bytes()) }
        fn write_u64(&mut self, a: u32, v: u64) { self.wr(a, &v.to_le_bytes()) }
        fn write_u128(&mut self, a: u32, v: u128) { self.wr(a, &v.to_le_bytes()) }
        fn call(&mut self, _: u32, _: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) { (0, Ps2F32::ZERO) }
    }

    /// A model 2000 units from the camera with one detailed and one far
    /// part of these vertex counts: (status, detailed hidden, far hidden).
    fn far_away(full: bool, detailed: u16, far: u16) -> (u8, bool, bool) {
        const M: u32 = 0x60_0000;
        let (centre, module, parts, groups) = (M + 0x1000, M + 0x2000, M + 0x3000, M + 0x4000);
        let mut g = Ram(vec![0; 8 << 20]);
        g.write_u16(M + 0x68, 2);
        for (at, v) in [(0x78, module), (0x7c, parts), (0x88, centre)] {
            g.write_u32(M + at, v);
        }
        for o in [0, 4, 8] {
            g.write_u32(M + 0x110 + o, 1f32.to_bits());
        }
        g.write_u32(centre, 2000f32.to_bits());
        for a in [PRJ_RATE_NUM, 0x5232ec] {
            g.write_u32(a, 515f32.to_bits());
        }
        for (p, (lod, n)) in [(DETAILED, detailed), (FAR, far)].into_iter().enumerate() {
            let (part, group) = (parts + p as u32 * 0x180, groups + p as u32 * 0x100);
            g.write_u8(part + 1, 1);
            g.write_u32(part + 4, lod);
            g.write_u32(part + 0x14, group);
            g.write_u32(group, group + 0x10);
            g.write_u16(group + 0x10, n);
            g.write_u8(module + 0x10 + p as u32 * 0x50 + 0x18, 1);
        }
        FULL_DETAIL.store(full, Ordering::Relaxed);
        run_150030(&mut g, &[u64::from(M)], &[]);
        assert_eq!(g.read_u32(M) & NO_FAR, 0, "the game's own flag is as it was");
        let hidden = |g: &mut Ram, p: u32| g.read_u32(parts + p * 0x180 + 4) & 0x800_0000 != 0;
        (g.read_u8(M + 0x131), hidden(&mut g, 0), hidden(&mut g, 1))
    }

    #[test]
    fn full_detail_never_swaps_to_a_simpler_model() {
        assert_eq!(far_away(false, 2700, 900), (4, true, false));
        assert_eq!(far_away(true, 2700, 900), (2, false, true));
        // Its far version is the fuller one: left to the game.
        assert_eq!(far_away(true, 152, 224), (4, true, false));
    }
}
