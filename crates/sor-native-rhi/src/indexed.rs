//! Indexed drawing of what needs no clipping.
//!
//! The VU programs decide per triangle (guard-band reject, clipping), so
//! `model.wgsl` and `stage.wgsl` run each corner of each triangle on its own
//! and work out all three corners in every run: 9 vertex transforms a
//! triangle for models, 54 for level pieces that clip to the screen band.
//! Where a whole draw (or a run of a level piece's clusters) is well inside
//! the clip volume, none of that can change anything: it is drawn through an
//! index buffer and the shader only works out the vertex it was asked for,
//! once per vertex rather than per corner. Same expressions, same picture.
//! (With a back-face test it stays per corner, without the clipping runs.)
//!
//! `SOR_RHI_INDEXED=0`: off (every draw per corner, as before).

use sor_native::items::{Joints, Mat4, ModelMesh};

use crate::{ModelParams, Prep, Rec, MESHLET_TRIS};

pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !matches!(std::env::var("SOR_RHI_INDEXED").as_deref().map(str::trim), Ok("0") | Ok("off")))
}

/// `stage.wgsl` flags.x: the draw is indexed.
pub const STAGE_INDEXED: u32 = 2048;
/// And its clipping bits: the clipping programs, the screen band.
const STAGE_CLIP: u32 = 4;
const STAGE_BAND: u32 = 16;

/// Shortest run of a level piece's clusters drawn apart from the rest: a
/// draw call each, so not for a handful of triangles.
const MIN_RUN: usize = 2;

/// A box: centre and half size.
type Box3 = ([f32; 3], [f32; 3]);

/// Where a model mesh's vertices can be, per joint that moves them.
#[derive(Debug, Clone, Default)]
pub struct JointBoxes {
    boxes: Vec<(u32, Box3)>,
    /// Joints a pose must have.
    joints: usize,
    /// No vertex is further than this from its joint, on any axis.
    reach: f32,
}

/// Where the joints of a whole pose are, and how much the most a joint
/// stretches each axis: one look at a pose for all the parts that share it.
pub struct PoseBounds {
    /// Held: its id is only its own while it is alive.
    _joints: Joints,
    lo: [f32; 4],
    hi: [f32; 4],
    stretch: [f32; 4],
}

impl PoseBounds {
    fn of(joints: &Joints) -> Self {
        let (mut lo, mut hi, mut stretch) = ([f32::MAX; 4], [f32::MIN; 4], [0.0f32; 4]);
        for m in joints.iter() {
            for k in 0..4 {
                let s = m[0][k].abs() + m[1][k].abs() + m[2][k].abs();
                lo[k] = if m[3][k] < lo[k] { m[3][k] } else { lo[k] };
                hi[k] = if m[3][k] > hi[k] { m[3][k] } else { hi[k] };
                stretch[k] = if s > stretch[k] { s } else { stretch[k] };
            }
        }
        PoseBounds { _joints: joints.clone(), lo, hi, stretch }
    }

    /// Grows `out` by a box around [`JointBoxes::posed`]'s for this pose.
    fn around(&self, mesh: &JointBoxes, out: &mut ([f32; 3], [f32; 3])) {
        for k in 0..3 {
            out.0[k] = out.0[k].min(self.lo[k] - self.stretch[k] * mesh.reach);
            out.1[k] = out.1[k].max(self.hi[k] + self.stretch[k] * mesh.reach);
        }
    }
}

impl JointBoxes {
    /// A vertex on two joints is somewhere between the two places they put
    /// it, so it counts for both.
    pub fn of(mesh: &ModelMesh) -> Self {
        let mut boxes: Vec<Option<([f32; 3], [f32; 3])>> = Vec::new();
        for v in &mesh.vertices {
            let mut add = |addr: u32| {
                let j = (addr / 4) as usize;
                if boxes.len() <= j {
                    boxes.resize(j + 1, None);
                }
                let (lo, hi) = boxes[j].get_or_insert((v.pos, v.pos));
                for k in 0..3 {
                    lo[k] = lo[k].min(v.pos[k]);
                    hi[k] = hi[k].max(v.pos[k]);
                }
            };
            add(v.mat_a);
            if v.mat_b != 0 {
                add(v.mat_b);
            }
        }
        let joints = boxes.len();
        let reach = boxes.iter().flatten().flat_map(|(lo, hi)| lo.iter().chain(hi)).fold(0.0f32, |r, v| r.max(v.abs()));
        let boxes = boxes
            .into_iter()
            .enumerate()
            .filter_map(|(j, b)| {
                let (lo, hi) = b?;
                Some((j as u32, ([0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5), [0, 1, 2].map(|k| (hi[k] - lo[k]) * 0.5))))
            })
            .collect();
        JointBoxes { boxes, joints, reach }
    }

