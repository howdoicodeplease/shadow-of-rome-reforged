//! Spectator models for the detailed arena crowd (`sor_native::crowd`):
//! the game's own townsfolk, read from `game/IMAGE0`.

use std::collections::HashMap;
use std::path::Path;

use sor_native::crowd::{Assets, Person, Texture};
use sor_native::items::ModelMesh;

use crate::{hdmesh, model, oim, pack};

/// IMAGE0 file, model group and id, and which parts make one person
/// (empty: all of them), with the parts of its low-detail version.
struct Spec {
    file: usize,
    group: u8,
    id: u8,
    variants: &'static [(&'static [usize], &'static [usize])],
    /// Dress the bare-chested body in tunics (see [`TUNICS`]).
    dress: bool,
}

const SPECS: &[Spec] = &[
    // Townsman: full body part 16 with one of six heads (parts 0, 2, 4, 6,
    // 9, 12); the game's low-detail versions are body 17 and heads 1, 3,
    // 5, 7, 10, 13. The model is a bare-chested labourer in a loincloth:
    // dressed here in tunics like the people in the crowd picture.
    Spec {
        file: 299,
        group: 0x01,
        id: 0x01,
        variants: &[(&[16, 0], &[17, 1]), (&[16, 2], &[17, 3]), (&[16, 4], &[17, 5]), (&[16, 6], &[17, 7]), (&[16, 9], &[17, 10]), (&[16, 12], &[17, 13])],
        dress: true,
    },
    // Toga and two robes (heavier models: near spectators only).
    Spec { file: 310, group: 0x02, id: 0x28, variants: &[], dress: false },
    Spec { file: 314, group: 0x02, id: 0x2b, variants: &[], dress: false },
    Spec { file: 401, group: 0x02, id: 0x2a, variants: &[], dress: false },
];

/// Tunic colours as they look in the crowd picture (mostly white and
/// cream wool, some dyed), with how often each is worn.
const TUNICS: &[([u8; 3], u32)] = &[
    ([238, 226, 200], 4),
    ([224, 204, 166], 4),
    ([206, 194, 172], 2),
    ([150, 166, 192], 1),
    ([176, 92, 70], 1),
    ([190, 160, 96], 1),
    ([138, 150, 118], 1),
];

/// One group set (by part numbers) of a model file, joined per texture.
fn build(groups: &[hdmesh::Group], images: &[oim::Image], parts_of: &[usize]) -> Option<(Vec<(u64, ModelMesh)>, f32, f32)> {
    let mut by_tex: Vec<(u64, ModelMesh)> = Vec::new();
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for g in groups.iter().filter(|g| parts_of.is_empty() || parts_of.contains(&g.part)) {
        let (pix, clut) = (g.texture.0 as usize, g.texture.1 as usize);
        let img = images.iter().find(|i| i.pix == pix && i.palette == clut).or_else(|| images.iter().find(|i| i.pix == pix))?;
        for v in &g.mesh.vertices {
            lo = lo.min(v.pos[1]);
            hi = hi.max(v.pos[1]);
        }
        let slot = match by_tex.iter().position(|(id, _)| *id == img.id) {
            Some(k) => k,
            None => {
                by_tex.push((img.id, ModelMesh::default()));
                by_tex.len() - 1
            }
        };
        let mm = &mut by_tex[slot].1;
        mm.vertices.extend_from_slice(&g.mesh.vertices);
        mm.batches.extend_from_slice(&g.mesh.batches);
    }
    (!by_tex.is_empty() && hi > lo).then_some((by_tex, lo, hi))
}

