//! Real relief for level geometry: walls and ground rebuilt as finer
//! meshes whose surface follows the textures' height maps, so joints and
//! cracks are real grooves that catch light and cast shadow in every
//! renderer (raster, ray tracing, path tracing).
//!
//! Render side only: collisions and the game's own data stay as they are.
//! The relief only ever goes *into* the surface (the tops of the stones
//! stay on the game's plane), so nothing sinks into a floor or pokes
//! through a wall, and decals and footprints still lie on top.
//!
//! How a level part is rebuilt ([`Topology::new`], then [`Topology::chunk`]
//! per piece and level of detail):
//!
//! 1. Its strip becomes triangles with a facing (the back-face bit, which
//!    the levels store on every vertex). Corners at the same place are
//!    welded, and a triangle whose side has another triangle's corner on it
//!    is cut there, so neighbours share whole sides.
//! 2. Every side is classed once: shared by two triangles that both carry
//!    relief ([`Side::Shared`]), or not ([`Side::Fixed`]: an open edge, the
//!    border to another part, to a prop or a see-through layer). A fixed
//!    side does not move, so nothing opens up beside it.
//! 3. Sides are cut while they are too long for the relief below them. The
//!    choice is a function of the side alone, so the triangles on both
//!    sides agree without knowing each other: no gaps by construction.
//!    Inside a triangle the longest line is halved until all follow the
//!    relief ([`Topology::refine`]).
//! 4. A point inside a face sinks along the face's normal. A point on a
//!    shared side sinks so that it lies on *both* sunken faces (a mitre):
//!    a joint runs round a corner instead of tearing it open.
//!
//! 5. Where something else (another part, a frame, a ceiling) ends on a
//!    face or goes through it, the face stays up beside it
//!    ([`Topology::cap`]): sunken, it would leave a slit to see through.
//!
//!    An outer corner only gets chipped a little ([`CHIP`]): sunken all the
//!    way, posts and door frames would look molten.
//!
//! Pieces of different detail next to each other can differ by the coarser
//! one's tolerance; a short skirt behind their borders closes that.

use std::collections::HashMap;
use std::sync::Arc;

use crate::items::{MeshKey, StageMesh, StageVertex};
use crate::reference::stage_strip;

pub type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
fn lerp3(a: V3, b: V3, t: f32) -> V3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Areas whose walls and ground get relief (the game's area numbers): where
/// the story plays, each looked at all round. The rest are not checked.
pub const AREAS: &[u16] = &[
    0x10, 0x11, 0x12, 0x14, 0x15, 0x16, 0x20, 0x23, 0x24, 0x31, 0x40, 0x43,
    0x45, 0x50, 0x51, 0x53, 0x56, 0x61, 0x62, 0x70, 0x71, 0x77, 0x81, 0x8b,
    0x8c, 0x90, 0x93, 0xa0, 0xa2, 0xa4, 0xb5, 0xb7, 0xc0, 0xc1, 0xc2, 0xc5,
    0xc9, 0xcf, 0xe9, 0x107, 0x108, 0x111, 0x117, 0x118,
];

/// How deep walls go, as a share of the full depth, unless their texture is
/// one of [`ROUGH`]. Plaster, planks and carved marble are nearly smooth, and
/// their pictures hold painted mouldings, windows and stains: at the full
/// depth a skirting turns to rubble, a moulding gets teeth, and in a low sun
/// every stain is a dent. Only clear grooves go in, and those not far.
const FINISHED: f32 = 0.3;

/// Longest side of a face without relief in one piece, in [`Options::chunk`]s.
const FLAT_PIECES: f32 = 32.0;

/// A flat patch as large as a square of this side is the sea, not ground:
/// the widest ground (the burning street) comes to 18,000, the smallest sea
/// to 30,000. Dented, it would be frozen waves in fifty thousand pieces.
const SEA: f32 = 22_000.0;

/// Textures (by content id, in order) of rough stone, brick and rock, picked
/// by eye from every area of the story: these go to the full depth on walls.
/// All of the City Arena's and the cells' are here but the pale wall behind
/// the gates, whose wide stains look like dents. Walls with joints lighter
/// than their stones do not belong here: to a height map made from the
/// picture the stones are the holes.
const ROUGH: &[u64] = &[
    0x00410e1400082faf, 0x01465583479ccf7e, 0x0a2973902dca2f87, 0x0b61f5820fca38a6, 0x117c0f13d1a78347,
    0x130257787ac90365, 0x139816083baacd76, 0x1b210a3ed9d3f968, 0x1c58673f630c4097, 0x1c80c65852055753,
    0x1d0ad60492450944, 0x1d527069f5d9f5ed, 0x1e86382c225d433f, 0x20bf7bff79674394, 0x225a7ad9a0011cbf,
    0x22712f94461b3e0f, 0x231fb5d9f5db89cc, 0x28c0c39ad22fc7b7, 0x2937f0229de2780e, 0x2fad7ab2d67beb45,
    0x373288583a5f86f1, 0x3c17dc6d1ec85694, 0x3f908698214a586b, 0x42174f7993a5df96, 0x4611743d088a913c,
    0x463da506e59c0273, 0x474f421c5c8358b4, 0x4b9e3b7eea21a241, 0x4bc0b53271cec5fe, 0x4dfaddd0e1690c7b,
    0x563201b7be162ef1, 0x56979717eafde246, 0x5915a5d9f9af36e3, 0x595f52cd4e51427f, 0x5bc37d43fde4de7f,
    0x5fcfdd074c44b43d, 0x600623a8967b9099, 0x64a58e791ce85738, 0x71de71c5a221cf1a, 0x7fb722d66eefe7fb,
    0x80198c1e7fad1163, 0x885d1c22b80cd0b2, 0x898e65bf628698f8, 0x8b150522be9d7336, 0x9088f134c9876d94,
    0x9e8b8c3dcf663f3d, 0x9f26c1ded780aa91, 0xa6a311aa4952a996, 0xa855703fa1c29d4d, 0xa908e3ae4135d979,
    0xac75e543d0f3b6bb, 0xb17bd707f2e4b6e5, 0xb2e34406113119ed, 0xb7e5797b68768134, 0xb81e32d3be223925,
    0xb83af41d78c29d58, 0xbee8222602274bce, 0xc72ec5ec121d33d6, 0xc90a808aabc64b2e, 0xca492aa4faa17959,
    0xcbb2399f055a849c, 0xcc26c73e04879236, 0xce17223d9814c210, 0xcefd3deb0a950f22, 0xcf9b7caec9ac7748,
    0xd069e3ad335c9061, 0xd4cc071a500414a6, 0xd5e109d05596a6b5, 0xd8880983dc4ad216, 0xda6aac3ff372c78d,
    0xda6daba206c393d8, 0xe2e96b4f6e728815, 0xe36b56e99a02d4e6, 0xe922d00fc9de5f8b, 0xe9c7719e07294ae4,
    0xec3e1b0c1d50e095, 0xefb0a94b0337ac47, 0xf81cefdeb35634c4, 0xf9885fe8296d36ee, 0xfa82318a0a8d39a2,
];

/// Side of a [`Relief`] in texels, at most: about one per world unit on
/// the usual 200 unit repeat. Finer detail stays in the normal maps.
pub const RELIEF_SIZE: u32 = 256;

/// How deep a texture goes at each texel: 0 on the surface, 1 at the full
/// depth.
#[derive(Debug, Clone, PartialEq)]
pub struct Relief {
    w: usize,
    h: usize,
    depth: Vec<f32>,
    /// The same for ground, whose dents count wherever they are.
    ground: Vec<f32>,
    /// Only clear grooves (joints, the edges of panels), for finished walls.
    grooves: Vec<f32>,
    slopes: f32,
    /// Soil, pebbles or moss of a forest: their patches meet in hard joins
    /// that are drawn over at the level's own height ([`crate::seams`]), so
    /// a part that has any stays as it is.
    loose: bool,
}

fn blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    if r == 0 {
        return src.to_vec();
    }
    let n = (2 * r + 1) as f32;
    let mut tmp = vec![0.0; src.len()];
    let mut out = vec![0.0; src.len()];
    let pass = |get: &dyn Fn(usize) -> f32, len: usize, put: &mut dyn FnMut(usize, f32)| {
        let at = |i: isize| get(i.rem_euclid(len as isize) as usize);
        let mut s: f32 = (-(r as isize)..=r as isize).map(at).sum();
        for i in 0..len {
            put(i, s / n);
            s += at(i as isize + r as isize + 1) - at(i as isize - r as isize);
        }
    };
    for y in 0..h {
        pass(&|x| src[y * w + x], w, &mut |x, v| tmp[y * w + x] = v);
    }
    for x in 0..w {
        pass(&|y| tmp[y * w + x], h, &mut |y, v| out[y * w + x] = v);
    }
    out
}

/// Largest (`max`) or smallest value within `r` texels, wrapping.
fn morph(src: &[f32], w: usize, h: usize, r: usize, max: bool) -> Vec<f32> {
    let pick = |a: f32, b: f32| if max { a.max(b) } else { a.min(b) };
    let mut tmp = vec![0.0; src.len()];
    let mut out = vec![0.0; src.len()];
    for y in 0..h {
        for x in 0..w {
            tmp[y * w + x] = (0..=2 * r).map(|k| src[y * w + (x + w * (1 + r / w) + k - r) % w]).reduce(pick).unwrap_or(0.0);
        }
    }
    for x in 0..w {
        for y in 0..h {
            out[y * w + x] = (0..=2 * r).map(|k| tmp[(y + h * (1 + r / h) + k - r) % h * w + x]).reduce(pick).unwrap_or(0.0);
        }
    }
    out
}

