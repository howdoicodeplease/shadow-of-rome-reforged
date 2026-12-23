//! Detailed arena crowd (F1 > Display > "Detailed crowd"): the shared part.
//!
//! The arena stands show the crowd as about 250 flat cards, each the whole
//! of one 256x128 picture of 14 standing people. Near the camera those
//! cards are replaced by 3D spectators: the game's own townsfolk models
//! (plebeians, toga and robe wearers), loaded from the disc by
//! `sor-extract::crowd`, posed here (idle sway, cheering that follows the
//! arena's crowd meter) and drawn as ordinary skinned model draws.
//!
//! This module holds what both sides need and can be tested without a
//! game: the asset types, the rig found from a skeleton, the pose, the
//! cards found in a level mesh, and the camera position from a clip matrix.

use crate::items::{Mat4, ModelMesh, StageMesh};

/// A texture the crowd draws with, as the GS decodes it (RGBA8, alpha
/// 0..=0x80), under its content id.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Texture {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub texels: Vec<u32>,
}

/// One spectator model in its bind pose (T-pose, Y up, hips at the
/// origin, facing +Z).
#[derive(Debug, Clone, Default)]
pub struct Person {
    pub name: String,
    /// Each joint's parent.
    pub parents: Vec<Option<usize>>,
    /// Each joint's bind-pose position (model space).
    pub bind: Vec<[f32; 3]>,
    /// One mesh per texture (the model's groups with that texture joined),
    /// with the texture's id and whether its alpha cuts out pixels.
    pub meshes: Vec<(ModelMesh, u64)>,
    /// Lowest and highest vertex Y.
    pub min_y: f32,
    pub max_y: f32,
    /// The same person in the game's low-detail version (index into
    /// `Assets::people`), for spectators far away.
    pub lod: Option<usize>,
    /// This is some person's low-detail version (not picked on its own).
    pub low: bool,
}

/// Everything the crowd needs from the disc.
#[derive(Debug, Clone, Default)]
pub struct Assets {
    pub people: Vec<Person>,
    pub textures: Vec<Texture>,
}

/// The joints a pose moves, found from the bind pose.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rig {
    /// Upper arm and elbow, left (+X) then right (-X).
    pub arms: [Option<(usize, usize)>; 2],
    /// The joint the arms hang from (chest).
    pub chest: Option<usize>,
    /// The highest joint (head).
    pub head: Option<usize>,
}

impl Rig {
    pub fn find(p: &Person) -> Rig {
        let n = p.bind.len();
        let h = (p.max_y - p.min_y).max(1.0);
        let mut rig = Rig::default();
        for (side, sign) in [(0usize, 1.0f32), (1, -1.0)] {
            // Hand: the joint furthest out on this side, above the hips.
            let hand = (0..n).filter(|&j| p.bind[j][0] * sign > 0.2 * h && p.bind[j][1] > 0.0).max_by(|&a, &b| {
                (p.bind[a][0] * sign).total_cmp(&(p.bind[b][0] * sign))
            });
            let Some(hand) = hand else { continue };
            let hx = p.bind[hand][0] * sign;
            // Walk up to the joint whose parent sits near the centre line.
            let mut chain = vec![hand];
            let mut j = hand;
            while let Some(pj) = p.parents.get(j).copied().flatten() {
                if p.bind[pj][0] * sign < 0.1 * hx {
                    // Chest: the first joint up from here on the centre
                    // line (some skeletons have collarbones in between).
                    let mut c = pj;
                    while p.bind[c][0].abs() > 0.01 * h {
                        match p.parents.get(c).copied().flatten() {
                            Some(up) => c = up,
                            None => break,
                        }
                    }
                    rig.chest.get_or_insert(c);
                    break;
                }
                chain.push(pj);
                j = pj;
            }
            // chain: hand .. upper arm.
            if chain.len() >= 3 {
                let upper = chain[chain.len() - 1];
                let elbow = chain[chain.len() - 2];
                rig.arms[side] = Some((upper, elbow));
            }
        }
        // Head: the highest joint on the centre line (eye joints sit off it).
        rig.head = (0..n).filter(|&j| p.bind[j][0].abs() < 0.01 * h).max_by(|&a, &b| p.bind[a][1].total_cmp(&p.bind[b][1]));
        rig
    }
}

