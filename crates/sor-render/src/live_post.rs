//! Screen effects between the game's steps. Most of them work on the
//! picture alone and need nothing: the picture is already the moment's own.
//! Three depend on the camera as well, and were worked out with the kept
//! frame's: the glare and the flare of a light stand where that light was
//! on the screen, and the directional glow leans by the light's direction
//! as the camera saw it. Here they are given the picture's own camera.

use sor_native::interp;
use sor_native::items::{Mat4, PostDraw, PostEnv};

/// World to screen, and the matrix `update_directional_glow` turns the
/// light's direction with.
const WS: u32 = 0x4d_3930;
const VIEW: u32 = 0x4d_39b0;
/// Where in a glare's and a flare's work the light stands in the world.
const LIGHT_AT: usize = 0x10;
/// `SCREFC_ID_*`.
const DIRECTIONAL_GLOW: u8 = 7;
const LIGHT_GLARE: u8 = 13;
const LENS_FLARE: u8 = 14;
/// Where the picture's corner and its middle are in GS coordinates.
const CORNER: [f32; 2] = [1792.0, 1936.0];
const MIDDLE: [f32; 2] = [CORNER[0] + 256.0, CORNER[1] + 112.0];

/// Effect `p` as the camera `ws` sees it.
pub(crate) fn place(p: &mut PostDraw, ws: &Mat4) {
    let id = p.wk.first().copied().unwrap_or(0);
    let was = log().then(|| shown(&p.extra));
    if !matches!(id, DIRECTIONAL_GLOW | LIGHT_GLARE | LENS_FLARE) {
        return;
    }
    let Some(kept) = matrix(&p.env, WS).filter(|m| m != ws) else { return };
    if id == DIRECTIONAL_GLOW {
        // The view's own part of the two cameras.
        if let (Some(back), Some(v)) = (interp::inverse(&kept), matrix(&p.env, VIEW)) {
            put(&mut p.env, VIEW, &interp::mul(&interp::mul(ws, &back), &v));
        }
    } else if p.wk.len() >= LIGHT_AT + 12 {
        let light = [0, 4, 8].map(|o| p.f32(LIGHT_AT + o));
        if let (Some(from), Some(to)) = (screen(&kept, light), screen(ws, light)) {
            go_with_light(&mut p.extra, from, to, id == LENS_FLARE);
        }
    }
    if let Some(was) = was {
        eprintln!("live post {id}: {was:?} -> {:?}", shown(&p.extra));
    }
}

/// The box, the depth and the middle of each part, for the log.
fn shown(e: &[u32]) -> (Vec<u32>, Vec<[u32; 2]>) {
    let mut parts = Vec::new();
    if e.len() > 8 {
        let mut i = 8 + e[7] as usize;
        for _ in 0..e.get(i).copied().unwrap_or(0) {
            i += if i == 8 + e[7] as usize { 1 } else { 0 };
            let Some(points) = e.get(i + 1).and_then(|n| e.get(i + 2..i + 2 + 2 * *n as usize)) else { break };
            let (x, y) = (points.iter().skip(1).step_by(2).map(|p| p & 0xffff), points.iter().skip(1).step_by(2).map(|p| p >> 16));
            let mid = |v: &mut dyn Iterator<Item = u32>| v.fold((u32::MAX, 0), |(a, b), p| (a.min(p), b.max(p)));
            let (x, y) = (mid(&mut { x }), mid(&mut { y }));
            parts.push([(x.0 + x.1) / 32, (y.0 + y.1) / 32]);
            i += 2 + points.len();
        }
    }
    (e.get(1..6).map(<[u32]>::to_vec).unwrap_or_default(), parts)
}

/// `SOR_LIVE_POST_LOG=1`: what was moved.
fn log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_LIVE_POST_LOG").is_ok_and(|v| v.trim() == "1"))
}

fn matrix(env: &PostEnv, at: u32) -> Option<Mat4> {
    let m = env.matrix(at)?;
    Some(std::array::from_fn(|r| std::array::from_fn(|c| m[4 * r + c])))
}

fn put(env: &mut PostEnv, at: u32, m: &Mat4) {
    let i = (at - PostEnv::CAM_AT) as usize;
    for (k, v) in m.iter().flatten().enumerate() {
        env.cam[i + 4 * k..i + 4 * k + 4].copy_from_slice(&v.to_le_bytes());
    }
}

/// A world point in GS coordinates, with its depth; none behind the camera.
fn screen(ws: &Mat4, p: [f32; 3]) -> Option<[f32; 3]> {
    let c = |i: usize| p[0] * ws[0][i] + p[1] * ws[1][i] + p[2] * ws[2][i] + ws[3][i];
    let w = c(3);
    (w > 1e-3).then(|| [c(0) / w, c(1) / w, c(2) / w])
}