impl Relief {
    /// From a height map (0 deepest .. 255 top).
    ///
    /// The maps are worked out from pictures, where dark reads as deep. So
    /// only what is *narrow* and lower than its surroundings on both sides
    /// counts fully (joints, cracks, gaps between planks: the map's closing
    /// minus the map); a dark brick, a stain or a painted shadow is broad
    /// and stays on the surface. A little of the medium-sized unevenness is
    /// kept so that stones are not dead flat.
    pub fn from_height(w: u32, h: u32, height: &[u8]) -> Relief {
        let (sw, sh) = (w as usize, h as usize);
        assert_eq!(height.len(), sw * sh, "texel count");
        let k = (w.max(h).div_ceil(RELIEF_SIZE) as usize).max(1);
        let (w, h) = ((sw / k).max(1), (sh / k).max(1));
        let mut a = vec![0.0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let mut s = 0u32;
                for dy in 0..k {
                    for dx in 0..k {
                        s += height[(y * k + dy).min(sh - 1) * sw + (x * k + dx).min(sw - 1)] as u32;
                    }
                }
                a[y * w + x] = s as f32 / (255 * k * k) as f32;
            }
        }
        let a = blur(&a, w, h, (w.min(h) / 256).max(1));
        // Half the width of the widest joint: about 5 of 256 texels.
        let r = (w.min(h) / 48).max(1);
        let closed = morph(&morph(&a, w, h, r, true), w, h, r, false);
        let broad = blur(&a, w, h, (w.min(h) / 12).max(2));
        let fine = blur(&a, w, h, (w.min(h) / 85).max(1));
        let d: Vec<f32> = (0..w * h).map(|i| (closed[i] - a[i]) * 1.0 + (broad[i] - fine[i]) * 0.6).collect();
        // The surface is where the higher parts are (a fifth of the texels
        // or more), full depth what only the deepest few percent reach; a
        // nearly even texture stays nearly even.
        let mut s = d.clone();
        s.sort_by(f32::total_cmp);
        let at = |q: f32| s[((s.len() - 1) as f32 * q) as usize];
        let lo = at(0.2);
        let span = (at(0.97) - lo).max(0.16);
        let depth = d.iter().map(|&v| ((v - lo) / span).clamp(0.0, 1.0)).map(|t| t * (1.0 + 0.5 * t * (1.0 - t))).collect::<Vec<_>>();
        // Plaster and dressed stone are smooth where the picture is, and
        // their stains and shading stay on the surface; broken stone and
        // brickwork, busy all over, go as deep as they can. One texture
        // often holds both, so this is judged around each texel.
        let near = blur(&a, w, h, (w.min(h) / 85).max(1));
        let busy: Vec<f32> = a.iter().zip(&near).map(|(a, n)| (a - n).abs()).collect();
        let busy = blur(&busy, w, h, (w.min(h) / 25).max(1));
        let ground = blur(&depth, w, h, (w.min(h) / 256).max(1));
        let depth: Vec<f32> = depth.iter().zip(&busy).map(|(d, b)| d * (0.15 + 0.85 * ((b - 0.02) / 0.02).clamp(0.0, 1.0))).collect();
        let depth = blur(&depth, w, h, (w.min(h) / 256).max(1));
        // A stain is a faint dip, a joint a clear one.
        let grooves: Vec<f32> = closed.iter().zip(&a).map(|(c, a)| ((c - a - 0.1) / 0.25).clamp(0.0, 1.0)).collect();
        let grooves = blur(&grooves, w, h, (w.min(h) / 256).max(1));
        Relief { w, h, depth, ground, grooves, slopes: 1.0, loose: false }
    }

    /// How much of the relief's slopes ray tracing gets as normals: less
    /// when the texture has a normal map, which holds a part of them.
    pub fn with_slopes(self, slopes: f32) -> Relief {
        Relief { slopes, ..self }
    }

    /// As deep as this texture goes on walls ([`ROUGH`], [`FINISHED`]).
    pub fn of_texture(mut self, id: u64) -> Relief {
        self.loose = crate::seams::ground(id).is_some();
        if ROUGH.binary_search(&id).is_err() {
            self.depth = self.grooves.iter().map(|g| g * FINISHED).collect();
        }
        self
    }

    /// The one for ground.
    fn on_ground(&self) -> Relief {
        Relief { depth: self.ground.clone(), ..self.clone() }
    }

    /// Change of the depth per unit of u and v, over `step` to each side (at
    /// least a texel).
    fn slope(&self, uv: [f32; 2], step: f32) -> [f32; 2] {
        let (x, y) = (step.max(1.0 / self.w as f32), step.max(1.0 / self.h as f32));
        [
            (self.sample([uv[0] + x, uv[1]]) - self.sample([uv[0] - x, uv[1]])) / (2.0 * x),
            (self.sample([uv[0], uv[1] + y]) - self.sample([uv[0], uv[1] - y])) / (2.0 * y),
        ]
    }

    /// Depth at texture coordinates (repeats 1.0), bilinear.
    pub fn sample(&self, uv: [f32; 2]) -> f32 {
        let x = uv[0].rem_euclid(1.0) * self.w as f32 - 0.5;
        let y = uv[1].rem_euclid(1.0) * self.h as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let at = |i: f32, j: f32| self.depth[(j as isize).rem_euclid(self.h as isize) as usize * self.w + (i as isize).rem_euclid(self.w as isize) as usize];
        let a = at(x0, y0) * (1.0 - fx) + at(x0 + 1.0, y0) * fx;
        let b = at(x0, y0 + 1.0) * (1.0 - fx) + at(x0 + 1.0, y0 + 1.0) * fx;
        a * (1.0 - fy) + b * fy
    }
}

/// How deep and how finely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// Full depth on walls, on ground and overhead, world units.
    pub wall: f32,
    pub ground: f32,
    pub ceiling: f32,
    /// Size of the pieces detail is chosen for.
    pub chunk: f32,
}

impl Default for Options {
    fn default() -> Self {
        // A person is about 170 units tall: dents of up to 16 cm in walls, 4 cm
        // on the ground: the tops stay on the game's floor, so feet do not
        // sink, and a joint is narrower than a foot. Ceilings stay flat: light
        // from the windows grazes them, and every dent became a bright streak.
        let t = tune();
        Options { wall: t[0], ground: t[1], ceiling: t[2], chunk: 420.0 }
    }
}

/// Full depths (wall, ground, ceiling), and the share of the slopes that is
/// shaded where a normal map holds some too; `SOR_RELIEF_TUNE=16,4,0,0.6`.
pub fn tune() -> [f32; 4] {
    static T: std::sync::OnceLock<[f32; 4]> = std::sync::OnceLock::new();
    *T.get_or_init(|| {
        let mut t = [16.0, 4.0, 0.0, 0.6];
        for (t, v) in t.iter_mut().zip(std::env::var("SOR_RELIEF_TUNE").unwrap_or_default().split(',')) {
            *t = v.trim().parse().unwrap_or(*t);
        }
        t
    })
}

/// One level of detail: how far the mesh may stray from the relief, and
/// the shortest and longest side it cuts to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lod {
    pub tolerance: f32,
    pub min_side: f32,
    pub max_side: f32,
    /// Used from this distance on.
    pub from: f32,
}

pub const LODS: [Lod; 4] = [
    Lod { tolerance: 0.8, min_side: 3.0, max_side: 30.0, from: 0.0 },
    Lod { tolerance: 2.0, min_side: 9.0, max_side: 100.0, from: 400.0 },
    Lod { tolerance: 4.0, min_side: 24.0, max_side: 400.0, from: 1200.0 },
    // Across an arena: hardly more than the game's own triangles.
    Lod { tolerance: 12.0, min_side: 80.0, max_side: 1600.0, from: 2600.0 },
];

/// The detail for a piece `dist` away that is drawn at `now`: with some
/// slack before going coarser, so it does not flip back and forth.
pub fn pick_lod(dist: f32, now: Option<usize>) -> usize {
    let at = |d: f32| (0..LODS.len()).rev().find(|&i| d >= LODS[i].from).unwrap_or(0);
    match now {
        Some(n) if at(dist) > n => at(dist / 1.15).max(n),
        _ => at(dist),
    }
}

/// Keys of relief meshes: no guest address or other native key is this
/// high. The generation stays the source mesh's (ray tracing starts over
/// when a frame's first mesh has another generation).
const KEY: u32 = 0xf020_0000;
const KEY_MASK: u32 = 0xfff0_0000;

pub fn key(n: u32, source: MeshKey) -> MeshKey {
    MeshKey { addr: KEY | (n & !KEY_MASK), generation: source.generation }
}

pub fn is_relief(k: MeshKey) -> bool {
    k.addr & KEY_MASK == KEY
}

#[derive(Clone, Copy)]
struct Corner {
    pos: V3,
    uv: [f32; 2],
    rgb: V3,
    id: u32,
}

struct Face {
    c: [Corner; 3],
    n: V3,
    group: u32,
    /// Bits of the closing vertex (`StageVertex::rgbf[3]`) above the strip
    /// and facing bits.
    bits: u8,
    /// Facing bit for the order (0, 1, 2).
    parity: bool,
    /// Full depth here; 0 = no relief.
    amp: f32,
    /// World units per repeat of the texture.
    repeat: f32,
    /// Side k runs from corner k to k + 1.
    side: [u32; 3],
    /// Edges of other faces that end on this one ([`Topology::cap`]).
    ends: Vec<(V3, V3)>,
    /// Outer corners it runs up to, itself or by its neighbours.
    /// And how much each may be chipped.
    rims: Vec<(V3, V3, f32)>,
    /// Sides around it that do not move ([`Side::Fixed`]).
    still: Vec<(V3, V3)>,
}

