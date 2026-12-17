//! Spectator models for the detailed arena crowd (`sor_native::crowd`):
//! the game's own townsfolk, read from `game/IMAGE0`.

use std::collections::HashMap;
use std::path::Path;

use sor_native::crowd::{Assets, Person, Texture};
use sor_native::items::ModelMesh;

use crate::{hdmesh, model, oim, pack};

/// IMAGE0 file, model group and id, and which parts make one person
/// (`None`: all of them).
struct Spec {
    file: usize,
    group: u8,
    id: u8,
    variants: &'static [&'static [usize]],
}

const SPECS: &[Spec] = &[
    // Plebeian: body part 16 with one of six heads (each with its hair).
    Spec { file: 299, group: 0x01, id: 0x01, variants: &[&[16, 0, 1], &[16, 2, 3], &[16, 4, 5], &[16, 6, 7], &[16, 9, 10], &[16, 12, 13]] },
    // Toga and two robes. (The woman in the pink dress, 0438 01/04, stood
    // out too much against the stands.)
    Spec { file: 310, group: 0x02, id: 0x28, variants: &[] },
    Spec { file: 314, group: 0x02, id: 0x2b, variants: &[] },
    Spec { file: 401, group: 0x02, id: 0x2a, variants: &[] },
];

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
        let all: Vec<usize> = (0..parsed.parts.len()).collect();
        let variants: Vec<&[usize]> = if s.variants.is_empty() { vec![&all[..]] } else { s.variants.to_vec() };
        for (vi, parts_of) in variants.iter().enumerate() {
            let mut by_tex: Vec<(u64, ModelMesh)> = Vec::new();
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for g in groups.iter().filter(|g| parts_of.contains(&g.part)) {
                let (pix, clut) = (g.texture.0 as usize, g.texture.1 as usize);
                let Some(img) = images.iter().find(|i| i.pix == pix && i.palette == clut).or_else(|| images.iter().find(|i| i.pix == pix)) else {
                    continue;
                };
                if have.insert(img.id, ()).is_none() {
                    out.textures.push(Texture { id: img.id, width: img.width, height: img.height, texels: img.texels.clone() });
                }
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
            if by_tex.is_empty() || hi <= lo {
                continue;
            }
            out.people.push(Person {
                name: format!("{:02x}_{:02x}_{vi}", s.group, s.id),
                parents: parents.clone(),
                bind: bind.clone(),
                meshes: by_tex.into_iter().map(|(id, m)| (m, id)).collect(),
                min_y: lo,
                max_y: hi,
            });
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
        assert!(a.people.len() >= 9, "{}", a.people.len());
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
