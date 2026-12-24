//! Poses between two whole 60ths (delta-time-2 design, section 4).
//!
//! `from` is every model's pose at the whole 60th `n`, `to` the pose the
//! trial step reached, and [`at`] the pose a share `a` of the way. Nothing
//! here writes to the game.
//!
//! The game keeps a world matrix per joint (`classMODEL::mpWmat`), each
//! made from the matrix `_JNT_WK::pParent` points at: another joint of the
//! same body, the model's own `mWorld`, or a joint of *another* model (a
//! weapon in a hand, a held victim). So one rule serves bodies, weapons and
//! holds:
//!
//! - **turn**: each joint's world turn goes the short way round. World and
//!   not local, because the game often turns a body by flipping its root and
//!   counter-turning the hips in the same frame: the parts that are seen
//!   hardly move, and blending the root's flip would swing them;
//! - **place**: a joint stays where it is in its parent's frame, so limbs
//!   keep their length and a sword stays in the fist. Where the parent
//!   flipped, or was another matrix before, the place goes straight;
//! - **cuts**: a model that is new, changed or jumped stays at `from`, with
//!   everything that hangs on it, until the real step has it.
//!
//! `a <= 0` gives `from` and `a >= 1` gives `to`, bit for bit.

use std::collections::{BTreeMap, HashMap};

/// Rows of four floats, row vectors, translation last (as the VU has them).
pub use sor_native::items::Mat4;
use sor_sim::guest::Guest;

use crate::live;

const WORK_MAN: u32 = 0x004e_69e0;
const RAM_END: u32 = 0x0200_0000;
/// `classOBJ_MODEL::mModel`.
pub const MODEL: u32 = 0x50;

/// Whose work a model is (`classWORK_CORE::mGroup`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Who {
    Player,
    Enemy,
    Npc,
    Actor,
    Weapon,
    Object,
}