/// What a level part's neighbours need to know of it.
#[derive(Debug, Clone, Default)]
pub struct Borders {
    /// All its sides (a closed box can stand against a wall too): both ends,
    /// and the normal of the face it belongs to.
    lines: Vec<(V3, V3, V3)>,
    /// Its triangles, turned so that their normals point to the front.
    solid: Vec<[V3; 3]>,
}

impl Borders {
    pub fn new(mesh: &StageMesh) -> Borders {
        let (faces, _) = triangles(mesh);
        Borders { lines: edges(&faces, true), solid: faces.iter().map(Face::turned).collect() }
    }
}

/// Bounds of a level mesh.
pub fn bounds(mesh: &StageMesh) -> (V3, V3) {
    let mut b = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in &mesh.vertices {
        for k in 0..3 {
            b.0[k] = b.0[k].min(v.pos[k]);
            b.1[k] = b.1[k].max(v.pos[k]);
        }
    }
    b
}

/// Whether two boxes are close enough for the parts in them to meet.
pub fn touch(a: &(V3, V3), b: &(V3, V3)) -> bool {
    (0..3).all(|k| a.0[k] <= b.1[k] + REACH && b.0[k] <= a.1[k] + REACH)
}

fn sides_of(faces: &[Face]) -> HashMap<(u32, u32), Vec<(u32, u8)>> {
    let mut by_side: HashMap<(u32, u32), Vec<(u32, u8)>> = HashMap::new();
    for (f, face) in faces.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (face.c[k].id, face.c[(k + 1) % 3].id);
            by_side.entry((a.min(b), a.max(b))).or_default().push((f as u32, k as u8));
        }
    }
    by_side
}

/// Sides where the surface turns away from the room.
fn outer_corners(faces: &[Face], by_side: &HashMap<(u32, u32), Vec<(u32, u8)>>) -> Vec<(V3, V3, f32)> {
    let mut e: Vec<_> = by_side.values().filter(|on| on.len() == 2).map(|on| (on[0], on[1])).collect();
    e.sort_unstable();
    e.into_iter()
        .filter_map(|((f, k), (g, j))| {
            let (f, g) = (&faces[f as usize], &faces[g as usize]);
            let (a, b) = (f.c[k as usize].pos, f.c[(k as usize + 1) % 3].pos);
            let far = g.c[(j as usize + 2) % 3].pos;
            let folded = dot(f.n, g.n) < 0.8;
            // An inner corner with something much flatter, like the ledge at
            // the foot of a wall: a joint running into it would pull the
            // ledge in after it, stretched and ragged.
            if folded && dot(sub(far, a), f.n) >= 0.0 {
                let (low, high) = (f.amp.min(g.amp), f.amp.max(g.amp));
                return (low < high * 0.5).then_some((a, b, low));
            }
            folded.then(|| {
                // The top of a wall or a step: chipped, the sunlit top would
                // show as a bright line to an eye below it.
                let top = f.n[1].max(g.n[1]) > 0.7;
                (a, b, if top { 0.0 } else { CHIP })
            })
        })
        .collect()
}

/// All sides, or only the open ones.
fn edges(faces: &[Face], all: bool) -> Vec<(V3, V3, V3)> {
    let mut e: Vec<_> = sides_of(faces).into_values().filter(|on| all || on.len() == 1).flatten().collect();
    e.sort_unstable();
    e.into_iter()
        .map(|(f, k)| {
            let f = &faces[f as usize];
            (f.c[k as usize].pos, f.c[(k as usize + 1) % 3].pos, f.n)
        })
        .collect()
}

/// A mesh's triangles, welded and cut where another's corner lies on a
/// side; and how many corners there are.
fn triangles(mesh: &StageMesh) -> (Vec<Face>, usize) {
    let mut ids: HashMap<[i64; 3], u32> = HashMap::new();
    let mut weld = |p: V3| {
        let n = ids.len() as u32;
        *ids.entry(p.map(|v| (v as f64 * 32.0).round() as i64)).or_insert(n)
    };
    let mut faces: Vec<Face> = Vec::new();
    for (g, i) in stage_strip(mesh) {
        let vs = [i - 2, i - 1, i].map(|k| &mesh.vertices[k as usize]);
        let c = vs.map(|v| Corner {
            pos: v.pos,
            uv: [v.uv[0] as f32 / 4096.0, v.uv[1] as f32 / 4096.0],
            rgb: [v.rgbf[0] as f32, v.rgbf[1] as f32, v.rgbf[2] as f32],
            id: weld(v.pos),
        });
        if c[0].id == c[1].id || c[1].id == c[2].id || c[0].id == c[2].id {
            continue;
        }
        let m = cross(sub(c[1].pos, c[0].pos), sub(c[2].pos, c[0].pos));
        let l = len(m);
        if l < 1e-4 {
            continue;
        }
        let parity = vs[2].rgbf[3] & 1 != 0;
        let n = mul(m, if parity { 1.0 } else { -1.0 } / l);
        faces.push(Face { c, n, group: g, bits: vs[2].rgbf[3] & !3, parity, amp: 0.0, repeat: 1.0, side: [0; 3], ends: Vec::new(), rims: Vec::new(), still: Vec::new() });
    }
    cut_at_corners(&mut faces);
    (faces, ids.len())
}

/// Distance of `p` from the line `a`-`b`.
fn line_distance(p: V3, (a, b): (V3, V3)) -> f32 {
    let (d, v) = (sub(b, a), sub(p, a));
    let l2 = dot(d, d);
    let t = if l2 > 0.0 { (dot(v, d) / l2).clamp(0.0, 1.0) } else { 0.0 };
    len(sub(v, mul(d, t)))
}

/// A face stays up this far around an edge that ends on it, then goes down
/// this steeply.
const REST: f32 = 4.0;
const FALL: f32 = 1.5;
/// How far around it a face looks for others: more than the deepest relief.
const REACH: f32 = 20.0;
/// The deepest an outer corner is chipped, world units.
const CHIP: f32 = 1.0;

enum Side {
    Fixed,
    /// Two faces: each one's normal, depth, relief ([`Face::map`]) and texture coordinates
    /// at the side's two ends (ends in weld-id order); and the faces.
    Shared([(V3, f32, u32, [[f32; 2]; 2]); 2], [u32; 2]),
}

/// A piece of a level part.
struct Piece {
    /// (face, corners as barycentric coordinates, which sides have another
    /// piece beyond them).
    tris: Vec<(u32, [[f64; 3]; 3], [bool; 3])>,
}

/// A level part taken apart, ready to be rebuilt at any detail.
pub struct Topology {
    faces: Vec<Face>,
    sides: Vec<Side>,
    /// Where each welded corner goes.
    corners: Vec<V3>,
    /// From each welded corner to the back of the relief ([`Built::back`]);
    /// None: a thin sheet, which has none.
    backs: Vec<Option<V3>>,
    relief: Vec<Option<Arc<Relief>>>,
    groups: usize,
    pieces: Vec<Piece>,
    /// Bounds of each piece.
    pub bounds: Vec<(V3, V3)>,
}

/// A rebuilt piece.
#[derive(Debug, Clone, Default)]
pub struct Built {
    pub mesh: StageMesh,
    /// Normals for ray tracing, per vertex: the flat face's, tilted by the
    /// relief's slopes ([`Relief::with_slopes`]).
    pub normals: Vec<V3>,
    /// The flat face's normal per vertex.
    pub flat: Vec<V3>,
    pub triangles: u32,
    /// Triangles behind the relief that keep light out of it: group,
    /// corners, normal. A level's walls have no back, so the light outside
    /// would shine into a dent over the wall's top. Only for ray tracing.
    pub back: Vec<(u32, [StageVertex; 3], V3)>,
}

impl Built {
    /// The mesh for ray tracing (with the back), and its two normals.
    pub fn traced(&self) -> (StageMesh, Vec<V3>, Vec<V3>) {
        let mut m = StageMesh { vertices: Vec::with_capacity(self.mesh.vertices.len() + self.back.len() * 3), groups: Vec::new() };
        let (mut normals, mut flat) = (Vec::new(), Vec::new());
        let mut at = 0;
        for (g, &n) in self.mesh.groups.iter().enumerate() {
            let (start, to) = (m.vertices.len(), at + n as usize);
            m.vertices.extend_from_slice(&self.mesh.vertices[at..to]);
            normals.extend_from_slice(&self.normals[at..to]);
            flat.extend_from_slice(&self.flat[at..to]);
            at = to;
            for (_, t, n) in self.back.iter().filter(|b| b.0 == g as u32) {
                // Not for the picture (`rt::game::prepare_relief`).
                for (i, v) in t.iter().enumerate() {
                    let mut v = *v;
                    v.rgbf[3] = v.rgbf[3] & !3 | if i < 2 { 2 } else { 0 };
                    m.vertices.push(v);
                    normals.push([0.0; 3]);
                    flat.push(*n);
                }
            }
            m.groups.push((m.vertices.len() - start) as u32);
        }
        (m, normals, flat)
    }
}

/// The point nearest the start that lies on every sunken plane (`n . x =
/// -d` for each), at most `1.5 x` the deepest.
fn mitre(planes: &[(V3, f32)]) -> V3 {
    let deepest = planes.iter().fold(0.0f32, |m, p| m.max(p.1));
    if deepest <= 0.0 {
        return [0.0; 3];
    }
    // Two faces back to back: a thin sheet has no inside to sink into.
    if planes.iter().any(|a| planes.iter().any(|b| dot(a.0, b.0) < -0.5)) {
        return [0.0; 3];
    }
    let mut x = [0.0; 3];
    for _ in 0..12 {
        for &(n, d) in planes {
            x = sub(x, mul(n, (dot(x, n) + d) * 0.8));
        }
    }
    let l = len(x);
    if l > deepest * 1.5 { mul(x, deepest * 1.5 / l) } else { x }
}

