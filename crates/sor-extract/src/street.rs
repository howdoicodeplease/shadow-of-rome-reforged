//! The 3D people of street and square crowds (`sor_native::street`): the
//! game's own townspeople and legionaries, dressed and posed.
//!
//! The game dresses its townspeople the same way: a body model with a tunic,
//! toga or dress model on the same skeleton. They are the people who stand in
//! front of the painted crowd in the Forum, so the two match.

use std::collections::HashMap;
use std::path::Path;

use sor_native::crowd::{self as cr, Texture};
use sor_native::items::{Mat4, ModelMesh, ModelVertex};
use sor_native::street::{Assets, Figure, Kind};

use crate::crowd::{append, atlas, onto_atlas};
use crate::{hdmesh, model, oim, pack};

/// The one texture every street person draws with.
pub const ATLAS_ID: u64 = 0xc20d_57ee_7000_0001;

/// A model in IMAGE0 (file, group, id): the files that hold it, first found
/// first.
struct Source {
    files: &'static [usize],
    group: u8,
    id: u8,
}

const MAN: Source = Source { files: &[399, 299], group: 0x01, id: 0x01 };
const WOMAN: Source = Source { files: &[399], group: 0x01, id: 0x08 };
const LEGIONARY: Source = Source { files: &[400, 331], group: 0x02, id: 0x09 };
const TUNIC: Source = Source { files: &[399, 299], group: 0x04, id: 0x80 };
const TOGA: Source = Source { files: &[399, 299], group: 0x04, id: 0x81 };
const DRESS: Source = Source { files: &[399, 310], group: 0x04, id: 0x83 };
const HELMET: Source = Source { files: &[400], group: 0x04, id: 0x91 };
const SHIELD: Source = Source { files: &[400], group: 0x04, id: 0x92 };

/// A model read from the disc.
struct Loaded {
    groups: Vec<hdmesh::Group>,
    images: Vec<oim::Image>,
    parents: Vec<Option<usize>>,
    bind: Vec<[f32; 3]>,
}

fn read(game: &Path, s: &Source, packs: &mut HashMap<usize, Vec<pack::Part>>) -> Option<Loaded> {
    s.files.iter().find_map(|&f| {
        let parts = packs.entry(f).or_insert_with(|| {
            std::fs::read(game.join("IMAGE0").join(format!("{f:04}.bin"))).ok().and_then(|b| pack::link(&b)).unwrap_or_default()
        });
        let m = parts.iter().find(|p| p.kind == 0x84 && p.group == s.group && p.id == s.id && model::is_model(&p.data))?;
        let t = parts.iter().find(|p| p.kind == 0x80 && p.group == s.group && p.id == s.id && oim::is_oim(&p.data))?;
        let parsed = model::parse(&m.data)?;
        let groups = hdmesh::groups(&m.data);
        (!groups.is_empty()).then(|| Loaded {
            groups,
            images: oim::decode(&t.data),
            parents: parsed.joints.iter().map(|j| j.parent).collect(),
            bind: model::joint_world(&parsed.joints),
        })
    })
}

/// The parts of a model worn in one palette, with what they hide.
struct Worn<'a> {
    from: &'a Loaded,
    parts: &'a [usize],
    palette: usize,
    /// Where its joint 0 goes (things held or worn on one joint).
    on: Option<(usize, Mat4)>,
    /// Skin under clothes (bind pose): not drawn.
    hidden: fn([f32; 3]) -> bool,
}

fn nothing(_: [f32; 3]) -> bool {
    false
}

fn under_tunic(p: [f32; 3]) -> bool {
    let x = p[0].abs();
    p[1] > -56.0 && x < 47.0 && (p[1] < 22.0 || (x > 15.0 && p[1] < 52.0))
}

fn under_toga(p: [f32; 3]) -> bool {
    let x = p[0].abs();
    p[1] > -50.0 && x < 47.0 && (p[1] < 22.0 || (x > 15.0 && p[1] < 52.0))
}