/// The texels a mesh's tunic covers: triangles of the torso and thighs
/// (bind pose: from above the knees to below the shoulders, off the arms),
/// grown by two texels so seams are covered.
fn tunic_mask(meshes: &[&ModelMesh], w: u32, h: u32) -> Vec<bool> {
    let mut mask = vec![false; (w * h) as usize];
    for m in meshes {
        let mut at = 0usize;
        for &n in &m.batches {
            let vs = &m.vertices[at..(at + n as usize).min(m.vertices.len())];
            at += n as usize;
            for i in 2..vs.len() {
                if vs[i].h & 0x800 != 0 {
                    continue;
                }
                let t = [vs[i - 2], vs[i - 1], vs[i]];
                let c = [(t[0].pos[0] + t[1].pos[0] + t[2].pos[0]) / 3.0, (t[0].pos[1] + t[1].pos[1] + t[2].pos[1]) / 3.0];
                if !(c[1] > -48.0 && c[1] < 37.0 && c[0].abs() < 27.0) {
                    continue;
                }
                let uv: Vec<[f32; 2]> = t.iter().map(|v| [(v.uv[0] as f32 / 4096.0).rem_euclid(1.0) * w as f32, (v.uv[1] as f32 / 4096.0).rem_euclid(1.0) * h as f32]).collect();
                let (x0, x1) = (uv.iter().map(|p| p[0]).fold(f32::MAX, f32::min), uv.iter().map(|p| p[0]).fold(f32::MIN, f32::max));
                let (y0, y1) = (uv.iter().map(|p| p[1]).fold(f32::MAX, f32::min), uv.iter().map(|p| p[1]).fold(f32::MIN, f32::max));
                let edge = |a: [f32; 2], b: [f32; 2], p: [f32; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
                let area = edge(uv[0], uv[1], uv[2]);
                if area.abs() < 1e-6 {
                    continue;
                }
                for y in (y0.floor().max(0.0) as u32)..=(y1.ceil().min(h as f32 - 1.0) as u32) {
                    for x in (x0.floor().max(0.0) as u32)..=(x1.ceil().min(w as f32 - 1.0) as u32) {
                        let p = [x as f32 + 0.5, y as f32 + 0.5];
                        let (a, b, cc) = (edge(uv[1], uv[2], p) / area, edge(uv[2], uv[0], p) / area, edge(uv[0], uv[1], p) / area);
                        if a >= -0.02 && b >= -0.02 && cc >= -0.02 {
                            mask[(y * w + x) as usize] = true;
                        }
                    }
                }
            }
        }
    }
    // Grow by two texels.
    for _ in 0..2 {
        let m0 = mask.clone();
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                if m0[(y as u32 * w + x as u32) as usize] {
                    continue;
                }
                let near = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| {
                    let (nx, ny) = (x + dx, y + dy);
                    nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 && m0[(ny as u32 * w + nx as u32) as usize]
                });
                if near {
                    mask[(y as u32 * w + x as u32) as usize] = true;
                }
            }
        }
    }
    mask
}

/// The body texture with a tunic of colour `c` painted over `mask`: the
/// cloth keeps the original's folds and shading (its brightness against
/// the masked average), at the game's texture scale (0x80 = 1.0, so
/// colours are halved).
fn dress(texels: &[u32], mask: &[bool], c: [u8; 3], seed: u32) -> Vec<u32> {
    let lum = |t: u32| {
        let b = t.to_le_bytes();
        0.3 * b[0] as f32 + 0.59 * b[1] as f32 + 0.11 * b[2] as f32
    };
    let (mut sum, mut n) = (0.0f32, 0.0f32);
    for (t, &m) in texels.iter().zip(mask) {
        if m {
            sum += lum(*t);
            n += 1.0;
        }
    }
    let mean = (sum / n.max(1.0)).max(1.0);
    texels
        .iter()
        .zip(mask)
        .enumerate()
        .map(|(i, (&t, &m))| {
            if !m {
                return t;
            }
            let shade = (lum(t) / mean).clamp(0.55, 1.35);
            // A little weave noise.
            let mut x = (i as u32) ^ seed.wrapping_mul(0x9e37_79b9);
            x = x.wrapping_mul(0x85eb_ca6b);
            x ^= x >> 13;
            let noise = 0.94 + 0.12 * ((x >> 8) & 0xff) as f32 / 255.0;
            let k = 0.5 * shade * noise;
            let ch = |v: u8| ((v as f32 * k).clamp(0.0, 255.0)) as u32;
            ch(c[0]) | (ch(c[1]) << 8) | (ch(c[2]) << 16) | (t & 0xff00_0000)
        })
        .collect()
}

/// Content id for a painted texture (any value no game texture has).
fn dressed_id(base: u64, k: usize) -> u64 {
    (base ^ 0xd2e5_5ed0_0000_0000).rotate_left(7) ^ (k as u64 + 1)
}