impl Face {
    /// Its corners in the order that turns its normal to the front.
    fn turned(&self) -> [V3; 3] {
        let c = self.c.map(|c| c.pos);
        if self.parity { c } else { [c[0], c[2], c[1]] }
    }

    /// Which of a part's reliefs it has: its texture's as a wall, or (after
    /// all `groups` of those) as ground.
    fn map(&self, groups: usize) -> u32 {
        self.group + if self.n[1] > 0.7 { groups as u32 } else { 0 }
    }

    /// The deepest the face may go at a place on it.
    fn cap(&self, p: V3) -> f32 {
        let m = self.ends.iter().fold(f32::MAX, |m, &e| m.min((line_distance(p, e) - REST).max(0.0) * FALL));
        self.rims.iter().fold(m, |m, &(a, b, chip)| m.min(chip + line_distance(p, (a, b)) * 0.5))
    }
}

/// Where triangle `t` goes through the plane of face `f` (and `t`'s
/// normal).
fn through(f: &Face, t: &[V3; 3]) -> Option<(V3, V3, V3)> {
    let up = t.map(|p| dot(sub(p, f.c[0].pos), f.n));
    let (lo, hi) = (up[0].min(up[1]).min(up[2]), up[0].max(up[1]).max(up[2]));
    if lo > -0.5 || hi < 0.5 {
        return None;
    }
    let mut at = (0..3).filter_map(|k| {
        let j = (k + 1) % 3;
        ((up[k] > 0.0) != (up[j] > 0.0)).then(|| lerp3(t[k], t[j], up[k] / (up[k] - up[j])))
    });
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    Some((at.next()?, at.next()?, mul(n, 1.0 / len(n).max(1e-6))))
}

/// How far face `f` may sink before triangle `t` behind it: half the way to
/// the other side of a wall (that sinks too), all of it to a second layer.
fn behind(f: &Face, t: &[V3; 3]) -> Option<f32> {
    let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
    if dot(n, f.n).abs() < 0.7 * len(n) {
        return None;
    }
    let deep = t.map(|p| -dot(sub(p, f.c[0].pos), f.n));
    let d = deep[0].min(deep[1]).min(deep[2]);
    let c = f.c.map(|c| c.pos);
    // Side by side, seen from the front.
    let over = (0..3).all(|k| {
        let (a, b) = (sub(c[(k + 1) % 3], c[k]), sub(c[(k + 2) % 3], c[k]));
        let m = cross(a, f.n);
        let m = mul(m, if dot(b, m) > 0.0 { 1.0 } else { -1.0 } / len(m).max(1e-6));
        t.iter().any(|&p| dot(sub(p, c[k]), m) > 0.1)
    });
    // One that faces the same way does not sink towards this one.
    let half = if dot(n, f.n) > 0.0 { 1.0 } else { 0.5 };
    (d > 0.5 && over).then_some(d * half)
}

/// Things by place, so that a face only looks at those around it.
struct Grid<T> {
    all: Vec<T>,
    cells: HashMap<[i32; 3], Vec<u32>>,
}

impl<T: Copy> Grid<T> {
    const CELL: f32 = 160.0;

    fn cells(p: [V3; 3], (lo, hi): &(V3, V3)) -> impl Iterator<Item = [i32; 3]> {
        let at = |v: f32| (v / Self::CELL).floor() as i32;
        let a = [0, 1, 2].map(|k| at((p[0][k].min(p[1][k]).min(p[2][k]) - REACH).max(lo[k] - REACH)));
        let b = [0, 1, 2].map(|k| at((p[0][k].max(p[1][k]).max(p[2][k]) + REACH).min(hi[k] + REACH)));
        (a[0]..=b[0]).flat_map(move |x| (a[1]..=b[1]).flat_map(move |y| (a[2]..=b[2]).map(move |z| [x, y, z])))
    }

    /// The things within `area`.
    fn new(all: impl Iterator<Item = T>, area: (V3, V3), corners: impl Fn(&T) -> [V3; 3]) -> Self {
        let mut g = Grid { all: all.collect(), cells: HashMap::new() };
        for (i, t) in g.all.iter().enumerate() {
            for c in Self::cells(corners(t), &area) {
                g.cells.entry(c).or_default().push(i as u32);
            }
        }
        g
    }

    fn around(&self, f: &Face) -> Vec<T> {
        let everywhere = ([f32::MIN; 3], [f32::MAX; 3]);
        let mut ids: Vec<u32> = Self::cells(f.c.map(|c| c.pos), &everywhere).filter_map(|c| self.cells.get(&c)).flatten().copied().collect();
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().map(|i| self.all[i as usize]).collect()
    }
}

/// The parts of `edges` that end on face `f`: on its surface or as deep
/// behind it as it may sink, not running along with it, and not on a side
/// that stays up anyway.
fn ends_on(f: &Face, sides: &[Side], edges: &[(V3, V3, V3)]) -> Vec<(V3, V3)> {
    let reach = REST + f.amp / FALL;
    let lo = [0, 1, 2].map(|k| f.c.iter().fold(f32::MAX, |m, c| m.min(c.pos[k])) - reach);
    let hi = [0, 1, 2].map(|k| f.c.iter().fold(f32::MIN, |m, c| m.max(c.pos[k])) + reach);
    let mut out = Vec::new();
    for &(mut a, mut b, n) in edges {
        if (0..3).any(|k| a[k].max(b[k]) < lo[k] || a[k].min(b[k]) > hi[k]) || dot(n, f.n).abs() > 0.9 {
            continue;
        }
        // The part between just above the face and its full depth.
        let up = |p: V3| dot(sub(p, f.c[0].pos), f.n);
        let mut gone = false;
        for (at, sign) in [(1.5, 1.0), (-(f.amp + 1.0), -1.0)] {
            let (x, y) = ((up(a) - at) * sign, (up(b) - at) * sign);
            match (x > 0.0, y > 0.0) {
                (true, true) => gone = true,
                (true, false) => a = lerp3(a, b, x / (x - y)),
                (false, true) => b = lerp3(b, a, y / (y - x)),
                _ => {}
            }
        }
        // Laid onto the face; none of it near the triangle?
        let flat = |p: V3| sub(p, mul(f.n, up(p)));
        let e = (flat(a), flat(b));
        let beyond = (0..3).any(|k| {
            let (p, q, o) = (f.c[k].pos, f.c[(k + 1) % 3].pos, f.c[(k + 2) % 3].pos);
            let m = cross(sub(q, p), f.n);
            let m = mul(m, if dot(sub(o, p), m) > 0.0 { -1.0 } else { 1.0 } / len(m).max(1e-6));
            let d = [e.0, e.1].map(|x| dot(sub(x, p), m));
            d[0].min(d[1]) > reach || matches!(sides[f.side[k] as usize], Side::Fixed) && d[0].abs().max(d[1].abs()) < 0.2
        });
        if !gone && !beyond {
            out.push(e);
        }
    }
    out
}

