//! 3D people for the crowds of streets and squares (F1 > "Street crowds"):
//! the shared part.
//!
//! Outside the arena the game shows a crowd as part of the level: flat cards
//! with several people painted on each, and in one square crude folded
//! bodies. This module knows those pictures ([`picture`]), finds who stands
//! where in a level mesh ([`people`]) and joins 3D people into a few big
//! meshes ([`join`]).
//!
//! The people are the game's own ([`Figure`], loaded by
//! `sor_extract::street`), already posed: standing, arms down. Each moves on
//! two joints only (the upper body leans, the head turns), so a square of
//! hundreds costs a few matrices a person.

use std::collections::HashMap;

use crate::crowd::{hash, ident, mul, rot, translate, unit, Texture};
use crate::items::{Mat4, MeshKey, ModelMesh, StageMesh, StageVertex};

/// Generation of the street people's meshes: who they are for ray tracing
/// (lit as characters, not in the rays) and the ground effects (no prints).
pub const GEN: u32 = 0xc20f_c20f;

/// Whether `key` is a mesh of street people.
pub fn is_street(key: MeshKey) -> bool {
    key.generation == GEN
}

/// Who a figure is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A man in a tunic.
    Man,
    /// A woman in a long dress.
    Woman,
    /// A man in a toga.
    Toga,
    /// A legionary with his shield.
    Shield,
    /// A legionary with empty hands.
    Guard,
}

/// A figure's joints: still, the upper body, the head.
pub const JOINTS: usize = 3;

/// One 3D person, posed: feet at y = 0, facing +Z. Vertices name the joints
/// above as `joint * 4`.
#[derive(Debug, Clone)]
pub struct Figure {
    pub kind: Kind,
    /// Up close: a mesh per picture (its key in [`Assets::pictures`]), on
    /// the game's own pictures, so they get what named characters get
    /// (sharper textures, materials).
    pub near: Vec<(u64, ModelMesh)>,
    /// Further off: one mesh on [`Assets::texture`].
    pub far: ModelMesh,
    pub height: f32,
    /// Where the upper body leans from and the head turns about.
    pub hips: [f32; 3],
    pub neck: [f32; 3],
}

/// A picture people wear up close.
#[derive(Debug, Clone)]
pub struct Skin {
    /// The picture's id, or another where it is worn a second way.
    pub key: u64,
    pub texture: Texture,
    /// Whether its alpha cuts holes (hair, frayed hems).
    pub cut_out: bool,
}

/// Everything the street people need from the disc.
#[derive(Debug, Clone, Default)]
pub struct Assets {
    pub figures: Vec<Figure>,
    /// All pictures in one, for everyone further off.
    pub texture: Option<Texture>,
    pub pictures: Vec<Skin>,
}

/// What a level picture of people shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    /// Cards of townspeople; soldiers with shields; men in togas.
    Town,
    Soldiers,
    Togas,
    /// Crude folded bodies of townsmen, and of soldiers.
    TownBodies,
    SoldierBodies,
}

/// The pictures of people that have 3D people to take their place, by
/// content id: the Forum by night and by day, and a hall at dusk. Not here:
/// the spectators in the stands of the arenas and the circus (they cheer;
/// `crate::crowd` does the Colosseum's), the rowers and the pair of officers
/// (nobody on the disc stands in for them), and the bodies in the cells.
const PICTURES: &[(u64, Picture)] = &[
    (0xdc510f6cff9c0874, Picture::Town),
    (0xa9a8142313336940, Picture::Town),
    (0x530340eb2c0a8b38, Picture::Town),
    (0xc3c358276578b454, Picture::Town),
    (0x7fe7a9456f1ded8d, Picture::Town),
    (0xa4dac29f3428cfaa, Picture::Soldiers),
    (0x43983e227cb72dc5, Picture::Togas),
    (0x4be10e1d91c62aab, Picture::TownBodies),
    (0xec444fd3c1a73486, Picture::TownBodies),
    (0x24455fe626c88ebd, Picture::TownBodies),
    (0x8929bacbf4413222, Picture::TownBodies),
    (0x894c66f85b8697f1, Picture::SoldierBodies),
    (0x02f6d75603a59583, Picture::SoldierBodies),
];