fn under_dress(p: [f32; 3]) -> bool {
    p[1] > -88.0 && p[1] < 24.0 && p[0].abs() < 38.0
}

/// `m` without the triangles `drop` names (by centroid) and the vertices
/// only they used.
fn cull(m: &ModelMesh, drop: fn([f32; 3]) -> bool) -> ModelMesh {
    let mut out = ModelMesh::default();
    let mut at = 0usize;
    for &n in &m.batches {
        let vs = &m.vertices[at..(at + n as usize).min(m.vertices.len())];
        at += n as usize;
        let shown = |i: usize| {
            i >= 2 && vs[i].h & 0x800 == 0 && {
                let c = [0, 1, 2].map(|k| (vs[i - 2].pos[k] + vs[i - 1].pos[k] + vs[i].pos[k]) / 3.0);
                !drop(c)
            }
        };
        let start = out.vertices.len();
        for (i, v) in vs.iter().enumerate() {
            let s = [i, i + 1, i + 2].map(|k| k < vs.len() && shown(k));
            if s.iter().any(|&x| x) {
                let mut v = *v;
                if s[0] {
                    v.h &= !0x800;
                } else {
                    v.h |= 0x800;
                }
                out.vertices.push(v);
            }
        }
        let kept = out.vertices.len() - start;
        if kept > 0 {
            out.batches.push(kept as u32);
        }
    }
    out
}

/// Weights of a vertex's two joints, 0..1.
fn weights(v: &ModelVertex) -> (f32, f32) {
    let (a, b) = ((v.h & 31) as f32, ((v.h >> 5) & 31) as f32);
    if v.mat_b == 0 || a + b <= 0.0 {
        (1.0, 0.0)
    } else {
        (a / (a + b), b / (a + b))
    }
}

/// `m` moved to its pose, its vertices left on the street people's three
/// joints (`region` of each joint: 0 still, 1 upper body, 2 head).
fn settle(m: &mut ModelMesh, pose: &[Mat4], region: &[u32]) {
    for v in &mut m.vertices {
        let (wa, wb) = weights(v);
        let last = pose.len() - 1;
        let (ja, jb) = (((v.mat_a / 4) as usize).min(last), ((v.mat_b / 4) as usize).min(last));
        let mix = |x: [f32; 3], y: [f32; 3]| [0, 1, 2].map(|k| x[k] * wa + y[k] * wb);
        let turn = |m: &Mat4, n: [f32; 3]| [0, 1, 2].map(|r| m[0][r] * n[0] + m[1][r] * n[1] + m[2][r] * n[2]);
        v.pos = mix(cr::apply(&pose[ja], v.pos), cr::apply(&pose[jb], v.pos));
        let n = mix(turn(&pose[ja], v.normal), turn(&pose[jb], v.normal));
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
        v.normal = n.map(|x| x / l);
        let (mut ra, mut rb) = (region[ja], region[jb]);
        let (mut a, mut b) = (v.h & 31, (v.h >> 5) & 31);
        if wb == 0.0 || ra == rb {
            (rb, a, b) = (0, 31, 0);
        } else if rb == 0 {
            // B = 0 means "A alone": the still joint goes first.
            std::mem::swap(&mut ra, &mut rb);
            std::mem::swap(&mut a, &mut b);
        }
        v.mat_a = ra * 4;
        v.mat_b = rb * 4;
        v.h = (v.h & !0x3ff) | a | (b << 5);
    }
}

/// Which of the street people's joints each of a skeleton's joints moves
/// with.
fn regions(parents: &[Option<usize>], bind: &[[f32; 3]], chest: usize, head: usize) -> Vec<u32> {
    (0..bind.len())
        .map(|j| {
            let mut k = Some(j);
            while let Some(x) = k {
                if x == head {
                    return 2;
                }
                if x == chest {
                    return 1;
                }
                k = parents[x];
            }
            0
        })
        .collect()
}

/// How the arms hang: degrees down from the T-pose, elbow bend, for the left
/// (+X) and right arm.
type Arms = [(f32, f32, f32); 2];

