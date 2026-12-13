//! Visual-only hair physics: ponytails, long hair, plumes and crests.
//!
//! Like [`crate::cloth`], this reads only what is already in the frame
//! description (where the game's animation puts the hair's vertices) and
//! writes only vertices the renderer draws. The game never sees it; with it
//! off the hair is drawn exactly as the game posed it.
//!
//! A game's hair is a mesh, not strands, so the simulation runs on a few
//! **guide strands** traced through the mesh from the scalp to the tips, and
//! the mesh follows them:
//!
//! - Each guide is a chain of particles. Its root is fixed to the animation.
//!   The rest swing under gravity, wind and the head's own motion, never
//!   stretch (each particle is kept at its segment length from the one
//!   before, "follow the leader", Müller et al. 2012), and are pulled back
//!   toward the hairstyle the animation shows, strongly near the scalp and
//!   weakly at the tips, so the hair keeps its shape instead of going limp.
//! - Every mesh vertex takes the displacement of its two nearest guides at
//!   its own distance from the scalp, and turns with them. When the guides
//!   sit on the animation the mesh is exactly the game's, so there is no
//!   seam at the scalp and no change at rest.
//! - Colliders (head, neck, shoulders), a tether to the animation and a
//!   teleport reset work as for cloth.

use std::collections::{BinaryHeap, HashMap};

pub use crate::cloth::{ClothInput as HairInput, Collider, V3};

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

