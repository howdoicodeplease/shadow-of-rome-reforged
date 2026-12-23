//! Natural ground without hard joins (F1 "Texture edges", with the texture
//! pack's edge repair).
//!
//! The game lays its forest ground from quads that each carry a texture of
//! their own, turned, mirrored or scaled as the artist liked, and from
//! textures that do not quite tile. Where two of them meet, stones and
//! leaves are cut along a straight line. Two things hide that, and neither
//! changes the ground's shape, light or textures:
//!
//! - *Tile borders* ([`Ground::u`], [`Ground::v`]): close to the border of a
//!   texture repeat the shaders look the ground up half a repeat further on,
//!   where the texture has no border. Which of the two shows is decided per
//!   pixel by which is higher (brighter), so the change runs round stones.
//! - *Joins between patches* ([`build`]): the ground of one side is carried
//!   on over the other for [`WIDTH`] units as an extra see-through layer (an
//!   *overlay*) that thins out the same way, stone by stone.
//!
//! - *Tree trunks* ([`trunks`]): bark stops in a ring above the roots, which
//!   have a picture of their own; it is carried on down over them likewise.
//!
//! Only textures in [`GROUNDS`] take part: walls, wood, paving and anything
//! made by hand to meet in a line keep doing so.

use std::collections::HashMap;
use std::sync::Arc;

use crate::items::{MeshKey, StageMesh, StageVertex};
use crate::reference::stage_strip;

/// What a texture of [`GROUNDS`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ground,
    /// A trunk's, grain along u; it fills v = 0 to 0.5.
    Bark,
    /// The foot of a trunk, that bark grows down over.
    Root,
}

/// A natural ground texture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    pub kind: Kind,
    /// Content id of the game's texture.
    pub id: u64,
    /// Where two meet, the higher one grows over the other.
    pub rank: u8,
    /// It repeats along u / v (else it changes from one ground into another
    /// that way, so half a repeat further on is something else).
    pub u: bool,
    pub v: bool,
    /// Mean and spread of its brightness (0..255) at 128 texels a repeat:
    /// brightness stands in for height.
    pub mean: f32,
    pub spread: f32,
    /// The dark parts are the high ones: thick leaves with pale rock
    /// between them.
    pub dark: bool,
}

const fn g(id: u64, rank: u8, u: bool, v: bool, mean: f32, spread: f32) -> Ground {
    Ground { kind: Kind::Ground, id, rank, u, v, mean, spread, dark: false }
}

const fn tree(kind: Kind, id: u64, mean: f32, spread: f32) -> Ground {
    Ground { kind, ..g(id, 0, false, false, mean, spread) }
}

const fn leaves(g: Ground) -> Ground {
    Ground { dark: true, ..g }
}

/// The ground of the forest levels (areas 0x50 to 0x56).
pub const GROUNDS: &[Ground] = &[
    // Soil with a mossy edge along v = 0.
    g(0xf895bb60953f43e0, 0, true, false, 84.0, 28.0),
    g(0x6b32884e9dd90082, 0, true, false, 118.0, 31.8),
    g(0x4ee7fbd42f47b213, 0, true, false, 67.0, 22.7),
    // Pebbles thinning out into soil along v.
    g(0x9e0a139636a69b65, 1, true, false, 92.0, 32.8),
    // Soil, leaves, dry grass.
    g(0x70fc1fd48941af5a, 2, true, true, 96.0, 17.8),
    g(0xb58dd041efcbf77e, 2, true, true, 82.0, 24.4),
    g(0x4de08cdcd7dae8cf, 2, true, true, 46.0, 18.4),
    g(0xa3e9c732fac6675b, 2, true, true, 58.0, 22.9),
    g(0x257c8a0f9ce6f0ef, 2, true, true, 64.0, 10.5),
    g(0x337cb14a65d7fbf7, 3, true, true, 74.0, 14.5),
    g(0x610dd5b3333fa2aa, 1, true, false, 62.0, 16.5),
    // Pebbles.
    g(0x0ffedaeda9a974df, 4, true, true, 91.0, 39.5),
    // Moss: in patches, then thick.
    g(0xebc9dd9d7f1b5248, 5, true, true, 67.0, 23.7),
    g(0x275e5f33cf2f8158, 5, true, true, 68.0, 24.2),
    leaves(g(0x5906fec4ddc65bc1, 6, true, true, 66.0, 30.4)),
    leaves(g(0x46589b0f558480f2, 6, true, true, 67.0, 31.8)),
    // Trees: the same bark twice (with other see-through parts), and roots.
    tree(Kind::Bark, 0x07dd75d984add620, 116.5, 35.6),
    tree(Kind::Bark, 0x07d77ae3afaec779, 116.0, 35.6),
    tree(Kind::Root, 0xea6e786e4312c29d, 0.0, 1.0),
];