/// Joint matrices (bind space to posed) with the arms down.
fn stand(m: &Loaded, rig: &cr::Rig, arms: &Arms) -> Vec<Mat4> {
    let n = m.bind.len();
    let mut local = vec![cr::ident(); n];
    for (side, sign) in [(0usize, 1.0f32), (1, -1.0)] {
        let Some((upper, elbow)) = rig.arms[side] else { continue };
        let (down, forward, bend) = arms[side];
        let (down, forward, bend) = (down.to_radians(), forward.to_radians(), bend.to_radians());
        // Down about Z, then the whole arm forward about X.
        local[upper] = cr::mul(&cr::rot(0, -forward), &cr::rot(2, -sign * down));
        // The forearm swings forward: about Y in the arm's T-pose.
        local[elbow] = cr::rot(1, -sign * bend);
    }
    let mut world: Vec<Mat4> = Vec::with_capacity(n);
    for j in 0..n {
        let (pw, pb) = m.parents[j].filter(|&p| p < j).map_or((cr::ident(), [0.0; 3]), |p| (world[p], m.bind[p]));
        let off = [0, 1, 2].map(|k| m.bind[j][k] - pb[k]);
        world.push(cr::mul(&cr::mul(&pw, &cr::translate(off)), &local[j]));
    }
    world.iter().zip(&m.bind).map(|(w, b)| cr::mul(w, &cr::translate(b.map(|x| -x)))).collect()
}

/// One figure's mesh (per picture) from what it is made of and wears.
fn dress(pose: &[Mat4], region: &[u32], worn: &[Worn], textures: &mut Vec<Texture>) -> Vec<(ModelMesh, u64)> {
    let mut out: Vec<(ModelMesh, u64)> = Vec::new();
    for w in worn {
        for g in w.from.groups.iter().filter(|g| w.parts.contains(&g.part)) {
            let pix = g.texture.0 as usize;
            let palette = w.palette.max(g.texture.1 as usize);
            let Some(img) = w.from.images.iter().find(|i| i.pix == pix && i.palette == palette).or_else(|| w.from.images.iter().find(|i| i.pix == pix)) else {
                continue;
            };
            let mut m = cull(&g.mesh, w.hidden);
            if m.vertices.is_empty() {
                continue;
            }
            if let Some((joint, at)) = &w.on {
                // Held: all of it on one joint of the body.
                for v in &mut m.vertices {
                    v.pos = cr::apply(at, v.pos);
                    v.normal = [0, 1, 2].map(|r| at[0][r] * v.normal[0] + at[1][r] * v.normal[1] + at[2][r] * v.normal[2]);
                    v.mat_a = *joint as u32 * 4;
                    v.mat_b = 0;
                    v.h = (v.h & !0x3ff) | 31;
                }
            }
            settle(&mut m, pose, region);
            if !textures.iter().any(|t| t.id == img.id) {
                textures.push(Texture { id: img.id, width: img.width, height: img.height, texels: img.texels.clone() });
            }
            match out.iter_mut().find(|(_, id)| *id == img.id) {
                Some((a, _)) => append(a, &m),
                None => out.push((m, img.id)),
            }
        }
    }
    out
}

struct Raw {
    kind: Kind,
    near: Vec<(ModelMesh, u64)>,
    far: Vec<(ModelMesh, u64)>,
    hips: [f32; 3],
    neck: [f32; 3],
}

/// A body ready to be dressed: its rig, regions.
struct Model {
    m: Loaded,
    rig: cr::Rig,
    region: Vec<u32>,
    hips: [f32; 3],
    neck: [f32; 3],
}

fn prepare(m: Loaded) -> Option<Model> {
    let ys = || m.groups.iter().flat_map(|g| g.mesh.vertices.iter().map(|v| v.pos[1]));
    let p = cr::Person {
        parents: m.parents.clone(),
        bind: m.bind.clone(),
        min_y: ys().fold(f32::MAX, f32::min),
        max_y: ys().fold(f32::MIN, f32::max),
        ..Default::default()
    };
    let rig = cr::Rig::find(&p);
    let (chest, head) = (rig.chest?, rig.head?);
    let region = regions(&m.parents, &m.bind, chest, head);
    let (hips, neck) = (m.bind[chest], m.bind[head]);
    Some(Model { m, rig, region, hips, neck })
}