    /// The box around the mesh posed by `joints`, grown into `out`. False:
    /// a joint is missing (the shader has its own answer for that).
    fn posed(&self, joints: &[Mat4], out: &mut ([f32; 3], [f32; 3])) -> bool {
        // Kept in locals of plain arrays: this runs for every joint of the
        // crowd, every picture.
        let (mut lo, mut hi) = ([f32::MAX; 4], [f32::MIN; 4]);
        for (j, (c, h)) in &self.boxes {
            let Some(m) = joints.get(*j as usize) else { return false };
            for k in 0..4 {
                let mid = m[0][k] * c[0] + m[1][k] * c[1] + m[2][k] * c[2] + m[3][k];
                let half = m[0][k].abs() * h[0] + m[1][k].abs() * h[1] + m[2][k].abs() * h[2];
                lo[k] = if mid - half < lo[k] { mid - half } else { lo[k] };
                hi[k] = if mid + half > hi[k] { mid + half } else { hi[k] };
            }
        }
        for k in 0..3 {
            out.0[k] = out.0[k].min(lo[k]);
            out.1[k] = out.1[k].max(hi[k]);
        }
        !self.boxes.is_empty()
    }
}

/// Row `k` of a column-major matrix.
fn row(m: &Mat4, k: usize) -> [f32; 4] {
    [m[0][k], m[1][k], m[2][k], m[3][k]]
}

/// `a * s + b`.
fn axpy(a: [f32; 4], s: f32, b: [f32; 4]) -> [f32; 4] {
    [0, 1, 2, 3].map(|k| a[k] * s + b[k])
}

/// The six planes of clip matrix `m` (inside: `dot(plane, (p, 1)) >= 0`);
/// inside all of them w is positive.
fn clip_planes(m: &Mat4) -> [[f32; 4]; 6] {
    let w = row(m, 3);
    let [x, y, z] = [0, 1, 2].map(|k| row(m, k));
    [axpy(x, 1.0, w), axpy(x, -1.0, w), axpy(y, 1.0, w), axpy(y, -1.0, w), axpy(z, 1.0, w), axpy(z, -1.0, w)]
}

/// The box is on the inside of every plane, with room for rounding.
/// NaN anywhere: false.
fn box_inside(planes: &[[f32; 4]], (c, h): &Box3) -> bool {
    planes.iter().all(|p| {
        let mid = [p[0] * c[0], p[1] * c[1], p[2] * c[2]];
        let half = p[0].abs() * h[0] + p[1].abs() * h[1] + p[2].abs() * h[2];
        let size = mid[0].abs() + mid[1].abs() + mid[2].abs() + p[3].abs() + half;
        mid[0] + mid[1] + mid[2] + p[3] - half > size * 1e-4
    })
}

/// What the clip planes do to a level cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seen {
    /// Nothing: every triangle is drawn whole.
    Whole,
    /// Maybe something.
    Part,
    /// No triangle of it reaches the picture.
    Out,
}

/// The planes a level draw is held against: the clip volume and the screen
/// band (`stage.wgsl` `band`), and the picture itself.
struct StagePlanes {
    whole: [[f32; 4]; 10],
    picture: [[f32; 4]; 5],
}

