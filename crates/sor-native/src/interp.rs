//! Frames between game ticks: the math for drawing a tick's native items
//! again at a time between it and the tick before (ADR 0002).
//!
//! The game runs at 60 Hz. To show more frames than that, the renderer
//! draws the newest tick's items again with:
//!
//! - **joints and world matrices** lerped between the previous tick and the
//!   newest one, per `PartKey` (the backend's motion history);
//! - **the camera** moved by a world-space delta `D` between the newest
//!   tick's view and the in-between view, built from the orbit camera's
//!   two placements (`sor_machine::CameraTick`) plus the mouse turned since
//!   the newest tick (`LookDelta` in the app).
//!
//! Matrices are rows of four floats used with row vectors, as the VU does
//! (`p' = p * M`, the fourth row is the translation). The game's screen
//! matrix is `Ws = V * P` (world to view, then projection). For a view
//! `V'` the in-between screen matrix is `V' * P = (V' * V^-1) * Ws`, so only
//! the delta `D = V' * V^-1` is needed, never the game's projection; any
//! fixed axis change the game applies after its look-at cancels out of `D`.
//! The combined world-to-screen matrices themselves are never lerped.
//!
//! Nothing here runs in the game: the simulation stays bit-exact.

use crate::items::{Joints, Mat4};

/// One placement of the camera (as `sor_machine::CameraTick`, which this
/// crate does not depend on): eye, the point looked at, world up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub pos: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
}

/// Mouse turn since the newest tick, in radians: yaw about world up
/// (positive turns right), pitch (positive tilts up), both about the
/// orbit's target, as the orbit camera will turn on the next tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Look {
    pub yaw: f32,
    pub pitch: f32,
}

pub const IDENTITY: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm(a: [f32; 3]) -> Option<[f32; 3]> {
    let l = dot(a, a).sqrt();
    (l > 1e-6 && l.is_finite()).then(|| scale(a, 1.0 / l))
}
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    add(a, scale(sub(b, a), t))
}

/// `a * b` (row vectors: apply `a`, then `b`).
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut o = [[0.0f32; 4]; 4];
    for (r, row) in o.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = (0..4).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    o
}

/// Transforms a point (w = 1) by `m`.
pub fn apply(p: [f32; 3], m: &Mat4) -> [f32; 4] {
    let mut o = [0.0f32; 4];
    for (c, v) in o.iter_mut().enumerate() {
        *v = p[0] * m[0][c] + p[1] * m[1][c] + p[2] * m[2][c] + m[3][c];
    }
    o
}

/// Element-wise lerp. Fine for the small steps between two 60 Hz ticks;
/// `t` outside 0..1 extrapolates.
pub fn lerp_mat(a: &Mat4, b: &Mat4, t: f32) -> Mat4 {
    let mut o = *b;
    for r in 0..4 {
        for c in 0..4 {
            o[r][c] = a[r][c] + (b[r][c] - a[r][c]) * t;
        }
    }
    o
}

/// Joints at `t` between the previous tick's and the newest: the newest
/// as they are when the count changed (a new pose set, nothing to blend).
pub fn lerp_joints(prev: &[Mat4], cur: &[Mat4], t: f32) -> Vec<Mat4> {
    if prev.len() != cur.len() || t >= 1.0 {
        return cur.to_vec();
    }
    // As `lerp_mat`, over the numbers in a row (which the compiler does
    // several at a time).
    let mut o = cur.to_vec();
    for (o, a) in o.as_flattened_mut().as_flattened_mut().iter_mut().zip(prev.as_flattened().as_flattened()) {
        *o = a + (*o - a) * t;
    }
    o
}

/// [`lerp_joints`] of shared poses: one that did not change stays shared
/// (every other tick's, for the far crowd).
pub fn lerp_shared(prev: &Joints, cur: &Joints, t: f32) -> Joints {
    if prev.id() == cur.id() || prev.len() != cur.len() || t >= 1.0 || prev[..] == cur[..] {
        return cur.clone();
    }
    lerp_joints(prev, cur, t).into()
}

