//! Visual-only cloth for capes, skirts and banners.
//!
//! The game animates cloth as ordinary skinned vertices. This module lets
//! the renderer replace those vertices with simulated ones. It reads only
//! values that are already in the frame description (skinned positions and
//! joint matrices) and writes only vertices the renderer draws, so the game
//! never sees it and its logic stays bit-exact. Turn it off and the part is
//! drawn exactly as the game posed it.
//!
//! The solver is small-step XPBD (Macklin et al., "Small Steps in Physics
//! Simulation"): one constraint pass per substep, compliance in physical
//! units so the look does not depend on the substep count. Three things keep
//! it well behaved on top of a game animation it knows nothing about:
//!
//! - **Pins**: vertices with freedom 0 follow the animation exactly.
//! - **Tethers**: every other vertex may stray from where the animation puts
//!   it by at most `freedom * max_distance`. A cape can swing, but it can
//!   never leave the character or fall through the world.
//! - **Teleport reset**: when the animation jumps (a cut, a respawn) the
//!   cloth is moved with it and its velocity cleared.
//!
//! [`ClothSolver`] is the seam for other solvers. A learned solver such as
//! NeDO (NVIDIA and Dalian University of Technology, December 2026) is a
//! drop-in at this level once it can run outside Python.

pub type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}
fn lerp(a: V3, b: V3, t: f32) -> V3 {
    add(a, scale(sub(b, a), t))
}

/// A shape the cloth cannot enter, in the same space as the cloth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Collider {
    Sphere { centre: V3, radius: f32 },
    /// A bone: two end points and a radius.
    Capsule { a: V3, b: V3, radius: f32 },
    /// Points with `dot(normal, p) < offset` are inside (a floor).
    Plane { normal: V3, offset: f32 },
}

impl Collider {
    /// The closest surface point and outward normal for a point within
    /// `margin` of the shape, or `None` when it is further out.
    pub(crate) fn resolve(&self, p: V3, margin: f32) -> Option<(V3, V3)> {
        match *self {
            Collider::Sphere { centre, radius } => push_from(p, centre, radius + margin),
            Collider::Capsule { a, b, radius } => {
                let ab = sub(b, a);
                let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
                push_from(p, add(a, scale(ab, t)), radius + margin)
            }
            Collider::Plane { normal, offset } => {
                let d = dot(normal, p) - offset - margin;
                (d < 0.0).then(|| (sub(p, scale(normal, d)), normal))
            }
        }
    }
}

fn push_from(p: V3, centre: V3, radius: f32) -> Option<(V3, V3)> {
    let d = sub(p, centre);
    let len = length(d);
    if len >= radius {
        return None;
    }
    let n = if len > 1e-6 { scale(d, 1.0 / len) } else { [0.0, 1.0, 0.0] };
    Some((add(centre, scale(n, radius)), n))
}

/// How the cloth behaves. Lengths are in the units of the mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClothParams {
    pub gravity: V3,
    /// Stretch compliance (inverse stiffness); 0 is inextensible.
    pub stretch_compliance: f32,
    /// Bend compliance; larger folds more easily.
    pub bend_compliance: f32,
    /// Velocity lost per second, 0..1 or so.
    pub damping: f32,
    /// How strongly air pushes on the cloth.
    pub drag: f32,
    /// Fraction of sliding removed on contact, 0..1.
    pub friction: f32,
    /// Gap kept between cloth and colliders.
    pub thickness: f32,
    /// How far a fully free vertex may stray from its animated position.
    pub max_distance: f32,
    /// A pin moving further than this in one step is a teleport.
    pub teleport_distance: f32,
    pub substeps: u32,
}

impl Default for ClothParams {
    fn default() -> Self {
        Self {
            gravity: [0.0, -9.81, 0.0],
            stretch_compliance: 0.0,
            bend_compliance: 0.02,
            damping: 0.6,
            drag: 1.5,
            friction: 0.3,
            thickness: 0.01,
            max_distance: 0.6,
            teleport_distance: 2.0,
            substeps: 8,
        }
    }
}

/// What the animation and the world provide for one step.
#[derive(Debug, Clone, Copy)]
pub struct ClothInput<'a> {
    /// Where the game's animation puts every vertex this frame.
    pub targets: &'a [V3],
    pub colliders: &'a [Collider],
    pub wind: V3,
    pub dt: f32,
}