impl Topology {
    /// `relief` per texture group (None: the group stays as it is). None
    /// when nothing in the part gets relief, or it holds loose ground
    /// ([`crate::seams::GROUNDS`]).
    /// `near`: the open edges of the parts around it.
    pub fn new(mesh: &StageMesh, relief: Vec<Option<Arc<Relief>>>, near: &[&Borders], opt: &Options) -> Option<Topology> {
        if relief.len() != mesh.groups.len() || relief.iter().all(Option::is_none) || relief.iter().flatten().any(|r| r.loose) {
            return None;
        }
        // 1. Triangles, welded.
        let (mut faces, corner_n) = triangles(mesh);
        if faces.is_empty() {
            return None;
        }

        // How big the flat patch around each face is: small props keep
        // their shape.
        let by_side = sides_of(&faces);
        let mut root: Vec<u32> = (0..faces.len() as u32).collect();
        fn find(r: &mut [u32], mut a: u32) -> u32 {
            while r[a as usize] != a {
                r[a as usize] = r[r[a as usize] as usize];
                a = r[a as usize];
            }
            a
        }
        for on in by_side.values() {
            for w in on.windows(2) {
                let (a, b) = (w[0].0, w[1].0);
                if faces[a as usize].group == faces[b as usize].group && dot(faces[a as usize].n, faces[b as usize].n) > 0.9 {
                    let (a, b) = (find(&mut root, a), find(&mut root, b));
                    root[a.max(b) as usize] = a.min(b);
                }
            }
        }
        let mut area = vec![0.0f32; faces.len()];
        for f in 0..faces.len() {
            let c = &faces[f].c;
            area[find(&mut root, f as u32) as usize] += 0.5 * len(cross(sub(c[1].pos, c[0].pos), sub(c[2].pos, c[0].pos)));
        }
        // How narrow the patch is, and which way it runs: its border and its
        // extents.
        let mut border = vec![0.0f32; faces.len()];
        let mut lo = vec![[f32::MAX; 3]; faces.len()];
        let mut hi = vec![[f32::MIN; 3]; faces.len()];
        let mut on_border: Vec<_> = by_side.values().collect();
        on_border.sort_unstable();
        for on in on_border {
            let of: Vec<u32> = on.iter().map(|&(f, _)| find(&mut root, f)).collect();
            for (i, &(f, k)) in on.iter().enumerate() {
                let c = &faces[f as usize].c;
                let (a, b) = (c[k as usize].pos, c[(k as usize + 1) % 3].pos);
                let it = of[i] as usize;
                if of.iter().filter(|&&o| o == of[i]).count() == 1 {
                    border[it] += len(sub(b, a));
                }
                for x in 0..3 {
                    lo[it][x] = lo[it][x].min(a[x]).min(b[x]);
                    hi[it][x] = hi[it][x].max(a[x]).max(b[x]);
                }
            }
        }
        // Each texture as it is on walls, then all of them as ground.
        let ground: Vec<_> = relief.iter().map(|r| r.as_ref().map(|r| Arc::new(r.on_ground()))).collect();
        let groups = relief.len();
        let relief: Vec<_> = relief.into_iter().chain(ground).collect();
        for f in 0..faces.len() {
            let patch = find(&mut root, f as u32) as usize;
            let a = area[patch].sqrt();
            let face = &mut faces[f];
            if relief[face.group as usize].is_none() {
                continue;
            }
            let uvs = face.c.map(|c| c.uv);
            let e = |a: usize, b: usize| [uvs[b][0] - uvs[a][0], uvs[b][1] - uvs[a][1]];
            let (u, v) = (e(0, 1), e(0, 2));
            let uv_area = (u[0] * v[1] - u[1] * v[0]).abs();
            let at = len(cross(sub(face.c[1].pos, face.c[0].pos), sub(face.c[2].pos, face.c[0].pos)));
            if uv_area < 1e-9 {
                continue;
            }
            let repeat = (at / uv_area).sqrt();
            let full = if face.n[1] > 0.7 {
                opt.ground
            } else if face.n[1] < -0.7 {
                opt.ceiling
            } else {
                opt.wall
            };
            // Depth follows the scale of the picture; one stretched over a
            // huge area is painted distance, not a wall.
            face.repeat = repeat;
            face.amp = full.min(0.08 * repeat) * ((a - 40.0) / 80.0).clamp(0.0, 1.0) * if repeat > 900.0 || a > SEA { 0.0 } else { 1.0 };
            // Door frames, posts and mouldings are cut stone, often with a
            // piece of the wall's own picture on them: nearly smooth. Dented
            // like the wall they look crumpled.
            let size = sub(hi[patch], lo[patch]);
            let (tall, wide) = (size[1], size[0].max(size[2]));
            if face.n[1].abs() < 0.7 && (tall > 2.0 * wide || wide > 8.0 * tall) {
                let narrow = 2.0 * area[patch] / border[patch].max(1.0);
                face.amp *= 0.12 + 0.88 * ((narrow - 55.0) / 30.0).clamp(0.0, 1.0);
            }
        }
        if faces.iter().all(|f| f.amp <= 0.0) {
            return None;
        }

        // A thin wall must not be dented through to its other side.
        let all: Vec<[V3; 3]> = faces.iter().map(Face::turned).collect();
        let solid = Grid::new(near.iter().flat_map(|b| &b.solid).chain(&all).copied(), bounds(mesh), |t| *t);
        for f in faces.iter_mut().filter(|f| f.amp > 0.0) {
            let room = solid.around(f).iter().filter_map(|t| behind(f, t)).fold(f32::MAX, f32::min);
            f.amp = f.amp.min((room - 1.0).max(0.0));
        }

        // 2. Sides and corners.
        let mut keys: Vec<(u32, u32)> = by_side.keys().copied().collect();
        keys.sort_unstable();
        let mut sides = Vec::with_capacity(keys.len());
        let mut fixed = vec![false; corner_n];
        for k in keys {
            let on = &by_side[&k];
            let rec = |&(f, s): &(u32, u8)| {
                let face = &faces[f as usize];
                let (a, b) = (&face.c[s as usize], &face.c[(s as usize + 1) % 3]);
                let uv = if a.id < b.id { [a.uv, b.uv] } else { [b.uv, a.uv] };
                (face.n, face.amp, face.map(groups), uv)
            };
            let shared = on.len() == 2 && on.iter().all(|&(f, _)| faces[f as usize].amp > 0.0);
            let id = sides.len() as u32;
            sides.push(if shared {
                Side::Shared([rec(&on[0]), rec(&on[1])], [on[0].0, on[1].0])
            } else {
                fixed[k.0 as usize] = true;
                fixed[k.1 as usize] = true;
                Side::Fixed
            });
            for &(f, s) in on {
                faces[f as usize].side[s as usize] = id;
            }
        }
        let own = edges(&faces, false);
        let edges = Grid::new(near.iter().flat_map(|b| &b.lines).chain(&own).copied(), bounds(mesh), |e| [e.0, e.1, e.1]);
        let rims = Grid::new(outer_corners(&faces, &by_side).into_iter(), bounds(mesh), |e| [e.0, e.1, e.1]);
        let mut still: Vec<(u32, usize)> = by_side.values().map(|on| (on[0].0, on[0].1 as usize)).collect();
        still.retain(|&(f, k)| matches!(sides[faces[f as usize].side[k] as usize], Side::Fixed));
        still.sort_unstable();
        let still = still.iter().map(|&(f, k)| (faces[f as usize].c[k].pos, faces[f as usize].c[(k + 1) % 3].pos));
        let still = Grid::new(still.collect::<Vec<_>>().into_iter(), bounds(mesh), |e| [e.0, e.1, e.1]);
        for f in &mut faces {
            if f.amp > 0.0 {
                let mut lines = edges.around(f);
                lines.extend(solid.around(f).iter().filter_map(|t| through(f, t)));
                f.ends = ends_on(f, &sides, &lines);
                let along = |a: V3, b: V3| [a, b].iter().all(|&p| dot(sub(p, f.c[0].pos), f.n).abs() < 0.2);
                (f.rims, f.still) = (rims.around(f), still.around(f));
                f.rims.retain(|e| along(e.0, e.1));
                f.still.retain(|e| along(e.0, e.1));
            }
        }
        let mut planes: Vec<Vec<(V3, f32)>> = vec![Vec::new(); corner_n];
        for f in &faces {
            let Some(r) = &relief[f.map(groups) as usize] else { continue };
            for c in &f.c {
                let d = (r.sample(c.uv) * f.amp).min(f.cap(c.pos));
                match planes[c.id as usize].iter_mut().find(|p| dot(p.0, f.n) > 0.995) {
                    Some(p) => p.1 = p.1.min(d),
                    None => planes[c.id as usize].push((f.n, d)),
                }
            }
        }
        let corners = planes.iter().zip(&fixed).map(|(p, &fx)| if fx { [0.0; 3] } else { mitre(p) }).collect();

        let mut deep: Vec<Vec<(V3, f32)>> = vec![Vec::new(); corner_n];
        for f in faces.iter().filter(|f| f.amp > 0.0) {
            for c in &f.c {
                match deep[c.id as usize].iter_mut().find(|p| dot(p.0, f.n) > 0.995) {
                    Some(p) => p.1 = p.1.max(f.amp + 1.0),
                    None => deep[c.id as usize].push((f.n, f.amp + 1.0)),
                }
            }
        }
        // Nowhere less deep than the front can be.
        let back = |p: &Vec<(V3, f32)>| {
            let o = mitre(p);
            let short = p.iter().fold(1.0f32, |m, &(n, d)| m.max(d / (-dot(o, n)).max(1e-6)));
            (short < 1.0 / 0.6).then(|| mul(o, short))
        };
        let backs = deep.iter().map(back).collect();

        // 3. Pieces: faces cut to half a piece's size, grouped by place.
        let mut t = Topology { faces, sides, corners, backs, relief, groups: mesh.groups.len(), pieces: Vec::new(), bounds: Vec::new() };
        let mut at: HashMap<[i32; 3], usize> = HashMap::new();
        for f in 0..t.faces.len() {
            // The sea and far hills carry no relief: in pieces of the usual
            // size a quay's sea alone would be fifty thousand.
            let longest = if t.faces[f].amp > 0.0 { opt.chunk * 0.5 } else { opt.chunk * FLAT_PIECES };
            let mut stack = vec![[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]];
            while let Some(tri) = stack.pop() {
                let p = tri.map(|b| t.base(f, b));
                let cut = [0, 1, 2].map(|k| len(sub(p[k], p[(k + 1) % 3])) > longest);
                if cut.iter().any(|&c| c) {
                    subdivide(tri, cut, &mut |t| stack.push(t));
                    continue;
                }
                let mid = mul(add(add(p[0], p[1]), p[2]), 1.0 / 3.0);
                let cell = mid.map(|v| (v / opt.chunk).floor() as i32);
                let n = *at.entry(cell).or_insert_with(|| {
                    t.pieces.push(Piece { tris: Vec::new() });
                    t.bounds.push(([f32::MAX; 3], [f32::MIN; 3]));
                    t.pieces.len() - 1
                });
                t.pieces[n].tris.push((f as u32, tri, [false; 3]));
                for q in p {
                    for k in 0..3 {
                        t.bounds[n].0[k] = t.bounds[n].0[k].min(q[k]);
                        t.bounds[n].1[k] = t.bounds[n].1[k].max(q[k]);
                    }
                }
            }
        }
        // Which cut-outs' sides have another piece beyond them.
        let quant = |p: V3| p.map(|v| (v as f64 * 32.0).round() as i64);
        let ends = |t: &Topology, f: u32, tri: &[[f64; 3]; 3], k: usize| {
            let (a, b) = (quant(t.base(f as usize, tri[k])), quant(t.base(f as usize, tri[(k + 1) % 3])));
            if a < b { (a, b) } else { (b, a) }
        };
        let mut owner: HashMap<([i64; 3], [i64; 3]), (usize, bool)> = HashMap::new();
        for (n, p) in t.pieces.iter().enumerate() {
            for (f, tri, _) in &p.tris {
                for k in 0..3 {
                    let e = owner.entry(ends(&t, *f, tri, k)).or_insert((n, false));
                    e.1 |= e.0 != n;
                }
            }
        }
        let mut pieces = std::mem::take(&mut t.pieces);
        for p in &mut pieces {
            for (f, tri, other) in &mut p.tris {
                *other = [0, 1, 2].map(|k| owner[&ends(&t, *f, tri, k)].1);
            }
        }
        t.pieces = pieces;
        Some(t)
    }