pub fn ident() -> Mat4 {
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

/// `a * b` (column-major: `m[c][r]`).
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    // Whole columns at a time (four sums side by side).
    b.map(|b| std::array::from_fn(|r| a[0][r] * b[0] + a[1][r] * b[1] + a[2][r] * b[2] + a[3][r] * b[3]))
}

pub fn translate(t: [f32; 3]) -> Mat4 {
    let mut m = ident();
    m[3] = [t[0], t[1], t[2], 1.0];
    m
}

pub fn scale(s: f32) -> Mat4 {
    let mut m = ident();
    for (i, c) in m.iter_mut().enumerate().take(3) {
        c[i] = s;
    }
    m
}

/// Rotation about X, Y or Z (`axis` 0, 1, 2) by `a` radians.
pub fn rot(axis: usize, a: f32) -> Mat4 {
    let (s, c) = a.sin_cos();
    let mut m = ident();
    let (i, j) = match axis {
        0 => (1, 2),
        1 => (2, 0),
        _ => (0, 1),
    };
    m[i][i] = c;
    m[i][j] = s;
    m[j][i] = -s;
    m[j][j] = c;
    m
}

pub fn apply(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let mut o = [0.0; 3];
    for (r, v) in o.iter_mut().enumerate() {
        *v = m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r];
    }
    o
}

/// What one spectator is doing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mood {
    /// Seconds since start, plus the person's own phase.
    pub t: f32,
    /// 0 calm .. 1 roaring (the crowd meter, with the person's temper).
    pub cheer: f32,
    /// The person's own variation 0..1 (style of cheering, tempo).
    pub style: f32,
}

/// The joint matrices of `p` posed for `mood`, placed by `place` (world
/// from model space): what a model draw's `joints` hold (bind space to
/// world).
/// Ray-tracing stand-ins for the spectators (F1 > Display > "Crowd in ray
/// tracing"): each person in the rays takes the nearest of a small bank of
/// canned poses, built once and shared by everyone in that pose, placed by
/// one transform (an instance), instead of being skinned and rebuilt every
/// frame. The picture's spectators keep their own exact pose.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RtCrowd {
    /// Bank poses (person space, `pose` with an identity place): id and
    /// joint matrices. Each is sent when first used and now and then again
    /// (for replays); the renderer keeps them.
    pub poses: Vec<(u64, Vec<Mat4>)>,
    /// This frame's spectators.
    pub people: Vec<RtPerson>,
}

/// One spectator in [`RtCrowd`]: its draws are the model draws whose
/// `PartKey` has `instance` and `part >> 8 == j`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RtPerson {
    pub instance: u32,
    pub j: u32,
    /// Bank pose id (see [`RtCrowd::poses`]).
    pub pose: u64,
    /// Person space to world: the draw's joints are `place` times the
    /// person-space ones.
    pub place: Mat4,
}

/// Cheering phases in the pose bank (per style, plus one calm pose).
pub const BANK_PHASES: u32 = 8;

/// The bank pose nearest to `mood`: its index (0 calm, 1..=BANK_PHASES
/// cheering, +BANK_PHASES+1 for pumpers) and the mood that makes it.
pub fn bank_pose(mood: Mood) -> (u32, Mood) {
    let clapper = mood.style < 0.35;
    let style = if clapper { 0.17 } else { 0.67 };
    let base = if clapper { 0 } else { BANK_PHASES + 1 };
    if mood.cheer < 0.5 {
        return (base, Mood { t: 0.0, cheer: 0.0, style });
    }
    // The main beat: claps repeat every 1/tempo s, fist pumps every 2/tempo.
    let beats = if clapper { 1.0 } else { 2.0 };
    let tempo = 1.6 + mood.style * 1.4;
    let phase = (mood.t * tempo / beats).rem_euclid(1.0);
    let k = ((phase * BANK_PHASES as f32).round() as u32) % BANK_PHASES;
    let tempo_b = 1.6 + style * 1.4;
    (base + 1 + k, Mood { t: k as f32 / BANK_PHASES as f32 * beats / tempo_b, cheer: 1.0, style })
}