/// `flags.x` bits of `stage.wgsl` (and `seam.x` of the ray tracing
/// prepasses): the texture's borders along u / v are hidden, and the draw is
/// an overlay whose vertices carry how much of it shows.
pub const HIDE_U: u32 = 1 << 7;
pub const HIDE_V: u32 = 1 << 8;
pub const OVERLAY: u32 = 1 << 9;
/// [`Ground::dark`].
pub const DARK: u32 = 1 << 10;

/// The row of [`GROUNDS`] of a texture.
pub fn ground(id: u64) -> Option<u8> {
    GROUNDS.iter().position(|g| g.id == id).map(|i| i as u8)
}

impl Ground {
    pub fn flags(&self) -> u32 {
        self.u as u32 * HIDE_U | self.v as u32 * HIDE_V | self.dark as u32 * DARK
    }

    /// `seam.x` for the ray tracing prepasses: the same bits, counted from 1.
    pub fn seam(&self, overlay: bool) -> f32 {
        ((self.flags() | if overlay { OVERLAY } else { 0 }) / HIDE_U) as f32
    }

    /// `flags.x` for `stage.wgsl`: the borders to hide, the mean in bits
    /// 16..24 and the spread (half steps) in 24..32.
    pub fn packed(&self) -> u32 {
        self.flags() | (self.mean as u32) << 16 | ((self.spread * 2.0) as u32) << 24
    }
}

/// How far (world units, about 1 cm) one patch grows over the next.
pub const WIDTH: f32 = 40.0;
/// Overlays are cut into squares this wide, so that how much shows follows
/// the join.
const SQUARE: f32 = 20.0;
/// The map of what lies on top.
const CELL: f32 = 4.0;
/// Largest map side; a wider level gets coarser cells.
const MAX_SIDE: f32 = 3000.0;
/// Ground further apart than this up or down does not meet.
const STEP: f32 = 14.0;
/// Ground no steeper than this (y of the normal).
const FLAT: f32 = 0.6;
/// Texture coordinates of the two sides of an edge that count as the same.
/// The game's quads stop a hundredth or two short of a whole repeat.
const SAME_UV: f32 = 0.06;
/// The most an overlay's vertex can say it shows; 1 = all of it.
pub const MOST: f32 = 1.26;
/// Added to it, so that nothing of a join shines through.
const SURE: f32 = 0.08;

/// Overlay meshes' keys: no guest address or other native key is like it.
const KEY_ADDR: u32 = 0xf031_0000;
const KEY_GEN: u32 = 0xf031_f031;

/// The key of the `n`th overlay made.
pub fn key(n: u32) -> MeshKey {
    MeshKey { addr: KEY_ADDR | (n & 0xffff), generation: KEY_GEN ^ (n >> 16) }
}

pub fn is_overlay(k: MeshKey) -> bool {
    k.addr & 0xffff_0000 == KEY_ADDR && (k.generation ^ KEY_GEN) < 0x1_0000
}

/// How much of an overlay shows at a vertex, kept in the spare bits of `f`.
fn put_weight(f: u8, w: f32) -> u8 {
    f & 3 | ((w.clamp(0.0, MOST) / MOST * 63.0).round() as u8) << 2
}

/// A vertex's [`put_weight`] as the ray tracing prepasses' colour alpha.
pub fn weight_alpha(f: u8) -> u8 {
    ((f >> 2) as u32 * 255 / 63) as u8
}

/// A level part and which of its groups are ground ([`ground`]).
#[derive(Clone)]
pub struct Part {
    pub mesh: Arc<StageMesh>,
    pub grounds: Vec<Option<u8>>,
}