/// Loads every spectator model it can find under `game` (the folder with
/// `IMAGE0`); missing files are skipped.
pub fn load(game: &Path) -> Assets {
    let mut out = Assets::default();
    let mut have: HashMap<u64, ()> = HashMap::new();
    for s in SPECS {
        let Ok(b) = std::fs::read(game.join("IMAGE0").join(format!("{:04}.bin", s.file))) else { continue };
        let Some(parts) = pack::link(&b) else { continue };
        let Some(m) = parts.iter().find(|p| p.kind == 0x84 && p.group == s.group && p.id == s.id && model::is_model(&p.data)) else {
            continue;
        };
        let Some(tex) = parts.iter().find(|t| t.kind == 0x80 && t.group == s.group && t.id == s.id && oim::is_oim(&t.data)) else {
            continue;
        };
        let Some(parsed) = model::parse(&m.data) else { continue };
        let images = oim::decode(&tex.data);
        let groups = hdmesh::groups(&m.data);
        if groups.is_empty() {
            continue;
        }
        let parents: Vec<Option<usize>> = parsed.joints.iter().map(|j| j.parent).collect();
        let bind = model::joint_world(&parsed.joints);
        let variants: Vec<(&[usize], &[usize])> = if s.variants.is_empty() { vec![(&[][..], &[][..])] } else { s.variants.to_vec() };
        let mut add_tex = |out: &mut Assets, id: u64, w: u32, h: u32, texels: Vec<u32>| {
            if have.insert(id, ()).is_none() {
                out.textures.push(Texture { id, width: w, height: h, texels });
            }
        };
        // Tunics: one painted body texture per colour, masked from the
        // full and low-detail bodies together.
        let mut tunics: Vec<(u64, u64)> = Vec::new(); // (body id, dressed id) per colour
        if s.dress {
            let body_parts: Vec<usize> = variants.iter().flat_map(|(a, b)| [a[0], b[0]]).collect();
            if let Some((bodies, _, _)) = build(&groups, &images, &body_parts) {
                // The body texture: the one the full body draws with.
                if let Some((bid, _)) = build(&groups, &images, &[variants[0].0[0]]).and_then(|b| b.0.into_iter().next()) {
                    if let Some(img) = images.iter().find(|i| i.id == bid) {
                        let meshes: Vec<&ModelMesh> = bodies.iter().filter(|(id, _)| *id == bid).map(|(_, m)| m).collect();
                        let mask = tunic_mask(&meshes, img.width, img.height);
                        for (k, (c, _)) in TUNICS.iter().enumerate() {
                            let id = dressed_id(bid, k);
                            add_tex(&mut out, id, img.width, img.height, dress(&img.texels, &mask, *c, k as u32));
                            tunics.push((bid, id));
                        }
                    }
                }
            }
        }
        for (vi, (hi_parts, lo_parts)) in variants.iter().enumerate() {
            let Some((hi_m, lo, hi)) = build(&groups, &images, hi_parts) else { continue };
            let lo_m = if lo_parts.is_empty() { None } else { build(&groups, &images, lo_parts) };
            for (id, _) in hi_m.iter().chain(lo_m.iter().flat_map(|l| l.0.iter())) {
                if let Some(img) = images.iter().find(|i| i.id == *id) {
                    add_tex(&mut out, img.id, img.width, img.height, img.texels.clone());
                }
            }
            // Each colour a person of its own (weighted by how often it is
            // worn); undressed models once.
            let outfits: Vec<Option<usize>> = if tunics.is_empty() {
                vec![None]
            } else {
                TUNICS.iter().enumerate().flat_map(|(k, (_, n))| std::iter::repeat_n(Some(k), *n as usize)).collect()
            };
            for (oi, outfit) in outfits.into_iter().enumerate() {
                let swap = |ms: &[(u64, ModelMesh)]| -> Vec<(ModelMesh, u64)> {
                    ms.iter()
                        .map(|(id, m)| {
                            let id = match outfit {
                                Some(k) if tunics[k].0 == *id => tunics[k].1,
                                _ => *id,
                            };
                            (m.clone(), id)
                        })
                        .collect()
                };
                let lod = lo_m.as_ref().map(|(lm, llo, lhi)| {
                    out.people.push(Person {
                        name: format!("{:02x}_{:02x}_{vi}_{oi}_low", s.group, s.id),
                        parents: parents.clone(),
                        bind: bind.clone(),
                        meshes: swap(lm),
                        min_y: *llo,
                        max_y: *lhi,
                        lod: None,
                        low: true,
                    });
                    out.people.len() - 1
                });
                out.people.push(Person {
                    name: format!("{:02x}_{:02x}_{vi}_{oi}", s.group, s.id),
                    parents: parents.clone(),
                    bind: bind.clone(),
                    meshes: swap(&hi_m),
                    min_y: lo,
                    max_y: hi,
                    lod,
                    low: false,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    /// With `SOR_TEST_GAME` set to an installed game folder: every
    /// spectator loads with its arms found.
    #[test]
    fn loads_spectators() {
        let Some(game) = std::env::var_os("SOR_TEST_GAME") else { return };
        let a = super::load(std::path::Path::new(&game));
        for p in &a.people {
            let rig = sor_native::crowd::Rig::find(p);
            let verts: usize = p.meshes.iter().map(|m| m.0.vertices.len()).sum();
            eprintln!("{} joints {} meshes {} verts {} y {:.0}..{:.0} rig {:?}", p.name, p.bind.len(), p.meshes.len(), verts, p.min_y, p.max_y, rig);
            assert!(rig.arms.iter().all(Option::is_some), "{}", p.name);
        }
        assert!(a.people.len() >= 40, "{}", a.people.len());
        eprintln!("{} textures", a.textures.len());
    }
}

#[cfg(test)]
mod picture {
    use sor_native::crowd::*;

    /// With `SOR_TEST_GAME` and `SOR_CROWD_DUMP` (a file): writes every
    /// spectator posed calm and cheering as triangles `x y z` lines, for a
    /// look (one blank line between people).
    #[test]
    fn dump_posed() {
        let (Some(game), Some(dump)) = (std::env::var_os("SOR_TEST_GAME"), std::env::var_os("SOR_CROWD_DUMP")) else { return };
        let a = super::load(std::path::Path::new(&game));
        let mut s = String::new();
        for (k, p) in a.people.iter().enumerate() {
            let rig = Rig::find(p);
            for (row, cheer, t) in [(0.0f32, 0.0f32, 0.0f32), (1.0, 1.0, 0.1), (2.0, 1.0, 0.45)] {
                let place = translate([k as f32 * 120.0, row * -250.0, 0.0]);
                let style = if row == 2.0 { 0.2 } else { 0.8 };
                let m = pose(p, &rig, Mood { t, cheer, style }, &place);
                for (mesh, _) in &p.meshes {
                    let mut at = 0usize;
                    for &b in &mesh.batches {
                        let vs = &mesh.vertices[at..at + b as usize];
                        at += b as usize;
                        let w: Vec<[f32; 3]> = vs
                            .iter()
                            .map(|v| {
                                let wa = ((v.h & 31) << 3) as f32;
                                let wb = (((v.h >> 5) & 31) << 3) as f32;
                                let (ja, jb) = ((v.mat_a / 4) as usize, (v.mat_b / 4) as usize);
                                let pa = apply(&m[ja.min(m.len() - 1)], v.pos);
                                if v.mat_b == 0 || wa + wb <= 0.0 {
                                    return pa;
                                }
                                let pb = apply(&m[jb.min(m.len() - 1)], v.pos);
                                let f = wa / (wa + wb);
                                [pa[0] * f + pb[0] * (1.0 - f), pa[1] * f + pb[1] * (1.0 - f), pa[2] * f + pb[2] * (1.0 - f)]
                            })
                            .collect();
                        for i in 2..vs.len() {
                            if vs[i].h & 0x800 != 0 {
                                continue;
                            }
                            for q in [w[i - 2], w[i - 1], w[i]] {
                                s += &format!("{} {} {}\n", q[0], q[1], q[2]);
                            }
                        }
                    }
                }
            }
        }
        std::fs::write(dump, s).unwrap();
    }
}

#[cfg(test)]
mod bench {
    /// With `SOR_TEST_GAME`: time to pose 800 spectators (release build).
    #[test]
    fn pose_cost() {
        let Some(game) = std::env::var_os("SOR_TEST_GAME") else { return };
        use sor_native::crowd::*;
        let a = super::load(std::path::Path::new(&game));
        let rigs: Vec<Rig> = a.people.iter().map(Rig::find).collect();
        let t0 = std::time::Instant::now();
        let mut sink = 0.0f32;
        for i in 0..800 {
            let k = i % a.people.len();
            let m = pose(&a.people[k], &rigs[k], Mood { t: i as f32 * 0.1, cheer: 0.5, style: 0.3 }, &translate([i as f32, 0.0, 0.0]));
            sink += m[0][3][0];
        }
        eprintln!("800 poses: {:.3} ms ({sink})", t0.elapsed().as_secs_f64() * 1000.0);
    }
}