/// Moves a glare's or a flare's `extra` (see `sor-machine`
/// `native/post_glow.rs`) with its light, which stood at `at` on the screen
/// and stands at `to` now. A glare stands on its light; the parts of a
/// flare stand along the line from the light through the middle.
fn go_with_light(e: &mut [u32], at: [f32; 3], to: [f32; 3], flare: bool) -> Option<()> {
    if e.len() < 8 || e[0] != 2 {
        return None;
    }
    let step = [to[0] - at[0], to[1] - at[1]];
    let xy = |v: u32| [(v & 0xffff) as f32 / 16.0, (v >> 16) as f32 / 16.0];
    let fixed = |v: f32| (v * 16.0).round() as i32;
    let moved = |v: u32, by: f32| (v as i32 + fixed(by)).clamp(0, 0xffff) as u32;
    // The box that tells how much of the light is hidden: about the light,
    // but whole inside the picture (12.4 fixed point, without the corner).
    for (k, whole) in [(0, 512.0), (1, 224.0)] {
        let size = (e[3 + k] as f32 - e[1 + k] as f32) / 16.0;
        let start = (to[k] - CORNER[k] - size / 2.0).min(whole - size).max(0.0);
        (e[1 + k], e[3 + k]) = (fixed(start) as u32, fixed(start + size) as u32);
    }
    e[5] = to[2].clamp(0.0, u32::MAX as f32) as u32;
    let line = [at[0] - MIDDLE[0], at[1] - MIDDLE[1]];
    let far = line[0] * line[0] + line[1] * line[1];
    let mut i = 8 + e[7] as usize;
    let prims = *e.get(i)?;
    i += 1;
    for _ in 0..prims {
        let n = *e.get(i + 1)? as usize;
        let points = e.get_mut(i + 2..i + 2 + 2 * n)?;
        i += 2 + 2 * n;
        let share = if flare && far > 1.0 {
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for p in points.chunks_exact(2) {
                for (k, v) in xy(p[1]).into_iter().enumerate() {
                    (lo[k], hi[k]) = (lo[k].min(v), hi[k].max(v));
                }
            }
            ((lo[0] + hi[0]) / 2.0 - MIDDLE[0]) * line[0] / far + ((lo[1] + hi[1]) / 2.0 - MIDDLE[1]) * line[1] / far
        } else {
            1.0
        };
        for p in points.chunks_exact_mut(2) {
            p[1] = moved(p[1] & 0xffff, step[0] * share) | moved(p[1] >> 16, step[1] * share) << 16;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, y: f32) -> u32 {
        (x * 16.0) as u32 | ((y * 16.0) as u32) << 16
    }

    /// A light 80 right of and 40 over the middle, one part of the flare on
    /// it and one half way out on the other side.
    fn lit() -> (Vec<u32>, [f32; 3]) {
        let (x, y) = (MIDDLE[0] + 80.0, MIDDLE[1] - 40.0);
        let b = |v: f32, c: f32| ((v - c) * 16.0) as u32;
        let mut e = vec![2, b(x - 2.0, CORNER[0]), b(y - 2.0, CORNER[1]), b(x + 2.0, CORNER[0]), b(y + 2.0, CORNER[1]), 1000, 255, 1, 0, 2];
        for (cx, cy) in [(x, y), (MIDDLE[0] - 40.0, MIDDLE[1] + 20.0)] {
            e.extend([4, 2, 7, point(cx - 3.0, cy), 7, point(cx + 3.0, cy)]);
        }
        (e, [x, y, 1000.0])
    }

    #[test]
    fn a_flare_stays_on_the_line_through_the_middle() {
        let (was, at) = lit();
        let to = [at[0] + 8.0, at[1] + 4.0, 1010.0];
        let mut e = was.clone();
        go_with_light(&mut e, at, to, true).unwrap();
        assert_eq!((e[1] - was[1], e[2] - was[2], e[5]), (128, 64, 1010));
        let step = |k: usize| ((e[k] & 0xffff) as i32 - (was[k] & 0xffff) as i32, (e[k] >> 16) as i32 - (was[k] >> 16) as i32);
        assert_eq!(step(13), (128, 64));
        assert_eq!(step(19), (-64, -32));
        // A glare goes with its light whole.
        let mut e = was.clone();
        go_with_light(&mut e, at, to, false).unwrap();
        assert_eq!(e[19], was[19] + 128 + (64 << 16));
    }

    #[test]
    fn the_box_stays_in_the_picture() {
        let (was, at) = lit();
        let mut e = was.clone();
        go_with_light(&mut e, at, [at[0] + 400.0, at[1], 1000.0], false).unwrap();
        assert_eq!((e[1], e[2], e[3], e[4]), (8192 - 64, was[2], 8192, was[4]));
    }
}