impl StagePlanes {
    fn of(wc: &Mat4, ws: &Mat4, offset_size: [f32; 4]) -> Self {
        let [ox, oy, w, h] = offset_size;
        let (x, y, sw) = (row(ws, 0), row(ws, 1), row(ws, 3));
        // Edges at x0, y0, x1, y1.
        let edges = |e: [f32; 4]| [axpy(sw, -e[0], x), axpy(x, -1.0, sw.map(|v| v * e[2])), axpy(sw, -e[1], y), axpy(y, -1.0, sw.map(|v| v * e[3]))];
        let (mx, my) = (w * 0.25, h * 0.25);
        let c = clip_planes(wc);
        let b = edges([ox - mx, oy - my, ox + w + mx, oy + h + my]);
        // A pixel of margin for the jitter, as `meshlet_cull.wgsl`.
        let p = edges([ox - 2.0, oy - 2.0, ox + w + 2.0, oy + h + 2.0]);
        StagePlanes { whole: [c[0], c[1], c[2], c[3], c[4], c[5], b[0], b[1], b[2], b[3]], picture: [sw, p[0], p[1], p[2], p[3]] }
    }

    fn sees(&self, s: &[f32; 4]) -> Seen {
        // (centre's distance, sphere's reach), both times the normal's length.
        let at = |p: &[f32; 4]| {
            let d = p[0] * s[0] + p[1] * s[1] + p[2] * s[2] + p[3];
            (d, s[3] * (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt(), (p[3].abs() + d.abs()) * 1e-4)
        };
        if s[3] < 0.0 || self.picture.iter().map(at).any(|(d, r, _)| d < -r) {
            return Seen::Out;
        }
        if self.whole.iter().map(at).all(|(d, r, e)| d > r + e) {
            Seen::Whole
        } else {
            Seen::Part
        }
    }
}

/// Index buffer of a level mesh: the corners of every triangle slot of
/// `tris` (`StageMeshData::tris`), padding slots empty.
pub fn stage_indices(tris: &[u32]) -> Vec<u32> {
    tris.iter().flat_map(|&i| if i >= 2 { [i - 2, i - 1, i] } else { [0; 3] }).collect()
}

/// `(first, count, how)` runs of a group's triangle range by what the planes
/// do to its clusters, in order.
fn runs(first: u32, count: u32, seen: impl Fn(usize) -> Seen) -> Vec<(u32, u32, Seen)> {
    let end = first + count;
    let mut out: Vec<(u32, u32, Seen)> = Vec::new();
    let (c0, c1) = (first / MESHLET_TRIS, end.div_ceil(MESHLET_TRIS));
    let kinds: Vec<Seen> = (c0..c1).map(|c| seen(c as usize)).collect();
    let mut i = 0;
    while i < kinds.len() {
        let mut j = i + 1;
        while j < kinds.len() && kinds[j] == kinds[i] {
            j += 1;
        }
        let whole_draw = i == 0 && j == kinds.len();
        // A short run goes with the others: per corner is always right.
        let kind = if j - i < MIN_RUN && !whole_draw { Seen::Part } else { kinds[i] };
        let a = ((c0 + i as u32) * MESHLET_TRIS).max(first);
        let b = ((c0 + j as u32) * MESHLET_TRIS).min(end);
        match out.last_mut() {
            Some(l) if l.2 == kind => l.1 += b - a,
            _ => out.push((a, b - a, kind)),
        }
        i = j;
    }
    out
}

impl Prep {
    /// Marks the model draw `rec` as indexed (or as unclipped) when nothing of it can be
    /// rejected or clipped.
    pub(crate) fn index_model(&mut self, rec: &mut Rec) {
        if !self.indexed || !on() {
            return;
        }
        let Rec::Model { params, mesh, joints, prev_joints, jlerp, vertices, indexed, .. } = rec else { return };
        // Not the back-face programs without clipping (2, 12: they look at
        // the triangle), the mask (11: likewise) or world points (4: no
        // joints).
        let program = params.flags[0];
        if !matches!(program, 0 | 1 | 3 | 5..=10) {
            return;
        }
        // 1 never rejects.
        if program != 1 {
            let Some(b) = self.model_boxes.get(mesh) else { return };
            // First by the whole pose, which its parts share: a box around
            // the exact one, so inside means inside.
            let prev = prev_joints.as_ref().filter(|_| jlerp.is_some());
            let has = |j: &Joints| !b.boxes.is_empty() && j.len() >= b.joints;
            let near = has(joints) && prev.is_none_or(has) && {
                let mut at = ([f32::MAX; 3], [f32::MIN; 3]);
                for j in std::iter::once(&*joints).chain(prev) {
                    self.pose_bounds.entry(j.id()).or_insert_with(|| PoseBounds::of(j)).around(b, &mut at);
                }
                model_inside(params, at)
            };
            let mut at = ([f32::MAX; 3], [f32::MIN; 3]);
            if !near && !b.posed(joints, &mut at) {
                return;
            }
            // Blended on the GPU: somewhere between the two poses.
            if !near && jlerp.is_some() && !prev_joints.as_ref().is_some_and(|p| b.posed(p, &mut at)) {
                return;
            }
            if !near && !model_inside(params, at) {
                return;
            }
        }
        // The clipping programs' nine runs a triangle.
        if matches!(program, 5 | 6 | 8) {
            *vertices /= 3;
        }
        if program == 6 {
            // Still by triangle for the back-face test, but nothing to clip.
            params.flags[0] = 2;
            return;
        }
        *indexed = true;
        self.stats.indexed += u64::from(*vertices / 3);
    }