pub fn pose(p: &Person, rig: &Rig, mood: Mood, place: &Mat4) -> Vec<Mat4> {
    let mut out = Vec::with_capacity(p.bind.len());
    pose_onto(p, rig, mood, place, &mut out);
    out
}

/// [`pose`], its joints added to the end of `out`.
pub fn pose_onto(p: &Person, rig: &Rig, mood: Mood, place: &Mat4, out: &mut Vec<Mat4>) {
    use std::f32::consts::PI;
    let n = p.bind.len();
    let t = mood.t;
    let tempo = 1.6 + mood.style * 1.4;
    let c = mood.cheer.clamp(0.0, 1.0);
    // Local rotations: the few joints that have one (two arms of two, the
    // chest, the head), a later one of the same joint in place of an earlier.
    let mut local = [(usize::MAX, [[0.0f32; 4]; 4]); 6];
    let deg = PI / 180.0;
    // Arms: hang at the sides when calm; raised and pumping when cheering.
    // Some people clap (arms forward) instead of raising them.
    let clapper = mood.style < 0.35;
    for (side, sign) in [(0usize, 1.0f32), (1, -1.0)] {
        let Some((upper, elbow)) = rig.arms[side] else { continue };
        let sway = (t * 0.7 + side as f32 * 1.3).sin() * 4.0 * deg;
        let down = -sign * 75.0 * deg + sway;
        let (shoulder, fwd, bend) = if clapper {
            let clap = (t * tempo * 2.0 * PI).sin() * 0.5 + 0.5;
            // Arms forward and in, hands meeting.
            (-sign * 60.0 * deg, (30.0 + 25.0 * clap) * deg * c, -sign * (50.0 + 30.0 * clap) * deg * c)
        } else {
            let pump = (t * tempo * PI + side as f32 * mood.style * 3.0).sin() * 0.5 + 0.5;
            let up = sign * (40.0 + 35.0 * pump) * deg;
            (up, 10.0 * deg * c, sign * (20.0 + 50.0 * (1.0 - pump)) * deg * c)
        };
        let a = down + (shoulder - down) * c;
        // Upper arm: about Z (down / up), then swung forward about Y.
        local[side * 2] = (upper, mul(&rot(1, -sign * fwd), &rot(2, a)));
        local[side * 2 + 1] = (elbow, mul(&rot(1, -sign * bend.abs() * 0.6), &rot(2, bend * 0.4)));
    }
    if let Some(ch) = rig.chest {
        let lean = (t * 0.5).sin() * 2.0 * deg + c * 6.0 * deg * (t * tempo * PI).sin().max(0.0);
        local[4] = (ch, mul(&rot(2, (t * 0.37 + mood.style * 5.0).sin() * 3.0 * deg), &rot(0, -lean)));
    }
    if let Some(hd) = rig.head {
        let look = (t * 0.23 + mood.style * 9.0).sin() * 20.0 * deg;
        let nod = (t * 0.9).sin() * 4.0 * deg - c * 8.0 * deg;
        local[5] = (hd, mul(&rot(1, look), &rot(0, nod)));
    }
    // Bob with the cheering.
    let bob = c * 2.5 * (t * tempo * 2.0 * PI).sin().abs();
    let root = mul(place, &translate([0.0, bob, 0.0]));
    // Forward kinematics (parents come before children in the game's
    // skeletons; done in order with a fallback for any that do not).
    let first = out.len();
    out.resize(first + n, root);
    let world = &mut out[first..];
    let mut buf = [false; 64];
    let mut long = Vec::new();
    let done: &mut [bool] = if n <= buf.len() {
        &mut buf[..n]
    } else {
        long.resize(n, false);
        &mut long
    };
    for _ in 0..n {
        let mut left = false;
        for j in 0..n {
            if done[j] {
                continue;
            }
            let (pw, pb) = match p.parents[j] {
                Some(pj) if done[pj] => (world[pj], p.bind[pj]),
                Some(_) => {
                    left = true;
                    continue;
                }
                None => (root, [0.0; 3]),
            };
            let b = p.bind[j];
            let at = shift(&pw, [b[0] - pb[0], b[1] - pb[1], b[2] - pb[2]]);
            world[j] = local.iter().rev().find(|l| l.0 == j).map_or(at, |l| mul_affine(&at, &l.1));
            done[j] = true;
        }
        if !left {
            break;
        }
    }
    for (w, b) in world.iter_mut().zip(&p.bind) {
        *w = shift(w, [-b[0], -b[1], -b[2]]);
    }
}