/// The solver seam: anything that turns animated targets into cloth
/// positions. [`Cloth`] is the built-in XPBD one.
pub trait ClothSolver {
    fn step(&mut self, input: &ClothInput<'_>);
    fn positions(&self) -> &[V3];
}

#[derive(Debug, Clone, Copy)]
struct Distance {
    a: u32,
    b: u32,
    rest: f32,
    bend: bool,
}

/// One piece of cloth.
#[derive(Debug, Clone)]
pub struct Cloth {
    pub params: ClothParams,
    indices: Vec<u32>,
    freedom: Vec<f32>,
    constraints: Vec<Distance>,
    /// Per vertex: the nearest pinned vertex and the rest distance to it.
    /// A vertex can never be further from its pin than that (long range
    /// attachments, Kim et al. 2012), which stops the sheet stretching under
    /// its own weight without needing many solver passes.
    anchors: Vec<Option<(u32, f32)>>,
    pos: Vec<V3>,
    prev: Vec<V3>,
    vel: Vec<V3>,
    last_targets: Vec<V3>,
    started: bool,
}

impl Cloth {
    /// Build from a triangle mesh in its rest pose. `freedom[i]` is 0 for a
    /// pinned vertex and up to 1 for a fully free one.
    ///
    /// Vertices at the same rest position are welded for the simulation, so
    /// a mesh split along UV seams does not tear.
    pub fn new(rest: &[V3], indices: &[u32], freedom: &[f32], params: ClothParams) -> Self {
        assert_eq!(rest.len(), freedom.len());
        assert_eq!(indices.len() % 3, 0);
        let mut constraints = Vec::new();
        let mut edges: std::collections::HashMap<(u32, u32), u32> = std::collections::HashMap::new();
        for tri in indices.chunks_exact(3) {
            for k in 0..3 {
                let (a, b, c) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
                let key = (a.min(b), a.max(b));
                match edges.get(&key) {
                    None => {
                        edges.insert(key, c);
                        constraints.push(Distance { a, b, rest: length(sub(rest[a as usize], rest[b as usize])), bend: false });
                    }
                    Some(&other) if other != c => {
                        // The two vertices opposite a shared edge resist
                        // folding along it.
                        constraints.push(Distance { a: other, b: c, rest: length(sub(rest[other as usize], rest[c as usize])), bend: true });
                    }
                    Some(_) => {}
                }
            }
        }
        // Weld duplicates with zero-length links.
        let mut seen: std::collections::HashMap<[u32; 3], u32> = std::collections::HashMap::new();
        for (i, p) in rest.iter().enumerate() {
            let key = p.map(f32::to_bits);
            match seen.get(&key) {
                Some(&first) => constraints.push(Distance { a: first, b: i as u32, rest: 0.0, bend: false }),
                None => {
                    seen.insert(key, i as u32);
                }
            }
        }
        let pinned: Vec<u32> = (0..rest.len() as u32).filter(|&i| freedom[i as usize] <= 0.0).collect();
        let anchors = (0..rest.len())
            .map(|i| {
                if freedom[i] <= 0.0 {
                    return None;
                }
                pinned.iter().map(|&p| (p, length(sub(rest[i], rest[p as usize])))).min_by(|a, b| a.1.total_cmp(&b.1))
            })
            .collect();
        Self {
            params,
            anchors,
            indices: indices.to_vec(),
            freedom: freedom.to_vec(),
            constraints,
            pos: rest.to_vec(),
            prev: rest.to_vec(),
            vel: vec![[0.0; 3]; rest.len()],
            last_targets: rest.to_vec(),
            started: false,
        }
    }

    /// A rectangular sheet, `nx` by `ny` vertices, top row first. Returns
    /// positions, triangle indices and UVs.
    pub fn grid(origin: V3, across: V3, down: V3, nx: u32, ny: u32) -> (Vec<V3>, Vec<u32>, Vec<[f32; 2]>) {
        let mut pos = Vec::new();
        let mut uv = Vec::new();
        for y in 0..ny {
            for x in 0..nx {
                let (u, v) = (x as f32 / (nx - 1) as f32, y as f32 / (ny - 1) as f32);
                pos.push(add(origin, add(scale(across, u), scale(down, v))));
                uv.push([u, v]);
            }
        }
        let mut idx = Vec::new();
        for y in 0..ny - 1 {
            for x in 0..nx - 1 {
                let i = y * nx + x;
                // Alternate the diagonal so the sheet has no preferred shear.
                if (x + y) % 2 == 0 {
                    idx.extend_from_slice(&[i, i + nx, i + 1, i + 1, i + nx, i + nx + 1]);
                } else {
                    idx.extend_from_slice(&[i, i + nx, i + nx + 1, i, i + nx + 1, i + 1]);
                }
            }
        }
        (pos, idx, uv)
    }