/// The tunics' and dresses' palettes, as often as they are worn: mostly
/// undyed grey and cream wool, like the painted crowds.
const TUNICS: [usize; 12] = [0, 2, 0, 4, 2, 0, 1, 2, 3, 0, 4, 2];
const GOWNS: [usize; 6] = [0, 3, 4, 0, 1, 2];

const MAN_HEADS: [(usize, usize); 6] = [(0, 1), (2, 3), (4, 5), (6, 7), (9, 10), (12, 13)];
const WOMAN_HEADS: [(&[usize], &[usize]); 6] = [
    (&[3, 4, 5, 6, 7], &[38, 39, 40]),
    (&[8, 9, 10, 11, 12, 13, 14], &[41, 42, 43]),
    (&[15, 16, 17, 18, 19], &[44, 45, 46]),
    (&[20, 21, 22, 23], &[47, 48, 49]),
    (&[24, 25, 26, 27, 28, 29], &[50, 51, 52]),
    (&[30, 31, 32, 33, 34, 35, 36], &[53, 54, 55, 56]),
];

/// Loads the street people from `game` (the folder with `IMAGE0`); what is
/// missing is left out.
pub fn load(game: &Path) -> Assets {
    let mut packs = HashMap::new();
    let mut textures: Vec<Texture> = Vec::new();
    let mut raw: Vec<Raw> = Vec::new();
    let mut get = |s: &Source| read(game, s, &mut packs);
    let (tunic, toga, gown) = (get(&TUNIC), get(&TOGA), get(&DRESS));
    // (down, forward, elbow bend) of each arm.
    let calm: [Arms; 3] = [
        [(76.0, 2.0, 14.0), (74.0, -3.0, 18.0)],
        [(70.0, 6.0, 34.0), (77.0, 0.0, 10.0)],
        [(78.0, -4.0, 8.0), (70.0, 8.0, 30.0)],
    ];
    if let Some(b) = get(&MAN).and_then(prepare) {
        // Tunics: every head, the five colours in turn; togas: half as many.
        let wear = tunic.iter().map(|t| (t, Kind::Man, &[0usize][..], &[1usize][..], TUNICS.len(), under_tunic as fn([f32; 3]) -> bool));
        let wear = wear.chain(toga.iter().map(|t| (t, Kind::Toga, &[0usize][..], &[1usize, 2][..], 5, under_toga as _)));
        for (t, kind, hi, lo, count, hidden) in wear {
            let colours: &[usize] = if kind == Kind::Man { &TUNICS } else { &[0, 1, 2] };
            for k in 0..count {
                let (hh, hl) = MAN_HEADS[(k + k / 6) % 6];
                let pose = stand(&b.m, &b.rig, &calm[k % 3]);
                let mut make = |body: usize, head: usize, cloth: &[usize]| {
                    let worn = [
                        Worn { from: &b.m, parts: &[body], palette: 0, on: None, hidden },
                        Worn { from: &b.m, parts: &[head], palette: 0, on: None, hidden: nothing },
                        Worn { from: t, parts: cloth, palette: colours[k % colours.len()], on: None, hidden: nothing },
                    ];
                    dress(&pose, &b.region, &worn, &mut textures)
                };
                let (near, far) = (make(16, hh, hi), make(17, hl, lo));
                raw.push(Raw { kind, near, far, hips: b.hips, neck: b.neck });
            }
        }
    }
    if let (Some(b), Some(t)) = (get(&WOMAN).and_then(prepare), &gown) {
        for (k, (hh, hl)) in WOMAN_HEADS.iter().enumerate() {
            let pose = stand(&b.m, &b.rig, &calm[k % 3]);
            let mut make = |body: &[usize], head: &[usize], cloth: usize| {
                let worn = [
                    Worn { from: &b.m, parts: body, palette: 0, on: None, hidden: under_dress },
                    Worn { from: &b.m, parts: head, palette: 0, on: None, hidden: nothing },
                    Worn { from: t, parts: &[cloth], palette: GOWNS[k % GOWNS.len()], on: None, hidden: nothing },
                ];
                dress(&pose, &b.region, &worn, &mut textures)
            };
            let (near, far) = (make(&[0, 1, 2], hh, 0), make(&[37], hl, 0));
            raw.push(Raw { kind: Kind::Woman, near, far, hips: b.hips, neck: b.neck });
        }
    }
    legionaries(&mut get, &mut raw, &mut textures);

    // One picture for everyone.
    let mut out = Assets::default();
    if raw.is_empty() {
        return out;
    }
    let (mut big, at) = atlas(&textures);
    big.id = ATLAS_ID;
    for r in raw {
        let mut near = onto_atlas(&r.near, &at, big.width, big.height);
        let mut far = onto_atlas(&r.far, &at, big.width, big.height);
        let (lo, hi) = near.vertices.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v.pos[1]), b.max(v.pos[1])));
        if near.vertices.is_empty() || far.vertices.is_empty() {
            continue;
        }
        for v in near.vertices.iter_mut().chain(&mut far.vertices) {
            v.pos[1] -= lo;
        }
        let up = |p: [f32; 3]| [p[0], p[1] - lo, p[2]];
        out.figures.push(Figure { kind: r.kind, near, far, height: hi - lo, hips: up(r.hips), neck: up(r.neck) });
    }
    out.texture = Some(big);
    out
}