/// `m * translate(t)`.
fn shift(m: &Mat4, t: [f32; 3]) -> Mat4 {
    let mut o = *m;
    for (r, v) in o[3].iter_mut().enumerate() {
        *v += m[0][r] * t[0] + m[1][r] * t[1] + m[2][r] * t[2];
    }
    o
}

/// `a * b` for affine matrices (bottom rows 0 0 0 1).
fn mul_affine(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut o: Mat4 = b.map(|b| std::array::from_fn(|r| a[0][r] * b[0] + a[1][r] * b[1] + a[2][r] * b[2]));
    for r in 0..3 {
        o[3][r] += a[3][r];
        o[r][3] = 0.0;
    }
    o[3][3] = 1.0;
    o
}

/// One crowd card in a level mesh: four vertices of a strip with the whole
/// texture on it, standing upright.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Card {
    /// First vertex index in the mesh.
    pub first: u32,
    /// Bottom edge centre, in the mesh's space.
    pub base: [f32; 3],
    /// Bottom edge direction (unit) and length.
    pub along: [f32; 3],
    pub width: f32,
    pub height: f32,
}

/// The strips (runs) of `mesh`'s group `group`: vertex ranges, each
/// starting where a strip restarts (two restart flags in a row after a
/// vertex that closed a triangle).
pub(crate) fn runs(mesh: &StageMesh, group: usize) -> Vec<(u32, u32)> {
    let start: u32 = mesh.groups.iter().take(group).sum();
    let Some(&count) = mesh.groups.get(group) else { return Vec::new() };
    let vs = &mesh.vertices;
    let end = (start + count).min(vs.len() as u32);
    let restart = |i: u32| vs[i as usize].rgbf[3] & 2 != 0;
    let mut runs = Vec::new();
    let mut i = start;
    while i < end {
        let s = i;
        i += 1;
        while i < end && !(restart(i) && !restart(i - 1)) {
            i += 1;
        }
        runs.push((s, i));
    }
    runs
}

/// The cards of `mesh`'s group `group`: quads (four vertices at an even
/// offset in a strip; neighbouring cards often share a strip) whose UVs
/// cover the texture's whole height. Many are cut: a piece of the
/// picture's width (the stands' ends, between pillars); they count too.
pub fn cards(mesh: &StageMesh, group: usize) -> Vec<Card> {
    let vs = &mesh.vertices;
    let mut out = Vec::new();
    for (s, e) in runs(mesh, group) {
        let mut i = s;
        while i + 4 <= e {
            if let Some(c) = card_at(vs, i) {
                out.push(c);
            }
            i += 2;
        }
    }
    out
}

/// The narrowest piece of a card picture taken for a card (1/4096 of its
/// width): the game's pieces seen are 690 and up.
const MIN_PIECE: u16 = 480;