    /// Freedom from distance to the nearest pinned vertex: 0 at the pins,
    /// rising to 1 at `full_at` and beyond. The usual way to bind a cape:
    /// pin the collar, free the hem.
    pub fn freedom_from_pins(rest: &[V3], pinned: &[u32], full_at: f32) -> Vec<f32> {
        rest.iter()
            .map(|p| {
                let d = pinned.iter().map(|&i| length(sub(*p, rest[i as usize]))).fold(f32::MAX, f32::min);
                (d / full_at.max(1e-6)).clamp(0.0, 1.0)
            })
            .collect()
    }

    pub fn indices(&self) -> &[u32] {
        &self.indices
    }

    pub fn velocities(&self) -> &[V3] {
        &self.vel
    }

    /// Area-weighted vertex normals of the current shape.
    pub fn normals(&self) -> Vec<V3> {
        let mut n = vec![[0.0f32; 3]; self.pos.len()];
        for t in self.indices.chunks_exact(3) {
            let (a, b, c) = (self.pos[t[0] as usize], self.pos[t[1] as usize], self.pos[t[2] as usize]);
            let f = cross(sub(b, a), sub(c, a));
            for &i in t {
                n[i as usize] = add(n[i as usize], f);
            }
        }
        for v in &mut n {
            let l = length(*v);
            *v = if l > 1e-12 { scale(*v, 1.0 / l) } else { [0.0, 1.0, 0.0] };
        }
        n
    }

    /// Join vertices the mesh splits but that belong together (a seam
    /// whose two sides are skinned differently, so their animated
    /// positions differ): `canon[i]` is the vertex `i` is joined to (itself
    /// for none). Joined vertices are held together with zero-length links.
    pub fn weld(&mut self, canon: &[u32]) {
        for (i, &c) in canon.iter().enumerate() {
            if c as usize != i && (c as usize) < self.pos.len() && i < self.pos.len() {
                self.constraints.push(Distance { a: c, b: i as u32, rest: 0.0, bend: false });
            }
        }
    }

    /// Put the cloth exactly on the animation and stop it.
    pub fn reset(&mut self, targets: &[V3]) {
        self.pos.copy_from_slice(targets);
        self.prev.copy_from_slice(targets);
        self.last_targets.copy_from_slice(targets);
        self.vel.fill([0.0; 3]);
        self.started = true;
    }

    fn teleported(&self, targets: &[V3]) -> Option<V3> {
        // Judge by the pinned vertices; a cloth with none uses them all.
        let mut sum = [0.0f32; 3];
        let mut count = 0.0f32;
        let any_pin = self.freedom.iter().any(|&f| f <= 0.0);
        for (i, target) in targets.iter().enumerate() {
            if !any_pin || self.freedom[i] <= 0.0 {
                sum = add(sum, sub(*target, self.last_targets[i]));
                count += 1.0;
            }
        }
        let mean = scale(sum, 1.0 / count.max(1.0));
        (length(mean) > self.params.teleport_distance).then_some(mean)
    }