/// What grows over a part: one group per ground, lowest first.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Overlay {
    pub part: usize,
    pub mesh: StageMesh,
    pub grounds: Vec<u8>,
}

type V3 = [f32; 3];
type V2 = [f32; 2];

struct Tri {
    part: u32,
    ground: u8,
    /// Closing vertex's `f`.
    f: u8,
    p: [V3; 3],
    uv: [V2; 3],
    rgb: [V3; 3],
    /// uv = at + ux * x + uz * z.
    ux: V2,
    uz: V2,
    at: V2,
    /// Height likewise.
    y: V3,
}

impl Tri {
    fn uv_at(&self, x: f32, z: f32) -> V2 {
        [0, 1].map(|k| self.at[k] + self.ux[k] * x + self.uz[k] * z)
    }

    fn y_at(&self, x: f32, z: f32) -> f32 {
        self.y[0] + self.y[1] * x + self.y[2] * z
    }
}

/// Slopes and offset of the plane through three values over (x, z).
fn plane(p: &[V3; 3], v: [f32; 3]) -> Option<V3> {
    let (ax, az) = ((p[1][0] - p[0][0]) as f64, (p[1][2] - p[0][2]) as f64);
    let (bx, bz) = ((p[2][0] - p[0][0]) as f64, (p[2][2] - p[0][2]) as f64);
    let d = ax * bz - bx * az;
    if d.abs() < 1e-3 {
        return None;
    }
    let (va, vb) = ((v[1] - v[0]) as f64, (v[2] - v[0]) as f64);
    let sx = (va * bz - vb * az) / d;
    let sz = (ax * vb - bx * va) / d;
    Some([(v[0] as f64 - sx * p[0][0] as f64 - sz * p[0][2] as f64) as f32, sx as f32, sz as f32])
}

fn triangles(parts: &[Part]) -> Vec<Tri> {
    let mut out = Vec::new();
    for (n, part) in parts.iter().enumerate() {
        for (grp, i) in stage_strip(&part.mesh) {
            let Some(&Some(ground)) = part.grounds.get(grp as usize) else { continue };
            if GROUNDS[ground as usize].kind != Kind::Ground {
                continue;
            }
            let v: [&StageVertex; 3] = [2, 1, 0].map(|k| &part.mesh.vertices[i as usize - k]);
            let p = v.map(|v| v.pos);
            if p.iter().flatten().any(|c| !c.is_finite()) {
                continue;
            }
            let e = |k: usize| [0, 1, 2].map(|j| p[k][j] - p[0][j]);
            let (a, b) = (e(1), e(2));
            let ny = a[2] * b[0] - a[0] * b[2];
            let nx = a[1] * b[2] - a[2] * b[1];
            let nz = a[0] * b[1] - a[1] * b[0];
            let l = (nx * nx + ny * ny + nz * nz).sqrt();
            if l < 1.0 || ny.abs() < FLAT * l {
                continue;
            }
            let uv = v.map(|v| [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0]);
            let (Some(pu), Some(pv), Some(y)) = (plane(&p, uv.map(|c| c[0])), plane(&p, uv.map(|c| c[1])), plane(&p, p.map(|c| c[1]))) else { continue };
            out.push(Tri {
                part: n as u32,
                ground,
                f: v[2].rgbf[3] & 1,
                p,
                uv,
                rgb: v.map(|v| [v.rgbf[0] as f32, v.rgbf[1] as f32, v.rgbf[2] as f32]),
                ux: [pu[1], pv[1]],
                uz: [pu[2], pv[2]],
                at: [pu[0], pv[0]],
                y,
            });
        }
    }
    out
}

fn find(up: &mut [u32], mut i: u32) -> u32 {
    while up[i as usize] != i {
        up[i as usize] = up[up[i as usize] as usize];
        i = up[i as usize];
    }
    i
}

/// Whether the texture runs on from one triangle to the next over an edge.
fn runs_on(g: &Ground, a: &Tri, ea: [usize; 2], b: &Tri, eb: [usize; 2]) -> bool {
    for (&i, &j) in ea.iter().zip(&eb) {
        for (k, wraps) in [g.u, g.v].into_iter().enumerate() {
            let d = a.uv[i][k] - b.uv[j][k];
            if (if wraps { d - d.round() } else { d }).abs() > SAME_UV {
                return false;
            }
        }
    }
    let s = |t: &Tri| [t.ux[0], t.ux[1], t.uz[0], t.uz[1]];
    let (sa, sb) = (s(a), s(b));
    let most = sa.iter().chain(&sb).fold(0.0f32, |m, v| m.max(v.abs()));
    sa.iter().zip(&sb).all(|(x, y)| (x - y).abs() < 0.5 * most)
}