/// The people picture a level texture is, if any.
pub fn picture(texture: u64) -> Option<Picture> {
    PICTURES.iter().find(|p| p.0 == texture).map(|p| p.1)
}

/// What an area's townspeople look at, and what its soldiers and senators
/// do (points in the level's own space).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Focus {
    pub town: [f32; 3],
    pub guests: [f32; 3],
}

/// The areas with street people: the Forum's and the hall at dusk.
pub const AREAS: [u16; 9] = [0x80, 0x81, 0x82, 0xa0, 0xa2, 0xa4, 0xa6, 0xa7, 0xf4];

/// Where the painted people show it: in the Forum at night the town looks at
/// Caesar's pyre, those on the temple's steps look at the town; by day the
/// town stands around the fights in the middle of the Forum. Elsewhere (a few
/// people each) they look at their own middle.
const FOCUS: &[(u16, Focus)] = {
    const FIGHTS: Focus = Focus { town: [0.0, 0.0, 1500.0], guests: [0.0, 0.0, 1500.0] };
    &[
        (0xa0, Focus { town: [0.0, 0.0, -700.0], guests: [0.0, 0.0, 2000.0] }),
        (0xa4, FIGHTS),
        (0xa6, FIGHTS),
        (0xa7, FIGHTS),
        (0xf4, FIGHTS),
    ]
};

/// What the crowd of `area` looks at, if known.
pub fn focus(area: u16) -> Option<Focus> {
    FOCUS.iter().find(|f| f.0 == area).map(|f| f.1)
}

/// One person's place: the ground under the feet, the way they face (0 is
/// +Z, towards +X), their size and what makes them different.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub pos: [f32; 3],
    pub yaw: f32,
    pub size: f32,
    pub kind: Kind,
    pub seed: u32,
}

/// The people painted on a card, left to right (0..1 of the picture) and
/// whether they stand in the back row.
const TOWN: &[(f32, bool)] = &[
    (0.06, false),
    (0.11, true),
    (0.21, false),
    (0.27, true),
    (0.34, false),
    (0.40, true),
    (0.47, false),
    (0.60, true),
    (0.69, false),
    (0.76, true),
    (0.92, false),
];
const SOLDIERS: &[(f32, bool)] = &[(0.08, false), (0.23, false), (0.38, false), (0.66, false), (0.90, false)];
const TOGAS: &[(f32, bool)] = &[(0.05, true), (0.14, false), (0.24, true), (0.38, false), (0.56, true), (0.67, false), (0.73, true), (0.90, false)];

/// The game's people are this tall (level units), and its cards' front row
/// this much of the card.
const TALL: f32 = 181.0;
const FRONT_ROW: f32 = 0.78;
/// Nobody stands closer to another than this.
const APART: f32 = 54.0;
/// The back row stands this far behind the front one.
const BEHIND: f32 = 36.0;

/// A card: four vertices of a strip, its bottom edge from left to right of
/// the picture.
struct Card {
    left: [f32; 3],
    right: [f32; 3],
    u: [f32; 2],
    height: f32,
}

fn card(q: &[StageVertex]) -> Option<Card> {
    let mut k = [0usize, 1, 2, 3];
    k.sort_by_key(|&i| std::cmp::Reverse(q[i].uv[1]));
    let (mut a, mut b) = (q[k[0]], q[k[1]]);
    if a.uv[0] > b.uv[0] {
        std::mem::swap(&mut a, &mut b);
    }
    let up = (q[k[2]].pos[1] + q[k[3]].pos[1] - a.pos[1] - b.pos[1]) * 0.5;
    let wide = ((b.pos[0] - a.pos[0]).powi(2) + (b.pos[2] - a.pos[2]).powi(2)).sqrt();
    let upright = up > 60.0 && q[k[1]].uv[1] > q[k[2]].uv[1];
    (upright && wide > 20.0 && b.uv[0] > a.uv[0] + 200).then(|| Card {
        left: a.pos,
        right: b.pos,
        u: [a.uv[0] as f32 / 4096.0, b.uv[0] as f32 / 4096.0],
        height: up,
    })
}