    fn apply_air(&mut self, wind: V3, h: f32) {
        if self.params.drag <= 0.0 {
            return;
        }
        for t in self.indices.chunks_exact(3) {
            let i = [t[0] as usize, t[1] as usize, t[2] as usize];
            let f = cross(sub(self.pos[i[1]], self.pos[i[0]]), sub(self.pos[i[2]], self.pos[i[0]]));
            let area2 = length(f);
            if area2 < 1e-12 {
                continue;
            }
            let n = scale(f, 1.0 / area2);
            let v = scale(add(add(self.vel[i[0]], self.vel[i[1]]), self.vel[i[2]]), 1.0 / 3.0);
            // Air pushes along the normal in proportion to how fast it
            // meets the triangle. Implicit in the cloth's own speed, so a
            // large drag cannot overshoot.
            let rel = dot(sub(wind, v), n);
            let k = self.params.drag * h;
            let dv = scale(n, rel * k / (1.0 + k));
            for &j in &i {
                if self.freedom[j] > 0.0 {
                    self.vel[j] = add(self.vel[j], dv);
                }
            }
        }
    }
}

impl ClothSolver for Cloth {
    fn step(&mut self, input: &ClothInput<'_>) {
        let n = self.pos.len();
        assert_eq!(input.targets.len(), n);
        if !self.started {
            self.reset(input.targets);
        }
        if let Some(shift) = self.teleported(input.targets) {
            for i in 0..n {
                self.pos[i] = add(self.pos[i], shift);
                self.last_targets[i] = add(self.last_targets[i], shift);
            }
            self.vel.fill([0.0; 3]);
        }
        let p = self.params;
        let steps = p.substeps.max(1);
        let h = (input.dt / steps as f32).max(1e-6);
        let (stretch, bend) = (p.stretch_compliance / (h * h), p.bend_compliance / (h * h));
        let keep = (1.0 - p.damping * h).clamp(0.0, 1.0);

        for s in 0..steps {
            let t = (s + 1) as f32 / steps as f32;
            self.apply_air(input.wind, h);
            for i in 0..n {
                self.prev[i] = self.pos[i];
                if self.freedom[i] <= 0.0 {
                    self.pos[i] = lerp(self.last_targets[i], input.targets[i], t);
                } else {
                    self.vel[i] = add(self.vel[i], scale(p.gravity, h));
                    self.pos[i] = add(self.pos[i], scale(self.vel[i], h));
                }
            }
            for c in &self.constraints {
                let (a, b) = (c.a as usize, c.b as usize);
                let (wa, wb) = (f32::from(self.freedom[a] > 0.0), f32::from(self.freedom[b] > 0.0));
                let w = wa + wb;
                if w == 0.0 {
                    continue;
                }
                let d = sub(self.pos[b], self.pos[a]);
                let len = length(d);
                if len < 1e-9 {
                    continue;
                }
                let lambda = (len - c.rest) / (w + if c.bend { bend } else { stretch });
                let dir = scale(d, lambda / len);
                self.pos[a] = add(self.pos[a], scale(dir, wa));
                self.pos[b] = sub(self.pos[b], scale(dir, wb));
            }
            for i in 0..n {
                if self.freedom[i] <= 0.0 {
                    continue;
                }
                if let Some((pin, rest)) = self.anchors[i] {
                    let off = sub(self.pos[i], self.pos[pin as usize]);
                    let dist = length(off);
                    if dist > rest {
                        self.pos[i] = add(self.pos[pin as usize], scale(off, rest / dist));
                    }
                }
                // Tether to the animation first, so a collider has the last
                // word only where the animation allows the cloth to be.
                let target = lerp(self.last_targets[i], input.targets[i], t);
                let reach = self.freedom[i] * p.max_distance;
                let off = sub(self.pos[i], target);
                let dist = length(off);
                if dist > reach {
                    self.pos[i] = add(target, scale(off, reach / dist.max(1e-9)));
                }
                for col in input.colliders {
                    if let Some((surface, normal)) = col.resolve(self.pos[i], p.thickness) {
                        // Remove part of the slide along the surface.
                        let moved = sub(surface, self.prev[i]);
                        let slide = sub(moved, scale(normal, dot(moved, normal)));
                        self.pos[i] = sub(surface, scale(slide, p.friction));
                    }
                }
            }
            for i in 0..n {
                self.vel[i] = scale(sub(self.pos[i], self.prev[i]), keep / h);
            }
        }
        self.last_targets.copy_from_slice(input.targets);
    }