/// Which patch each triangle is in: ground of one texture that runs on.
/// Patches come lowest first, in an order that does not depend on how much
/// of the level is there.
fn patches(tris: &[Tri]) -> Vec<u32> {
    let mut up: Vec<u32> = (0..tris.len() as u32).collect();
    let q = |p: &V3| p.map(|c| c.round() as i32);
    let mut edges: HashMap<([i32; 3], [i32; 3]), Vec<(u32, [usize; 2])>> = HashMap::new();
    for (n, t) in tris.iter().enumerate() {
        for k in 0..3 {
            let (mut i, mut j) = (k, (k + 1) % 3);
            if q(&t.p[i]) > q(&t.p[j]) {
                (i, j) = (j, i);
            }
            let at = edges.entry((q(&t.p[i]), q(&t.p[j]))).or_default();
            for &(o, e) in at.iter() {
                let b = &tris[o as usize];
                if b.ground == t.ground && runs_on(&GROUNDS[t.ground as usize], t, [i, j], b, e) {
                    let (x, y) = (find(&mut up, n as u32), find(&mut up, o));
                    up[x as usize] = y;
                }
            }
            at.push((n as u32, [i, j]));
        }
    }
    let mut first: HashMap<u32, (u8, u8, [i32; 3])> = HashMap::new();
    for (n, t) in tris.iter().enumerate() {
        let r = find(&mut up, n as u32);
        let c = t.p.iter().map(q).min().expect("three");
        let e = first.entry(r).or_insert((GROUNDS[t.ground as usize].rank, t.ground, c));
        e.2 = e.2.min(c);
    }
    let mut order: Vec<_> = first.into_iter().map(|(r, k)| (k, r)).collect();
    order.sort_unstable();
    let rank: HashMap<u32, u32> = order.iter().enumerate().map(|(i, &(_, r))| (r, i as u32)).collect();
    (0..tris.len() as u32).map(|n| rank[&find(&mut up, n)]).collect()
}

const NONE: u32 = u32::MAX;

/// A place where a patch ends: what is on top next to it is something else.
#[derive(Clone, Copy)]
struct End {
    x: f32,
    z: f32,
    y: f32,
    tri: u32,
    patch: u32,
}

/// What grows over each part.
pub fn build(parts: &[Part]) -> Vec<Overlay> {
    let mut all = grounds(parts);
    for (part, ground, v) in trunks(parts) {
        let at = all.iter().position(|o| o.part >= part).unwrap_or(all.len());
        if all.get(at).is_none_or(|o| o.part != part) {
            all.insert(at, Overlay { part, ..Default::default() });
        }
        all[at].grounds.push(ground);
        all[at].mesh.groups.push(v.len() as u32);
        all[at].mesh.vertices.extend(v);
    }
    all
}

/// How far bark reaches down over the roots, at most.
const BARK_REACH: f32 = 60.0;