/// A flat patch on the ground (the shadow painted under a folded body): its
/// middle.
fn patch(q: &[StageVertex]) -> Option<[f32; 3]> {
    let (lo, hi) = bounds(q);
    let (x, z) = (hi[0] - lo[0], hi[2] - lo[2]);
    (hi[1] - lo[1] < 2.0 && x.max(z) > 40.0 && x.max(z) < 220.0 && x.min(z) > 15.0).then(|| [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5))
}

fn bounds(q: &[StageVertex]) -> ([f32; 3], [f32; 3]) {
    q.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), v| ([0, 1, 2].map(|k| lo[k].min(v.pos[k])), [0, 1, 2].map(|k| hi[k].max(v.pos[k]))))
}

/// The quads of group `group`: four vertices each, at even offsets of a
/// strip.
fn quads(mesh: &StageMesh, group: usize) -> Vec<&[StageVertex]> {
    let mut out = Vec::new();
    for (s, e) in crate::crowd::runs(mesh, group) {
        let mut i = s;
        while i + 4 <= e {
            out.push(&mesh.vertices[i as usize..i as usize + 4]);
            i += 2;
        }
    }
    out
}

/// The patches of a folded-bodies group: strips of just four vertices.
fn patches(mesh: &StageMesh, group: usize) -> Vec<(u32, [f32; 3])> {
    crate::crowd::runs(mesh, group)
        .into_iter()
        .filter(|(s, e)| e - s == 4)
        .filter_map(|(s, e)| patch(&mesh.vertices[s as usize..e as usize]).map(|p| (s, p)))
        .collect()
}