/// The work lists: `classWORK_MAN::mpList_tag[mGroup]`.
pub const LISTS: [(u32, Who); 6] = [
    (WORK_MAN, Who::Player),
    (WORK_MAN + 0x4, Who::Enemy),
    (WORK_MAN + 0x8, Who::Npc),
    (WORK_MAN + 0xc, Who::Actor),
    (WORK_MAN + 0x10, Who::Weapon),
    (WORK_MAN + 0x20, Who::Object),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    /// World matrix.
    pub world: Mat4,
    /// `_JNT_WK::ofs`: `drawn = ofs * world`.
    pub ofs: Mat4,
    /// The game's own drawn matrix (`mpWnmat`) for `world`.
    pub drawn: Mat4,
    /// Guest address of the matrix this joint hangs on (0: none).
    pub parent: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelPose {
    /// Guest address of the `classMODEL` (work + 0x50).
    pub model: u32,
    pub who: Who,
    /// `mWork_unq_id`: another work in the same memory has another one.
    pub unq: u32,
    /// `mpMod`: the mesh in use.
    pub module: u32,
    /// `mWorld` (guest address `model + 0x10`).
    pub world: Mat4,
    /// Guest address of the first joint's world matrix.
    pub wmat: u32,
    pub joints: Vec<Joint>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Poses {
    pub models: Vec<ModelPose>,
}

/// The pose model `this` is drawn with now, or `None` when it is hidden. An
/// attached model (attribute 0x2000) is drawn with its parent's skeleton.
/// `who` and `unq` are filled in by [`owners`].
pub(crate) fn model(g: &mut dyn Guest, this: u32) -> Option<ModelPose> {
    let drawn = live::joints(g, this)?;
    Some(pose(g, this, drawn))
}

/// The same, hidden or not: for a model already seen drawn.
pub(crate) fn model_kept(g: &mut dyn Guest, this: u32) -> Option<ModelPose> {
    let drawn = live::joints_kept(g, this)?;
    Some(pose(g, this, drawn))
}

fn pose(g: &mut dyn Guest, this: u32, drawn: Vec<Mat4>) -> ModelPose {
    let skel = if g.read_u32(this) & 0x2000 != 0 { g.read_u32(this + 0x120) } else { this };
    let (module, jnt, wmat) = (g.read_u32(skel + 0x78), g.read_u32(skel + 0x80), g.read_u32(skel + 0x90));
    let has = jnt != 0 && wmat != 0;
    let joints = drawn
        .into_iter()
        .zip(0u32..)
        .map(|(drawn, j)| {
            let (w, k) = (wmat + j * 0x40, jnt + j * 0xe0);
            if has {
                let (world, ofs) = (live::mat4(g, w), live::mat4(g, k + 0x40));
                // Some parts are written in only one of the two buffers
                // (trackside objects of the race); the other still holds
                // the unit matrix.
                let plain = mul(&ofs, &world);
                let drawn = if dist(&drawn, &plain) > UNWRITTEN { plain } else { drawn };
                Joint { world, ofs, drawn, parent: g.read_u32(k + 0xd0) }
            } else {
                Joint { world: drawn, ofs: UNIT, drawn, parent: 0 }
            }
        })
        .collect();
    ModelPose { model: this, who: Who::Object, unq: 0, module, world: live::mat4(g, skel + 0x10), wmat, joints }
}

/// Fills in whose each model is, from the work lists.
pub(crate) fn owners(g: &mut dyn Guest, p: &mut Poses) {
    let ok = |p: u32| p != 0 && p & 3 == 0 && p < RAM_END - 0x1000;
    let mut of = HashMap::new();
    for (head, who) in LISTS {
        let (mut l, mut n) = (g.read_u32(head), 0);
        while ok(l) && n < 1024 {
            let w = g.read_u32(l + 4);
            if ok(w) {
                of.insert(w + MODEL, (who, g.read_u32(w + 0xc)));
            }
            l = g.read_u32(l);
            n += 1;
        }
    }
    for m in &mut p.models {
        if let Some(&(who, unq)) = of.get(&m.model) {
            (m.who, m.unq) = (who, unq);
        }
    }
}

/// A drawn matrix further than this from where its joint is was never
/// written, in game units.
const UNWRITTEN: f32 = 1000.0;
const UNIT: Mat4 = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

type V3 = [f32; 3];
fn row3(m: &Mat4, r: usize) -> V3 {
    [m[r][0], m[r][1], m[r][2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn lerp3(a: V3, b: V3, t: f32) -> V3 {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}
/// `a * b` (row vectors: `a` first).
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut o = [[0.0; 4]; 4];
    for (r, row) in o.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = (0..4).map(|k| a[r][k] * b[k][c]).sum();
        }
    }
    o
}

/// A matrix as a turn (quaternion x y z w) and a length per axis. `None`
/// when it is no turn: squashed, sheared or mirrored.
fn split(m: &Mat4) -> Option<([f32; 4], V3)> {
    let mut len = [0.0; 3];
    let mut r = [[0.0f32; 3]; 3];
    for i in 0..3 {
        let v = row3(m, i);
        len[i] = dot(v, v).sqrt();
        if !(len[i] > 1e-6 && len[i].is_finite()) {
            return None;
        }
        r[i] = v.map(|x| x / len[i]);
    }
    if dot(r[0], r[1]).abs() > 0.02 || dot(r[1], r[2]).abs() > 0.02 || dot(r[0], r[2]).abs() > 0.02 || dot(cross(r[0], r[1]), r[2]) < 0.0 {
        return None;
    }
    let t = r[0][0] + r[1][1] + r[2][2];
    let mut q = if t > 0.0 {
        [r[1][2] - r[2][1], r[2][0] - r[0][2], r[0][1] - r[1][0], 1.0 + t]
    } else if r[0][0] >= r[1][1] && r[0][0] >= r[2][2] {
        [1.0 + r[0][0] - r[1][1] - r[2][2], r[0][1] + r[1][0], r[2][0] + r[0][2], r[1][2] - r[2][1]]
    } else if r[1][1] >= r[2][2] {
        [r[0][1] + r[1][0], 1.0 + r[1][1] - r[0][0] - r[2][2], r[1][2] + r[2][1], r[2][0] - r[0][2]]
    } else {
        [r[2][0] + r[0][2], r[1][2] + r[2][1], 1.0 + r[2][2] - r[0][0] - r[1][1], r[0][1] - r[1][0]]
    };
    let l = q.iter().map(|x| x * x).sum::<f32>().sqrt();
    q.iter_mut().for_each(|x| *x /= l);
    Some((q, len))
}

fn join(q: [f32; 4], len: V3, p: V3) -> Mat4 {
    let [x, y, z, w] = q;
    let r = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
        [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
        [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    let mut m = [[0.0; 4]; 4];
    for i in 0..3 {
        for c in 0..3 {
            m[i][c] = r[i][c] * len[i];
        }
    }
    m[3] = [p[0], p[1], p[2], 1.0];
    m
}

fn slerp(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let mut d: f32 = (0..4).map(|i| a[i] * b[i]).sum();
    let s = if d < 0.0 { -1.0 } else { 1.0 };
    d = (d * s).min(1.0);
    let (ka, kb) = if d > 0.9995 {
        (1.0 - t, t)
    } else {
        let th = d.acos();
        (((1.0 - t) * th).sin() / th.sin(), (t * th).sin() / th.sin())
    };
    let q: [f32; 4] = std::array::from_fn(|i| ka * a[i] + kb * s * b[i]);
    let l = q.iter().map(|x| x * x).sum::<f32>().sqrt();
    q.map(|x| x / l)
}

/// The turn between two matrices, in radians (0 when either is no turn).
pub fn turn(a: &Mat4, b: &Mat4) -> f32 {
    let (Some((p, _)), Some((q, _))) = (split(a), split(b)) else { return 0.0 };
    let d: f32 = (0..4).map(|i| p[i] * q[i]).sum();
    2.0 * d.abs().min(1.0).acos()
}

fn dist(a: &Mat4, b: &Mat4) -> f32 {
    let d = sub(row3(a, 3), row3(b, 3));
    dot(d, d).sqrt()
}

/// Inverse of an affine matrix.
fn inverse(m: &Mat4) -> Option<Mat4> {
    let (a, b, c) = (row3(m, 0), row3(m, 1), row3(m, 2));
    let (x, y, z) = (cross(b, c), cross(c, a), cross(a, b));
    let d = dot(a, x);
    if !(d.abs() > 1e-9 && d.is_finite()) {
        return None;
    }
    let mut o = [[0.0; 4]; 4];
    for i in 0..3 {
        o[i] = [x[i] / d, y[i] / d, z[i] / d, 0.0];
    }
    let p = row3(m, 3);
    for i in 0..3 {
        o[3][i] = -(p[0] * o[0][i] + p[1] * o[1][i] + p[2] * o[2][i]);
    }
    o[3][3] = 1.0;
    Some(o)
}

fn place(p: V3, m: &Mat4) -> V3 {
    std::array::from_fn(|c| p[0] * m[0][c] + p[1] * m[1][c] + p[2] * m[2][c] + m[3][c])
}

/// Furthest a character goes in one 60th without it being a jump cut, in
/// game units (a run is about 10 to 20). Weapons and objects fly faster.
const JUMP_BODY: f32 = 200.0;
const JUMP_THING: f32 = 600.0;
/// A parent that turned more than this flipped (see the module notes).
const FLIP: f32 = std::f32::consts::FRAC_PI_2;

fn is_cut(f: &ModelPose, t: &ModelPose) -> bool {
    if f.unq != t.unq || f.module != t.module || f.joints.len() != t.joints.len() || f.wmat != t.wmat {
        return true;
    }
    let far = match f.who {
        Who::Weapon | Who::Object => JUMP_THING,
        _ => JUMP_BODY,
    };
    // The joints, not `mWorld`: that is what is seen.
    let near = f.joints.iter().zip(&t.joints).map(|(a, b)| dist(&a.world, &b.world)).fold(f32::INFINITY, f32::min);
    // NaN counts as a cut.
    near.partial_cmp(&far).is_none_or(|o| o == std::cmp::Ordering::Greater)
}

/// One matrix of a pose at `from`, at `to` and in between.
#[derive(Clone, Copy)]
struct Span {
    from: Mat4,
    to: Mat4,
    at: Mat4,
    /// The model it belongs to is held at `from`.
    held: bool,
}

/// `m` blended with its place kept in the parent's frame.
fn blend(f: &Mat4, t: &Mat4, a: f32, parent: Option<&Span>) -> Mat4 {
    if f == t && parent.is_none_or(|p| p.from == p.to) {
        return *f;
    }
    let straight = lerp3(row3(f, 3), row3(t, 3), a);
    let p = parent
        .filter(|p| turn(&p.from, &p.to) < FLIP)
        .and_then(|p| {
            let (lf, lt) = (place(row3(f, 3), &inverse(&p.from)?), place(row3(t, 3), &inverse(&p.to)?));
            Some(place(lerp3(lf, lt, a), &p.at))
        })
        .filter(|p| p.iter().all(|x| x.is_finite()))
        .unwrap_or(straight);
    match (split(f), split(t)) {
        (Some((qf, lf)), Some((qt, lt))) => join(slerp(qf, qt, a), lerp3(lf, lt, a), p),
        _ => {
            let mut m: Mat4 = std::array::from_fn(|r| std::array::from_fn(|c| lerp(f[r][c], t[r][c], a)));
            m[3][..3].copy_from_slice(&p);
            m
        }
    }
}

/// The poses at share `a` of the way from `from` to `to`. Models only in
/// `to` are left out (not there yet); models only in `from` stay.
pub fn at(from: &Poses, to: &Poses, a: f32) -> Poses {
    // NaN: `from`.
    if a.is_nan() || a <= 0.0 {
        return from.clone();
    }
    if a >= 1.0 {
        return to.clone();
    }
    let by_model: HashMap<u32, &ModelPose> = to.models.iter().map(|m| (m.model, m)).collect();
    // Matrix address -> model, joint (None: `mWorld`), to follow parents
    // into other models.
    let mut owner: HashMap<u32, (usize, Option<usize>)> = HashMap::new();
    for (i, m) in from.models.iter().enumerate() {
        owner.insert(m.model + 0x10, (i, None));
        for j in 0..m.joints.len() {
            owner.insert(m.wmat + 0x40 * j as u32, (i, Some(j)));
        }
    }
    let pair: Vec<Option<&ModelPose>> =
        from.models.iter().map(|f| by_model.get(&f.model).copied().filter(|t| !is_cut(f, t))).collect();

    struct Walk<'a> {
        from: &'a Poses,
        pair: &'a [Option<&'a ModelPose>],
        owner: &'a HashMap<u32, (usize, Option<usize>)>,
        done: HashMap<u32, Option<Span>>,
        a: f32,
    }
    impl Walk<'_> {
        fn get(&mut self, addr: u32) -> Option<Span> {
            if let Some(s) = self.done.get(&addr) {
                return *s;
            }
            let &(i, j) = self.owner.get(&addr)?;
            // A ring of parents (never seen) ends here instead of looping.
            self.done.insert(addr, None);
            let f = &self.from.models[i];
            let s = match (j, self.pair[i]) {
                (None, None) => Span { from: f.world, to: f.world, at: f.world, held: true },
                (Some(j), None) => {
                    let w = f.joints[j].world;
                    Span { from: w, to: w, at: w, held: true }
                }
                (None, Some(t)) => Span { from: f.world, to: t.world, at: blend(&f.world, &t.world, self.a, None), held: false },
                (Some(j), Some(t)) => {
                    let (jf, jt) = (&f.joints[j], &t.joints[j]);
                    // Changed hands: no common parent, go straight.
                    let parent = if jf.parent == jt.parent { self.get(jf.parent) } else { None };
                    if parent.is_some_and(|p| p.held) {
                        // Hangs on something held at `from`: held with it.
                        Span { from: jf.world, to: jf.world, at: jf.world, held: true }
                    } else {
                        let at = blend(&jf.world, &jt.world, self.a, parent.as_ref());
                        Span { from: jf.world, to: jt.world, at, held: false }
                    }
                }
            };
            self.done.insert(addr, Some(s));
            Some(s)
        }
    }
    let mut w = Walk { from, pair: &pair, owner: &owner, done: HashMap::with_capacity(owner.len()), a };
    let mut out = from.clone();
    for (i, m) in out.models.iter_mut().enumerate() {
        if let Some(s) = w.get(m.model + 0x10) {
            m.world = s.at;
        }
        for (j, jn) in m.joints.iter_mut().enumerate() {
            if let Some(s) = w.get(m.wmat + 0x40 * j as u32) {
                jn.set(s.at);
                // The shift on its way from one to the other.
                if let (false, Some(t)) = (s.held, pair[i]) {
                    let (sf, st) = (from.models[i].joints[j].shift(), t.joints[j].shift());
                    if sf != st {
                        sf.iter().for_each(|d| jn.add(d, -a));
                        st.iter().for_each(|d| jn.add(d, a));
                    }
                }
            }
        }
    }
    out
}

impl Joint {
    fn set(&mut self, world: Mat4) {
        // Unmoved: keep the game's own bits.
        if world != self.world {
            let shift = self.shift();
            self.world = world;
            self.drawn = mul(&self.ofs, &world);
            if let Some(s) = shift {
                self.add(&s, 1.0);
            }
        }
    }

    /// What the game added to `ofs * world` for drawing: it seats the men
    /// of a chariot race 10 units lower than their skeleton. `None` when
    /// there is nothing but rounding.
    fn shift(&self) -> Option<Mat4> {
        let plain = mul(&self.ofs, &self.world);
        let d: Mat4 = std::array::from_fn(|r| std::array::from_fn(|c| self.drawn[r][c] - plain[r][c]));
        let far = |r: usize, e: f32| d[r].iter().any(|x| x.abs() > e);
        (far(3, 0.05) || (0..3).any(|r| far(r, 0.001))).then_some(d)
    }

    fn add(&mut self, d: &Mat4, k: f32) {
        for (row, e) in self.drawn.iter_mut().zip(d) {
            for (v, e) in row.iter_mut().zip(e) {
                *v += e * k;
            }
        }
    }
}

impl Poses {
    /// What the renderer takes: per model, the matrices it draws with
    /// (as `mpWnmat`).
    pub fn drawn(&self) -> BTreeMap<u32, Vec<Mat4>> {
        self.models.iter().map(|m| (m.model, m.joints.iter().map(|j| j.drawn).collect())).collect()
    }
    /// Puts `other`'s models in place of the same ones here.
    pub(crate) fn put(&mut self, other: &Poses) {
        for o in &other.models {
            match self.models.iter_mut().find(|m| m.model == o.model) {
                Some(m) => m.clone_from(o),
                None => self.models.push(o.clone()),
            }
        }
    }
    pub(crate) fn of(models: BTreeMap<u32, ModelPose>) -> Poses {
        Poses { models: models.into_values().collect() }
    }
    /// The models `at` would not move between `self` and `to` because they
    /// were cut (tests, tuning).
    pub fn cuts(&self, to: &Poses) -> Vec<u32> {
        self.models.iter().filter(|f| to.get(f.model).is_some_and(|t| is_cut(f, t))).map(|f| f.model).collect()
    }
    fn get(&self, model: u32) -> Option<&ModelPose> {
        self.models.iter().find(|m| m.model == model)
    }
}

/// How far the shown pose is from the path it should be on: per joint a
/// turn and a move.
type Offset = HashMap<u32, (u32, Vec<([f32; 4], V3)>)>;

/// Biggest step [`Ease`] smooths, in game units for the model's nearest
/// joint. Beyond it the change is a real cut and is shown as one.
const EASE_MOST: f32 = 60.0;

/// The poses for pictures one after another, without a sideways step when
/// the input changes in the middle of a 60th.
///
/// New input gives a new target, so the path the next picture is on is not
/// the one the last picture was on. The new path is followed at once (the
/// reaction is not delayed); only the gap between the two paths, at the
/// moment of the last picture, is added on top and fades to nothing by the
/// next whole 60th. The same covers a real step that got other input than
/// the last trial. With steady input there is no gap and [`Ease::show`] is
/// [`at`], bit for bit.
#[derive(Default)]
pub struct Ease {
    n: u64,
    /// The whole 60th `n` and the target the last picture was on.
    from: Poses,
    to: Poses,
    /// The last picture: its share and what was shown.
    a: f32,
    shown: Poses,
    /// The gap, and the time (counted from `n`) it was measured at.
    gap: Offset,
    gap_at: f32,
    started: bool,
}

impl Ease {
    /// The picture at `n + a`: `from` is what step `n` drew
    /// ([`crate::Boot::drawn`]), `to` where the newest trials say things are
    /// heading ([`live::Poses::with_near`]). Models only in `to` wait for
    /// the real step. The camera is `from`'s: `live_camera` moves it.
    pub fn picture(&mut self, n: u64, from: &live::Poses, to: &live::Poses, a: f32) -> live::Poses {
        let rigs = self.show(n, &from.rigs, &to.rigs, a);
        live::Poses { models: rigs.drawn(), rigs, wc: from.wc, ws: from.ws, cam: from.cam, turn: Default::default(), fx: None }
    }

    /// Forgets the last picture (after a load, a menu, a camera cut).
    pub fn reset(&mut self) {
        *self = Ease::default();
    }

    /// The poses for a picture at `n + a`: `from` is the whole 60th `n`,
    /// `to` the newest trial's result from it. Call it once per picture, in
    /// order.
    pub fn show(&mut self, n: u64, from: &Poses, to: &Poses, a: f32) -> Poses {
        let a = if a.is_nan() { 0.0 } else { a.clamp(0.0, 1.0) };
        if !self.started || n > self.n + 1 || n < self.n || (n == self.n && a < self.a) {
            self.gap.clear();
        } else if n == self.n {
            // (`from` too: beside the game a way is shown before its step is
            // done, and the step's own end then takes the foreseen one's
            // place.)
            if *to != self.to || *from != self.from {
                self.gap = gap(&self.shown, &at(from, to, self.a));
                self.gap_at = self.a;
            }
        } else {
            // The real step is in: where the last picture should have been
            // is known now.
            if *from == self.to {
                // As foreseen: any gap has just faded out.
                self.gap.clear();
            } else {
                self.gap = gap(&self.shown, &at(&self.from, from, self.a));
            }
            self.gap_at = self.a - 1.0;
        }
        let mut out = at(from, to, a);
        let left = if self.gap_at < 1.0 { (1.0 - a) / (1.0 - self.gap_at) } else { 0.0 };
        if !self.gap.is_empty() && left > 0.0 {
            add(&mut out, &self.gap, left);
        }
        if left <= 0.0 {
            self.gap.clear();
        }
        if !self.started || n != self.n || *from != self.from {
            self.from = from.clone();
        }
        if !self.started || *to != self.to {
            self.to = to.clone();
        }
        (self.n, self.a, self.started) = (n, a, true);
        self.shown = out.clone();
        out
    }
}

/// `shown` seen from `path`, for the models that differ and are near.
fn gap(shown: &Poses, path: &Poses) -> Offset {
    let mut o = Offset::new();
    for p in &path.models {
        let Some(s) = shown.get(p.model) else { continue };
        if s == p || s.unq != p.unq || s.module != p.module || s.joints.len() != p.joints.len() {
            continue;
        }
        let near = s.joints.iter().zip(&p.joints).map(|(a, b)| dist(&a.world, &b.world)).fold(f32::INFINITY, f32::min);
        if near.partial_cmp(&EASE_MOST).is_none_or(|o| o == std::cmp::Ordering::Greater) {
            continue;
        }
        let joints = s
            .joints
            .iter()
            .zip(&p.joints)
            .map(|(s, p)| {
                let q = match (split(&s.world), split(&p.world)) {
                    // A flip is no gap to fade: show the new side at once.
                    (Some((qs, _)), Some((qp, _))) if turn(&s.world, &p.world) < FLIP => qmul(conj(qp), qs),
                    _ => [0.0, 0.0, 0.0, 1.0],
                };
                (q, sub(row3(&s.world, 3), row3(&p.world, 3)))
            })
            .collect();
        o.insert(p.model, (p.unq, joints));
    }
    o
}

fn conj(q: [f32; 4]) -> [f32; 4] {
    [-q[0], -q[1], -q[2], q[3]]
}
/// First `a`, then `b` (as row-vector matrices `a * b`).
fn qmul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [
        bw * ax + bx * aw + by * az - bz * ay,
        bw * ay - bx * az + by * aw + bz * ax,
        bw * az + bx * ay - by * ax + bz * aw,
        bw * aw - bx * ax - by * ay - bz * az,
    ]
}