    /// What the part is made of (logs and tools).
    pub fn summary(&self) -> String {
        let relief = self.faces.iter().filter(|f| f.amp > 0.0).count();
        let (mut fixed, mut shared) = (0.0f32, 0.0f32);
        for f in self.faces.iter().filter(|f| f.amp > 0.0) {
            for k in 0..3 {
                let l = len(sub(f.c[k].pos, f.c[(k + 1) % 3].pos));
                match self.sides[f.side[k] as usize] {
                    Side::Fixed => fixed += l,
                    Side::Shared(..) => shared += l * 0.5,
                }
            }
        }
        format!("{relief} of {} faces, sides shared {shared:.0} fixed {fixed:.0}", self.faces.len())
    }

    /// The place of a point of face `f` before it sinks; on a side the same
    /// to the last bit from either face.
    fn base(&self, f: usize, b: [f64; 3]) -> V3 {
        let c = &self.faces[f].c;
        match (0..3).find(|&k| b[k] == 0.0) {
            Some(z) if b.iter().all(|&v| v != 1.0) => {
                let (i, j) = ((z + 1) % 3, (z + 2) % 3);
                let (p, q, t) = if c[i].id < c[j].id { (&c[i], &c[j], b[j]) } else { (&c[j], &c[i], b[i]) };
                [0, 1, 2].map(|k| (p.pos[k] as f64 + (q.pos[k] as f64 - p.pos[k] as f64) * t) as f32)
            }
            _ => self.flat(f, b).0,
        }
    }

    /// Position, texture coordinates and colour of a point of face `f`
    /// before it sinks.
    fn flat(&self, f: usize, b: [f64; 3]) -> (V3, [f32; 2], V3) {
        let c = &self.faces[f].c;
        let mix = |v: [f32; 3]| (v[0] as f64 * b[0] + v[1] as f64 * b[1] + v[2] as f64 * b[2]) as f32;
        (
            [0, 1, 2].map(|k| mix([c[0].pos[k], c[1].pos[k], c[2].pos[k]])),
            [0, 1].map(|k| mix([c[0].uv[k], c[1].uv[k], c[2].uv[k]])),
            [0, 1, 2].map(|k| mix([c[0].rgb[k], c[1].rgb[k], c[2].rgb[k]])),
        )
    }

    /// `map`: [`Face::map`].
    fn depth(&self, map: u32, uv: [f32; 2]) -> f32 {
        self.relief[map as usize].as_ref().map_or(0.0, |r| r.sample(uv))
    }

    /// Where a point of face `f` ends up, and how deep that is (0..1).
    fn point(&self, f: usize, b: [f64; 3]) -> (V3, f32) {
        let face = &self.faces[f];
        // On a corner, on a side, or inside.
        if let Some(k) = (0..3).find(|&k| b[k] == 1.0) {
            let c = &face.c[k];
            let o = self.corners[c.id as usize];
            return (add(c.pos, o), (len(o) / face.amp.max(1e-3)).min(1.0));
        }
        if let Some(z) = (0..3).find(|&k| b[k] == 0.0) {
            // The side opposite corner z: from z + 1 to z + 2.
            let (i, j) = ((z + 1) % 3, (z + 2) % 3);
            let (a, c) = (&face.c[i], &face.c[j]);
            // Both faces work from the same end, so they get the same
            // point to the last bit.
            let (p, q, t) = if a.id < c.id { (a, c, b[j]) } else { (c, a, b[i]) };
            let pos = [0, 1, 2].map(|k| (p.pos[k] as f64 + (q.pos[k] as f64 - p.pos[k] as f64) * t) as f32);
            let t = t as f32;
            return match &self.sides[face.side[i] as usize] {
                Side::Fixed => (pos, 0.0),
                Side::Shared(s, faces) => {
                    let mut d = [0, 1].map(|i| {
                        let (_, amp, g, uv) = s[i];
                        (self.depth(g, lerp2(uv[0], uv[1], t)) * amp).min(self.faces[faces[i] as usize].cap(pos))
                    });
                    if dot(s[0].0, s[1].0) > 0.98 {
                        // One flat surface: one depth.
                        d = [(d[0] + d[1]) * 0.5; 2];
                    }
                    let o = mitre(&[(s[0].0, d[0]), (s[1].0, d[1])]);
                    (add(pos, o), (len(o) / face.amp.max(1e-3)).min(1.0))
                }
            };
        }
        let (p, uv, _) = self.flat(f, b);
        let d = (self.depth(face.map(self.groups), uv) * face.amp).min(face.cap(p));
        (add(p, mul(face.n, -d)), d / face.amp.max(1e-3))
    }

    /// The normal ray tracing shades a point of face `f` with: no finer than
    /// the mesh is. One that leans another way than its triangle sends the
    /// path tracer's rays into the wall (black shards on far walls).
    fn normal(&self, f: usize, b: [f64; 3], lod: &Lod) -> V3 {
        let face = &self.faces[f];
        let Some(r) = self.relief[face.map(self.groups) as usize].as_ref().filter(|r| r.slopes > 0.0 && face.amp > 0.0) else { return face.n };
        // On walls the light grazes the stones, and the normal maps alone
        // stay flat there.
        let slopes = if face.n[1] > 0.7 { r.slopes } else { r.slopes.max(1.0) };
        let c = &face.c;
        let (e1, e2) = (sub(c[1].pos, c[0].pos), sub(c[2].pos, c[0].pos));
        let t = |k: usize| [c[k].uv[0] - c[0].uv[0], c[k].uv[1] - c[0].uv[1]];
        // No slope where the relief is held up. Rays start a step along the
        // normal: a leaning one would take that step through the ceiling
        // the face ends at.
        let (p, uv, _) = self.flat(f, b);
        let near = face.still.iter().chain(&face.ends).fold(f32::MAX, |m, &e| m.min(line_distance(p, e)));
        let share = ((near - 4.0) / 8.0).clamp(0.0, 1.0);
        let g = r.slope(uv, lod.min_side * 0.5 / face.repeat).map(|v| v * share);
        let along = |t: [f32; 2]| g[0] * t[0] + g[1] * t[1];
        let (g1, g2) = (along(t(1)), along(t(2)));
        let vol = dot(face.n, cross(e1, e2));
        if vol.abs() < 1e-3 {
            return face.n;
        }
        let up = mul(add(mul(cross(e2, face.n), g1), mul(cross(face.n, e1), g2)), face.amp * slopes / vol);
        let n = add(face.n, up);
        mul(n, 1.0 / len(n))
    }

    /// Whether the line `a`-`b` of face `f` is cut in its middle: too long,
    /// or the relief strays too far from it. On a side of the face the same
    /// answer comes from the face beyond it.
    fn cut(&self, f: usize, a: [f64; 3], b: [f64; 3], lod: &Lod) -> bool {
        let on_side = (0..3).find(|&k| a[k] == 0.0 && b[k] == 0.0);
        let swap = on_side.is_some_and(|z| {
            let c = &self.faces[f].c;
            let (i, j) = ((z + 1) % 3, (z + 2) % 3);
            let up = if c[i].id < c[j].id { j } else { i };
            a[up] > b[up]
        });
        let (a, b) = if swap { (b, a) } else { (a, b) };
        let (pa, pb) = (self.base(f, a), self.base(f, b));
        let l = len(sub(pa, pb));
        // Finer beside an edge that ends here: that is where a slit would be.
        let beside = |f: &Face| {
            let mid = lerp3(pa, pb, 0.5);
            f.ends.iter().any(|&e| line_distance(mid, e) < l * 0.5 + REST)
        };
        let side = on_side.map(|z| &self.sides[self.faces[f].side[(z + 1) % 3] as usize]);
        let fine = match side {
            Some(Side::Shared(_, two)) => two.iter().any(|&f| beside(&self.faces[f as usize])),
            _ => beside(&self.faces[f]),
        };
        let lod = &if fine { Lod { tolerance: lod.tolerance * 0.25, min_side: (lod.min_side * 0.4).min(4.0), ..*lod } } else { *lod };
        if fine && matches!(side, Some(Side::Fixed)) && l > lod.min_side * 3.0 {
            // It is straight, but the triangles on it could not follow.
            return self.faces[f].amp > 0.0;
        }
        if self.faces[f].amp <= 0.0 {
            return false;
        }
        // Over the edge itself hardly any depth passes: the wall behind a
        // ceiling's edge would show through the slit, and be lit. Lines this
        // short lie flat there.
        if fine && l > REST && lod.tolerance < 8.0 {
            let faces = match side {
                Some(Side::Shared(_, two)) => *two,
                _ => [f as u32; 2],
            };
            let (qa, qb) = (self.point(f, a).0, self.point(f, b).0);
            let n = (l / 0.7).ceil().clamp(2.0, 150.0) as usize;
            let open = (1..n).any(|i| {
                let t = i as f32 / n as f32;
                let m = lerp3(pa, pb, t);
                len(sub(m, lerp3(qa, qb, t))) > 0.03 && faces.iter().any(|&f| self.faces[f as usize].ends.iter().any(|&e| line_distance(m, e) < 0.7))
            });
            if open {
                return true;
            }
        }
        if l <= lod.min_side * 2.0 {
            return false;
        }
        if l > lod.max_side {
            return true;
        }
        let (qa, qb) = (self.point(f, a).0, self.point(f, b).0);
        let n = (l / if fine { 0.7 } else { 1.6 }).ceil().clamp(2.0, 48.0) as usize;
        (1..n).any(|i| {
            let t = i as f64 / n as f64;
            let m = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
            len(sub(self.point(f, m).0, lerp3(qa, qb, t as f32))) > lod.tolerance
        })
    }

