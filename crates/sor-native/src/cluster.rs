//! Cluster levels of detail for high-poly models (mods, enhanced meshes).
//!
//! The game's own meshes are tiny and never need this. A modded statue with
//! a million triangles does: ray tracing it at full detail from across the
//! arena wastes build time and memory. This module cuts such a mesh into
//! small clusters and builds coarser clusters on top of them, so that any
//! view can pick a mix of fine and coarse clusters with no cracks between
//! them (the scheme Nanite made well known, and the input NVIDIA's RTX Mega
//! Geometry is designed around).
//!
//! - Clusters respect the limits of a cluster acceleration structure
//!   (`VK_NV_cluster_acceleration_structure`: at most 64 triangles and 64
//!   vertices by default), and [`Cluster::local`] gives exactly the input
//!   that API takes, so the NVIDIA path can consume them unchanged.
//! - On any GPU, [`ClusterMesh::select`] returns the cut for a viewpoint and
//!   [`ClusterMesh::indices`] the triangle list to put in an ordinary BLAS.
//!
//! How cracks are avoided: clusters are simplified in groups, and the
//! vertices a group shares with its neighbours are locked while it is
//! simplified. All clusters made from one group carry the same error and
//! bounding sphere, and so do the clusters they replace, so a view takes
//! either all of a group's fine clusters or all of its coarse ones.

use std::collections::{BinaryHeap, HashMap};

pub type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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

/// Centre and radius.
pub type Sphere = [f32; 4];

fn sphere_of(points: impl Iterator<Item = V3> + Clone) -> Sphere {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in points.clone() {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let c: V3 = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5);
    let r = points.map(|p| length(sub(p, c))).fold(0.0, f32::max);
    [c[0], c[1], c[2], r]
}

