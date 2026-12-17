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
//! RAM stays bit-exact with the option off.
//!
//! - `parts_disp_set`: its `Midd` and far distances are multiplied by
//!   `prj_rate2 = (0x5232e0 / 0x5232ec)^2` (the projection's zoom), and
//!   nothing else in the call reads 0x5232e0; scaling that value by `k` for
//!   the call (restored right after) scales both distances by `k`. The near
//!   fade (`Near`/`Wipe`, models close to the camera) is not touched.
//! - `clipping`: the distance test uses `(mDist + radius) * k`. Its room
//!   masks (`CLIP_GROUP`) are visibility, not distance, and stay as they
//!   are.

#![allow(clippy::all)]

use std::sync::atomic::{AtomicU32, Ordering};

use crate::gen::GenPort;
use crate::guest::Guest;
use crate::rt::{self, Mem};
use sor_ps2::Ps2F32;

/// Draw distance scale in percent (100 = original).
pub static DRAW_DISTANCE: AtomicU32 = AtomicU32::new(100);

/// The projection zoom read by `parts_disp_set` (numerator of `prj_rate`).
const PRJ_RATE_NUM: u32 = 0x5232e0;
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
    (0, Ps2F32::ZERO)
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