fn card_at(vs: &[crate::items::StageVertex], s: u32) -> Option<Card> {
    let q: Vec<_> = (s..s + 4).map(|k| vs[k as usize]).collect();
    let (u0, u1) = q.iter().fold((u16::MAX, 0u16), |(a, b), v| (a.min(v.uv[0]), b.max(v.uv[0])));
    let (v0, v1) = q.iter().fold((u16::MAX, 0u16), |(a, b), v| (a.min(v.uv[1]), b.max(v.uv[1])));
    // Whole height: 0..1 in 1/4096 (a little slack for half texels);
    // any piece of the width from about an eighth.
    if u1 - u0 < MIN_PIECE || v1 - v0 < 3900 {
        return None;
    }
    // Bottom: the two vertices with the larger V (the picture's feet).
    let mut idx = [0usize, 1, 2, 3];
    idx.sort_by_key(|&k| std::cmp::Reverse(q[k].uv[1]));
    let (b0, b1) = (q[idx[0]].pos, q[idx[1]].pos);
    let (t0, t1) = (q[idx[2]].pos, q[idx[3]].pos);
    let d = [b1[0] - b0[0], b1[1] - b0[1], b1[2] - b0[2]];
    let width = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if width <= 0.0 || q[idx[0]].uv[0].abs_diff(q[idx[1]].uv[0]) < MIN_PIECE {
        return None;
    }
    let base = [(b0[0] + b1[0]) * 0.5, (b0[1] + b1[1]) * 0.5, (b0[2] + b1[2]) * 0.5];
    let top = [(t0[0] + t1[0]) * 0.5, (t0[1] + t1[1]) * 0.5, (t0[2] + t1[2]) * 0.5];
    let hv = [top[0] - base[0], top[1] - base[1], top[2] - base[2]];
    let height = (hv[0] * hv[0] + hv[1] * hv[1] + hv[2] * hv[2]).sqrt();
    // Bottom edge in the picture's left-to-right order.
    let (l, r) = if q[idx[0]].uv[0] < q[idx[1]].uv[0] { (b0, b1) } else { (b1, b0) };
    let d = [r[0] - l[0], r[1] - l[1], r[2] - l[2]];
    Some(Card { first: s, base, along: [d[0] / width, d[1] / width, d[2] / width], width, height })
}

/// `mesh` with the cards starting at `drop` (vertex indices, as
/// [`cards`] gives them) left out of group `group`. Strips holding a
/// dropped card are cut into separate quads (winding kept: each vertex
/// keeps its parity bit), so their other cards draw exactly as before.
pub fn without(mesh: &StageMesh, group: usize, drop: &[u32]) -> StageMesh {
    let start: u32 = mesh.groups.iter().take(group).sum();
    let Some(&count) = mesh.groups.get(group) else { return mesh.clone() };
    let vs = &mesh.vertices;
    let mut out = StageMesh { vertices: vs[..start as usize].to_vec(), groups: mesh.groups.clone() };
    let piece = |out: &mut StageMesh, a: u32, n: u32| {
        for k in 0..n {
            let mut v = vs[(a + k) as usize];
            if k < 2 {
                v.rgbf[3] |= 2;
            } else {
                v.rgbf[3] &= !2;
            }
            out.vertices.push(v);
        }
    };
    for (s, e) in runs(mesh, group) {
        if !drop.iter().any(|&d| d >= s && d < e) {
            out.vertices.extend_from_slice(&vs[s as usize..e as usize]);
            continue;
        }
        // Triangles close at s+2 .. e-1; quads at even offsets cover two
        // each, an odd strip's last one goes alone.
        let mut i = s;
        while i + 4 <= e {
            if !drop.contains(&i) {
                piece(&mut out, i, 4);
            }
            i += 2;
        }
        if i + 3 == e {
            piece(&mut out, i, 3);
        }
    }
    let end = (start + count) as usize;
    let kept = out.vertices.len() - start as usize;
    out.vertices.extend_from_slice(&vs[end.min(vs.len())..]);
    out.groups[group] = kept as u32;
    out
}