fn sphere_around(spheres: &[Sphere]) -> Sphere {
    let s = sphere_of(spheres.iter().map(|s| [s[0], s[1], s[2]]));
    let c = [s[0], s[1], s[2]];
    let r = spheres.iter().map(|s| length(sub([s[0], s[1], s[2]], c)) + s[3]).fold(0.0, f32::max);
    [c[0], c[1], c[2], r]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClusterLimits {
    pub max_triangles: usize,
    pub max_vertices: usize,
    /// Clusters simplified together.
    pub group_size: usize,
}

impl Default for ClusterLimits {
    fn default() -> Self {
        Self { max_triangles: 64, max_vertices: 64, group_size: 4 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cluster {
    /// Triangles, as indices into [`ClusterMesh::positions`].
    pub triangles: Vec<[u32; 3]>,
    /// 0 for the original detail.
    pub level: u32,
    /// Bounds of this cluster's own triangles.
    pub bounds: Sphere,
    /// Error and sphere shared by every cluster made from the same group.
    pub error: f32,
    pub lod_sphere: Sphere,
    /// The same for the group that replaces this cluster with coarser ones;
    /// the error is infinite when nothing does.
    pub parent_error: f32,
    pub parent_sphere: Sphere,
}

/// A cluster in the form a cluster acceleration structure build takes: its
/// own vertex list and 8-bit indices into it.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalCluster {
    /// Indices into [`ClusterMesh::positions`].
    pub vertices: Vec<u32>,
    pub indices: Vec<u8>,
}

impl Cluster {
    pub fn local(&self) -> LocalCluster {
        let mut vertices: Vec<u32> = Vec::new();
        let mut indices = Vec::with_capacity(self.triangles.len() * 3);
        for t in &self.triangles {
            for &v in t {
                let i = vertices.iter().position(|&x| x == v).unwrap_or_else(|| {
                    vertices.push(v);
                    vertices.len() - 1
                });
                indices.push(i as u8);
            }
        }
        LocalCluster { vertices, indices }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClusterMesh {
    /// Unique positions (source vertices at the same place are merged).
    pub positions: Vec<V3>,
    /// For each position, one source vertex that sits there. Coarse levels
    /// reuse source vertices, so a source vertex buffer serves every level.
    pub source_vertex: Vec<u32>,
    pub clusters: Vec<Cluster>,
    pub levels: u32,
}

// ------------------------------------------------------------ simplifier

#[derive(Clone, Copy, Default)]
struct Quadric {
    // Symmetric 4x4: a2 ab ac ad b2 bc bd c2 cd d2, plus total weight.
    m: [f64; 10],
    w: f64,
}

impl Quadric {
    fn plane(n: [f64; 3], d: f64, w: f64) -> Self {
        let [a, b, c] = n;
        Self { m: [a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d].map(|x| x * w), w }
    }
    fn add(&mut self, o: &Quadric) {
        for i in 0..10 {
            self.m[i] += o.m[i];
        }
        self.w += o.w;
    }
    fn cost(&self, p: V3) -> f64 {
        let [x, y, z] = p.map(f64::from);
        let m = &self.m;
        (m[0] * x * x + 2.0 * m[1] * x * y + 2.0 * m[2] * x * z + 2.0 * m[3] * x + m[4] * y * y + 2.0 * m[5] * y * z + 2.0 * m[6] * y + m[7] * z * z + 2.0 * m[8] * z + m[9]).max(0.0)
    }
}

struct Candidate {
    cost: f64,
    from: u32,
    to: u32,
    stamp: (u32, u32),
}
impl PartialEq for Candidate {
    fn eq(&self, o: &Self) -> bool {
        self.cost == o.cost
    }
}
impl Eq for Candidate {}
impl PartialOrd for Candidate {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Candidate {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        // Smallest cost first out of the max-heap.
        o.cost.total_cmp(&self.cost)
    }
}

/// Collapse edges until at most `target` triangles are left or the next
/// collapse would cost more than `max_error`. Locked vertices stay. Returns the triangles and the error in units of length.
fn simplify(pos: &[V3], input: &[[u32; 3]], locked: &dyn Fn(u32) -> bool, target: usize, max_error: f64) -> (Vec<[u32; 3]>, f32) {
    // Local numbering.
    let mut local: HashMap<u32, u32> = HashMap::new();
    let mut global: Vec<u32> = Vec::new();
    let mut tris: Vec<[u32; 3]> = input
        .iter()
        .map(|t| {
            t.map(|v| {
                *local.entry(v).or_insert_with(|| {
                    global.push(v);
                    global.len() as u32 - 1
                })
            })
        })
        .collect();
    let n = global.len();
    let p = |v: u32| pos[global[v as usize] as usize];
    let normal = |t: &[u32; 3]| cross(sub(p(t[1]), p(t[0])), sub(p(t[2]), p(t[0])));

    let mut quadrics = vec![Quadric::default(); n];
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut edge_use: HashMap<(u32, u32), (u32, u32)> = HashMap::new();
    for (ti, t) in tris.iter().enumerate() {
        let nrm = normal(t);
        let area = length(nrm) as f64 * 0.5;
        if area > 0.0 {
            let unit = nrm.map(|c| f64::from(c) / (area * 2.0));
            let a = p(t[0]).map(f64::from);
            let q = Quadric::plane(unit, -(unit[0] * a[0] + unit[1] * a[1] + unit[2] * a[2]), area);
            for &v in t {
                quadrics[v as usize].add(&q);
            }
        }
        for k in 0..3 {
            around[t[k] as usize].push(ti as u32);
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let e = edge_use.entry((a.min(b), a.max(b))).or_insert((0, ti as u32));
            e.0 += 1;
        }
    }
    // An open border that is not locked keeps its outline: a plane through
    // the edge, at right angles to its triangle, weighs on both ends.
    for (&(a, b), &(count, ti)) in &edge_use {
        if count != 1 || (locked(global[a as usize]) && locked(global[b as usize])) {
            continue;
        }
        let nrm = normal(&tris[ti as usize]);
        let edge = sub(p(b), p(a));
        let side = cross(edge, nrm);
        let len = length(side) as f64;
        if len > 0.0 {
            let unit = side.map(|c| f64::from(c) / len);
            let pa = p(a).map(f64::from);
            let w = f64::from(dot(edge, edge)) * 4.0;
            let q = Quadric::plane(unit, -(unit[0] * pa[0] + unit[1] * pa[1] + unit[2] * pa[2]), w);
            quadrics[a as usize].add(&q);
            quadrics[b as usize].add(&q);
        }
    }

    // Vertices on an open border, and the border edges themselves: a border
    // vertex may only slide along the border, never be pulled inwards.
    let mut on_border = vec![false; n];
    let mut border_edges: std::collections::HashSet<(u32, u32)> = std::collections::HashSet::new();
    for (&(a, b), &(count, _)) in &edge_use {
        if count == 1 {
            on_border[a as usize] = true;
            on_border[b as usize] = true;
            border_edges.insert((a, b));
        }
    }
    let mut stamp = vec![0u32; n];
    let mut alive = vec![true; tris.len()];
    let mut live = tris.len();
    let mut heap = BinaryHeap::new();
    let cost_of = |quadrics: &[Quadric], from: u32, to: u32| {
        let mut q = quadrics[from as usize];
        q.add(&quadrics[to as usize]);
        q.cost(p(to)) / q.w.max(1e-30)
    };
    for &(a, b) in edge_use.keys() {
        for (from, to) in [(a, b), (b, a)] {
            if !locked(global[from as usize]) {
                heap.push(Candidate { cost: cost_of(&quadrics, from, to), from, to, stamp: (0, 0) });
            }
        }
    }

    let mut worst = 0.0f64;
    while live > target {
        let Some(c) = heap.pop() else { break };
        if c.stamp != (stamp[c.from as usize], stamp[c.to as usize]) {
            continue;
        }
        if on_border[c.from as usize] && !border_edges.contains(&(c.from.min(c.to), c.from.max(c.to))) {
            continue;
        }
        if c.cost.sqrt() > max_error {
            break;
        }
        // The two ends may share only the vertices of the triangles on the
        // edge, or the collapse would pinch the surface into a fin.
        let ring = |v: u32| -> Vec<u32> {
            let mut r: Vec<u32> = around[v as usize].iter().filter(|&&ti| alive[ti as usize]).flat_map(|&ti| tris[ti as usize]).filter(|&x| x != v).collect();
            r.sort_unstable();
            r.dedup();
            r
        };
        let (ring_from, ring_to) = (ring(c.from), ring(c.to));
        let common = ring_from.iter().filter(|v| ring_to.binary_search(v).is_ok()).count();
        let on_edge = around[c.from as usize].iter().filter(|&&ti| alive[ti as usize] && tris[ti as usize].contains(&c.to)).count();
        if common != on_edge {
            continue;
        }
        // Would any surviving triangle flip or collapse?
        let mut ok = true;
        for &ti in &around[c.from as usize] {
            let t = tris[ti as usize];
            if !alive[ti as usize] || t.contains(&c.to) {
                continue;
            }
            let moved = t.map(|v| if v == c.from { c.to } else { v });
            // A triangle with all three corners locked lies along the group's
            // edge, where the neighbouring group could make the very same one.
            if !t.iter().all(|&v| locked(global[v as usize])) && moved.iter().all(|&v| locked(global[v as usize])) {
                ok = false;
                break;
            }
            let (before, after) = (normal(&t), normal(&moved));
            if dot(before, after) <= 0.2 * length(before) * length(after) || length(after) == 0.0 {
                ok = false;
                break;
            }
        }
        if !ok {
            continue;
        }
        worst = worst.max(c.cost);
        let moved_tris = std::mem::take(&mut around[c.from as usize]);
        for ti in moved_tris {
            if !alive[ti as usize] {
                continue;
            }
            if tris[ti as usize].contains(&c.to) {
                alive[ti as usize] = false;
                live -= 1;
            } else {
                for v in &mut tris[ti as usize] {
                    if *v == c.from {
                        *v = c.to;
                    }
                }
                around[c.to as usize].push(ti);
            }
        }
        let moved_edges: Vec<(u32, u32)> = border_edges.iter().copied().filter(|e| e.0 == c.from || e.1 == c.from).collect();
        for e in moved_edges {
            border_edges.remove(&e);
            let other = if e.0 == c.from { e.1 } else { e.0 };
            if other != c.to {
                border_edges.insert((other.min(c.to), other.max(c.to)));
            }
        }
        let q = quadrics[c.from as usize];
        quadrics[c.to as usize].add(&q);
        stamp[c.from as usize] = u32::MAX;
        stamp[c.to as usize] += 1;
        // Refresh the edges at the surviving vertex.
        let mut ring: Vec<u32> = Vec::new();
        for &ti in &around[c.to as usize] {
            if alive[ti as usize] {
                ring.extend(tris[ti as usize].iter().filter(|&&v| v != c.to));
            }
        }
        ring.sort_unstable();
        ring.dedup();
        for v in ring {
            for (from, to) in [(v, c.to), (c.to, v)] {
                if !locked(global[from as usize]) {
                    heap.push(Candidate { cost: cost_of(&quadrics, from, to), from, to, stamp: (stamp[from as usize], stamp[to as usize]) });
                }
            }
        }
    }
    let out = tris.iter().zip(&alive).filter(|(_, a)| **a).map(|(t, _)| t.map(|v| global[v as usize])).collect();
    (out, worst.sqrt() as f32)
}

// --------------------------------------------------------------- builder

fn morton(p: V3, lo: V3, size: f32) -> u32 {
    let spread = |v: f32| {
        let mut x = ((v.clamp(0.0, 1.0)) * 1023.0) as u32;
        x = (x | (x << 16)) & 0x0300_00ff;
        x = (x | (x << 8)) & 0x0300_f00f;
        x = (x | (x << 4)) & 0x030c_30c3;
        (x | (x << 2)) & 0x0924_9249
    };
    let q: V3 = std::array::from_fn(|k| (p[k] - lo[k]) / size.max(1e-20));
    spread(q[0]) | (spread(q[1]) << 1) | (spread(q[2]) << 2)
}

struct Space {
    lo: V3,
    size: f32,
}

/// Cut triangles into clusters within the limits. Each cluster grows from a
/// seed across shared edges, always taking the neighbour nearest its centre,
/// so clusters come out compact with short outlines.
fn clusterize(pos: &[V3], tris: &[[u32; 3]], space: &Space, limits: &ClusterLimits) -> Vec<Vec<[u32; 3]>> {
    let centre = |t: &[u32; 3]| -> V3 { std::array::from_fn(|k| (pos[t[0] as usize][k] + pos[t[1] as usize][k] + pos[t[2] as usize][k]) / 3.0) };
    let centres: Vec<V3> = tris.iter().map(centre).collect();
    let mut by_edge: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            by_edge.entry((a.min(b), a.max(b))).or_default().push(i as u32);
        }
    }
    let mut order: Vec<(u32, usize)> = centres.iter().enumerate().map(|(i, c)| (morton(*c, space.lo, space.size), i)).collect();
    order.sort_unstable();
    let mut taken = vec![false; tris.len()];
    let mut out = Vec::new();
    for (_, seed) in order {
        if taken[seed] {
            continue;
        }
        let mut cluster: Vec<[u32; 3]> = Vec::new();
        let mut verts: Vec<u32> = Vec::new();
        let mut frontier: Vec<u32> = vec![seed as u32];
        let mut sum = [0.0f32; 3];
        while cluster.len() < limits.max_triangles {
            let mid: V3 = if cluster.is_empty() { centres[seed] } else { sum.map(|c| c / cluster.len() as f32) };
            // Nearest candidate that still fits; one that adds no vertex
            // fills a notch and is taken first.
            let mut best: Option<(usize, (usize, f32))> = None;
            for (slot, &t) in frontier.iter().enumerate() {
                let new = tris[t as usize].iter().filter(|v| !verts.contains(v)).count();
                if verts.len() + new > limits.max_vertices {
                    continue;
                }
                let score = (new.min(1), length(sub(centres[t as usize], mid)));
                if best.map(|(_, b)| score < b) != Some(false) {
                    best = Some((slot, score));
                }
            }
            let Some((slot, _)) = best else { break };
            let t = frontier.swap_remove(slot) as usize;
            taken[t] = true;
            cluster.push(tris[t]);
            for k in 0..3 {
                sum[k] += centres[t][k];
            }
            for k in 0..3 {
                let (a, b) = (tris[t][k], tris[t][(k + 1) % 3]);
                if !verts.contains(&a) {
                    verts.push(a);
                }
                for &n in &by_edge[&(a.min(b), a.max(b))] {
                    if !taken[n as usize] && !frontier.contains(&n) {
                        frontier.push(n);
                    }
                }
            }
        }
        out.push(cluster);
    }
    out
}

/// Put clusters into groups of about `size` that share as much outline as
/// possible, so that little of a group's outline is locked.
fn group_clusters(clusters: &[Cluster], open: &[usize], size: usize, vertex_count: usize) -> Vec<Vec<usize>> {
    // Shared vertices between each pair of open clusters.
    let mut users: Vec<Vec<u32>> = vec![Vec::new(); vertex_count];
    for (slot, &c) in open.iter().enumerate() {
        for &v in clusters[c].triangles.iter().flatten() {
            if users[v as usize].last() != Some(&(slot as u32)) && !users[v as usize].contains(&(slot as u32)) {
                users[v as usize].push(slot as u32);
            }
        }
    }
    let mut shared: Vec<HashMap<u32, u32>> = vec![HashMap::new(); open.len()];
    for u in &users {
        for &a in u {
            for &b in u {
                if a != b {
                    *shared[a as usize].entry(b).or_insert(0) += 1;
                }
            }
        }
    }
    const NONE: u32 = u32::MAX;
    let mut group_of = vec![NONE; open.len()];
    let mut groups: Vec<Vec<u32>> = Vec::new();
    for seed in 0..open.len() {
        if group_of[seed] != NONE {
            continue;
        }
        let g = groups.len() as u32;
        let mut members = vec![seed as u32];
        group_of[seed] = g;
        while members.len() < size {
            let mut tally: HashMap<u32, u32> = HashMap::new();
            for &m in &members {
                for (&n, &count) in &shared[m as usize] {
                    if group_of[n as usize] == NONE {
                        *tally.entry(n).or_insert(0) += count;
                    }
                }
            }
            let Some((&next, _)) = tally.iter().max_by_key(|(&n, &count)| (count, std::cmp::Reverse(n))) else { break };
            group_of[next as usize] = g;
            members.push(next);
        }
        groups.push(members);
    }
    // A group that could not grow joins the neighbour it touches most.
    for g in 0..groups.len() {
        if groups[g].len() * 2 > size || groups[g].is_empty() {
            continue;
        }
        let mut tally: HashMap<u32, u32> = HashMap::new();
        for &m in &groups[g] {
            for (&n, &count) in &shared[m as usize] {
                if group_of[n as usize] != g as u32 {
                    *tally.entry(group_of[n as usize]).or_insert(0) += count;
                }
            }
        }
        if let Some((&to, _)) = tally.iter().max_by_key(|(&n, &count)| (count, std::cmp::Reverse(n))) {
            let moved = std::mem::take(&mut groups[g]);
            for &m in &moved {
                group_of[m as usize] = to;
            }
            groups[to as usize].extend(moved);
        }
    }
    groups.into_iter().filter(|g| !g.is_empty()).map(|g| g.into_iter().map(|slot| open[slot as usize]).collect()).collect()
}

impl ClusterMesh {
    /// Build the cluster hierarchy of a triangle mesh.
    pub fn build(source: &[V3], indices: &[u32], limits: ClusterLimits) -> Self {
        assert!(limits.max_triangles >= 4 && limits.max_vertices >= 6 && limits.max_vertices <= 256 && limits.group_size >= 2);
        // Merge vertices at the same position: seams must not open.
        let mut ids: HashMap<[u32; 3], u32> = HashMap::new();
        let mut positions = Vec::new();
        let mut source_vertex = Vec::new();
        let weld: Vec<u32> = source
            .iter()
            .enumerate()
            .map(|(i, p)| {
                *ids.entry(p.map(|c| (c + 0.0).to_bits())).or_insert_with(|| {
                    positions.push(*p);
                    source_vertex.push(i as u32);
                    positions.len() as u32 - 1
                })
            })
            .collect();
        let tris: Vec<[u32; 3]> = indices
            .chunks_exact(3)
            .map(|t| [weld[t[0] as usize], weld[t[1] as usize], weld[t[2] as usize]])
            .filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
            .collect();
        let all = sphere_of(positions.iter().copied());
        let space = Space { lo: [all[0] - all[3], all[1] - all[3], all[2] - all[3]], size: all[3] * 2.0 };

        let leaf = |t: Vec<[u32; 3]>, level: u32, error: f32, lod_sphere: Option<Sphere>| {
            let bounds = sphere_of(t.iter().flatten().map(|&v| positions[v as usize]));
            Cluster { triangles: t, level, bounds, error, lod_sphere: lod_sphere.unwrap_or(bounds), parent_error: f32::INFINITY, parent_sphere: bounds }
        };
        let mut clusters: Vec<Cluster> = clusterize(&positions, &tris, &space, &limits).into_iter().map(|t| leaf(t, 0, 0.0, None)).collect();
        // Clusters still waiting for a coarser replacement.
        let mut open: Vec<usize> = (0..clusters.len()).collect();
        let mut level = 0;
        while open.len() > 1 {
            level += 1;
            open.sort_by_key(|&c| morton([clusters[c].bounds[0], clusters[c].bounds[1], clusters[c].bounds[2]], space.lo, space.size));
            let groups = group_clusters(&clusters, &open, limits.group_size, positions.len());
            // Which group uses each vertex; a second user locks it.
            const SHARED: u32 = u32::MAX;
            const UNUSED: u32 = u32::MAX - 1;
            let mut owner = vec![UNUSED; positions.len()];
            let mut mark = |cluster: &Cluster, group: u32| {
                for &v in cluster.triangles.iter().flatten() {
                    let o = &mut owner[v as usize];
                    *o = if *o == UNUSED || *o == group { group } else { SHARED };
                }
            };
            for (g, members) in groups.iter().enumerate() {
                for &c in members {
                    mark(&clusters[c], g as u32);
                }
            }
            let mut next_open = Vec::new();
            let mut progressed = false;
            for members in &groups {
                let input: Vec<[u32; 3]> = members.iter().flat_map(|&c| clusters[c].triangles.iter().copied()).collect();
                let reach = sphere_around(&members.iter().map(|&c| clusters[c].bounds).collect::<Vec<_>>())[3];
                let (output, error) = simplify(&positions, &input, &|v| owner[v as usize] == SHARED, input.len() / 2, f64::from(reach) * 0.1);
                if std::env::var_os("SOR_CLUSTER_TRACE").is_some() {
                    let lockedn = input.iter().flatten().filter(|&&v| owner[v as usize] == SHARED).collect::<std::collections::HashSet<_>>().len();
                    let verts = input.iter().flatten().collect::<std::collections::HashSet<_>>().len();
                    eprintln!("DBG level {level} group of {} : {} -> {} tris, {verts} verts {lockedn} locked, err {error}", members.len(), input.len(), output.len());
                }
                if output.is_empty() || output.len() * 4 > input.len() * 3 {
                    // Not worth a level. Try again next round, when the
                    // neighbours have changed and the groups fall differently.
                    next_open.extend(members);
                    continue;
                }
                progressed = true;
                let child_spheres: Vec<Sphere> = members.iter().map(|&c| clusters[c].lod_sphere).collect();
                let sphere = sphere_around(&child_spheres);
                let child_error = members.iter().map(|&c| clusters[c].error).fold(0.0, f32::max);
                let error = error.max(child_error).max(1e-12) * 1.0001;
                for &c in members {
                    clusters[c].parent_error = error;
                    clusters[c].parent_sphere = sphere;
                }
                for t in clusterize(&positions, &output, &space, &limits) {
                    next_open.push(clusters.len());
                    clusters.push(leaf(t, level, error, Some(sphere)));
                }
            }
            open = next_open;
            if !progressed {
                break;
            }
        }
        Self { positions, source_vertex, clusters, levels: level + 1 }
    }

    /// Error seen from `eye`: world error over distance to the sphere.
    fn seen(sphere: Sphere, error: f32, eye: V3) -> f32 {
        if error.is_infinite() {
            return f32::INFINITY;
        }
        error / (length(sub(eye, [sphere[0], sphere[1], sphere[2]])) - sphere[3]).max(1e-6)
    }

    /// The clusters to use from `eye`, allowing an error of `tolerance` per
    /// unit of distance. For a screen `h` pixels high with vertical field of
    /// view `fov`, `tolerance = pixels * 2 tan(fov / 2) / h`. 0 gives the
    /// original mesh.
    pub fn select(&self, eye: V3, tolerance: f32) -> Vec<u32> {
        (0..self.clusters.len() as u32)
            .filter(|&i| {
                let c = &self.clusters[i as usize];
                Self::seen(c.lod_sphere, c.error, eye) <= tolerance && Self::seen(c.parent_sphere, c.parent_error, eye) > tolerance
            })
            .collect()
    }

    /// Triangle list of a cut, as indices into the *source* vertex buffer.
    pub fn indices(&self, cut: &[u32]) -> Vec<u32> {
        cut.iter().flat_map(|&c| self.clusters[c as usize].triangles.iter().flatten().map(|&v| self.source_vertex[v as usize])).collect()
    }

    pub fn triangle_count(&self, cut: &[u32]) -> usize {
        cut.iter().map(|&c| self.clusters[c as usize].triangles.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bumpy closed torus with duplicated seam vertices, like a real
    /// model with UV seams.
    fn torus(nu: u32, nv: u32) -> (Vec<V3>, Vec<u32>) {
        let mut pos = Vec::new();
        for i in 0..=nu {
            for j in 0..=nv {
                let (u, v) = ((i % nu) as f32 / nu as f32 * std::f32::consts::TAU, (j % nv) as f32 / nv as f32 * std::f32::consts::TAU);
                let r = 0.35 + 0.03 * (u * 7.0).sin() * (v * 5.0).cos();
                pos.push([(1.0 + r * v.cos()) * u.cos(), r * v.sin(), (1.0 + r * v.cos()) * u.sin()]);
            }
        }
        let mut idx = Vec::new();
        for i in 0..nu {
            for j in 0..nv {
                let a = i * (nv + 1) + j;
                let b = a + nv + 1;
                idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        (pos, idx)
    }

    fn edge_counts(mesh: &ClusterMesh, cut: &[u32]) -> HashMap<(u32, u32), u32> {
        let mut edges = HashMap::new();
        for &c in cut {
            for t in &mesh.clusters[c as usize].triangles {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
            }
        }
        edges
    }

    fn point_triangle_distance(p: V3, a: V3, b: V3, c: V3) -> f32 {
        // Ericson, Real-Time Collision Detection 5.1.5.
        let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
        let (d1, d2) = (dot(ab, ap), dot(ac, ap));
        if d1 <= 0.0 && d2 <= 0.0 {
            return length(ap);
        }
        let bp = sub(p, b);
        let (d3, d4) = (dot(ab, bp), dot(ac, bp));
        if d3 >= 0.0 && d4 <= d3 {
            return length(bp);
        }
        let at = |v: f32, w: f32| -> V3 { std::array::from_fn(|k| a[k] + ab[k] * v + ac[k] * w) };
        let vc = d1 * d4 - d3 * d2;
        if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
            return length(sub(p, at(d1 / (d1 - d3), 0.0)));
        }
        let cp = sub(p, c);
        let (d5, d6) = (dot(ab, cp), dot(ac, cp));
        if d6 >= 0.0 && d5 <= d6 {
            return length(cp);
        }
        let vb = d5 * d2 - d1 * d6;
        if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
            return length(sub(p, at(0.0, d2 / (d2 - d6))));
        }
        let va = d3 * d6 - d5 * d4;
        if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
            let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
            return length(sub(p, at(1.0 - w, w)));
        }
        let denom = 1.0 / (va + vb + vc);
        length(sub(p, at(vb * denom, vc * denom)))
    }

    #[test]
    fn full_detail_is_the_original_mesh() {
        let (pos, idx) = torus(96, 48);
        let mesh = ClusterMesh::build(&pos, &idx, ClusterLimits::default());
        let cut = mesh.select([5.0, 2.0, 0.0], 0.0);
        assert_eq!(mesh.triangle_count(&cut), idx.len() / 3);
        assert!(cut.iter().all(|&c| mesh.clusters[c as usize].level == 0));
        // Same triangles, by position.
        let key = |t: [V3; 3]| {
            let mut k = t.map(|p| p.map(f32::to_bits));
            k.sort_unstable();
            k
        };
        let mut a: Vec<_> = idx.chunks_exact(3).map(|t| key([pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]])).collect();
        let out = mesh.indices(&cut);
        let mut b: Vec<_> = out.chunks_exact(3).map(|t| key([pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]])).collect();
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b);
    }

    #[test]
    fn clusters_fit_a_cluster_acceleration_structure() {
        let (pos, idx) = torus(96, 48);
        let mesh = ClusterMesh::build(&pos, &idx, ClusterLimits::default());
        assert!(mesh.levels >= 4, "only {} levels", mesh.levels);
        for c in &mesh.clusters {
            let local = c.local();
            assert!(c.triangles.len() <= 64 && local.vertices.len() <= 64);
            assert_eq!(local.indices.len(), c.triangles.len() * 3);
            for (k, &i) in local.indices.iter().enumerate() {
                assert_eq!(local.vertices[i as usize], c.triangles[k / 3][k % 3]);
            }
            assert!(c.parent_error >= c.error);
        }
    }

    #[test]
    fn every_cut_is_watertight_and_coarser_with_distance() {
        let (pos, idx) = torus(128, 64);
        let mesh = ClusterMesh::build(&pos, &idx, ClusterLimits::default());
        let full = idx.len() / 3;
        let mut last = usize::MAX;
        let mut fewest = usize::MAX;
        // The eye is off to one side, so cuts mix levels across the mesh.
        for tolerance in [0.0, 0.0005, 0.001, 0.002, 0.004, 0.008, 0.016, 0.05, 0.2, 1e9] {
            let cut = mesh.select([2.2, 0.4, 0.3], tolerance);
            let count = mesh.triangle_count(&cut);
            assert!(count > 0 && count <= last, "tolerance {tolerance}: {count} after {last}");
            last = count;
            fewest = fewest.min(count);
            let levels: std::collections::BTreeSet<u32> = cut.iter().map(|&c| mesh.clusters[c as usize].level).collect();
            // A crack or a T-junction leaves an edge with one triangle. Two
            // groups may each run an inner edge between the same two shared
            // vertices, so four is allowed; an odd count never is.
            let edges = edge_counts(&mesh, &cut);
            let bad = edges.values().filter(|&&n| n % 2 != 0).count();
            assert_eq!(bad, 0, "tolerance {tolerance}: {bad} open edges, levels {levels:?}");
            let doubled = edges.values().filter(|&&n| n != 2).count();
            assert!(doubled * 200 <= edges.len(), "tolerance {tolerance}: {doubled} of {} edges doubled", edges.len());
        }
        assert!(fewest * 20 < full, "coarsest cut still has {fewest} of {full} triangles");
        // Some tolerance really does mix levels.
        let mixed = mesh.select([2.2, 0.4, 0.3], 0.004);
        let levels: std::collections::BTreeSet<u32> = mixed.iter().map(|&c| mesh.clusters[c as usize].level).collect();
        assert!(levels.len() >= 2, "levels {levels:?}");
    }

    #[test]
    fn the_reported_error_bounds_the_real_one() {
        let (pos, idx) = torus(96, 48);
        let mesh = ClusterMesh::build(&pos, &idx, ClusterLimits::default());
        let eye = [6.0, 0.0, 0.0];
        for tolerance in [0.001, 0.004] {
            let cut = mesh.select(eye, tolerance);
            assert!(mesh.triangle_count(&cut) < idx.len() / 3);
            let reported = cut.iter().map(|&c| mesh.clusters[c as usize].error).fold(0.0, f32::max);
            let tris: Vec<[V3; 3]> = cut.iter().flat_map(|&c| mesh.clusters[c as usize].triangles.iter().map(|t| t.map(|v| mesh.positions[v as usize]))).collect();
            let mut worst = 0.0f32;
            for p in mesh.positions.iter().step_by(7) {
                let d = tris.iter().map(|t| point_triangle_distance(*p, t[0], t[1], t[2])).fold(f32::MAX, f32::min);
                worst = worst.max(d);
            }
            assert!(worst <= reported * 3.0 + 1e-5, "tolerance {tolerance}: real {worst}, reported {reported}");
            // And the tolerance was honoured at the eye.
            assert!(reported / 4.5 <= tolerance * 1.5, "reported {reported} for tolerance {tolerance}");
        }
    }

    #[test]
    fn an_open_sheet_keeps_its_outline() {
        // A flat square: everything inside can go, the border must not move.
        let n = 40u32;
        let mut pos = Vec::new();
        for y in 0..=n {
            for x in 0..=n {
                pos.push([x as f32 / n as f32, 0.0, y as f32 / n as f32]);
            }
        }
        let mut idx = Vec::new();
        for y in 0..n {
            for x in 0..n {
                let a = y * (n + 1) + x;
                idx.extend_from_slice(&[a, a + n + 1, a + 1, a + 1, a + n + 1, a + n + 2]);
            }
        }
        let mesh = ClusterMesh::build(&pos, &idx, ClusterLimits::default());
        let cut = mesh.select([0.5, 3.0, 0.5], 1e9);
        assert!(mesh.triangle_count(&cut) * 8 < idx.len() / 3, "{} triangles left", mesh.triangle_count(&cut));
        let area: f32 = cut
            .iter()
            .flat_map(|&c| mesh.clusters[c as usize].triangles.iter())
            .map(|t| length(cross(sub(mesh.positions[t[1] as usize], mesh.positions[t[0] as usize]), sub(mesh.positions[t[2] as usize], mesh.positions[t[0] as usize]))) * 0.5)
            .sum();
        assert!((area - 1.0).abs() < 1e-3, "area {area}, {} triangles", mesh.triangle_count(&cut));
    }
}