/// A legionary's spear: a thin shaft and a point, on its own small picture.
fn spear(foot: [f32; 3], length: f32) -> (ModelMesh, Texture) {
    // Wood on the left half, iron on the right.
    let texels = (0..64u32).map(|i| if i % 8 < 4 { 0x80_1b_2a_3a + (i / 8 % 3) * 0x02_03_04 } else { 0x80_46_44_42 }).collect();
    let picture = Texture { id: ATLAS_ID ^ 0x5bea, width: 8, height: 8, texels };
    let mut m = ModelMesh::default();
    let point = 22.0;
    for (y0, y1, r0, r1, u) in [(0.0, length - point, 1.5, 1.2, 1000u16), (length - point, length, 2.6, 0.1, 3000)] {
        let start = m.vertices.len();
        for j in 0..=3 {
            let a = j as f32 / 3.0 * std::f32::consts::TAU;
            let n = [a.sin(), 0.0, a.cos()];
            for (y, r, v) in [(y1, r1, 0u16), (y0, r0, 4095)] {
                let pos = [foot[0] + n[0] * r, foot[1] + y, foot[2] + n[2] * r];
                m.vertices.push(ModelVertex { pos, mat_a: 0, normal: n, mat_b: 0, uv: [u, v], h: 31 });
            }
        }
        m.vertices[start].h |= 0x800;
        m.vertices[start + 1].h |= 0x800;
        m.batches.push((m.vertices.len() - start) as u32);
    }
    (m, picture)
}