fn add(p: &mut Poses, gap: &Offset, k: f32) {
    for m in &mut p.models {
        let Some((unq, g)) = gap.get(&m.model) else { continue };
        if *unq != m.unq || g.len() != m.joints.len() {
            continue;
        }
        for (j, (q, d)) in m.joints.iter_mut().zip(g) {
            let at = row3(&j.world, 3);
            let to: V3 = std::array::from_fn(|c| at[c] + d[c] * k);
            let w = match split(&j.world) {
                Some((r, len)) => join(qmul(r, slerp([0.0, 0.0, 0.0, 1.0], *q, k)), len, to),
                None => {
                    let mut w = j.world;
                    w[3][..3].copy_from_slice(&to);
                    w
                }
            };
            j.set(w);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rot_y(deg: f32, p: V3) -> Mat4 {
        let (s, c) = deg.to_radians().sin_cos();
        [[c, 0.0, -s, 0.0], [0.0, 1.0, 0.0, 0.0], [s, 0.0, c, 0.0], [p[0], p[1], p[2], 1.0]]
    }
    fn hang(local: Mat4, parent: &Mat4) -> Mat4 {
        mul(&local, parent)
    }
    /// A body at `base` whose arm joint (joint 1) is 60 units out, and a
    /// sword hung on the arm.
    fn scene(base: Mat4, arm: f32) -> Poses {
        let a = hang(rot_y(arm, [60.0, 0.0, 0.0]), &base);
        let sword = hang(rot_y(90.0, [10.0, 0.0, 0.0]), &a);
        let j = |world, parent| Joint { world, ofs: rot_y(0.0, [0.0; 3]), drawn: world, parent };
        Poses {
            models: vec![
                // The sword first: order must not matter.
                ModelPose { model: 0x9000, who: Who::Weapon, unq: 2, module: 8, world: rot_y(0.0, [0.0; 3]), wmat: 0xa000, joints: vec![j(sword, 0x2040)] },
                ModelPose { model: 0x1000, who: Who::Player, unq: 1, module: 4, world: base, wmat: 0x2000, joints: vec![j(base, 0x1010), j(a, 0x2000)] },
            ],
        }
    }
    fn close(a: &Mat4, b: &Mat4) {
        for r in 0..4 {
            for c in 0..4 {
                assert!((a[r][c] - b[r][c]).abs() < 0.01, "{a:?}\n{b:?}");
            }
        }
    }

    #[test]
    fn ends_are_exact() {
        let (f, t) = (scene(rot_y(0.0, [0.0; 3]), 0.0), scene(rot_y(30.0, [5.0, 0.0, 0.0]), 50.0));
        assert_eq!(at(&f, &t, 0.0), f);
        assert_eq!(at(&f, &t, 1.0), t);
        assert_eq!(at(&f, &t, f32::NAN), f);
        assert_eq!(at(&f, &f, 0.3), f);
    }

    #[test]
    fn swing_goes_round_not_through() {
        let (f, t) = (scene(rot_y(0.0, [0.0; 3]), 0.0), scene(rot_y(40.0, [8.0, 0.0, 0.0]), 40.0));
        let want = scene(rot_y(20.0, [4.0, 0.0, 0.0]), 20.0);
        for (g, w) in at(&f, &t, 0.5).models.iter().zip(&want.models) {
            for (a, b) in g.joints.iter().zip(&w.joints) {
                close(&a.world, &b.world);
            }
        }
    }

    #[test]
    fn root_flip_with_counter_turn_is_still() {
        // Root turns 180, the arm's own turn undoes it in place.
        let f = scene(rot_y(0.0, [0.0; 3]), 0.0);
        let mut t = f.clone();
        t.models[1].world = rot_y(180.0, [0.0; 3]);
        t.models[1].joints[0].world = rot_y(180.0, [0.0; 3]);
        t.models[1].joints[0].drawn = rot_y(180.0, [0.0; 3]);
        let m = at(&f, &t, 0.5);
        close(&m.models[1].joints[1].world, &f.models[1].joints[1].world);
        close(&m.models[0].joints[0].world, &f.models[0].joints[0].world);
    }

    #[test]
    fn jump_holds_the_body_and_its_sword() {
        let (f, t) = (scene(rot_y(0.0, [0.0; 3]), 0.0), scene(rot_y(0.0, [5000.0, 0.0, 0.0]), 0.0));
        assert_eq!(at(&f, &t, 0.7), f);
    }

    #[test]
    fn another_model_in_the_same_memory_is_a_cut() {
        let (f, mut t) = (scene(rot_y(0.0, [0.0; 3]), 0.0), scene(rot_y(20.0, [0.0; 3]), 0.0));
        t.models[1].unq = 77;
        assert_eq!(at(&f, &t, 0.5), f);
    }

    #[test]
    fn a_missing_model_stays_and_a_new_one_waits() {
        let f = scene(rot_y(0.0, [0.0; 3]), 0.0);
        let mut t = f.clone();
        t.models.remove(0);
        assert_eq!(at(&f, &t, 0.5), f);
        assert_eq!(at(&t, &f, 0.5).models.len(), 1);
    }

    fn sword(p: &Poses) -> V3 {
        row3(&p.models[0].joints[0].world, 3)
    }
    fn body(p: &Poses) -> V3 {
        row3(&p.models[1].joints[0].world, 3)
    }
    fn walk(x: f32, z: f32) -> Poses {
        scene(rot_y(0.0, [x, 0.0, z]), 0.0)
    }

    #[test]
    fn steady_input_is_the_plain_path() {
        let mut e = Ease::default();
        for n in 0..4u64 {
            let (f, t) = (walk(10.0 * n as f32, 0.0), walk(10.0 * (n + 1) as f32, 0.0));
            for a in [0.1, 0.4, 0.75] {
                assert_eq!(e.show(n, &f, &t, a), at(&f, &t, a));
            }
        }
    }

    #[test]
    fn new_input_turns_at_once_without_a_step() {
        let mut e = Ease::default();
        let (s, ahead, aside) = (walk(0.0, 0.0), walk(10.0, 0.0), walk(0.0, 10.0));
        let x0 = body(&e.show(5, &s, &ahead, 0.5));
        assert!((x0[0] - 5.0).abs() < 1e-3);
        // Same moment, other target: nothing jumps.
        let x1 = body(&e.show(5, &s, &aside, 0.5));
        assert!(dot(sub(x1, x0), sub(x1, x0)).sqrt() < 1e-3, "{x0:?} {x1:?}");
        // Next picture: already moving the new way...
        let x2 = body(&e.show(5, &s, &aside, 0.75));
        assert!(x2[2] > x1[2] + 2.4, "{x2:?}");
        // ... and exactly on the game's pose at the whole 60th.
        assert_eq!(e.show(6, &aside, &walk(0.0, 20.0), 0.0).models[1].joints[0].world[3][2], 10.0);
    }

    #[test]
    fn a_real_step_with_other_input_fades_in() {
        let mut e = Ease::default();
        let (s, ahead, aside) = (walk(0.0, 0.0), walk(10.0, 0.0), walk(0.0, 10.0));
        let x0 = body(&e.show(5, &s, &ahead, 0.95));
        let (n1, n2) = (walk(0.0, 10.0), walk(0.0, 20.0));
        assert_eq!(n1, aside);
        // A step of 0.1 of a 60th: about 1 unit of walking plus a tenth of
        // the 13 units the paths are apart, not all of it.
        let p = e.show(6, &n1, &n2, 0.05);
        let d = sub(body(&p), x0);
        assert!(dot(d, d).sqrt() < 3.0, "{d:?}");
        // The sword stays in the hand all the way.
        for a in [0.05, 0.3, 0.6, 0.9] {
            let p = e.show(6, &n1, &n2, a);
            let h = sub(sword(&p), row3(&p.models[1].joints[1].world, 3));
            assert!((dot(h, h).sqrt() - 10.0).abs() < 0.01);
        }
        assert_eq!(e.show(6, &n1, &n2, 1.0), n2);
    }

    #[test]
    fn quaternion_order_matches_matrices() {
        let (a, b) = (rot_y(30.0, [0.0; 3]), [[1.0, 0.0, 0.0, 0.0], [0.0, 0.6, 0.8, 0.0], [0.0, -0.8, 0.6, 0.0], [0.0, 0.0, 0.0, 1.0]]);
        let (qa, qb) = (split(&a).unwrap().0, split(&b).unwrap().0);
        close(&join(qa, [1.0; 3], [0.0; 3]), &a);
        close(&join(qmul(qa, qb), [1.0; 3], [0.0; 3]), &mul(&a, &b));
    }

    #[test]
    fn a_seated_man_keeps_his_shift() {
        let down = |p: &mut Poses, y: f32| p.models[1].joints.iter_mut().for_each(|j| j.drawn[3][1] -= y);
        let (mut f, mut t) = (walk(0.0, 0.0), walk(10.0, 0.0));
        down(&mut f, 10.0);
        down(&mut t, 10.0);
        let p = at(&f, &t, 0.5);
        assert!((p.models[1].joints[0].drawn[3][1] - (p.models[1].joints[0].world[3][1] - 10.0)).abs() < 1e-3);
        assert!((p.models[1].joints[0].drawn[3][0] - 5.0).abs() < 1e-3);
        // Sitting down: half way there at a half.
        let p = at(&walk(0.0, 0.0), &t, 0.5);
        assert!((p.models[1].joints[0].drawn[3][1] - (p.models[1].joints[0].world[3][1] - 5.0)).abs() < 1e-3);
    }
}