/// World to view for an eye at `v.pos` looking at `v.target` (rows: the
/// view's right, up, forward axes in the columns; translation last).
/// `None` when the placement is degenerate.
pub fn look_at(v: &View) -> Option<Mat4> {
    let f = norm(sub(v.target, v.pos))?;
    let r = norm(cross(v.up, f))?;
    let u = cross(f, r);
    let t = [-dot(r, v.pos), -dot(u, v.pos), -dot(f, v.pos)];
    Some([
        [r[0], u[0], f[0], 0.0],
        [r[1], u[1], f[1], 0.0],
        [r[2], u[2], f[2], 0.0],
        [t[0], t[1], t[2], 1.0],
    ])
}

/// Inverse of a rigid world-to-view matrix (rotation rows + translation).
pub fn rigid_inverse(m: &Mat4) -> Mat4 {
    // Rotation part R (3x3, rows of m); inverse = R^T, translation -t R^T.
    let mut o = IDENTITY;
    for r in 0..3 {
        for c in 0..3 {
            o[r][c] = m[c][r];
        }
    }
    let t = [m[3][0], m[3][1], m[3][2]];
    for c in 0..3 {
        o[3][c] = -(t[0] * o[0][c] + t[1] * o[1][c] + t[2] * o[2][c]);
    }
    o
}

/// The view `t` of the way from `prev` to `cur`, then turned by `look`
/// about the target (yaw about world up, pitch about the view's right).
pub fn between(prev: &View, cur: &View, t: f32, look: Look) -> View {
    let mut v = View { pos: lerp3(prev.pos, cur.pos, t), target: lerp3(prev.target, cur.target, t), up: cur.up };
    if look.yaw != 0.0 || look.pitch != 0.0 {
        let up = norm(v.up).unwrap_or([0.0, 1.0, 0.0]);
        let mut arm = sub(v.pos, v.target);
        arm = rotate(arm, up, look.yaw);
        if let Some(right) = norm(cross(up, scale(arm, -1.0))) {
            // Pitch about the view's right axis, the eye's height above
            // the target kept within 85 degrees of level.
            let len = dot(arm, arm).sqrt().max(1e-6);
            let elev = (dot(arm, up) / len).clamp(-1.0, 1.0).asin();
            let lim = 85f32.to_radians();
            let to = (elev + look.pitch).clamp(-lim, lim);
            arm = rotate(arm, right, to - elev);
        }
        v.pos = add(v.target, arm);
    }
    v
}

/// Rodrigues rotation of `p` by `angle` about unit axis `k`.
fn rotate(p: [f32; 3], k: [f32; 3], angle: f32) -> [f32; 3] {
    let (s, c) = angle.sin_cos();
    add(add(scale(p, c), scale(cross(k, p), s)), scale(k, dot(k, p) * (1.0 - c)))
}

/// The world-space delta `D` that moves the newest tick's camera to the
/// in-between one: `Ws' = D * Ws` (and the same for the clip matrix Wc).
/// Identity when either placement is degenerate.
pub fn camera_delta(prev: &View, cur: &View, t: f32, look: Look) -> Mat4 {
    let want = between(prev, cur, t, look);
    match (look_at(&want), look_at(cur)) {
        (Some(vi), Some(vc)) => mul(&vi, &rigid_inverse(&vc)),
        _ => IDENTITY,
    }
}

/// How far between the previous tick and the newest a frame drawn now is:
/// `since` the newest tick's picture was first shown, over one tick.
/// Clamped to 0..=1 (frames never run ahead of the newest tick).
pub fn alpha(since: std::time::Duration, tick: std::time::Duration) -> f32 {
    if tick.is_zero() {
        return 1.0;
    }
    (since.as_secs_f32() / tick.as_secs_f32()).clamp(0.0, 1.0)
}