    /// Splits level draws (from `at` on) into runs drawn indexed, runs drawn
    /// per corner, and leaves out what the picture never shows.
    pub(crate) fn index_stage(&mut self, out: &mut Vec<Rec>, at: usize) {
        if !self.indexed || !on() || at >= out.len() {
            return;
        }
        // One level piece: every group has the same camera and mesh.
        let Rec::Stage { params, mesh, .. } = &out[at] else { return };
        let Some(spheres) = self.stage_spheres.get(mesh) else { return };
        let planes = StagePlanes::of(&params.wc, &params.ws, params.offset_size);
        let mut split = Vec::with_capacity(out.len() - at);
        for r in out.drain(at..) {
            let Rec::Stage { pipe, params, mesh, first, count, per, tex, sampler, material, .. } = r else {
                split.push(r);
                continue;
            };
            // The back-face test looks at the triangle: still by corner, but
            // with nothing to clip three runs do.
            let faces = params.flags[0] & 1 != 0;
            let seen = |c: usize| spheres.get(c).map_or(Seen::Part, |s| planes.sees(s));
            for (first, count, how) in runs(first, count, seen) {
                let mut params = params;
                let mut per = per;
                let indexed = match how {
                    Seen::Out => {
                        self.stats.triangles = self.stats.triangles.saturating_sub(u64::from(count));
                        continue;
                    }
                    Seen::Whole => {
                        params.flags[0] &= !(STAGE_CLIP | STAGE_BAND);
                        per = 3;
                        !faces
                    }
                    Seen::Part => false,
                };
                if indexed {
                    params.flags[0] |= STAGE_INDEXED;
                    self.stats.indexed += u64::from(count);
                }
                split.push(Rec::Stage { pipe, params, mesh, first, count, per, tex, sampler, material, indexed });
            }
        }
        out.append(&mut split);
    }
}

/// The posed box `lo..hi` is inside `params`' clip volume.
fn model_inside(params: &ModelParams, (lo, hi): ([f32; 3], [f32; 3])) -> bool {
    let b = ([0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5), [0, 1, 2].map(|k| (hi[k] - lo[k]) * 0.5));
    box_inside(&clip_planes(&params.wc), &b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_native::items::ModelVertex;

    /// A camera at the origin looking along +z: w = z, x and y within it.
    const CAM: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 1.0], [0.0, 0.0, -2.0, 0.0]];

    fn moved(x: f32, z: f32) -> Mat4 {
        [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [x, 0.0, z, 1.0]]
    }

    fn mesh() -> ModelMesh {
        let mut m = ModelMesh::default();
        for (pos, a, b) in [([0.0, 0.0, 0.0], 0, 0), ([2.0, 1.0, 0.0], 4, 0), ([1.0, -1.0, 1.0], 0, 4)] {
            m.vertices.push(ModelVertex { pos, mat_a: a, mat_b: b, ..Default::default() });
        }
        m
    }