/// The eye position of a clip matrix `wc` (world to clip, perspective):
/// the point clip x, y and w are all zero at. `None` if degenerate.
pub fn eye(wc: &Mat4) -> Option<[f32; 3]> {
    // Rows 0, 1, 3: a[r] . (x, y, z) = -m[3][r].
    let row = |r: usize| [wc[0][r], wc[1][r], wc[2][r], -wc[3][r]];
    let (a, b, c) = (row(0), row(1), row(3));
    let det3 = |m: [[f32; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let m = [[a[0], a[1], a[2]], [b[0], b[1], b[2]], [c[0], c[1], c[2]]];
    let d = det3(m);
    if d.abs() < 1e-12 {
        return None;
    }
    let mut out = [0.0; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let mut mk = m;
        mk[0][k] = a[3];
        mk[1][k] = b[3];
        mk[2][k] = c[3];
        *o = det3(mk) / d;
    }
    Some(out)
}

/// A small deterministic hash for per-person variety.
pub fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// `hash` as 0..1.
pub fn unit(x: u32) -> f32 {
    (hash(x) >> 8) as f32 / (1u32 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::StageVertex;

    fn person() -> Person {
        // The game's townsfolk skeleton (g01_01).
        let parents = vec![None, Some(0), Some(1), Some(2), Some(0), Some(4), Some(5), Some(0), Some(7), Some(7), Some(9), Some(7), Some(11), Some(10), Some(12)];
        let bind = vec![
            [0.0, 0.0, 0.0],
            [-11.0, -17.0, 0.0],
            [-11.0, -60.0, 0.0],
            [-11.0, -103.0, 0.0],
            [11.0, -17.0, 0.0],
            [11.0, -60.0, 0.0],
            [11.0, -103.0, 0.0],
            [0.0, 0.0, 0.0],
            [0.0, 44.0, -3.0],
            [-23.0, 35.0, -3.0],
            [-50.0, 35.0, -3.0],
            [23.0, 35.0, -3.0],
            [50.0, 35.0, -3.0],
            [-76.0, 35.0, -3.0],
            [76.0, 35.0, -3.0],
        ];
        Person { name: "g01_01".into(), parents, bind, meshes: Vec::new(), min_y: -110.0, max_y: 70.0, lod: None, low: false }
    }

    #[test]
    fn bank_pose_is_placed_by_one_transform() {
        let p = person();
        let r = Rig::find(&p);
        let place = mul(&translate([300.0, 20.0, -50.0]), &mul(&rot(1, 0.8), &scale(1.3)));
        for (t, cheer, style) in [(0.0, 0.0, 0.1), (1.3, 1.0, 0.2), (2.7, 1.0, 0.8), (5.1, 0.7, 0.5)] {
            let (idx, m) = bank_pose(Mood { t, cheer, style });
            assert!(idx < 2 * (BANK_PHASES + 1));
            let local = pose(&p, &r, m, &ident());
            let placed = pose(&p, &r, m, &place);
            for (a, b) in local.iter().zip(&placed) {
                let a = mul(&place, a);
                for c in 0..4 {
                    for k in 0..4 {
                        assert!((a[c][k] - b[c][k]).abs() < 1e-3, "{a:?} vs {b:?}");
                    }
                }
            }
        }
        // Same beat, same bank pose; calm people share one.
        assert_eq!(bank_pose(Mood { t: 0.1, cheer: 0.0, style: 0.9 }).0, bank_pose(Mood { t: 7.0, cheer: 0.2, style: 0.5 }).0);
    }

    #[test]
    fn finds_arms_and_head() {
        let p = person();
        let r = Rig::find(&p);
        assert_eq!(r.arms[0], Some((11, 12)));
        assert_eq!(r.arms[1], Some((9, 10)));
        assert_eq!(r.chest, Some(7));
        assert_eq!(r.head, Some(8));
    }

    #[test]
    fn calm_arms_hang_down() {
        let p = person();
        let r = Rig::find(&p);
        let m = pose(&p, &r, Mood { t: 0.0, cheer: 0.0, style: 0.5 }, &ident());
        // Left hand (joint 14) moves with its elbow's matrix (joint 12).
        let hand = apply(&m[12], p.bind[14]);
        assert!(hand[1] < 0.0, "hand {hand:?}");
        assert!(hand[0] > 0.0 && hand[0] < 40.0, "hand {hand:?}");
        // Legs stay put.
        let foot = apply(&m[3], p.bind[3]);
        assert!((foot[1] - p.bind[3][1]).abs() < 0.01);
        let m = pose(&p, &r, Mood { t: 0.3, cheer: 1.0, style: 0.9 }, &ident());
        let hand = apply(&m[12], p.bind[14]);
        assert!(hand[1] > 50.0, "raised hand {hand:?}");
    }

    #[test]
    fn eye_of_a_look_at() {
        // Camera at (10, 20, 30) looking down -Z: clip = P * T(-eye).
        let mut p = ident();
        p[2][3] = -1.0;
        p[3][3] = 0.0;
        let wc = mul(&p, &translate([-10.0, -20.0, -30.0]));
        let e = eye(&wc).unwrap();
        assert!((e[0] - 10.0).abs() < 1e-3 && (e[1] - 20.0).abs() < 1e-3 && (e[2] - 30.0).abs() < 1e-3, "{e:?}");
    }

    #[test]
    fn finds_cards() {
        let v = |x: f32, y: f32, u: u16, vv: u16, f: u8| StageVertex { pos: [x, y, 5.0], uv: [u, vv], rgbf: [0x80, 0x80, 0x80, f] };
        let mesh = StageMesh {
            vertices: vec![
                v(0.0, 100.0, 0, 0, 2),
                v(0.0, 0.0, 0, 4096, 2),
                v(200.0, 100.0, 4096, 0, 0),
                v(200.0, 0.0, 4096, 4096, 0),
                // Not the whole texture.
                v(0.0, 100.0, 0, 0, 2),
                v(0.0, 0.0, 0, 2048, 2),
                v(200.0, 100.0, 2048, 0, 0),
                v(200.0, 0.0, 2048, 2048, 0),
            ],
            groups: vec![8],
        };
        let c = cards(&mesh, 0);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].first, 0);
        assert!((c[0].width - 200.0).abs() < 1e-3 && (c[0].height - 100.0).abs() < 1e-3);
        assert_eq!(c[0].base, [100.0, 0.0, 5.0]);
        assert_eq!(c[0].along, [1.0, 0.0, 0.0]);
    }

    #[test]
    fn shared_strip_cards_and_without() {
        let v = |x: f32, y: f32, u: u16, vv: u16, f: u8| StageVertex { pos: [x, y, 0.0], uv: [u, vv], rgbf: [0x80, 0x80, 0x80, f] };
        // Two cards in one strip (mirrored UVs), then a lone card.
        let mesh = StageMesh {
            vertices: vec![
                v(0.0, 100.0, 0, 0, 2),
                v(0.0, 0.0, 0, 4096, 3),
                v(200.0, 100.0, 4096, 0, 0),
                v(200.0, 0.0, 4096, 4096, 1),
                v(400.0, 100.0, 0, 0, 0),
                v(400.0, 0.0, 0, 4096, 1),
                v(0.0, 300.0, 0, 0, 3),
                v(0.0, 200.0, 0, 4096, 2),
                v(200.0, 300.0, 4096, 0, 1),
                v(200.0, 200.0, 4096, 4096, 0),
            ],
            groups: vec![10],
        };
        let c = cards(&mesh, 0);
        assert_eq!(c.iter().map(|c| c.first).collect::<Vec<_>>(), vec![0, 2, 6]);
        let w = without(&mesh, 0, &[0]);
        // The strip's second card alone, then the lone card as it was.
        assert_eq!(w.groups, vec![8]);
        assert_eq!(w.vertices[0].pos, [200.0, 100.0, 0.0]);
        assert_eq!(w.vertices[0].rgbf[3], 2);
        assert_eq!(w.vertices[1].rgbf[3], 3);
        assert_eq!(w.vertices[2].rgbf[3], 0);
        assert_eq!(w.vertices[3].rgbf[3], 1);
        assert_eq!(cards(&w, 0).iter().map(|c| c.first).collect::<Vec<_>>(), vec![0, 4]);
    }
}