/// Who stands where in `mesh`, whose groups show `pictures`. `focus` is what
/// they look at; without one they look at the middle of the whole crowd.
pub fn people(mesh: &StageMesh, pictures: &[Option<Picture>], focus: Option<Focus>) -> Vec<Spot> {
    let cards: Vec<(Picture, Card)> = pictures
        .iter()
        .enumerate()
        .filter_map(|(g, p)| p.map(|p| (g, p)))
        .filter(|(_, p)| matches!(p, Picture::Town | Picture::Soldiers | Picture::Togas))
        .flat_map(|(g, p)| quads(mesh, g).into_iter().filter_map(move |q| card(q).map(|c| (p, c))))
        .collect();
    let bodies: Vec<(Picture, [f32; 3])> = pictures
        .iter()
        .enumerate()
        .filter_map(|(g, p)| p.map(|p| (g, p)))
        .filter(|(_, p)| matches!(p, Picture::TownBodies | Picture::SoldierBodies))
        .flat_map(|(g, p)| patches(mesh, g).into_iter().map(move |(_, at)| (p, at)))
        .collect();
    let focus = focus.unwrap_or_else(|| {
        let n = cards.len().max(1) as f32;
        let mid = cards.iter().fold([0.0; 3], |a, (_, c)| [0, 1, 2].map(|k| a[k] + (c.left[k] + c.right[k]) * 0.5 / n));
        Focus { town: mid, guests: mid }
    });
    let towards = |at: [f32; 3], p: [f32; 3]| (at[0] - p[0]).atan2(at[2] - p[2]);
    let mut spots = Vec::new();
    // The folded bodies stand in front, where the player looks first: they
    // keep their exact places.
    for (i, (p, at)) in bodies.iter().enumerate() {
        let seed = hash(0xb0d1 ^ (i as u32) << 8 ^ at[0].to_bits());
        let (kind, yaw) = match p {
            Picture::SoldierBodies => (Kind::Guard, towards(focus.town, *at) + std::f32::consts::PI),
            _ => (if unit(seed ^ 1) < 0.2 { Kind::Toga } else { Kind::Man }, towards(focus.town, *at) + (unit(seed ^ 2) - 0.5) * 0.5),
        };
        spots.push(Spot { pos: *at, yaw, size: 0.97 + 0.05 * unit(seed ^ 3), kind, seed });
    }
    for (i, (p, c)) in cards.iter().enumerate() {
        let d = [0, 1, 2].map(|k| c.right[k] - c.left[k]);
        let wide = (d[0] * d[0] + d[2] * d[2]).sqrt();
        let mid = [0, 1, 2].map(|k| (c.left[k] + c.right[k]) * 0.5);
        let look = if *p == Picture::Town { focus.town } else { focus.guests };
        // The card's side towards what they look at.
        let mut n = [-d[2] / wide, d[0] / wide];
        if n[0] * (look[0] - mid[0]) + n[1] * (look[2] - mid[2]) < 0.0 {
            n = [-n[0], -n[1]];
        }
        let row = match p {
            Picture::Soldiers => SOLDIERS,
            Picture::Togas => TOGAS,
            _ => TOWN,
        };
        let size = (c.height * FRONT_ROW / TALL).clamp(0.86, 1.0);
        for (j, &(u, back)) in row.iter().enumerate() {
            let t = (u - c.u[0]) / (c.u[1] - c.u[0]);
            if !(-0.01..=1.01).contains(&t) {
                continue;
            }
            let seed = hash(hash(mid[0].to_bits() ^ mid[2].to_bits().rotate_left(9) ^ i as u32) ^ (j as u32).wrapping_mul(0x85eb_ca6b));
            let soldier = *p == Picture::Soldiers;
            let t = t + if soldier { 0.0 } else { (unit(seed ^ 11) - 0.5) * 16.0 / wide };
            let step = if back { -BEHIND } else { 0.0 } + if soldier { 0.0 } else { (unit(seed ^ 12) - 0.5) * 18.0 };
            let pos = [c.left[0] + d[0] * t + n[0] * step, c.left[1] + d[1] * t, c.left[2] + d[2] * t + n[1] * step];
            let (kind, yaw) = match p {
                Picture::Soldiers => (Kind::Shield, n[0].atan2(n[1])),
                Picture::Togas => (Kind::Toga, towards(look, pos) + (unit(seed ^ 2) - 0.5) * 0.6),
                _ => {
                    let k = unit(seed ^ 1);
                    let kind = if k < 0.20 { Kind::Woman } else if k < 0.30 { Kind::Toga } else { Kind::Man };
                    (kind, towards(look, pos) + (unit(seed ^ 2) - 0.5) * 0.6)
                }
            };
            spots.push(Spot { pos, yaw, size: size * (0.95 + 0.08 * unit(seed ^ 3)), kind, seed });
        }
    }
    // The cards stand closer behind each other than people can: whoever
    // would stand in another is left out.
    let cell = |p: [f32; 3]| ((p[0] / APART).floor() as i32, (p[2] / APART).floor() as i32);
    let mut taken: HashMap<(i32, i32), Vec<[f32; 3]>> = HashMap::new();
    spots.retain(|s| {
        let (x, z) = cell(s.pos);
        let free = (-1..=1).flat_map(|a| (-1..=1).map(move |b| (x + a, z + b))).all(|c| {
            taken.get(&c).map_or(true, |v| v.iter().all(|q| (q[0] - s.pos[0]).powi(2) + (q[2] - s.pos[2]).powi(2) >= APART * APART || (q[1] - s.pos[1]).abs() > TALL))
        });
        if free {
            taken.entry((x, z)).or_default().push(s.pos);
        }
        free
    });
    spots
}

/// `mesh` without its people: the groups that show `pictures` emptied, the
/// ragged black shadows painted under the folded bodies with them (nobody
/// else in the crowd has one).
pub fn without(mesh: &StageMesh, pictures: &[Option<Picture>]) -> StageMesh {
    let mut out = StageMesh::default();
    let mut at = 0usize;
    for (g, &n) in mesh.groups.iter().enumerate() {
        let end = (at + n as usize).min(mesh.vertices.len());
        let start = out.vertices.len();
        match pictures.get(g).copied().flatten() {
            None => {
                out.vertices.extend_from_slice(&mesh.vertices[at..end]);
                // The strip runs on from group to group: this one starts
                // afresh after what was cut.
                if g > 0 && pictures[g - 1].is_some() {
                    for v in out.vertices.iter_mut().skip(start).take(2) {
                        v.rgbf[3] |= 2;
                    }
                }
            }
            Some(_) => {}
        }
        out.groups.push((out.vertices.len() - start) as u32);
        at = end;
    }
    out
}