fn sub(a: V3, b: V3) -> V3 {
    [0, 1, 2].map(|k| a[k] - b[k])
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `a` made one long; None if it is next to nothing.
fn unit(a: V3) -> Option<V3> {
    let l = dot(a, a).sqrt();
    (l > 1e-3).then(|| a.map(|c| c / l))
}

/// A triangle of a tree.
struct Wood {
    part: usize,
    ground: u8,
    f: u8,
    p: [V3; 3],
    uv: [V2; 3],
    rgb: [[u8; 3]; 3],
    n: V3,
}

/// The edge where a trunk's bark ends, and how the bark runs on past it.
#[derive(Clone, Copy)]
struct Ring {
    ground: u8,
    at: V3,
    along: V3,
    len: f32,
    /// Away from the trunk, in the plane of the roots' triangle.
    down: V3,
    uv: [V2; 2],
    /// Texture coordinates per unit down.
    per: V2,
    reach: f32,
}

/// Bark carried on over the roots: the part it lies on, which bark, and the
/// triangles.
fn trunks(parts: &[Part]) -> Vec<(usize, u8, Vec<StageVertex>)> {
    let mut wood: Vec<Wood> = Vec::new();
    for (n, part) in parts.iter().enumerate() {
        for (grp, i) in stage_strip(&part.mesh) {
            let Some(&Some(ground)) = part.grounds.get(grp as usize) else { continue };
            if GROUNDS[ground as usize].kind == Kind::Ground {
                continue;
            }
            let v: [&StageVertex; 3] = [2, 1, 0].map(|k| &part.mesh.vertices[i as usize - k]);
            let p = v.map(|v| v.pos);
            if p.iter().flatten().any(|c| !c.is_finite()) {
                continue;
            }
            let Some(n1) = unit(cross(sub(p[1], p[0]), sub(p[2], p[0]))) else { continue };
            let uv = v.map(|v| v.uv.map(|c| c as f32 / 4096.0));
            wood.push(Wood { part: n, ground, f: v[2].rgbf[3] & 1, p, uv, rgb: v.map(|v| [v.rgbf[0], v.rgbf[1], v.rgbf[2]]), n: n1 });
        }
    }
    let q = |p: &V3| p.map(|c| c.round() as i32);
    let edge = |t: &Wood, k: usize| {
        let (a, b) = (q(&t.p[k]), q(&t.p[(k + 1) % 3]));
        (a.min(b), a.max(b))
    };
    let is = |t: &Wood, k: Kind| GROUNDS[t.ground as usize].kind == k;
    let (mut bark, mut root) = (HashMap::new(), HashMap::<_, Vec<usize>>::new());
    for (n, t) in wood.iter().enumerate() {
        for k in 0..3 {
            if is(t, Kind::Bark) {
                bark.entry(edge(t, k)).or_insert((n, k));
            } else {
                root.entry(edge(t, k)).or_default().push(n);
            }
        }
    }
    // The roots' triangles along the bark's end.
    let mut rings: HashMap<usize, Ring> = HashMap::new();
    for (n, t) in wood.iter().enumerate().filter(|(_, t)| is(t, Kind::Root)) {
        for k in 0..3 {
            let Some(&(b, j)) = bark.get(&edge(t, k)) else { continue };
            let b = &wood[b];
            let (e0, e1, far) = (j, (j + 1) % 3, (j + 2) % 3);
            let (at, side) = (b.p[e0], sub(b.p[e1], b.p[e0]));
            let Some(along) = unit(side) else { continue };
            // Straight away from the edge, to a triangle's third corner.
            let off = |c: V3| {
                let d = sub(c, at);
                let s = dot(d, along);
                (s, sub(d, along.map(|x| x * s)))
            };
            let ((s, up), (_, dn)) = (off(b.p[far]), off(t.p[(k + 2) % 3]));
            let (Some(_), Some(down)) = (unit(up), unit(dn)) else { continue };
            let (len, h) = (dot(side, along), dot(up, up).sqrt());
            let per = [0, 1].map(|c| (b.uv[e0][c] + (b.uv[e1][c] - b.uv[e0][c]) * s / len - b.uv[far][c]) / h);
            rings.insert(n, Ring { ground: b.ground, at, along, len, down, uv: [b.uv[e0], b.uv[e1]], per, reach: dot(dn, dn).sqrt().min(BARK_REACH) });
        }
    }
    let mut out: Vec<(usize, u8, Vec<StageVertex>)> = Vec::new();
    for (n, t) in wood.iter().enumerate().filter(|(_, t)| is(t, Kind::Root)) {
        // One that only has a corner on the ring goes with the neighbour it
        // makes a flat piece with.
        let ring = rings.get(&n).or_else(|| {
            let beside = (0..3).flat_map(|k| root.get(&edge(t, k)).into_iter().flatten()).filter(|&&o| o != n);
            let flat = |o: &usize| dot(wood[*o].n, t.n).abs();
            beside.filter_map(|o| Some((flat(o), rings.get(o)?))).max_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1)
        });
        let Some(r) = ring else { continue };
        let place = t.p.map(|p| {
            let d = sub(p, r.at);
            (dot(d, r.along) / r.len, dot(d, r.down).max(0.0))
        });
        if place.iter().all(|c| c.1 >= r.reach) {
            continue;
        }
        let v = |i: usize, f: u8| {
            let (s, h) = place[i];
            let s = s.clamp(0.0, 1.0);
            // The bark repeats along u.
            let uv = [0, 1].map(|c| r.uv[0][c] + (r.uv[1][c] - r.uv[0][c]) * s + r.per[c] * h);
            let uv = [uv[0] + 1.0, uv[1].clamp(0.0, 0.5)].map(|c| (c * 4096.0).round().clamp(0.0, 65535.0) as u16);
            let shows = (1.0 + SURE) * (1.0 - h / r.reach);
            StageVertex { pos: t.p[i], uv, rgbf: [t.rgb[i][0], t.rgb[i][1], t.rgb[i][2], put_weight(f, shows)] }
        };
        let tri = [v(0, 2), v(1, 2), v(2, t.f)];
        match out.iter_mut().find(|o| (o.0, o.1) == (t.part, r.ground)) {
            Some(o) => o.2.extend(tri),
            None => out.push((t.part, r.ground, tri.to_vec())),
        }
    }
    out
}