    /// Piece `i` rebuilt at a level of detail.
    pub fn chunk(&self, i: usize, lod: &Lod) -> Built {
        self.rebuild(i, lod, true)
    }

    fn rebuild(&self, i: usize, lod: &Lod, skirts: bool) -> Built {
        let mut out = Built { mesh: StageMesh { vertices: Vec::new(), groups: vec![0; self.groups] }, ..Default::default() };
        let mut tris = self.pieces[i].tris.clone();
        tris.sort_by_key(|t| (self.faces[t.0 as usize].group, t.0));
        let mut at = 0;
        for g in 0..self.groups as u32 {
            let start = out.mesh.vertices.len();
            while at < tris.len() && self.faces[tris[at].0 as usize].group == g {
                let (f, tri, other) = tris[at];
                at += 1;
                self.emit(f as usize, tri, if skirts { other } else { [false; 3] }, lod, &mut out);
            }
            out.mesh.groups[g as usize] = (out.mesh.vertices.len() - start) as u32;
        }
        out
    }

    /// Cuts `tri` of face `f` until every line in it follows the relief.
    ///
    /// Its own sides are cut by [`Self::cut`] alone, so whatever lies
    /// beyond them has the same points there. Inside, always the longest
    /// line of a triangle is halved, in both triangles that share it (after
    /// the neighbour's own longest one): no gaps, no slivers, and it ends.
    #[allow(clippy::type_complexity)]
    fn refine(&self, f: usize, tri: [[f64; 3]; 3], lod: &Lod) -> (Vec<[f64; 3]>, Vec<[u32; 3]>) {
        struct Line {
            tris: [u32; 2],
            len: f32,
            wants: bool,
            /// A side of `tri`: only cut when it wants to be.
            outer: bool,
            /// Cutting it would leave slivers.
            shut: bool,
        }
        const NONE: u32 = u32::MAX;
        let pair = |a: u32, b: u32| (a.min(b), a.max(b));
        let mut verts: Vec<[f64; 3]> = tri.to_vec();
        let mut tris: Vec<[u32; 3]> = vec![[0, 1, 2]];
        let mut lines: HashMap<(u32, u32), Line> = HashMap::new();
        let line = |verts: &[[f64; 3]], a: u32, b: u32, tris: [u32; 2], outer: bool| {
            let (p, q) = (verts[a as usize], verts[b as usize]);
            Line { tris, len: len(sub(self.base(f, p), self.base(f, q))), wants: self.cut(f, p, q, lod), outer, shut: false }
        };
        for k in 0..3u32 {
            let (a, b) = (k, (k + 1) % 3);
            lines.insert(pair(a, b), line(&verts, a, b, [0, NONE], true));
        }
        let mut todo = vec![0u32];
        while let Some(&t0) = todo.last() {
            let sides = |t: u32| {
                let c: [u32; 3] = tris[t as usize];
                [0, 1, 2].map(|k| pair(c[k], c[(k + 1) % 3]))
            };
            let longest = |t: u32| sides(t).into_iter().max_by(|a, b| lines[a].len.total_cmp(&lines[b].len).then(a.cmp(b))).expect("three");
            if !sides(t0).iter().any(|s| lines[s].wants && !lines[s].shut) {
                todo.pop();
                continue;
            }
            let shut = |s: &(u32, u32)| lines[s].shut || lines[s].outer && !lines[s].wants;
            // How thin the halves of `t` get when `e`, not its longest side,
            // is cut: cutting on beside a side that must stay whole would
            // otherwise never end.
            let thin = |t: u32, e: (u32, u32)| {
                let o = tris[t as usize].into_iter().find(|&c| c != e.0 && c != e.1).expect("a third corner");
                let [p, q, o] = [e.0, e.1, o].map(|v| self.base(f, verts[v as usize]));
                let m = lerp3(p, q, 0.5);
                let area = len(cross(sub(q, p), sub(o, p))) * 0.5;
                let long = [sub(p, o), sub(q, o), sub(m, o), sub(m, p)].map(len).into_iter().fold(0.0, f32::max);
                area < 0.05 * long * long
            };
            let mut t = t0;
            let mut e = longest(t0);
            if shut(&e) {
                // The longest one stays whole for the face beyond it.
                let wanted = |outer: bool| sides(t0).into_iter().find(|s| lines[s].outer == outer && lines[s].wants && !lines[s].shut);
                match wanted(true).or_else(|| wanted(false)) {
                    Some(s) => e = s,
                    None => {
                        todo.pop();
                        continue;
                    }
                }
            }
            for _ in 0..64 {
                let l = &lines[&e];
                let n = if l.tris[0] == t { l.tris[1] } else { l.tris[0] };
                if n == NONE {
                    break;
                }
                let m = longest(n);
                if m == e || shut(&m) {
                    break;
                }
                (t, e) = (n, m);
            }
            let bad = !lines[&e].outer && lines[&e].tris.iter().any(|&t| t != NONE && longest(t) != e && thin(t, e));
            if bad {
                lines.get_mut(&e).expect("a line of a triangle").shut = true;
                continue;
            }
            // Halve line `e` in the triangles beside it.
            let old = lines.remove(&e).expect("a line of a triangle");
            let m = verts.len() as u32;
            verts.push([0, 1, 2].map(|k| (verts[e.0 as usize][k] + verts[e.1 as usize][k]) * 0.5));
            let mut halves = [[NONE; 2]; 2];
            for (n, &t) in old.tris.iter().enumerate().filter(|(_, &t)| t != NONE) {
                let c = tris[t as usize];
                let k = (0..3).find(|&k| pair(c[k], c[(k + 1) % 3]) == e).expect("its side");
                let (a, b, o) = (c[k], c[(k + 1) % 3], c[(k + 2) % 3]);
                let new = tris.len() as u32;
                tris[t as usize] = [a, m, o];
                tris.push([m, b, o]);
                let far = lines.get_mut(&pair(b, o)).expect("a line of a triangle");
                for x in &mut far.tris {
                    if *x == t {
                        *x = new;
                    }
                }
                lines.insert(pair(m, o), line(&verts, m, o, [t, new], false));
                halves[(a != e.0) as usize][n] = t;
                halves[(b != e.0) as usize][n] = new;
                todo.push(new);
            }
            lines.insert(pair(e.0, m), line(&verts, e.0, m, halves[0], old.outer));
            lines.insert(pair(e.1, m), line(&verts, e.1, m, halves[1], old.outer));
        }
        (verts, tris)
    }

    fn emit(&self, f: usize, tri: [[f64; 3]; 3], other: [bool; 3], lod: &Lod, out: &mut Built) {
        let face = &self.faces[f];
        let (verts, list) = self.refine(f, tri, lod);
        let make = |b: [f64; 3]| {
            let (_, uv, rgb) = self.flat(f, b);
            let (pos, d) = self.point(f, b);
            // Joints are a little darker, as the game's light would
            // leave them (ray tracing divides this out again).
            let k = 1.0 - 0.22 * d;
            StageVertex {
                pos,
                uv: uv.map(|v| (v * 4096.0).round().clamp(0.0, 65535.0) as u16),
                rgbf: [(rgb[0] * k).round() as u8, (rgb[1] * k).round() as u8, (rgb[2] * k).round() as u8, face.bits],
            }
        };
        let made: Vec<StageVertex> = verts.iter().map(|&b| make(b)).collect();
        let normals: Vec<V3> = verts.iter().map(|&b| self.normal(f, b, lod)).collect();
        out.triangles += list.len() as u32;
        // A skirt behind the piece's cut borders, against slits where the
        // next piece is drawn at another detail.
        let mut skirt: Vec<[(StageVertex, V3); 2]> = Vec::new();
        // At the face's border it goes behind what lies beyond too: straight
        // down from the top of a wall it would hang in front of the wall.
        let down = |b: [f64; 3]| {
            let deep = lod.tolerance + 0.5;
            let mut planes = vec![(face.n, deep)];
            for s in (0..3).filter(|&s| b[(s + 2) % 3] == 0.0) {
                match &self.sides[face.side[s] as usize] {
                    Side::Shared([f, g], _) if dot(f.0, g.0) < 0.98 => planes.extend([(f.0, deep), (g.0, deep)]),
                    Side::Shared(..) => {}
                    Side::Fixed => {
                        let (p, q, o) = (face.c[s].pos, face.c[(s + 1) % 3].pos, face.c[(s + 2) % 3].pos);
                        let m = cross(sub(q, p), face.n);
                        planes.push((mul(m, if dot(sub(o, p), m) > 0.0 { -1.0 } else { 1.0 } / len(m).max(1e-6)), deep));
                    }
                }
            }
            mitre(&planes)
        };
        if face.amp > 0.0 && other != [false; 3] {
            for t in &list {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    if on_border(&tri, other, verts[a as usize], verts[b as usize]) {
                        skirt.push([a, b].map(|v| (made[v as usize], down(verts[v as usize]))));
                    }
                }
            }
        }
        strips(&list, &mut |ids, start| {
            let mut v = made[ids.0 as usize];
            match start {
                true => v.rgbf[3] |= 2,
                false => v.rgbf[3] |= (face.parity != ids.1) as u8,
            }
            out.mesh.vertices.push(v);
            out.normals.push(normals[ids.0 as usize]);
            out.flat.push(face.n);
        });
        // Whatever lies beyond a fixed side still has it in one piece, so
        // points on it leave single pixels open. Triangles without a width,
        // from the side's start to each length of it, fill just those.
        for t in &list {
            for k in 0..3 {
                let (a, b) = (t[k] as usize, t[(k + 1) % 3] as usize);
                let side = (0..3).find(|&s| verts[a][(s + 2) % 3] == 0.0 && verts[b][(s + 2) % 3] == 0.0);
                let Some(s) = side.filter(|&s| matches!(self.sides[face.side[s] as usize], Side::Fixed)) else { continue };
                if verts[a][s] == 1.0 || verts[b][s] == 1.0 {
                    continue;
                }
                let mut start = [0.0; 3];
                start[s] = 1.0;
                for facing in 0..2 {
                    for (i, mut v) in [make(start), made[a], made[b]].into_iter().enumerate() {
                        v.rgbf[3] |= if i < 2 { 2 } else { facing };
                        out.mesh.vertices.push(v);
                        out.normals.push(face.n);
                        out.flat.push(face.n);
                    }
                }
                out.triangles += 2;
            }
        }
        if face.amp > 0.0 {
            if let [Some(p), Some(q), Some(r)] = face.c.map(|c| self.backs[c.id as usize]) {
                let front = tri.map(|b| StageVertex { pos: self.base(f, b), ..make(b) });
                let behind = [0, 1, 2].map(|i| {
                    let b = tri[i].map(|v| v as f32);
                    StageVertex { pos: add(front[i].pos, add(add(mul(p, b[0]), mul(q, b[1])), mul(r, b[2]))), ..front[i] }
                });
                out.back.push((face.group, behind, face.n));
                // Closed towards the sides that stay up.
                for k in 0..3 {
                    let l = (k + 1) % 3;
                    let side = (0..3).find(|&s| tri[k][(s + 2) % 3] == 0.0 && tri[l][(s + 2) % 3] == 0.0);
                    if side.is_some_and(|s| matches!(self.sides[face.side[s] as usize], Side::Fixed)) {
                        out.back.push((face.group, [front[k], front[l], behind[k]], face.n));
                        out.back.push((face.group, [front[l], behind[l], behind[k]], face.n));
                    }
                }
            }
        }
        for [(a, da), (b, db)] in skirt {
            let sink = |v: StageVertex, d: V3| StageVertex { pos: add(v.pos, d), ..v };
            for (i, mut v) in [a, b, sink(a, da), sink(b, db)].into_iter().enumerate() {
                v.rgbf[3] |= if i < 2 { 2 } else { (face.parity != (i % 2 == 0)) as u8 };
                out.mesh.vertices.push(v);
                out.normals.push(face.n);
                out.flat.push(face.n);
            }
            out.triangles += 2;
        }
    }
}