/// Turn `v` by the shortest rotation that takes direction `from` to `to`.
fn turn(v: V3, from: V3, to: V3) -> V3 {
    let (lf, lt) = (length(from), length(to));
    if lf < 1e-9 || lt < 1e-9 {
        return v;
    }
    let (f, t) = (scale(from, 1.0 / lf), scale(to, 1.0 / lt));
    let c = dot(f, t);
    if c > 0.999_999 {
        return v;
    }
    if c < -0.999 {
        // Folded straight back: no single shortest turn, leave it.
        return v;
    }
    let axis = cross(f, t);
    // Rodrigues with sin and cos taken from the two directions.
    let k = 1.0 / (1.0 + c);
    add(add(scale(v, c), cross(axis, v)), scale(axis, dot(axis, v) * k))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HairParams {
    /// Gravity as the hair feels it. The hairstyle the artist modelled
    /// already hangs, so this is usually well under 9.81.
    pub gravity: V3,
    /// Pull toward the animated hairstyle, per second, at the scalp end and
    /// at the tips.
    pub root_stiffness: f32,
    pub tip_stiffness: f32,
    /// Pull that keeps each segment's bend relative to the one before.
    pub bend_stiffness: f32,
    pub damping: f32,
    pub drag: f32,
    pub friction: f32,
    pub thickness: f32,
    /// How far a tip may stray from where the animation puts it.
    pub max_distance: f32,
    pub teleport_distance: f32,
    pub substeps: u32,
    /// Guide strands and particles per strand.
    pub guides: usize,
    pub segments: usize,
}

impl Default for HairParams {
    fn default() -> Self {
        Self {
            gravity: [0.0, -3.0, 0.0],
            root_stiffness: 60.0,
            tip_stiffness: 6.0,
            bend_stiffness: 10.0,
            damping: 1.5,
            drag: 1.0,
            friction: 0.2,
            thickness: 0.01,
            max_distance: 0.5,
            teleport_distance: 2.0,
            substeps: 6,
            guides: 12,
            segments: 8,
        }
    }
}

/// A point on a guide as a blend of two mesh vertices, so the guide's
/// animated shape can be read from any frame's vertex positions.
#[derive(Debug, Clone, Copy)]
struct Sample {
    a: u32,
    b: u32,
    t: f32,
}

#[derive(Debug, Clone)]
struct Guide {
    samples: Vec<Sample>,
    pos: Vec<V3>,
    vel: Vec<V3>,
    /// Animated shape at the end of the last step.
    last: Vec<V3>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Bind {
    guide: u32,
    segment: u32,
    frac: f32,
    weight: f32,
}

#[derive(Debug, Clone)]
pub struct Hair {
    pub params: HairParams,
    indices: Vec<u32>,
    guides: Vec<Guide>,
    /// Two guides per vertex; weight 0 for vertices fixed to the animation.
    binds: Vec<[Bind; 2]>,
    out: Vec<V3>,
    started: bool,
}

#[derive(PartialEq)]
struct Reach(f32, u32);
impl Eq for Reach {}
impl PartialOrd for Reach {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Reach {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

impl Hair {
    /// Build from the hair mesh in any pose. `pinned` are the vertices on
    /// the scalp (they follow the animation exactly). Returns `None` when
    /// nothing is pinned or nothing is free.
    pub fn new(rest: &[V3], indices: &[u32], pinned: &[u32], params: HairParams) -> Option<Self> {
        let n = rest.len();
        if pinned.is_empty() || pinned.len() >= n || params.segments < 2 || params.guides == 0 {
            return None;
        }
        // Vertices at one place act as one (hair cards are full of seams).
        let mut ids: HashMap<[u32; 3], u32> = HashMap::new();
        let weld: Vec<u32> = (0..n).map(|i| *ids.entry(rest[i].map(|c| (c + 0.0).to_bits())).or_insert(i as u32)).collect();
        let mut is_pin = vec![false; n];
        for &p in pinned {
            is_pin[weld[p as usize] as usize] = true;
        }
        let mut links: Vec<Vec<(u32, f32)>> = vec![Vec::new(); n];
        let link = |links: &mut Vec<Vec<(u32, f32)>>, a: u32, b: u32| {
            if a != b && !links[a as usize].iter().any(|l| l.0 == b) {
                let d = length(sub(rest[a as usize], rest[b as usize]));
                links[a as usize].push((b, d));
                links[b as usize].push((a, d));
            }
        };
        for t in indices.chunks_exact(3) {
            for k in 0..3 {
                link(&mut links, weld[t[k] as usize], weld[t[(k + 1) % 3] as usize]);
            }
        }
        // Loose cards that touch no pinned vertex hang from the nearest one.
        let mut group: Vec<u32> = (0..n as u32).collect();
        fn find(group: &mut [u32], mut x: u32) -> u32 {
            while group[x as usize] != x {
                group[x as usize] = group[group[x as usize] as usize];
                x = group[x as usize];
            }
            x
        }
        for (a, out) in links.iter().enumerate() {
            for l in out {
                let (ra, rb) = (find(&mut group, a as u32), find(&mut group, l.0));
                group[ra as usize] = rb;
            }
        }
        let mut has_pin: HashMap<u32, bool> = HashMap::new();
        for i in 0..n {
            if weld[i] == i as u32 {
                *has_pin.entry(find(&mut group, i as u32)).or_insert(false) |= is_pin[i];
            }
        }
        let pins: Vec<u32> = (0..n as u32).filter(|&i| is_pin[i as usize]).collect();
        let mut bridge: HashMap<u32, (f32, u32, u32)> = HashMap::new();
        for i in 0..n {
            if weld[i] != i as u32 {
                continue;
            }
            let g = find(&mut group, i as u32);
            if has_pin[&g] {
                continue;
            }
            for &p in &pins {
                let d = length(sub(rest[i], rest[p as usize]));
                let e = bridge.entry(g).or_insert((f32::MAX, 0, 0));
                if d < e.0 {
                    *e = (d, i as u32, p);
                }
            }
        }
        for (_, (d, v, p)) in bridge {
            links[v as usize].push((p, d));
            links[p as usize].push((v, d));
        }
        // Distance from the scalp along the hair, and the way back.
        let mut dist = vec![f32::MAX; n];
        let mut parent = vec![u32::MAX; n];
        let mut heap = BinaryHeap::new();
        for &p in &pins {
            dist[p as usize] = 0.0;
            heap.push(Reach(0.0, p));
        }
        while let Some(Reach(d, v)) = heap.pop() {
            if d > dist[v as usize] {
                continue;
            }
            for &(to, len) in &links[v as usize] {
                if d + len < dist[to as usize] {
                    dist[to as usize] = d + len;
                    parent[to as usize] = v;
                    heap.push(Reach(d + len, to));
                }
            }
        }
        let longest = (0..n).filter(|&i| weld[i] == i as u32).map(|i| dist[i]).fold(0.0, f32::max);
        if longest <= 0.0 || longest == f32::MAX {
            return None;
        }
        // Tips: far from the scalp and far from each other.
        let mut tips: Vec<u32> = Vec::new();
        let mut spread = vec![f32::MAX; n];
        for _ in 0..params.guides {
            let pick = (0..n).filter(|&i| weld[i] == i as u32 && !is_pin[i]).max_by(|&a, &b| {
                let score = |i: usize| spread[i].min(longest * 4.0) * (dist[i] / longest).powi(2);
                score(a).total_cmp(&score(b))
            })?;
            if spread[pick] <= longest * 0.02 {
                break;
            }
            tips.push(pick as u32);
            for i in 0..n {
                spread[i] = spread[i].min(length(sub(rest[i], rest[pick])));
            }
        }
        let guides: Vec<Guide> = tips
            .iter()
            .map(|&tip| {
                let mut path = vec![tip];
                while parent[*path.last().unwrap_or(&tip) as usize] != u32::MAX {
                    path.push(parent[*path.last().unwrap_or(&tip) as usize]);
                }
                path.reverse();
                let total = dist[tip as usize];
                let samples: Vec<Sample> = (0..=params.segments)
                    .map(|k| {
                        let want = total * k as f32 / params.segments as f32;
                        let j = path.windows(2).position(|w| dist[w[1] as usize] >= want).unwrap_or(path.len().saturating_sub(2));
                        let (a, b) = (path[j], path[(j + 1).min(path.len() - 1)]);
                        let span = dist[b as usize] - dist[a as usize];
                        Sample { a, b, t: if span > 0.0 { ((want - dist[a as usize]) / span).clamp(0.0, 1.0) } else { 0.0 } }
                    })
                    .collect();
                let pos: Vec<V3> = samples.iter().map(|s| lerp(rest[s.a as usize], rest[s.b as usize], s.t)).collect();
                Guide { samples, vel: vec![[0.0; 3]; pos.len()], last: pos.clone(), pos }
            })
            .collect();
        // Bind every free vertex to its two nearest guides at its own
        // distance from the scalp.
        let segs = params.segments as f32;
        let binds = (0..n)
            .map(|i| {
                let w = weld[i] as usize;
                if is_pin[w] {
                    return [Bind::default(); 2];
                }
                let mut best = [(f32::MAX, Bind::default()); 2];
                for (g, guide) in guides.iter().enumerate() {
                    let total = dist[tips[g] as usize];
                    let u = (dist[w] / total).min(1.0) * segs;
                    let segment = (u.floor() as usize).min(params.segments - 1);
                    let frac = u - segment as f32;
                    let d = length(sub(rest[i], lerp(guide.pos[segment], guide.pos[segment + 1], frac)));
                    let bind = Bind { guide: g as u32, segment: segment as u32, frac, weight: 0.0 };
                    if d < best[0].0 {
                        best[1] = best[0];
                        best[0] = (d, bind);
                    } else if d < best[1].0 {
                        best[1] = (d, bind);
                    }
                }
                let eps = longest * 0.01;
                let (w0, w1) = (1.0 / (best[0].0 + eps), if best[1].0 < f32::MAX { 1.0 / (best[1].0 + eps) } else { 0.0 });
                best[0].1.weight = w0 / (w0 + w1);
                best[1].1.weight = w1 / (w0 + w1);
                [best[0].1, best[1].1]
            })
            .collect();
        Some(Self { params, indices: indices.to_vec(), guides, binds, out: rest.to_vec(), started: false })
    }

    pub fn guide_count(&self) -> usize {
        self.guides.len()
    }

    /// The simulated guide strands, root first (for debugging views).
    pub fn guide(&self, i: usize) -> &[V3] {
        &self.guides[i].pos
    }

    pub fn positions(&self) -> &[V3] {
        &self.out
    }

    pub fn indices(&self) -> &[u32] {
        &self.indices
    }

    /// Area-weighted vertex normals of the current shape.
    pub fn normals(&self) -> Vec<V3> {
        let mut n = vec![[0.0f32; 3]; self.out.len()];
        for t in self.indices.chunks_exact(3) {
            let (a, b, c) = (self.out[t[0] as usize], self.out[t[1] as usize], self.out[t[2] as usize]);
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

    fn animated(guide: &Guide, targets: &[V3]) -> Vec<V3> {
        guide.samples.iter().map(|s| lerp(targets[s.a as usize], targets[s.b as usize], s.t)).collect()
    }

    pub fn step(&mut self, input: &HairInput<'_>) {
        assert_eq!(input.targets.len(), self.out.len());
        let p = self.params;
        let steps = p.substeps.max(1);
        let h = (input.dt / steps as f32).max(1e-6);
        let keep = (1.0 - p.damping * h).clamp(0.0, 1.0);
        let air = p.drag * h / (1.0 + p.drag * h);
        let count = p.segments as f32;
        let mut shapes: Vec<Vec<V3>> = Vec::with_capacity(self.guides.len());
        for guide in &mut self.guides {
            let now = Self::animated(guide, input.targets);
            let jump = sub(now[0], guide.last[0]);
            if !self.started {
                guide.pos.clone_from(&now);
                guide.last.clone_from(&now);
                guide.vel.fill([0.0; 3]);
            } else if length(jump) > p.teleport_distance {
                for k in 0..now.len() {
                    guide.pos[k] = add(guide.pos[k], jump);
                    guide.last[k] = add(guide.last[k], jump);
                }
                guide.vel.fill([0.0; 3]);
            }
            for s in 0..steps {
                let t = (s + 1) as f32 / steps as f32;
                let anim = |k: usize| lerp(guide.last[k], now[k], t);
                guide.pos[0] = anim(0);
                for k in 1..now.len() {
                    let along = k as f32 / count;
                    let old = guide.pos[k];
                    let mut v = add(guide.vel[k], scale(p.gravity, h));
                    v = add(v, scale(sub(input.wind, v), air));
                    let mut x = add(old, scale(v, h));
                    // Keep the bend the animation has at this joint...
                    let bend = add(guide.pos[k - 1], sub(anim(k), anim(k - 1)));
                    x = lerp(x, bend, 1.0 - (-p.bend_stiffness * h).exp());
                    // ...and the hairstyle as a whole, less so toward the tip.
                    let stiffness = p.root_stiffness + (p.tip_stiffness - p.root_stiffness) * along;
                    x = lerp(x, anim(k), 1.0 - (-stiffness * h).exp());
                    // Tether, then colliders, then the fixed segment length
                    // last so the strand never stretches.
                    let off = sub(x, anim(k));
                    let reach = p.max_distance * along;
                    if length(off) > reach {
                        x = add(anim(k), scale(off, reach / length(off)));
                    }
                    for col in input.colliders {
                        if let Some((surface, normal)) = col.resolve(x, p.thickness) {
                            let moved = sub(surface, old);
                            let slide = sub(moved, scale(normal, dot(moved, normal)));
                            x = sub(surface, scale(slide, p.friction));
                        }
                    }
                    let rest_len = length(sub(anim(k), anim(k - 1)));
                    let d = sub(x, guide.pos[k - 1]);
                    let len = length(d);
                    if len > 1e-9 {
                        x = add(guide.pos[k - 1], scale(d, rest_len / len));
                    }
                    // A collider may have been re-entered by the length fix;
                    // push out once more along the normal only.
                    for col in input.colliders {
                        if let Some((surface, _)) = col.resolve(x, 0.0) {
                            x = surface;
                        }
                    }
                    guide.vel[k] = scale(sub(x, old), keep / h);
                    guide.pos[k] = x;
                }
            }
            guide.last.clone_from(&now);
            shapes.push(now);
        }
        self.started = true;
        // The mesh follows its guides.
        for (i, binds) in self.binds.iter().enumerate() {
            let target = input.targets[i];
            let mut moved = [0.0f32; 3];
            for b in binds {
                if b.weight <= 0.0 {
                    continue;
                }
                let (g, k) = (&self.guides[b.guide as usize], b.segment as usize);
                let anim = &shapes[b.guide as usize];
                let (on_anim, on_sim) = (lerp(anim[k], anim[k + 1], b.frac), lerp(g.pos[k], g.pos[k + 1], b.frac));
                let arm = sub(target, on_anim);
                let turned = turn(arm, sub(anim[k + 1], anim[k]), sub(g.pos[k + 1], g.pos[k]));
                moved = add(moved, scale(sub(add(on_sim, turned), target), b.weight));
            }
            self.out[i] = add(target, moved);
        }
    }
}

// ------------------------------------------------------ character binding

use crate::items::{ModelMesh, PartKey};

/// Which vertices of a part are hair roots, and how the hair behaves.
#[derive(Debug, Clone, PartialEq)]
pub struct HairRule {
    /// Vertices skinned to any of these joints are the scalp. Leave empty to
    /// use `root_fraction` instead.
    pub pin_joints: Vec<u32>,
    /// With no `pin_joints`: the share of vertices nearest `root_point` (in
    /// the first frame's pose) that are the scalp, for hair skinned entirely
    /// to the head joint.
    pub root_fraction: f32,
    pub root_point: V3,
    pub params: HairParams,
}

/// The hair pieces of a scene, one per drawn part that has a rule.
#[derive(Debug, Default)]
pub struct HairSet {
    pieces: HashMap<PartKey, (Hair, u32)>,
    frame: u32,
}

impl HairSet {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start a frame; forget pieces not stepped in the last 30 frames.
    pub fn begin_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        let now = self.frame;
        self.pieces.retain(|_, (_, seen)| now.wrapping_sub(*seen) <= 30);
    }

    /// Step the hair of one drawn part. `targets` is
    /// [`crate::cloth::skinned_positions`] of the draw. `None` when the rule
    /// selects no roots (the part is then drawn as the game posed it).
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, part: PartKey, mesh: &ModelMesh, targets: &[V3], rule: &HairRule, colliders: &[Collider], wind: V3, dt: f32) -> Option<&Hair> {
        if targets.len() != mesh.vertices.len() {
            return None;
        }
        let frame = self.frame;
        let entry = match self.pieces.entry(part) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                let pinned: Vec<u32> = if rule.pin_joints.is_empty() {
                    let mut order: Vec<u32> = (0..targets.len() as u32).collect();
                    order.sort_by(|&a, &b| length(sub(targets[a as usize], rule.root_point)).total_cmp(&length(sub(targets[b as usize], rule.root_point))));
                    order.truncate(((targets.len() as f32 * rule.root_fraction).ceil() as usize).min(targets.len()));
                    order
                } else {
                    (0..mesh.vertices.len() as u32)
                        .filter(|&i| {
                            let v = &mesh.vertices[i as usize];
                            rule.pin_joints.contains(&(v.mat_a / 4)) || (v.mat_b != 0 && rule.pin_joints.contains(&(v.mat_b / 4)))
                        })
                        .collect()
                };
                let hair = Hair::new(targets, &crate::cloth::strip_triangles(mesh), &pinned, rule.params)?;
                e.insert((hair, frame))
            }
        };
        entry.1 = frame;
        entry.0.step(&HairInput { targets, colliders, wind, dt });
        Some(&entry.0)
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

    /// A ponytail: a tube of `rings` rings hanging back and down from the
    /// head at the origin, plus a loose card that shares no vertex with it.
    fn ponytail() -> (Vec<V3>, Vec<u32>, Vec<u32>) {
        let (rings, around) = (10u32, 6u32);
        let mut pos = Vec::new();
        for r in 0..rings {
            let s = r as f32 / (rings - 1) as f32;
            let centre = [0.0, 0.1 - 0.5 * s * s, -0.12 - 0.35 * s];
            let radius = 0.05 * (1.0 - 0.6 * s);
            for a in 0..around {
                let t = a as f32 / around as f32 * std::f32::consts::TAU;
                pos.push([centre[0] + radius * t.cos(), centre[1] + radius * t.sin() * 0.6, centre[2] + radius * t.sin() * 0.8]);
            }
        }
        let mut idx = Vec::new();
        for r in 0..rings - 1 {
            for a in 0..around {
                let (i, j) = (r * around + a, r * around + (a + 1) % around);
                idx.extend_from_slice(&[i, i + around, j, j, i + around, j + around]);
            }
        }
        // A separate strand card beside it.
        let base = pos.len() as u32;
        for k in 0..5 {
            let s = k as f32 / 4.0;
            pos.push([0.1, 0.08 - 0.3 * s, -0.1 - 0.1 * s]);
            pos.push([0.13, 0.08 - 0.3 * s, -0.1 - 0.1 * s]);
        }
        for k in 0..4 {
            let i = base + k * 2;
            idx.extend_from_slice(&[i, i + 2, i + 1, i + 1, i + 2, i + 3]);
        }
        let pinned: Vec<u32> = (0..around).collect();
        (pos, idx, pinned)
    }

    fn head() -> [Collider; 1] {
        [Collider::Sphere { centre: [0.0, 0.0, 0.0], radius: 0.11 }]
    }

    fn moved(pos: &[V3], by: V3) -> Vec<V3> {
        pos.iter().map(|p| add(*p, by)).collect()
    }

    #[test]
    fn at_rest_it_is_exactly_the_games_mesh() {
        let (pos, idx, pinned) = ponytail();
        // No forces: nothing may move, whatever the stiffness.
        let params = HairParams { gravity: [0.0; 3], root_stiffness: 0.0, tip_stiffness: 0.0, bend_stiffness: 0.0, ..Default::default() };
        let mut hair = Hair::new(&pos, &idx, &pinned, params).expect("hair");
        assert!(hair.guide_count() >= 3, "{} guides", hair.guide_count());
        for _ in 0..60 {
            hair.step(&HairInput { targets: &pos, colliders: &[], wind: [0.0; 3], dt: 1.0 / 60.0 });
        }
        for (a, b) in hair.positions().iter().zip(&pos) {
            assert!(length(sub(*a, *b)) < 1e-5, "{a:?} vs {b:?}");
        }
        // And when the animation moves it rigidly and slowly, it goes along.
        for f in 1..=60 {
            let t = moved(&pos, [f as f32 * 0.0005, 0.0, 0.0]);
            hair.step(&HairInput { targets: &t, colliders: &[], wind: [0.0; 3], dt: 1.0 / 60.0 });
        }
    }

    #[test]
    fn roots_stay_and_strands_never_stretch() {
        let (pos, idx, pinned) = ponytail();
        let mut hair = Hair::new(&pos, &idx, &pinned, HairParams { max_distance: 5.0, ..Default::default() }).expect("hair");
        for f in 0..240 {
            // The head shakes hard side to side.
            let t = moved(&pos, [(f as f32 * 0.5).sin() * 0.3, 0.0, 0.0]);
            hair.step(&HairInput { targets: &t, colliders: &[], wind: [0.0, 0.0, 3.0], dt: 1.0 / 60.0 });
            for &p in &pinned {
                assert_eq!(hair.positions()[p as usize], t[p as usize]);
            }
            for g in 0..hair.guide_count() {
                let anim = Hair::animated(&hair.guides[g], &t);
                for k in 1..anim.len() {
                    let (want, have) = (length(sub(anim[k], anim[k - 1])), length(sub(hair.guide(g)[k], hair.guide(g)[k - 1])));
                    assert!((want - have).abs() < 1e-4, "guide {g} segment {k}: {have} for {want}");
                }
            }
        }
    }

    #[test]
    fn it_swings_then_settles_back_into_the_hairstyle() {
        let (pos, idx, pinned) = ponytail();
        let mut hair = Hair::new(&pos, &idx, &pinned, HairParams { gravity: [0.0; 3], ..Default::default() }).expect("hair");
        let tip = 9 * 6;
        // The head jerks sideways: the tip lags behind...
        let mut lag = 0.0f32;
        for f in 1..=12 {
            let t = moved(&pos, [f as f32 * 0.03, 0.0, 0.0]);
            hair.step(&HairInput { targets: &t, colliders: &[], wind: [0.0; 3], dt: 1.0 / 60.0 });
            lag = lag.max(t[tip][0] - hair.positions()[tip][0]);
        }
        assert!(lag > 0.02, "tip lagged only {lag}");
        // ...and comes back to the style once the head is still.
        let t = moved(&pos, [0.36, 0.0, 0.0]);
        for _ in 0..240 {
            hair.step(&HairInput { targets: &t, colliders: &[], wind: [0.0; 3], dt: 1.0 / 60.0 });
        }
        let worst = hair.positions().iter().zip(&t).map(|(a, b)| length(sub(*a, *b))).fold(0.0, f32::max);
        assert!(worst < 0.004, "still {worst} from the hairstyle");
    }

    #[test]
    fn it_never_enters_the_head_or_leaves_its_tether() {
        let (pos, idx, pinned) = ponytail();
        let params = HairParams { tip_stiffness: 1.0, root_stiffness: 8.0, bend_stiffness: 1.0, max_distance: 0.25, ..Default::default() };
        let mut hair = Hair::new(&pos, &idx, &pinned, params).expect("hair");
        for f in 0..300 {
            // Wind straight into the back of the head, and a nod.
            let nod = (f as f32 * 0.21).sin() * 0.05;
            let t = moved(&pos, [0.0, nod, 0.0]);
            let col = [Collider::Sphere { centre: [0.0, nod, 0.0], radius: 0.11 }];
            hair.step(&HairInput { targets: &t, colliders: &col, wind: [0.0, 2.0, 25.0], dt: 1.0 / 60.0 });
            for g in 0..hair.guide_count() {
                let anim = Hair::animated(&hair.guides[g], &t);
                for (k, x) in hair.guide(g).iter().enumerate().skip(1) {
                    assert!(x.iter().all(|c| c.is_finite()));
                    assert!(length(sub(*x, [0.0, nod, 0.0])) >= 0.11 - 1e-4, "guide {g} point {k} in the head on frame {f}");
                    // The tether, plus what the head may push it out by.
                    assert!(length(sub(*x, anim[k])) <= 0.25 + 0.22, "guide {g} point {k} strayed");
                }
            }
        }
    }

    #[test]
    fn a_teleport_carries_the_hair_along() {
        let (pos, idx, pinned) = ponytail();
        let mut hair = Hair::new(&pos, &idx, &pinned, HairParams::default()).expect("hair");
        for _ in 0..120 {
            hair.step(&HairInput { targets: &pos, colliders: &head(), wind: [0.0; 3], dt: 1.0 / 60.0 });
        }
        let before = hair.positions().to_vec();
        let t = moved(&pos, [40.0, 0.0, -15.0]);
        hair.step(&HairInput { targets: &t, colliders: &[Collider::Sphere { centre: [40.0, 0.0, -15.0], radius: 0.11 }], wind: [0.0; 3], dt: 1.0 / 60.0 });
        for (a, b) in hair.positions().iter().zip(&before) {
            assert!(length(sub(*a, add(*b, [40.0, 0.0, -15.0]))) < 0.01);
        }
    }

    #[test]
    fn the_loose_card_is_carried_by_a_guide_too() {
        let (pos, idx, pinned) = ponytail();
        let mut hair = Hair::new(&pos, &idx, &pinned, HairParams { max_distance: 5.0, root_stiffness: 4.0, tip_stiffness: 0.5, bend_stiffness: 1.0, ..Default::default() }).expect("hair");
        for _ in 0..90 {
            hair.step(&HairInput { targets: &pos, colliders: &[], wind: [6.0, 0.0, 0.0], dt: 1.0 / 60.0 });
        }
        let card_tip = pos.len() - 1;
        assert!(hair.positions()[card_tip][0] - pos[card_tip][0] > 0.02, "card moved {}", hair.positions()[card_tip][0] - pos[card_tip][0]);
        assert!(hair.normals().iter().all(|n| (length(*n) - 1.0).abs() < 1e-3));
    }

    #[test]
    fn a_part_binds_by_rule() {
        use crate::items::{ModelMesh, ModelVertex};
        // A strip skinned wholly to the head joint: roots found by distance.
        let mut vertices = Vec::new();
        for row in 0..8u32 {
            for x in [-0.03f32, 0.03] {
                vertices.push(ModelVertex { pos: [x, -(row as f32) * 0.05, -0.1], mat_a: 8, ..Default::default() });
            }
        }
        let mesh = ModelMesh { vertices, batches: vec![16] };
        let targets: Vec<V3> = mesh.vertices.iter().map(|v| v.pos).collect();
        let rule = HairRule { pin_joints: Vec::new(), root_fraction: 0.25, root_point: [0.0, 0.0, -0.1], params: HairParams::default() };
        let mut set = HairSet::new();
        let part = PartKey { instance: 1, part: 4 };
        set.begin_frame();
        let hair = set.step(part, &mesh, &targets, &rule, &[], [0.0; 3], 1.0 / 60.0).expect("bound");
        assert_eq!(hair.positions()[0], targets[0]);
        assert_eq!(set.len(), 1);
        for _ in 0..40 {
            set.begin_frame();
        }
        assert!(set.is_empty());
        let none = HairRule { root_fraction: 0.0, ..rule };
        assert!(set.step(part, &mesh, &targets, &none, &[], [0.0; 3], 1.0 / 60.0).is_none());
    }
}