/// General 4x4 inverse (`None` when singular).
pub fn inverse(m: &Mat4) -> Option<Mat4> {
    let a: [f64; 16] = std::array::from_fn(|i| f64::from(m[i / 4][i % 4]));
    let mut inv = [0f64; 16];
    inv[0] = a[5] * a[10] * a[15] - a[5] * a[11] * a[14] - a[9] * a[6] * a[15] + a[9] * a[7] * a[14] + a[13] * a[6] * a[11] - a[13] * a[7] * a[10];
    inv[4] = -a[4] * a[10] * a[15] + a[4] * a[11] * a[14] + a[8] * a[6] * a[15] - a[8] * a[7] * a[14] - a[12] * a[6] * a[11] + a[12] * a[7] * a[10];
    inv[8] = a[4] * a[9] * a[15] - a[4] * a[11] * a[13] - a[8] * a[5] * a[15] + a[8] * a[7] * a[13] + a[12] * a[5] * a[11] - a[12] * a[7] * a[9];
    inv[12] = -a[4] * a[9] * a[14] + a[4] * a[10] * a[13] + a[8] * a[5] * a[14] - a[8] * a[6] * a[13] - a[12] * a[5] * a[10] + a[12] * a[6] * a[9];
    inv[1] = -a[1] * a[10] * a[15] + a[1] * a[11] * a[14] + a[9] * a[2] * a[15] - a[9] * a[3] * a[14] - a[13] * a[2] * a[11] + a[13] * a[3] * a[10];
    inv[5] = a[0] * a[10] * a[15] - a[0] * a[11] * a[14] - a[8] * a[2] * a[15] + a[8] * a[3] * a[14] + a[12] * a[2] * a[11] - a[12] * a[3] * a[10];
    inv[9] = -a[0] * a[9] * a[15] + a[0] * a[11] * a[13] + a[8] * a[1] * a[15] - a[8] * a[3] * a[13] - a[12] * a[1] * a[11] + a[12] * a[3] * a[9];
    inv[13] = a[0] * a[9] * a[14] - a[0] * a[10] * a[13] - a[8] * a[1] * a[14] + a[8] * a[2] * a[13] + a[12] * a[1] * a[10] - a[12] * a[2] * a[9];
    inv[2] = a[1] * a[6] * a[15] - a[1] * a[7] * a[14] - a[5] * a[2] * a[15] + a[5] * a[3] * a[14] + a[13] * a[2] * a[7] - a[13] * a[3] * a[6];
    inv[6] = -a[0] * a[6] * a[15] + a[0] * a[7] * a[14] + a[4] * a[2] * a[15] - a[4] * a[3] * a[14] - a[12] * a[2] * a[7] + a[12] * a[3] * a[6];
    inv[10] = a[0] * a[5] * a[15] - a[0] * a[7] * a[13] - a[4] * a[1] * a[15] + a[4] * a[3] * a[13] + a[12] * a[1] * a[7] - a[12] * a[3] * a[5];
    inv[14] = -a[0] * a[5] * a[14] + a[0] * a[6] * a[13] + a[4] * a[1] * a[14] - a[4] * a[2] * a[13] - a[12] * a[1] * a[6] + a[12] * a[2] * a[5];
    inv[3] = -a[1] * a[6] * a[11] + a[1] * a[7] * a[10] + a[5] * a[2] * a[11] - a[5] * a[3] * a[10] - a[9] * a[2] * a[7] + a[9] * a[3] * a[6];
    inv[7] = a[0] * a[6] * a[11] - a[0] * a[7] * a[10] - a[4] * a[2] * a[11] + a[4] * a[3] * a[10] + a[8] * a[2] * a[7] - a[8] * a[3] * a[6];
    inv[11] = -a[0] * a[5] * a[11] + a[0] * a[7] * a[9] + a[4] * a[1] * a[11] - a[4] * a[3] * a[9] - a[8] * a[1] * a[7] + a[8] * a[3] * a[5];
    inv[15] = a[0] * a[5] * a[10] - a[0] * a[6] * a[9] - a[4] * a[1] * a[10] + a[4] * a[2] * a[9] + a[8] * a[1] * a[6] - a[8] * a[2] * a[5];
    let det = a[0] * inv[0] + a[1] * inv[4] + a[2] * inv[8] + a[3] * inv[12];
    if det.abs() < 1e-30 || !det.is_finite() {
        return None;
    }
    Some(std::array::from_fn(|r| std::array::from_fn(|c| (inv[r * 4 + c] / det) as f32)))
}