    fn positions(&self) -> &[V3] {
        &self.pos
    }
}

// ------------------------------------------------------ character binding

use crate::items::{Mat4, ModelDraw, ModelMesh, PartKey};

/// Triangle list of a model mesh's strips (a vertex with the no-kick bit
/// ends no triangle).
pub fn strip_triangles(mesh: &ModelMesh) -> Vec<u32> {
    let mut out = Vec::new();
    let mut base = 0u32;
    for &count in &mesh.batches {
        for i in 2..count {
            let v = base + i;
            if mesh.vertices[v as usize].h & (1 << 11) == 0 {
                if i % 2 == 0 {
                    out.extend_from_slice(&[v - 2, v - 1, v]);
                } else {
                    out.extend_from_slice(&[v - 1, v - 2, v]);
                }
            }
        }
        base += count;
    }
    out
}

fn apply(m: &Mat4, p: V3) -> V3 {
    std::array::from_fn(|k| m[0][k] * p[0] + m[1][k] * p[1] + m[2][k] * p[2] + m[3][k])
}

/// Where the game's animation puts each vertex of a drawn part, in world
/// space: the cloth's targets.
pub fn skinned_positions(draw: &ModelDraw, mesh: &ModelMesh) -> Vec<V3> {
    mesh.vertices.iter().map(|v| apply(&crate::reference::skin(draw, v), v.pos)).collect()
}

/// The inverse of an affine matrix (columns first, as [`Mat4`]); `None`
/// when it is singular.
pub fn invert_affine(m: &Mat4) -> Option<Mat4> {
    let (a, b, c) = ([m[0][0], m[0][1], m[0][2]], [m[1][0], m[1][1], m[1][2]], [m[2][0], m[2][1], m[2][2]]);
    // Rows of the inverse 3x3 are the cross products of the columns.
    let r0 = cross(b, c);
    let r1 = cross(c, a);
    let r2 = cross(a, b);
    let det = dot(a, r0);
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    let k = 1.0 / det;
    let (r0, r1, r2) = (scale(r0, k), scale(r1, k), scale(r2, k));
    let t = [m[3][0], m[3][1], m[3][2]];
    let it = [-dot(r0, t), -dot(r1, t), -dot(r2, t)];
    Some([[r0[0], r1[0], r2[0], 0.0], [r0[1], r1[1], r2[1], 0.0], [r0[2], r1[2], r2[2], 0.0], [it[0], it[1], it[2], 1.0]])
}

/// Where a vertex must be in its mesh so that the draw's skinning puts it
/// at `world`: how a simulated position goes back into a mesh the GPU
/// skins as usual. `None` when the vertex's matrix is singular.
pub fn unskin(draw: &ModelDraw, v: &crate::items::ModelVertex, world: V3) -> Option<V3> {
    invert_affine(&crate::reference::skin(draw, v)).map(|inv| apply(&inv, world))
}

/// Capsules along bones, from the joint matrices of a draw: each entry is
/// (joint, joint, radius).
pub fn bone_capsules(joints: &[Mat4], bones: &[(usize, usize, f32)]) -> Vec<Collider> {
    let at = |j: usize| [joints[j][3][0], joints[j][3][1], joints[j][3][2]];
    bones.iter().filter(|b| b.0 < joints.len() && b.1 < joints.len()).map(|&(a, b, radius)| Collider::Capsule { a: at(a), b: at(b), radius }).collect()
}

/// Which vertices of a part are cloth and how.
#[derive(Debug, Clone, PartialEq)]
pub struct ClothRule {
    /// Vertices skinned to any of these joints are pinned (the shoulders of
    /// a cape, the belt of a skirt).
    pub pin_joints: Vec<u32>,
    /// Distance from the pins at which a vertex is fully free.
    pub full_at: f32,
    pub params: ClothParams,
}

/// The cloth pieces of a scene, one per drawn part that has a rule. Pieces
/// whose part was not drawn for a while are dropped.
#[derive(Debug, Default)]
pub struct ClothSet {
    pieces: std::collections::HashMap<PartKey, (Cloth, u32)>,
    frame: u32,
}

/// One part's cloth, out of its [`ClothSet`] for a step.
#[derive(Debug)]
pub struct LentPiece {
    piece: Option<(Cloth, u32)>,
    frame: u32,
}

impl LentPiece {
    /// [`ClothSet::step_free`] for this piece.
    #[allow(clippy::too_many_arguments)]
    pub fn step_free(
        &mut self,
        freedom: &[f32],
        indices: impl FnOnce() -> Vec<u32>,
        weld: &[u32],
        targets: &[V3],
        params: ClothParams,
        colliders: &[Collider],
        wind: V3,
        dt: f32,
    ) -> Option<&Cloth> {
        if targets.len() != freedom.len() || targets.is_empty() {
            return None;
        }
        let fresh = self.piece.as_ref().is_none_or(|(c, _)| c.positions().len() != targets.len());
        if fresh {
            let idx = indices();
            if idx.is_empty() || idx.len() % 3 != 0 || idx.iter().any(|&i| i as usize >= targets.len()) {
                return None;
            }
            let mut cloth = Cloth::new(targets, &idx, freedom, params);
            cloth.weld(weld);
            self.piece = Some((cloth, self.frame));
        }
        let entry = self.piece.as_mut()?;
        entry.1 = self.frame;
        entry.0.params = params;
        entry.0.step(&ClothInput { targets, colliders, wind, dt });
        Some(&entry.0)
    }
}

impl ClothSet {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start a frame; forget pieces not stepped in the last 30 frames.
    pub fn begin_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        let now = self.frame;
        self.pieces.retain(|_, (_, seen)| now.wrapping_sub(*seen) <= 30);
    }