/// What grows over each part's ground.
fn grounds(parts: &[Part]) -> Vec<Overlay> {
    let tris = triangles(parts);
    if tris.is_empty() {
        return Vec::new();
    }
    let patch = patches(&tris);

    // The level from above: which triangle is on top.
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in tris.iter().flat_map(|t| &t.p) {
        for (k, c) in [p[0], p[2]].into_iter().enumerate() {
            lo[k] = lo[k].min(c);
            hi[k] = hi[k].max(c);
        }
    }
    let cell = CELL.max((hi[0] - lo[0]).max(hi[1] - lo[1]) / MAX_SIDE);
    let (w, h) = (((hi[0] - lo[0]) / cell) as usize + 1, ((hi[1] - lo[1]) / cell) as usize + 1);
    let mut top = vec![NONE; w * h];
    let mut high = vec![f32::MIN; w * h];
    let centre = |i: usize, k: usize| lo[k] + (i as f32 + 0.5) * cell;
    for (n, t) in tris.iter().enumerate() {
        let range = |k: usize, most: usize| {
            let c = t.p.map(|p| (p[k * 2] - lo[k]) / cell - 0.5);
            let (a, b) = (c[0].min(c[1]).min(c[2]).ceil().max(0.0) as usize, c[0].max(c[1]).max(c[2]).floor());
            a..if b < 0.0 { 0 } else { (b as usize + 1).min(most) }
        };
        for j in range(1, h) {
            for i in range(0, w) {
                let (x, z) = (centre(i, 0), centre(j, 1));
                let y = t.y_at(x, z);
                if y > high[j * w + i] && inside(&t.p, x, z) {
                    (high[j * w + i], top[j * w + i]) = (y, n as u32);
                }
            }
        }
    }

    // Where patches end, in squares of `WIDTH`; `by` says where each
    // square's start.
    let of = |c: u32| if c == NONE { NONE } else { patch[c as usize] };
    let wide = [0, 1].map(|k| ((hi[k] - lo[k]) / WIDTH) as usize + 1);
    let square = |x: f32, z: f32| [(x, 0), (z, 1)].map(|(c, k)| (((c - lo[k]) / WIDTH).max(0.0) as usize).min(wide[k] - 1));
    let mut found: Vec<(usize, End)> = Vec::new();
    for j in 0..h {
        for i in 0..w {
            let c = top[j * w + i];
            if c == NONE {
                continue;
            }
            let near = [(i > 0).then(|| j * w + i - 1), (i + 1 < w).then(|| j * w + i + 1), (j > 0).then(|| (j - 1) * w + i), (j + 1 < h).then(|| (j + 1) * w + i)];
            if near.into_iter().flatten().any(|o| of(top[o]) != of(c)) {
                let (x, z) = (centre(i, 0), centre(j, 1));
                let s = square(x, z);
                found.push((s[1] * wide[0] + s[0], End { x, z, y: high[j * w + i], tri: c, patch: of(c) }));
            }
        }
    }
    found.sort_by_key(|e| e.0);
    let mut by = vec![0u32; wide[0] * wide[1] + 1];
    for (s, _) in &found {
        by[s + 1] += 1;
    }
    for i in 1..by.len() {
        by[i] += by[i - 1];
    }

    let mut out: Vec<HashMap<u32, (u8, Vec<StageVertex>)>> = parts.iter().map(|_| HashMap::new()).collect();
    let mut close: Vec<End> = Vec::new();
    let mut over: Vec<u32> = Vec::new();
    for (n, t) in tris.iter().enumerate() {
        let mine = patch[n];
        let m = |k: usize, f: fn(f32, f32) -> f32| f(f(t.p[0][k], t.p[1][k]), t.p[2][k]);
        let (x0, x1, z0, z1) = (m(0, f32::min), m(0, f32::max), m(2, f32::min), m(2, f32::max));
        // Cut into squares that lie the same for every triangle.
        for j in (z0 / SQUARE).floor() as i32..=(z1 / SQUARE).floor() as i32 {
            for i in (x0 / SQUARE).floor() as i32..=(x1 / SQUARE).floor() as i32 {
                // The ends within reach of the square that belong to what
                // grows over this triangle.
                let (x, z) = (i as f32 * SQUARE, j as f32 * SQUARE);
                let (a, b) = (square(x - WIDTH, z - WIDTH), square(x + SQUARE + WIDTH, z + SQUARE + WIDTH));
                close.clear();
                for sz in a[1]..=b[1] {
                    let row = |sx: usize| by[sz * wide[0] + sx] as usize;
                    close.extend(found[row(a[0])..row(b[0] + 1)].iter().map(|e| e.1).filter(|e| e.patch > mine && (e.x - x).max(x - e.x + SQUARE) < WIDTH + SQUARE && (e.z - z).max(z - e.z + SQUARE) < WIDTH + SQUARE));
                }
                if close.is_empty() {
                    continue;
                }
                let piece = cut(&t.p, [x, z], SQUARE);
                if piece.len() < 3 {
                    continue;
                }
                over.clear();
                over.extend(close.iter().map(|e| e.patch));
                over.sort_unstable();
                over.dedup();
                // The nearest end of `p`: how far it is, and its triangle.
                let nearest = |p: u32, c: V2| {
                    let y = t.y_at(c[0], c[1]);
                    let mut best = (WIDTH * WIDTH, NONE);
                    for e in close.iter().filter(|e| e.patch == p && (e.y - y).abs() < STEP) {
                        let d = (e.x - c[0]).powi(2) + (e.z - c[1]).powi(2);
                        if d < best.0 {
                            best = (d, e.tri);
                        }
                    }
                    (best.0.sqrt(), best.1)
                };
                let k = 1.0 / piece.len() as f32;
                let mid = piece.iter().fold([0.0; 2], |s, (c, _)| [s[0] + c[0] * k, s[1] + c[1] * k]);
                for &p in &over {
                    let near: Vec<(f32, u32)> = piece.iter().map(|&(c, _)| nearest(p, c)).collect();
                    let Some(&(_, any)) = near.iter().find(|e| e.1 != NONE) else { continue };
                    let from = nearest(p, mid).1;
                    let b = &tris[if from == NONE { any } else { from } as usize];
                    let uvs = carry_on(b, piece.iter().map(|&(c, _)| b.uv_at(c[0], c[1])).collect());
                    let group = &mut out[t.part as usize].entry(p).or_insert((b.ground, Vec::new())).1;
                    let vertex = |i: usize, f: u8| {
                        let (c, bary) = piece[i];
                        let mix = |v: [V3; 3], k: usize| (0..3).map(|n| v[n][k] * bary[n]).sum::<f32>();
                        // The game's own corners exactly.
                        let pos = match bary.iter().position(|&b| b == 1.0) {
                            Some(n) => t.p[n],
                            None => [c[0], mix(t.p, 1), c[1]],
                        };
                        let rgb = [0, 1, 2].map(|k| mix(t.rgb, k).round().clamp(0.0, 255.0) as u8);
                        let shows = if near[i].1 == NONE { 0.0 } else { 1.0 - near[i].0 / WIDTH + SURE };
                        StageVertex { pos, uv: uvs[i], rgbf: [rgb[0], rgb[1], rgb[2], put_weight(f, shows)] }
                    };
                    for k in 1..piece.len() - 1 {
                        group.extend([vertex(0, 2), vertex(k, 2), vertex(k + 1, t.f)]);
                    }
                }
            }
        }
    }

    let mut all = Vec::new();
    for (part, groups) in out.into_iter().enumerate() {
        if groups.is_empty() {
            continue;
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_unstable_by_key(|(p, _)| *p);
        let mut o = Overlay { part, ..Default::default() };
        for (_, (ground, v)) in groups {
            // Patches of one texture in a row are one draw.
            if o.grounds.last() == Some(&ground) {
                *o.mesh.groups.last_mut().expect("as many") += v.len() as u32;
            } else {
                o.grounds.push(ground);
                o.mesh.groups.push(v.len() as u32);
            }
            o.mesh.vertices.extend(v);
        }
        all.push(o);
    }
    all
}

/// A piece's texture coordinates as the game keeps them (12 bit fractions,
/// 0 to 16): along v or u that do not repeat they turn back at the border
/// instead of starting over with the other ground.
fn carry_on(b: &Tri, mut uv: Vec<V2>) -> Vec<[u16; 2]> {
    let g = &GROUNDS[b.ground as usize];
    for (k, wraps) in [g.u, g.v].into_iter().enumerate() {
        let tile = ((b.uv[0][k] + b.uv[1][k] + b.uv[2][k]) / 3.0).floor();
        if wraps {
            let least = uv.iter().fold(f32::MAX, |m, c| m.min(c[k])).floor();
            uv.iter_mut().for_each(|c| c[k] -= least);
        } else {
            for c in &mut uv {
                let v = (c[k] - tile).rem_euclid(2.0);
                c[k] = (if v > 1.0 { 2.0 - v } else { v }).clamp(0.01, 0.99);
            }
        }
    }
    uv.into_iter().map(|c| c.map(|v| (v * 4096.0).round().clamp(0.0, 65535.0) as u16)).collect()
}

fn bary(p: &[V3; 3], x: f32, z: f32) -> V3 {
    let (ax, az, bx, bz) = (p[1][0] - p[0][0], p[1][2] - p[0][2], p[2][0] - p[0][0], p[2][2] - p[0][2]);
    let d = ax * bz - bx * az;
    let b = ((x - p[0][0]) * bz - bx * (z - p[0][2])) / d;
    let c = (ax * (z - p[0][2]) - (x - p[0][0]) * az) / d;
    [1.0 - b - c, b, c]
}

fn inside(p: &[V3; 3], x: f32, z: f32) -> bool {
    bary(p, x, z).iter().all(|&b| b >= -1e-5)
}

/// The part of a triangle in a square, seen from above: its corners (x, z)
/// and how they mix the triangle's.
fn cut(p: &[V3; 3], at: V2, size: f32) -> Vec<(V2, V3)> {
    let mut a: Vec<(V2, V3)> = vec![([p[0][0], p[0][2]], [1.0, 0.0, 0.0]), ([p[1][0], p[1][2]], [0.0, 1.0, 0.0]), ([p[2][0], p[2][2]], [0.0, 0.0, 1.0])];
    for (k, sign, line) in [(0, 1.0, at[0]), (0, -1.0, at[0] + size), (1, 1.0, at[1]), (1, -1.0, at[1] + size)] {
        let d = |v: &(V2, V3)| (v.0[k] - line) * sign;
        let mut b = Vec::with_capacity(a.len() + 1);
        for i in 0..a.len() {
            let (v, w) = (a[i], a[(i + 1) % a.len()]);
            let (dv, dw) = (d(&v), d(&w));
            if dv >= 0.0 {
                b.push(v);
            }
            if (dv > 0.0 && dw < 0.0) || (dv < 0.0 && dw > 0.0) {
                let s = dv / (dv - dw);
                let mut c = [0, 1].map(|n| v.0[n] + (w.0[n] - v.0[n]) * s);
                c[k] = line;
                b.push((c, [0, 1, 2].map(|n| v.1[n] + (w.1[n] - v.1[n]) * s)));
            }
        }
        a = b;
        if a.len() < 3 {
            return Vec::new();
        }
    }
    a
}

#[cfg(test)]
mod tests;