/// The world-space move between two frames' screen matrices of one
/// camera: `M = Ws_prev * Ws_cur^-1 = V_prev * V_cur^-1`, which holds
/// whenever the projection is the same in both (the game's own camera,
/// any mode, cutscenes too). `None` when it is not a rigid move (the
/// field of view or the screen changed) or the move is too large for an
/// in-between frame (a camera cut).
pub fn ws_move(ws_prev: &Mat4, ws_cur: &Mat4) -> Option<Mat4> {
    let m = mul(ws_prev, &inverse(ws_cur)?);
    // Rotation rows orthonormal, last column (0, 0, 0, 1).
    for r in 0..3 {
        if m[r][3].abs() > 1e-3 {
            return None;
        }
        for c in 0..3 {
            let d: f32 = (0..3).map(|k| m[r][k] * m[c][k]).sum();
            let want = if r == c { 1.0 } else { 0.0 };
            if (d - want).abs() > 2e-3 {
                return None;
            }
        }
    }
    if (m[3][3] - 1.0).abs() > 1e-3 {
        return None;
    }
    // A cut: more than 45 degrees of turn in one tick.
    let trace = m[0][0] + m[1][1] + m[2][2];
    if trace < 1.0 + 2.0 * 45f32.to_radians().cos() {
        return None;
    }
    Some(m)
}

/// `M` raised to `s` in 0..=1 (identity at 0, `M` at 1) as a screw
/// motion: the turn by quaternion slerp from identity about the move's own
/// axis line (the pivot `c` with `c - cR` = the translation across the
/// axis), plus the share `s` of the slide along it. That is the same path
/// whatever frame `M` is written in, so a camera orbiting the player turns
/// about the player for the level (world frame) and for the player's own
/// parts (model frame) alike. Turning about the frame's origin instead
/// (translation scaled linearly) put the level and the characters on
/// different paths in in-between frames: on a fast turn far from the
/// world's origin, the player drawn twice up to a metre apart.
/// `SOR_INTERP_SCREW=0` = the old linear translation.
pub fn rigid_pow(m: &Mat4, s: f32) -> Mat4 {
    let q = quat_from(m);
    // Slerp from identity: angle * s about the same axis.
    let (w, v) = (q[3].clamp(-1.0, 1.0), [q[0], q[1], q[2]]);
    let (w, v) = if w < 0.0 { (-w, scale(v, -1.0)) } else { (w, v) };
    let half = w.acos();
    let qs = if half.abs() < 1e-6 {
        [v[0] * s, v[1] * s, v[2] * s, 1.0]
    } else {
        let k = (half * s).sin() / half.sin();
        [v[0] * k, v[1] * k, v[2] * k, (half * s).cos()]
    };
    let mut o = mat_from(qs);
    let t = [m[3][0], m[3][1], m[3][2]];
    o[3] = [t[0] * s, t[1] * s, t[2] * s, 1.0];
    if !screw_on() {
        return o;
    }
    // Too small a turn to find the axis line: the linear move is exact enough.
    let Some(u) = norm(v).filter(|_| half > 1e-4) else {
        return o;
    };
    let along = dot(t, u);
    let across = sub(t, scale(u, along));
    // c (I - R + u u^T) = across (the u u^T term pins c onto the plane
    // through the origin across the axis; I - R alone is singular there).
    let mut a = IDENTITY;
    for r in 0..3 {
        for c in 0..3 {
            a[r][c] = (if r == c { 1.0 } else { 0.0 }) - m[r][c] + u[r] * u[c];
        }
    }
    let Some(ai) = inverse(&a) else {
        return o;
    };
    let p = apply(across, &ai);
    let c = [p[0], p[1], p[2]];
    // x -> (x - c) R^s + c + s * along u.
    let cr = apply(c, &{
        let mut r = o;
        r[3] = [0.0, 0.0, 0.0, 1.0];
        r
    });
    let ts = add(sub(c, [cr[0], cr[1], cr[2]]), scale(u, along * s));
    o[3] = [ts[0], ts[1], ts[2], 1.0];
    o
}

fn screw_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_INTERP_SCREW").map_or(true, |v| v.trim() != "0"))
}