/// People standing together, drawn as one mesh.
#[derive(Debug, Clone, Default)]
pub struct Block {
    pub spots: Vec<Spot>,
    /// Each one's figure ([`Assets::figures`]).
    pub figures: Vec<usize>,
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}

/// The most people in a block, and the blocks' size (level units).
const BLOCK: usize = 32;
const BLOCK_SIZE: f32 = 500.0;

/// `spots` as blocks of neighbours, each person given a figure of their
/// kind (kinds without one are left out).
pub fn blocks(spots: &[Spot], assets: &Assets) -> Vec<Block> {
    let mut cells: std::collections::BTreeMap<(i32, i32), Block> = Default::default();
    let mut full = Vec::new();
    for s in spots {
        let of: Vec<usize> = (0..assets.figures.len()).filter(|&i| assets.figures[i].kind == s.kind).collect();
        if of.is_empty() {
            continue;
        }
        let k = ((s.pos[0] / BLOCK_SIZE).floor() as i32, (s.pos[2] / BLOCK_SIZE).floor() as i32);
        let b = cells.entry(k).or_default();
        b.spots.push(*s);
        // Nobody next to their double.
        let last = b.figures.len().saturating_sub(5);
        let any = hash(s.seed ^ 0xf1) as usize;
        let pick = (0..of.len()).map(|k| of[(any + k) % of.len()]).find(|f| !b.figures[last..].contains(f));
        b.figures.push(pick.unwrap_or(of[any % of.len()]));
        if b.spots.len() == BLOCK {
            full.push(std::mem::take(b));
        }
    }
    full.extend(cells.into_values().filter(|b| !b.spots.is_empty()));
    for b in &mut full {
        b.lo = [f32::MAX; 3];
        b.hi = [f32::MIN; 3];
        for (s, &f) in b.spots.iter().zip(&b.figures) {
            let r = 60.0 * s.size;
            for k in 0..3 {
                let (down, up) = if k == 1 { (0.0, assets.figures[f].height * s.size) } else { (r, r) };
                b.lo[k] = b.lo[k].min(s.pos[k] - down);
                b.hi[k] = b.hi[k].max(s.pos[k] + up);
            }
        }
    }
    full
}

/// A block's people in the level's space: far off one mesh on the shared
/// picture (`None`), up close one per picture. Joint 0 stands still; person
/// `k` has joints `1 + 2k` (upper body) and `2 + 2k` (head).
pub fn join(block: &Block, assets: &Assets, near: bool) -> Vec<(Option<u64>, ModelMesh)> {
    let mut out: Vec<(Option<u64>, ModelMesh)> = Vec::new();
    for (k, (s, &f)) in block.spots.iter().zip(&block.figures).enumerate() {
        let fig = &assets.figures[f];
        let (sin, cos) = s.yaw.sin_cos();
        let turn = |v: [f32; 3]| [v[0] * cos + v[2] * sin, v[1], v[2] * cos - v[0] * sin];
        let joint = |a: u32| if a == 0 { 0 } else { a + 8 * k as u32 };
        let mut add = |picture: Option<u64>, from: &ModelMesh| {
            let i = out.iter().position(|m| m.0 == picture).unwrap_or_else(|| {
                out.push((picture, ModelMesh::default()));
                out.len() - 1
            });
            let m = &mut out[i].1;
            m.vertices.extend(from.vertices.iter().map(|v| {
                let mut v = *v;
                let p = turn(v.pos);
                v.pos = [0, 1, 2].map(|i| p[i] * s.size + s.pos[i]);
                v.normal = turn(v.normal);
                v.mat_a = joint(v.mat_a);
                v.mat_b = joint(v.mat_b);
                v
            }));
            m.batches.extend_from_slice(&from.batches);
        };
        if near {
            for (id, m) in &fig.near {
                add(Some(*id), m);
            }
        } else {
            add(None, &fig.far);
        }
    }
    out
}

/// `m`, turned about `at` instead of the origin.
fn about(at: [f32; 3], m: &Mat4) -> Mat4 {
    mul(&mul(&translate(at), m), &translate(at.map(|x| -x)))
}