    fn posed(joints: &[Mat4]) -> Option<([f32; 3], [f32; 3])> {
        let mut at = ([f32::MAX; 3], [f32::MIN; 3]);
        JointBoxes::of(&mesh()).posed(joints, &mut at).then_some(at)
    }

    #[test]
    fn boxes_follow_the_joints() {
        let (lo, hi) = posed(&[moved(0.0, 10.0), moved(5.0, 20.0)]).unwrap();
        assert_eq!((lo, hi), ([0.0, -1.0, 10.0], [7.0, 1.0, 21.0]));
        // A joint the pose does not have.
        assert!(posed(&[moved(0.0, 10.0)]).is_none());
    }

    #[test]
    fn whole_pose_holds_the_exact_box() {
        let turned: Mat4 = [[0.0, -2.0, 0.0, 0.0], [1.5, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [-3.0, 4.0, 12.0, 1.0]];
        let b = JointBoxes::of(&mesh());
        for pose in [vec![moved(0.0, 10.0), moved(5.0, 20.0)], vec![turned, moved(-1.0, 9.0), moved(80.0, -5.0)]] {
            let (mut exact, mut around) = (([f32::MAX; 3], [f32::MIN; 3]), ([f32::MAX; 3], [f32::MIN; 3]));
            assert!(b.posed(&pose, &mut exact));
            PoseBounds::of(&pose.into()).around(&b, &mut around);
            for k in 0..3 {
                assert!(around.0[k] <= exact.0[k] && around.1[k] >= exact.1[k], "{around:?} {exact:?}");
            }
        }
    }

    #[test]
    fn only_wholly_inside_counts() {
        let p = clip_planes(&CAM);
        let inside = |x: f32, z: f32| box_inside(&p, &([x, 0.0, z], [1.0; 3]));
        assert!(inside(0.0, 10.0));
        assert!(!inside(8.5, 10.0)); // 9.5 against w = 9
        assert!(!inside(0.0, 1.0)); // reaches the near plane
        assert!(!inside(0.0, -10.0)); // behind the eye
        assert!(!inside(f32::NAN, 10.0));
    }

    #[test]
    fn runs_keep_order_and_cover_what_shows() {
        use Seen::*;
        let kinds = [Whole, Whole, Part, Whole, Part, Out, Out, Out, Whole, Whole];
        let r = runs(10, 9 * 64 + 20, |c| kinds[c]);
        assert_eq!(r, [(10, 118, Whole), (128, 192, Part), (320, 192, Out), (512, 94, Whole)]);
        // A piece of one cluster is not a short run.
        assert_eq!(runs(64, 5, |_| Whole), [(64, 5, Whole)]);
    }

    #[test]
    fn level_clusters() {
        // Screen = the clip volume's middle half, 100 x 100 at offset 0.
        let ws: Mat4 = [[100.0, 0.0, 0.0, 0.0], [0.0, 100.0, 0.0, 0.0], [50.0, 50.0, 0.0, 1.0], [0.0, 0.0, 0.0, 0.0]];
        let p = StagePlanes::of(&CAM, &ws, [0.0, 0.0, 100.0, 100.0]);
        assert_eq!(p.sees(&[0.0, 0.0, 10.0, 1.0]), Seen::Whole);
        assert_eq!(p.sees(&[0.0, 0.0, 10.0, 9.0]), Seen::Part);
        assert_eq!(p.sees(&[9.0, 0.0, 10.0, 1.0]), Seen::Out);
        // Past the picture's edge, inside the band's.
        assert_eq!(p.sees(&[5.5, 0.0, 10.0, 0.6]), Seen::Whole);
        assert_eq!(p.sees(&[7.2, 0.0, 10.0, 2.5]), Seen::Part);
        assert_eq!(p.sees(&[0.0, 0.0, -10.0, 1.0]), Seen::Out);
        assert_eq!(p.sees(&[0.0, 0.0, 0.0, -1.0]), Seen::Out);
    }

    #[test]
    fn indices_name_every_corner() {
        assert_eq!(stage_indices(&[2, 3, 0, 9]), [0, 1, 2, 1, 2, 3, 0, 0, 0, 7, 8, 9]);
    }
}