/// Quaternion (x, y, z, w) of a row-vector rotation matrix's 3x3 part.
fn quat_from(m: &Mat4) -> [f32; 4] {
    // Row-vector matrix = transpose of the column-vector one.
    let r = |i: usize, j: usize| m[j][i];
    let t = r(0, 0) + r(1, 1) + r(2, 2);
    let q = if t > 0.0 {
        let s = (t + 1.0).sqrt() * 2.0;
        [(r(2, 1) - r(1, 2)) / s, (r(0, 2) - r(2, 0)) / s, (r(1, 0) - r(0, 1)) / s, 0.25 * s]
    } else if r(0, 0) > r(1, 1) && r(0, 0) > r(2, 2) {
        let s = (1.0 + r(0, 0) - r(1, 1) - r(2, 2)).sqrt() * 2.0;
        [0.25 * s, (r(0, 1) + r(1, 0)) / s, (r(0, 2) + r(2, 0)) / s, (r(2, 1) - r(1, 2)) / s]
    } else if r(1, 1) > r(2, 2) {
        let s = (1.0 + r(1, 1) - r(0, 0) - r(2, 2)).sqrt() * 2.0;
        [(r(0, 1) + r(1, 0)) / s, 0.25 * s, (r(1, 2) + r(2, 1)) / s, (r(0, 2) - r(2, 0)) / s]
    } else {
        let s = (1.0 + r(2, 2) - r(0, 0) - r(1, 1)).sqrt() * 2.0;
        [(r(0, 2) + r(2, 0)) / s, (r(1, 2) + r(2, 1)) / s, 0.25 * s, (r(1, 0) - r(0, 1)) / s]
    };
    let l = q.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    q.map(|x| x / l)
}

/// Row-vector matrix of a unit quaternion (x, y, z, w).
fn mat_from(q: [f32; 4]) -> Mat4 {
    let [x, y, z, w] = q;
    // Column-vector rotation c, then transposed for rows.
    let c = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    let mut o = IDENTITY;
    for i in 0..3 {
        for j in 0..3 {
            o[j][i] = c[i][j];
        }
    }
    o
}