/// The legionaries: with shield and spear (the ranks on the temple steps),
/// and with empty hands (the line in front of the townspeople).
fn legionaries(get: &mut dyn FnMut(&Source) -> Option<Loaded>, raw: &mut Vec<Raw>, textures: &mut Vec<Texture>) {
    let Some(mut b) = get(&LEGIONARY).and_then(prepare) else { return };
    // The skin's alpha is how much it shines, not a cut-out.
    for t in b.m.images.iter_mut().flat_map(|i| &mut i.texels) {
        if t.to_le_bytes()[..3].iter().any(|&c| c >= 6) {
            *t |= 0x80 << 24;
        }
    }
    let (helmet, shield) = (get(&HELMET), get(&SHIELD));
    let (head, chest) = (b.rig.head.unwrap_or(0), b.rig.chest.unwrap_or(0));
    let feet = b.m.groups.iter().flat_map(|g| g.mesh.vertices.iter()).map(|v| v.pos[1]).fold(f32::MAX, f32::min);
    let hat = cr::translate([b.m.bind[head][0], b.m.bind[head][1] + 6.0, b.m.bind[head][2]]);
    // The shield lies on its back in its file: stood up, its boss forward,
    // its rim just off the ground.
    let upright: Mat4 = [[0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [1.0, 0.0, 0.0, 0.0], [14.0, feet + 68.0, 26.0, 1.0]];
    for (kind, arms) in [
        (Kind::Shield, [(66.0, 14.0, 62.0), (62.0, 10.0, 74.0)]),
        (Kind::Guard, [(68.0, 0.0, 22.0), (70.0, 3.0, 18.0)]),
    ] {
        for face in [3usize, 7] {
            let pose = stand(&b.m, &b.rig, &arms);
            let mut make = |parts: &[usize], hat_part: usize, board: usize| {
                let mut worn = vec![Worn { from: &b.m, parts, palette: 0, on: None, hidden: nothing }];
                if let Some(h) = &helmet {
                    worn.push(Worn { from: h, parts: std::slice::from_ref(if hat_part == 0 { &0 } else { &2 }), palette: 0, on: Some((head, hat)), hidden: nothing });
                }
                if let (Some(s), Kind::Shield) = (&shield, kind) {
                    worn.push(Worn { from: s, parts: std::slice::from_ref(if board == 4 { &4 } else { &2 }), palette: 0, on: Some((chest, upright)), hidden: nothing });
                }
                let mut out = dress(&pose, &b.region, &worn, textures);
                if kind == Kind::Shield {
                    let (m, t) = spear([-38.0, feet, 26.0], 236.0);
                    out.push((m, t.id));
                    if !textures.iter().any(|x| x.id == t.id) {
                        textures.push(t);
                    }
                }
                out
            };
            let (near, far) = (make(&[10, face, 9, 11, 16], 2, 2), make(&[19, 9, if face == 3 { 4 } else { 8 }, 26, 27], 2, 4));
            raw.push(Raw { kind, near, far, hips: b.hips, neck: b.neck });
        }
    }
}

#[cfg(test)]
mod tests {
    /// With `SOR_TEST_GAME` (an installed game folder): every kind loads;
    /// `SOR_STREET_DUMP` (a folder): the figures and their picture as files.
    #[test]
    fn loads_street_people() {
        let Some(game) = std::env::var_os("SOR_TEST_GAME") else { return };
        let a = super::load(std::path::Path::new(&game));
        for f in &a.figures {
            eprintln!("{:?} near {} far {} height {:.0}", f.kind, f.near.vertices.len(), f.far.vertices.len(), f.height);
        }
        if let Some(d) = std::env::var_os("SOR_STREET_DUMP") {
            let d = std::path::Path::new(&d);
            std::fs::create_dir_all(d).unwrap();
            let t = a.texture.as_ref().unwrap();
            let mut b: Vec<u8> = [t.width, t.height].iter().flat_map(|x| x.to_le_bytes()).collect();
            b.extend(t.texels.iter().flat_map(|x| x.to_le_bytes()));
            std::fs::write(d.join("atlas.bin"), b).unwrap();
            for (i, f) in a.figures.iter().enumerate() {
                for (n, m) in [("near", &f.near), ("far", &f.far)] {
                    let mut b = Vec::new();
                    let mut at = 0;
                    for &c in &m.batches {
                        for (k, v) in m.vertices[at..at + c as usize].iter().enumerate() {
                            for x in v.pos {
                                b.extend(x.to_le_bytes());
                            }
                            for x in v.uv {
                                b.extend((x as f32 / 4096.0).to_le_bytes());
                            }
                            b.extend((if k < 2 || v.h & 0x800 != 0 { 0.0f32 } else { 1.0 }).to_le_bytes());
                        }
                        at += c as usize;
                    }
                    std::fs::write(d.join(format!("{i:02}_{:?}_{n}.bin", f.kind)), b).unwrap();
                }
            }
        }
    }
}