    /// Step the cloth of one drawn part and return it, or `None` when the
    /// rule pins nothing or everything (then the part is drawn as the game
    /// posed it). `targets` is [`skinned_positions`] of the draw.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, part: PartKey, mesh: &ModelMesh, targets: &[V3], rule: &ClothRule, colliders: &[Collider], wind: V3, dt: f32) -> Option<&Cloth> {
        if targets.len() != mesh.vertices.len() {
            return None;
        }
        let frame = self.frame;
        let entry = match self.pieces.entry(part) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let pinned: Vec<u32> = (0..mesh.vertices.len() as u32)
                    .filter(|&i| {
                        let v = &mesh.vertices[i as usize];
                        rule.pin_joints.contains(&(v.mat_a / 4)) || (v.mat_b != 0 && rule.pin_joints.contains(&(v.mat_b / 4)))
                    })
                    .collect();
                if pinned.is_empty() || pinned.len() == mesh.vertices.len() {
                    return None;
                }
                let freedom = Cloth::freedom_from_pins(targets, &pinned, rule.full_at);
                e.insert((Cloth::new(targets, &strip_triangles(mesh), &freedom, rule.params), frame))
            }
        };
        if entry.0.positions().len() != targets.len() {
            return None;
        }
        entry.1 = frame;
        entry.0.step(&ClothInput { targets, colliders, wind, dt });
        Some(&entry.0)
    }

    /// Step a cloth whose vertices' freedom the caller worked out (0 =
    /// follows the animation, up to 1 = fully free). Same lifetime rules as
    /// [`ClothSet::step`]; `indices` is only asked for when the piece is new
    /// (or the part's vertex count changed).
    #[allow(clippy::too_many_arguments)]
    pub fn step_free(
        &mut self,
        part: PartKey,
        freedom: &[f32],
        indices: impl FnOnce() -> Vec<u32>,
        weld: &[u32],
        targets: &[V3],
        params: ClothParams,
        colliders: &[Collider],
        wind: V3,
        dt: f32,
    ) -> Option<&Cloth> {
        let mut piece = self.lend(part);
        let stepped = piece.step_free(freedom, indices, weld, targets, params, colliders, wind, dt).is_some();
        self.give_back(part, piece);
        if stepped { self.pieces.get(&part).map(|(c, _)| c) } else { None }
    }

    /// Take a part's piece out of the set, to step it on another thread
    /// ([`LentPiece::step_free`]). Pieces share nothing, so any number can
    /// be out at once and the order they are stepped in does not matter.
    /// Give each back ([`ClothSet::give_back`]) before lending it again.
    pub fn lend(&mut self, part: PartKey) -> LentPiece {
        LentPiece { piece: self.pieces.remove(&part), frame: self.frame }
    }

    /// Return a piece taken with [`ClothSet::lend`].
    pub fn give_back(&mut self, part: PartKey, lent: LentPiece) {
        if let Some(p) = lent.piece {
            self.pieces.insert(part, p);
        }
    }

    /// Forget every piece (an area change, the option turned off).
    pub fn clear(&mut self) {
        self.pieces.clear();
    }

    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(n: u32) -> (Vec<V3>, Vec<u32>, Vec<f32>) {
        // Hangs in the x/y plane from its top row.
        let (pos, idx, _) = Cloth::grid([-0.5, 2.0, 0.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0], n, n);
        let freedom = (0..n * n).map(|i| if i < n { 0.0 } else { 1.0 }).collect();
        (pos, idx, freedom)
    }

    fn run(cloth: &mut Cloth, targets: &[V3], colliders: &[Collider], wind: V3, frames: u32) {
        for _ in 0..frames {
            cloth.step(&ClothInput { targets, colliders, wind, dt: 1.0 / 60.0 });
        }
    }

    fn max_stretch(cloth: &Cloth) -> f32 {
        cloth
            .constraints
            .iter()
            .filter(|c| !c.bend && c.rest > 0.0)
            .map(|c| length(sub(cloth.pos[c.a as usize], cloth.pos[c.b as usize])) / c.rest)
            .fold(0.0, f32::max)
    }

    #[test]
    fn invert_affine_round_trips() {
        let m: Mat4 = [[0.0, 2.0, 0.0, 0.0], [-1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.5, 0.0], [3.0, -4.0, 5.0, 1.0]];
        let inv = invert_affine(&m).unwrap();
        let p = [1.5, -2.0, 7.0];
        let back = apply(&inv, apply(&m, p));
        for k in 0..3 {
            assert!((back[k] - p[k]).abs() < 1e-5, "{back:?}");
        }
        assert!(invert_affine(&[[0.0; 4]; 4]).is_none());
    }

    #[test]
    fn hangs_from_its_pins_without_stretching() {
        let (pos, idx, freedom) = sheet(12);
        let mut cloth = Cloth::new(&pos, &idx, &freedom, ClothParams { max_distance: 10.0, ..Default::default() });
        run(&mut cloth, &pos, &[], [0.0; 3], 240);
        for (i, pin) in pos.iter().enumerate().take(12) {
            assert_eq!(cloth.positions()[i], *pin, "pin {i} moved");
        }
        let stretch = max_stretch(&cloth);
        assert!(stretch < 1.05, "stretched by {stretch}");
        let speed = cloth.velocities().iter().map(|v| length(*v)).fold(0.0, f32::max);
        assert!(speed < 0.2, "still moving at {speed}");
    }

    #[test]
    fn never_enters_a_collider() {
        // A sheet dropped flat onto a sphere and a capsule above a floor.
        let (pos, idx, _) = Cloth::grid([-0.6, 1.5, -0.6], [1.2, 0.0, 0.0], [0.0, 0.0, 1.2], 16, 16);
        let freedom = vec![1.0; pos.len()];
        let params = ClothParams { max_distance: 100.0, ..Default::default() };
        let mut cloth = Cloth::new(&pos, &idx, &freedom, params);
        let colliders = [
            Collider::Sphere { centre: [0.0, 0.9, 0.0], radius: 0.3 },
            Collider::Capsule { a: [-0.5, 0.5, 0.3], b: [0.5, 0.5, 0.3], radius: 0.1 },
            Collider::Plane { normal: [0.0, 1.0, 0.0], offset: 0.0 },
        ];
        for frame in 0..300 {
            cloth.step(&ClothInput { targets: &pos, colliders: &colliders, wind: [0.0; 3], dt: 1.0 / 60.0 });
            for p in cloth.positions() {
                assert!(p.iter().all(|c| c.is_finite()));
                assert!(length(sub(*p, [0.0, 0.9, 0.0])) >= 0.3 - 1e-4, "inside the sphere on frame {frame}");
                assert!(p[1] >= -1e-4, "under the floor on frame {frame}");
            }
        }
        // It came to rest draped over the sphere, not hovering.
        let top = cloth.positions().iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!(top < 1.3 && top > 1.15, "top at {top}");
    }

    #[test]
    fn tethers_keep_it_near_the_animation() {
        let (pos, idx, _) = sheet(10);
        let pins: Vec<u32> = (0..10).collect();
        let freedom = Cloth::freedom_from_pins(&pos, &pins, 1.0);
        let params = ClothParams { max_distance: 0.15, ..Default::default() };
        let mut cloth = Cloth::new(&pos, &idx, &freedom, params);
        // A gale, and the animation swinging the whole sheet about.
        for frame in 0..240 {
            let swing = (frame as f32 * 0.2).sin() * 0.5;
            let targets: Vec<V3> = pos.iter().map(|p| [p[0] + swing, p[1], p[2] + swing * 0.5]).collect();
            cloth.step(&ClothInput { targets: &targets, colliders: &[], wind: [0.0, 0.0, 30.0], dt: 1.0 / 60.0 });
            for i in 0..pos.len() {
                let d = length(sub(cloth.positions()[i], targets[i]));
                assert!(d <= freedom[i] * 0.15 + 1e-4, "vertex {i} strayed {d} on frame {frame}");
            }
        }
    }

    #[test]
    fn wind_blows_it_downwind() {
        let (pos, idx, freedom) = sheet(10);
        let params = ClothParams { max_distance: 10.0, ..Default::default() };
        let mut calm = Cloth::new(&pos, &idx, &freedom, params);
        let mut windy = calm.clone();
        run(&mut calm, &pos, &[], [0.0; 3], 180);
        run(&mut windy, &pos, &[], [0.0, 0.0, 6.0], 180);
        let hem = |c: &Cloth| c.positions()[90..].iter().map(|p| p[2]).sum::<f32>() / 10.0;
        assert!(hem(&calm).abs() < 0.02, "calm hem at {}", hem(&calm));
        assert!(hem(&windy) > 0.15, "windy hem at {}", hem(&windy));
    }

    #[test]
    fn a_teleport_moves_the_cloth_without_a_whip() {
        let (pos, idx, freedom) = sheet(10);
        let params = ClothParams { max_distance: 10.0, ..Default::default() };
        let mut cloth = Cloth::new(&pos, &idx, &freedom, params);
        run(&mut cloth, &pos, &[], [0.0; 3], 120);
        let before: Vec<V3> = cloth.positions().to_vec();
        let moved: Vec<V3> = pos.iter().map(|p| [p[0] + 50.0, p[1], p[2] - 20.0]).collect();
        run(&mut cloth, &moved, &[], [0.0; 3], 1);
        for (i, was) in before.iter().enumerate() {
            let d = sub(cloth.positions()[i], add(*was, [50.0, 0.0, -20.0]));
            assert!(length(d) < 0.02, "vertex {i} off by {}", length(d));
        }
        let speed = cloth.velocities().iter().map(|v| length(*v)).fold(0.0, f32::max);
        assert!(speed < 1.0, "whipped at {speed}");
    }

    #[test]
    fn stays_finite_under_a_violent_animation() {
        let (pos, idx, freedom) = sheet(8);
        let mut cloth = Cloth::new(&pos, &idx, &freedom, ClothParams::default());
        let colliders = [Collider::Capsule { a: [0.0, 1.0, -0.1], b: [0.0, 2.0, -0.1], radius: 0.15 }];
        for frame in 0..600u32 {
            let a = frame as f32;
            let targets: Vec<V3> = pos.iter().map(|p| [p[0] + (a * 0.9).sin() * 1.5, p[1] + (a * 1.3).cos(), p[2] + (a * 0.37).sin() * 1.8]).collect();
            // Uneven frame times too.
            let dt = if frame % 7 == 0 { 1.0 / 20.0 } else { 1.0 / 60.0 };
            cloth.step(&ClothInput { targets: &targets, colliders: &colliders, wind: [3.0, 0.0, -4.0], dt });
            for (i, p) in cloth.positions().iter().enumerate() {
                assert!(p.iter().all(|c| c.is_finite()));
                // The tether, plus room for the bone to push it out.
                assert!(length(sub(*p, targets[i])) <= 0.6 + 0.35);
            }
        }
        assert!(cloth.normals().iter().all(|n| (length(*n) - 1.0).abs() < 1e-3));
    }

    #[test]
    fn duplicate_seam_vertices_stay_together() {
        // Two quads sharing an edge whose vertices are duplicated.
        let rest = vec![
            [0.0, 1.0, 0.0], [0.5, 1.0, 0.0], [0.0, 0.5, 0.0], [0.5, 0.5, 0.0],
            [0.5, 1.0, 0.0], [1.0, 1.0, 0.0], [0.5, 0.5, 0.0], [1.0, 0.5, 0.0],
        ];
        let idx = vec![0, 2, 1, 1, 2, 3, 4, 6, 5, 5, 6, 7];
        let freedom = vec![0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
        let mut cloth = Cloth::new(&rest, &idx, &freedom, ClothParams { max_distance: 10.0, ..Default::default() });
        run(&mut cloth, &rest, &[], [0.0, 0.0, 2.0], 120);
        let p = cloth.positions();
        assert!(length(sub(p[1], p[4])) < 1e-3 && length(sub(p[3], p[6])) < 1e-3);
        // And it really did swing from the single pin.
        assert!(length(sub(p[7], rest[7])) > 0.2);
    }

    #[test]
    fn a_character_part_binds_and_follows_its_joints() {
        use crate::items::{ModelMesh, ModelVertex};
        // A strip hanging from joint 1 down through joint 2.
        let mut vertices = Vec::new();
        for row in 0..8u32 {
            for x in [-0.2f32, 0.2] {
                vertices.push(ModelVertex { pos: [x, -(row as f32) * 0.1, 0.0], mat_a: if row == 0 { 4 } else { 8 }, ..Default::default() });
            }
        }
        let mesh = ModelMesh { vertices, batches: vec![16] };
        assert_eq!(strip_triangles(&mesh).len(), 14 * 3);
        let rule = ClothRule { pin_joints: vec![1], full_at: 0.5, params: ClothParams { max_distance: 0.3, ..Default::default() } };
        let mut set = ClothSet::new();
        let part = PartKey { instance: 3, part: 1 };
        let posed = |x: f32| -> Vec<V3> { mesh.vertices.iter().map(|v| [v.pos[0] + x, v.pos[1] + 2.0, v.pos[2]]).collect() };
        for frame in 0..120 {
            // The character walks along x.
            let x = frame as f32 * 0.02;
            set.begin_frame();
            let cloth = set.step(part, &mesh, &posed(x), &rule, &[], [0.0, 0.0, 4.0], 1.0 / 60.0).expect("bound");
            let p = cloth.positions();
            assert_eq!(p[0], [x - 0.2, 2.0, 0.0]);
            assert!(p.iter().all(|v| (v[0] - x).abs() < 0.6));
        }
        // The hem trails behind the walk and leans with the wind.
        let cloth = &set.pieces[&part].0;
        let hem = cloth.positions()[15];
        assert!(hem[2] > 0.05, "hem z {}", hem[2]);
        assert_eq!(set.len(), 1);
        for _ in 0..40 {
            set.begin_frame();
        }
        assert!(set.is_empty());
        // A rule that pins nothing leaves the part alone.
        let none = ClothRule { pin_joints: vec![9], ..rule };
        assert!(set.step(part, &mesh, &posed(0.0), &none, &[], [0.0; 3], 1.0 / 60.0).is_none());
    }
}