/// Screen (and clip) matrix for a frame `t` of the way from the previous
/// tick to the newest, from the two ticks' matrices: `M^(1-t) * Ws_cur`.
/// The newest one as it is when the move is not rigid.
pub fn ws_between(ws_prev: &Mat4, ws_cur: &Mat4, t: f32) -> Option<Mat4> {
    if t >= 1.0 {
        return None;
    }
    let m = ws_move(ws_prev, ws_cur)?;
    Some(mul(&rigid_pow(&m, 1.0 - t), ws_cur))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: &[f32], b: &[f32], eps: f32) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() <= eps)
    }

    fn proj() -> Mat4 {
        // A perspective like the game's: x, y scaled, w from view z.
        [[300.0, 0.0, 0.0, 0.0], [0.0, 300.0, 0.0, 0.0], [2048.0, 2048.0, 1.0, 1.0], [0.0, 0.0, -1.0, 0.0]]
    }

    fn screen(p: [f32; 3], m: &Mat4) -> [f32; 2] {
        let q = apply(p, m);
        [q[0] / q[3], q[1] / q[3]]
    }

    #[test]
    fn delta_matches_drawing_from_the_other_view() {
        let a = View { pos: [0.0, 50.0, -200.0], target: [0.0, 20.0, 0.0], up: [0.0, 1.0, 0.0] };
        let b = View { pos: [40.0, 55.0, -190.0], target: [5.0, 20.0, 3.0], up: [0.0, 1.0, 0.0] };
        // The game's matrix for b, with an axis flip after the look-at.
        let flip: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, -1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let game = |v: &View| mul(&mul(&look_at(v).unwrap(), &flip), &proj());
        let ws_b = game(&b);
        for t in [0.0f32, 0.25, 0.5, 1.0] {
            let d = camera_delta(&a, &b, t, Look::default());
            let ws_t = mul(&d, &ws_b);
            let want = game(&between(&a, &b, t, Look::default()));
            for p in [[0.0, 20.0, 0.0], [30.0, 0.0, 40.0], [-60.0, 80.0, 10.0]] {
                assert!(close(&screen(p, &ws_t), &screen(p, &want), 1e-2), "t {t} p {p:?}");
            }
        }
    }

    #[test]
    fn newest_tick_is_unchanged() {
        let a = View { pos: [0.0, 50.0, -200.0], target: [0.0, 20.0, 0.0], up: [0.0, 1.0, 0.0] };
        let b = View { pos: [10.0, 50.0, -200.0], target: [0.0, 20.0, 0.0], up: [0.0, 1.0, 0.0] };
        let d = camera_delta(&a, &b, 1.0, Look::default());
        for r in 0..4 {
            assert!(close(&d[r], &IDENTITY[r], 1e-5));
        }
    }

    #[test]
    fn look_orbits_about_the_target() {
        let v = View { pos: [0.0, 0.0, -100.0], target: [0.0, 0.0, 0.0], up: [0.0, 1.0, 0.0] };
        let turned = between(&v, &v, 1.0, Look { yaw: std::f32::consts::FRAC_PI_2, pitch: 0.0 });
        assert!(close(&turned.target, &v.target, 1e-4));
        let d = dot(sub(turned.pos, turned.target), sub(turned.pos, turned.target)).sqrt();
        assert!((d - 100.0).abs() < 1e-3);
        assert!(close(&turned.pos, &[-100.0, 0.0, 0.0], 1e-3) || close(&turned.pos, &[100.0, 0.0, 0.0], 1e-3));
        // Positive pitch raises the eye; it stops short of straight up.
        let up = between(&v, &v, 1.0, Look { yaw: 0.0, pitch: 0.3 });
        assert!(up.pos[1] > 25.0, "{:?}", up.pos);
        let top = between(&v, &v, 1.0, Look { yaw: 0.0, pitch: 3.0 });
        let e = (top.pos[1] / 100.0).asin().to_degrees();
        assert!((e - 85.0).abs() < 0.1, "elevation {e}");
    }

    #[test]
    fn joints_lerp_only_matching_sets() {
        let a = vec![IDENTITY];
        let mut m = IDENTITY;
        m[3] = [10.0, 0.0, 0.0, 1.0];
        let b = vec![m];
        let h = lerp_joints(&a, &b, 0.5);
        assert!(close(&h[0][3], &[5.0, 0.0, 0.0, 1.0], 1e-6));
        assert_eq!(lerp_joints(&a, &[m, m], 0.5).len(), 2);
        assert_eq!(lerp_joints(&a, &b, 1.0)[0], m);
    }

    #[test]
    fn rigid_inverse_inverts() {
        let v = View { pos: [3.0, 4.0, -5.0], target: [1.0, 0.0, 2.0], up: [0.0, 1.0, 0.0] };
        let m = look_at(&v).unwrap();
        let i = mul(&m, &rigid_inverse(&m));
        for r in 0..4 {
            assert!(close(&i[r], &IDENTITY[r], 1e-5));
        }
    }

    #[test]
    fn alpha_is_clamped() {
        use std::time::Duration;
        let tick = Duration::from_micros(16_667);
        assert_eq!(alpha(Duration::ZERO, tick), 0.0);
        assert!((alpha(Duration::from_micros(8_333), tick) - 0.5).abs() < 1e-3);
        assert_eq!(alpha(Duration::from_millis(40), tick), 1.0);
    }

    #[test]
    fn ws_between_follows_a_rigid_camera_move() {
        let a = View { pos: [0.0, 50.0, -200.0], target: [0.0, 20.0, 0.0], up: [0.0, 1.0, 0.0] };
        let b = View { pos: [12.0, 51.0, -197.0], target: [1.0, 20.0, 0.5], up: [0.0, 1.0, 0.0] };
        let game = |v: &View| mul(&look_at(v).unwrap(), &proj());
        let (wa, wb) = (game(&a), game(&b));
        assert!(ws_move(&wa, &wb).is_some());
        // Ends match exactly; the middle lands near the lerped camera.
        let w0 = ws_between(&wa, &wb, 0.0).unwrap();
        for p in [[0.0, 20.0, 0.0], [30.0, 0.0, 40.0]] {
            assert!(close(&screen(p, &w0), &screen(p, &wa), 1e-2), "t 0 {p:?}");
            let w5 = ws_between(&wa, &wb, 0.5).unwrap();
            let want = game(&between(&a, &b, 0.5, Look::default()));
            assert!(close(&screen(p, &w5), &screen(p, &want), 0.5), "t 0.5 {p:?}: {:?} vs {:?}", screen(p, &w5), screen(p, &want));
        }
        assert!(ws_between(&wa, &wb, 1.0).is_none());
    }

    #[test]
    fn ws_move_rejects_zoom_and_cuts() {
        let a = View { pos: [0.0, 50.0, -200.0], target: [0.0, 20.0, 0.0], up: [0.0, 1.0, 0.0] };
        let p2 = {
            let mut p = proj();
            p[0][0] *= 1.2;
            p[1][1] *= 1.2;
            p
        };
        let l = look_at(&a).unwrap();
        assert!(ws_move(&mul(&l, &proj()), &mul(&l, &p2)).is_none(), "field of view changed");
        let behind = View { pos: [0.0, 50.0, 200.0], target: [0.0, 20.0, 0.0], up: [0.0, 1.0, 0.0] };
        assert!(ws_move(&mul(&l, &proj()), &mul(&look_at(&behind).unwrap(), &proj())).is_none(), "cut");
    }

    #[test]
    fn rigid_pow_ends() {
        let a = View { pos: [3.0, 4.0, -5.0], target: [1.0, 0.0, 2.0], up: [0.0, 1.0, 0.0] };
        let b = View { pos: [3.5, 4.0, -5.2], target: [1.0, 0.1, 2.0], up: [0.0, 1.0, 0.0] };
        let m = mul(&look_at(&a).unwrap(), &rigid_inverse(&look_at(&b).unwrap()));
        let one = rigid_pow(&m, 1.0);
        let zero = rigid_pow(&m, 0.0);
        for r in 0..4 {
            assert!(close(&one[r], &m[r], 1e-4), "{one:?} vs {m:?}");
            assert!(close(&zero[r], &IDENTITY[r], 1e-6));
        }
    }
}