/// Whether `a`-`b` lies on one of the marked sides of `tri`.
fn on_border(tri: &[[f64; 3]; 3], marked: [bool; 3], a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).any(|k| {
        let (p, q) = (tri[k], tri[(k + 1) % 3]);
        let off = |x: [f64; 3]| {
            let (u, v) = ([q[0] - p[0], q[1] - p[1]], [x[0] - p[0], x[1] - p[1]]);
            (u[0] * v[1] - u[1] * v[0]).abs() < 1e-12
        };
        marked[k] && off(a) && off(b)
    })
}

/// Cuts the marked sides in their middle.
fn subdivide(t: [[f64; 3]; 3], cut: [bool; 3], put: &mut dyn FnMut([[f64; 3]; 3])) {
    let mid = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|k| (a[k] + b[k]) * 0.5);
    let m = [mid(t[0], t[1]), mid(t[1], t[2]), mid(t[2], t[0])];
    match cut {
        [true, true, true] => {
            put([t[0], m[0], m[2]]);
            put([m[0], t[1], m[1]]);
            put([m[2], m[1], t[2]]);
            put([m[0], m[1], m[2]]);
        }
        [false, false, false] => put(t),
        _ => {
            // Turn the triangle until side 0 is cut and side 2 is not.
            let r = (0..3).find(|&r| cut[r] && !cut[(r + 2) % 3]).unwrap_or(0);
            let (a, b, c) = (t[r], t[(r + 1) % 3], t[(r + 2) % 3]);
            let ab = m[r];
            if cut[(r + 1) % 3] {
                let bc = m[(r + 1) % 3];
                put([ab, b, bc]);
                put([a, ab, bc]);
                put([a, bc, c]);
            } else {
                put([a, ab, c]);
                put([ab, b, c]);
            }
        }
    }
}

/// Triangles as strips: `put((vertex, turned), start)`, `start` for the two
/// corners that open a strip, `turned` when the triangle this vertex closes
/// runs the other way round than the list has it.
fn strips(list: &[[u32; 3]], put: &mut dyn FnMut((u32, bool), bool)) {
    let mut by: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
    for (i, t) in list.iter().enumerate() {
        for k in 0..3 {
            by.entry((t[k], t[(k + 1) % 3])).or_default().push(i as u32);
        }
    }
    let mut used = vec![false; list.len()];
    // The unused triangle that has the side `a`-`b` in this direction.
    let next = |used: &[bool], a: u32, b: u32| by.get(&(a, b)).and_then(|v| v.iter().copied().find(|&i| !used[i as usize]));
    for i in 0..list.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        // Start on the corner whose far side has a neighbour.
        let t = list[i];
        let r = (0..3).find(|&r| next(&used, t[(r + 2) % 3], t[(r + 1) % 3]).is_some()).unwrap_or(0);
        let (a, b, c) = (t[r], t[(r + 1) % 3], t[(r + 2) % 3]);
        put((a, false), true);
        put((b, false), true);
        put((c, false), false);
        let (mut p, mut q, mut turned) = (b, c, true);
        loop {
            // Strip order (p, q, new): every other triangle is turned.
            let (x, y) = if turned { (q, p) } else { (p, q) };
            let Some(n) = next(&used, x, y) else { break };
            used[n as usize] = true;
            let t = list[n as usize];
            let v = t.into_iter().find(|&v| v != p && v != q).unwrap_or(q);
            put((v, turned), false);
            (p, q) = (q, v);
            turned = !turned;
        }
    }
}

/// Cuts triangles at other triangles' corners that lie on their sides.
fn cut_at_corners(faces: &mut Vec<Face>) {
    const CELL: f32 = 64.0;
    let cell = |p: V3| p.map(|v| (v / CELL).floor() as i32);
    let mut grid: HashMap<[i32; 3], Vec<(u32, V3)>> = HashMap::new();
    let mut seen = std::collections::HashSet::new();
    for c in faces.iter().flat_map(|f| f.c) {
        if seen.insert(c.id) {
            grid.entry(cell(c.pos)).or_default().push((c.id, c.pos));
        }
    }
    // The corner nearest the middle of a side, if one lies on it.
    let on = |a: &Corner, b: &Corner, o: V3| -> Option<(u32, V3, f32)> {
        let d = sub(b.pos, a.pos);
        let l2 = dot(d, d);
        let l = l2.sqrt();
        let whole = cross(d, sub(o, a.pos));
        let mut best: Option<(u32, V3, f32)> = None;
        let steps = (l / (CELL * 0.5)).ceil().max(1.0) as i32;
        // The painted distance: sides thousands of units long.
        if steps > 400 {
            return None;
        }
        let mut done = Vec::new();
        for s in 0..=steps {
            let c = cell(lerp3(a.pos, b.pos, s as f32 / steps as f32));
            for k in 0..27 {
                let c = [c[0] + k % 3 - 1, c[1] + k / 3 % 3 - 1, c[2] + k / 9 - 1];
                if done.contains(&c) {
                    continue;
                }
                done.push(c);
                for &(id, p) in grid.get(&c).into_iter().flatten() {
                    if id == a.id || id == b.id {
                        continue;
                    }
                    let t = dot(sub(p, a.pos), d) / l2;
                    if t * l < 0.05 || (1.0 - t) * l < 0.05 || len(sub(p, lerp3(a.pos, b.pos, t))) > 0.05 {
                        continue;
                    }
                    // Beside the third corner both halves would be one line
                    // and the same triangle again, without end.
                    let share = dot(cross(sub(p, a.pos), sub(o, a.pos)), whole) / dot(whole, whole).max(1e-12);
                    if share < t * 0.5 || 1.0 - share < (1.0 - t) * 0.5 {
                        continue;
                    }
                    if best.is_none_or(|o| (t - 0.5).abs() < (o.2 - 0.5).abs()) {
                        best = Some((id, p, t));
                    }
                }
            }
        }
        best
    };
    let mut i = 0;
    while i < faces.len() {
        let c = faces[i].c;
        // Next to nothing of a triangle: cutting it again and again gets
        // nowhere.
        let thin = {
            let s = [0, 1, 2].map(|k| sub(c[(k + 1) % 3].pos, c[k].pos));
            len(cross(s[0], s[1])) < 0.2 * s.iter().map(|&v| len(v)).fold(0.0, f32::max)
        };
        let hit = (0..3).filter(|_| !thin).find_map(|k| on(&c[k], &c[(k + 1) % 3], c[(k + 2) % 3].pos).map(|h| (k, h)));
        match hit {
            Some((k, (id, pos, t))) if faces.len() < 200_000 => {
                let (a, b, o) = (c[k], c[(k + 1) % 3], c[(k + 2) % 3]);
                let m = Corner { pos, uv: lerp2(a.uv, b.uv, t), rgb: lerp3(a.rgb, b.rgb, t), id };
                let f = &faces[i];
                let other = Face { c: [m, b, o], n: f.n, group: f.group, bits: f.bits, parity: f.parity, amp: 0.0, repeat: 1.0, side: [0; 3], ends: Vec::new(), rims: Vec::new(), still: Vec::new() };
                faces[i].c = [a, m, o];
                faces.push(other);
            }
            _ => i += 1,
        }
    }
    // Slivers a cut left behind.
    faces.retain(|f| f.c[0].id != f.c[1].id && f.c[1].id != f.c[2].id && f.c[0].id != f.c[2].id);
}

#[cfg(test)]
mod tests;