/// The block's joint matrices at `t` seconds: everyone shifts their weight a
/// little and looks around now and then, each in their own time.
pub fn pose(block: &Block, assets: &Assets, t: f32) -> Vec<Mat4> {
    let mut out = Vec::with_capacity(1 + 2 * block.spots.len());
    out.push(ident());
    for (s, &f) in block.spots.iter().zip(&block.figures) {
        let fig = &assets.figures[f];
        let (sin, cos) = s.yaw.sin_cos();
        let place = |v: [f32; 3]| [(v[0] * cos + v[2] * sin) * s.size + s.pos[0], v[1] * s.size + s.pos[1], (v[2] * cos - v[0] * sin) * s.size + s.pos[2]];
        let soldier = matches!(s.kind, Kind::Shield | Kind::Guard);
        let (sway, look) = if soldier { (0.35, 0.3) } else { (1.0, 1.0) };
        let own = 30.0 * unit(s.seed ^ 21);
        let speed = 0.8 + 0.5 * unit(s.seed ^ 22);
        let (a, b) = (((t + own) * 0.9 * speed).sin() * 0.022 * sway, ((t + own * 1.7) * 0.61 * speed).sin() * 0.026 * sway);
        let lean = about(place(fig.hips), &mul(&rot(0, a), &rot(2, b)));
        // A look to one side, held, then on to the next.
        let spell = 4.0 + 5.0 * unit(s.seed ^ 23);
        let at = (t + own) / spell;
        let side = |k: f32| {
            let x = unit(s.seed ^ (k as i32 as u32).wrapping_mul(0x2545_f491)) - 0.5;
            // Mostly straight ahead.
            x * x.abs() * 4.0 * 0.8 * look
        };
        let k = at.floor();
        let mix = ((at - k) * spell / 0.9).clamp(0.0, 1.0);
        let mix = mix * mix * (3.0 - 2.0 * mix);
        let yaw = side(k - 1.0) + (side(k) - side(k - 1.0)) * mix;
        out.push(lean);
        out.push(mul(&lean, &about(place(fig.neck), &rot(1, yaw))));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crowd::apply;
    use crate::items::ModelVertex;

    fn v(x: f32, y: f32, z: f32, u: f32, vv: f32, f: u8) -> StageVertex {
        StageVertex { pos: [x, y, z], uv: [(u * 4096.0) as u16, (vv * 4096.0) as u16], rgbf: [128, 128, 128, f] }
    }

    fn a_card(x: f32, z: f32) -> [StageVertex; 4] {
        [v(x, 220.0, z, 0.0, 0.25, 2), v(x, 0.0, z, 0.0, 0.5, 2), v(x + 450.0, 220.0, z, 1.0, 0.25, 0), v(x + 450.0, 0.0, z, 1.0, 0.5, 0)]
    }

    fn at(p: [f32; 3]) -> Focus {
        Focus { town: p, guests: p }
    }

    fn assets() -> Assets {
        let m = ModelMesh {
            vertices: (0..3).map(|i| ModelVertex { pos: [0.0, 60.0 * i as f32, 10.0], mat_a: 4 * i, normal: [0.0, 0.0, 1.0], mat_b: 0, uv: [0, 0], h: if i < 2 { 0x81f } else { 31 } }).collect(),
            batches: vec![3],
        };
        let f = |kind| Figure { kind, near: vec![(1, m.clone())], far: m.clone(), height: 180.0, hips: [0.0, 110.0, 0.0], neck: [0.0, 154.0, 0.0] };
        Assets { figures: vec![f(Kind::Man), f(Kind::Woman), f(Kind::Toga)], ..Default::default() }
    }

    #[test]
    fn a_card_becomes_people_looking_at_the_focus() {
        let mesh = StageMesh { vertices: a_card(0.0, 100.0).to_vec(), groups: vec![4] };
        let p = people(&mesh, &[Some(Picture::Town)], Some(at([225.0, 0.0, -900.0])));
        assert!(p.len() >= 5 && p.len() <= TOWN.len(), "{}", p.len());
        for (i, a) in p.iter().enumerate() {
            // Facing -Z, give or take.
            assert!(a.yaw.cos() < -0.7, "{a:?}");
            assert!((a.pos[2] - 100.0).abs() < 60.0 && a.pos[1] == 0.0);
            for b in &p[..i] {
                assert!((a.pos[0] - b.pos[0]).hypot(a.pos[2] - b.pos[2]) >= APART);
            }
        }
    }

    #[test]
    fn cut_leaves_only_the_walls() {
        let mut vs = vec![v(0.0, 0.0, 0.0, 0.0, 0.0, 2), v(1.0, 0.0, 0.0, 0.0, 0.0, 2), v(0.0, 1.0, 0.0, 0.0, 0.0, 0)];
        vs.extend(a_card(0.0, 100.0));
        // A folded body: its shadow on the ground and a triangle of it.
        vs.extend([v(0.0, 5.0, 0.0, 0.0, 0.0, 2), v(0.0, 5.0, 45.0, 0.0, 0.0, 2), v(80.0, 5.0, 0.0, 0.0, 0.0, 0), v(80.0, 5.0, 45.0, 0.0, 0.0, 0)]);
        vs.extend([v(20.0, 5.0, 20.0, 0.0, 0.0, 2), v(60.0, 5.0, 20.0, 0.0, 0.0, 2), v(40.0, 180.0, 20.0, 0.0, 0.0, 0)]);
        vs.extend([v(9.0, 0.0, 0.0, 0.0, 0.0, 0), v(9.0, 1.0, 0.0, 0.0, 0.0, 0), v(8.0, 0.0, 0.0, 0.0, 0.0, 0)]);
        let mesh = StageMesh { vertices: vs, groups: vec![3, 4, 7, 3] };
        let pics = [None, Some(Picture::Town), Some(Picture::SoldierBodies), None];
        let c = without(&mesh, &pics);
        assert_eq!(c.groups, vec![3, 0, 0, 3]);
        // The last wall closes no triangle with what was cut before it.
        assert_eq!(c.vertices[3].rgbf[3] & 2, 2);
        assert_eq!(c.vertices[4].rgbf[3] & 2, 2);
        let p = people(&mesh, &pics, Some(at([0.0, 0.0, -900.0])));
        assert_eq!(p[0].kind, Kind::Guard);
        assert_eq!(p[0].pos, [40.0, 5.0, 22.5]);
        // The guard looks the other way.
        assert!(p[0].yaw.cos() > 0.7);
    }

    #[test]
    fn joined_people_stand_in_their_places() {
        let a = assets();
        let mesh = StageMesh { vertices: a_card(0.0, 100.0).to_vec(), groups: vec![4] };
        let spots = people(&mesh, &[Some(Picture::Town)], None);
        let bs = blocks(&spots, &a);
        assert_eq!(bs.iter().map(|b| b.spots.len()).sum::<usize>(), spots.len());
        for b in &bs {
            let far = join(b, &a, false);
            assert_eq!((far.len(), far[0].0), (1, None));
            let near = join(b, &a, true);
            assert_eq!((near.len(), near[0].0), (1, Some(1)));
            assert_eq!(near[0].1, far[0].1);
            let m = &near[0].1;
            assert_eq!(m.vertices.len(), 3 * b.spots.len());
            let j = pose(b, &a, 12.3);
            assert_eq!(j.len(), 1 + 2 * b.spots.len());
            for (i, x) in m.vertices.iter().enumerate() {
                let s = b.spots[i / 3];
                assert!(((x.mat_a / 4) as usize) < j.len());
                let p = apply(&j[(x.mat_a / 4) as usize], x.pos);
                // Nobody leans far.
                assert!((p[0] - s.pos[0]).hypot(p[2] - s.pos[2]) < 20.0, "{p:?} {s:?}");
                for k in 0..3 {
                    assert!(p[k] > b.lo[k] - 1.0 && p[k] < b.hi[k] + 1.0);
                }
            }
        }
    }

    #[cfg(feature = "rt")]
    #[test]
    fn pictures_are_people_pictures() {
        for (id, _) in PICTURES {
            assert!(crate::rt::people::figure(*id).is_some(), "{id:x}");
        }
        assert_eq!(picture(0x0a3a508ef3000000), None);
    }
}