#[cfg(test)]
mod orbit {
    use super::*;
    fn proj() -> Mat4 {
        [[300.0, 0.0, 0.0, 0.0], [0.0, 300.0, 0.0, 0.0], [2048.0, 2048.0, 1.0, 1.0], [0.0, 0.0, -1.0, 0.0]]
    }
    fn screen(p: [f32; 3], m: &Mat4) -> [f32; 2] {
        let q = apply(p, m);
        [q[0] / q[3], q[1] / q[3]]
    }
    #[test]
    fn level_and_player_turn_together_far_from_the_origin() {
        for (tx, deg) in [(0.0f32, 20.0f32), (1000.0, 10.0), (3000.0, 10.0), (3000.0, 20.0), (5000.0, 30.0)] {
            let tgt = [tx, 20.0, tx * 0.5];
            let orbit = |a: f32| {
                let r = a.to_radians();
                View { pos: [tgt[0] + 200.0 * r.sin(), 80.0, tgt[2] - 200.0 * r.cos()], target: tgt, up: [0.0, 1.0, 0.0] }
            };
            let game = |v: &View| mul(&look_at(v).unwrap(), &proj());
            let (wa, wb) = (game(&orbit(0.0)), game(&orbit(deg)));
            let mut w = IDENTITY;
            w[3] = [tgt[0], tgt[1], tgt[2], 1.0];
            let (ca, cb) = (mul(&w, &wa), mul(&w, &wb));
            let stage = ws_between(&wa, &wb, 0.5).unwrap();
            let chr = ws_between(&ca, &cb, 0.5).unwrap();
            let truth = game(&orbit(deg * 0.5));
            // The player (at the orbit target) lands where the true
            // in-between camera puts it, drawn as a level point or as the
            // player's own part (was off by up to 230 units here).
            for (got, what) in [(screen(tgt, &stage), "level"), (screen([0.0; 3], &chr), "player")] {
                let want = screen(tgt, &truth);
                assert!((got[0] - want[0]).abs() < 1.0 && (got[1] - want[1]).abs() < 1.0, "{what} at tx {tx} turn {deg}: {got:?} vs {want:?}");
            }
        }
    }
}
