//! Detailed models for the renderer only (`sor_native::hdmesh`): edited
//! glTF exports in a mod's `hd-models` folder (named and laid out as the
//! export names them, exactly as for model swaps) become `.mesh` files in
//! the mod's `hd-meshes` folder, one per original group mesh, named by the
//! original's content hash. The game's files are not changed.
//!
//! Each edited model is built into a model file as a swap would be
//! ([`import::rebuild`]); then the groups of every replaced part are paired
//! with the original's by texture (picture and palette): the first
//! original group of a texture gets the new part's geometry for it, any
//! other original group of the same texture gets a mesh that draws
//! nothing. Geometry with a texture the original part did not use has no
//! draw to ride on and is left out (reported).

use std::collections::HashMap;
use std::path::Path;

use sor_native::hdmesh;
use sor_native::items::{ModelMesh, ModelVertex};

use crate::swap::Swap;
use crate::{import, models};

/// One group of a format-0 model file as the native hook reads it from
/// guest memory (`sor_machine::native::model::load_mesh`).
#[derive(Debug, Clone)]
pub struct Group {
    pub part: usize,
    /// Picture and palette numbers in the model's texture file.
    pub texture: (u8, u8),
    pub mesh: ModelMesh,
}

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

/// Every group of a character/prop model file (format 0), in part order.
/// Empty for level geometry or a damaged file.
pub fn groups(b: &[u8]) -> Vec<Group> {
    fn read(b: &[u8]) -> Option<Vec<Group>> {
        if !crate::model::is_model(b) || b[0x10 + 0x1a] != 0 {
            return None;
        }
        let parts = u16_at(b, 0)? as usize;
        let mut out = Vec::new();
        for part in 0..parts {
            let p = 0x10 + part * 0x50;
            let gt = u32_at(b, p + 0x20)? as usize;
            let gn = *b.get(p + 0x24)? as usize;
            for gi in 0..gn {
                let g = gt + gi * 0x1c;
                let n = u16_at(b, g)? as usize;
                let (vert, norm, tex, mat, matw) =
                    (u32_at(b, g + 4)? as usize, u32_at(b, g + 8)? as usize, u32_at(b, g + 0xc)? as usize, u32_at(b, g + 0x10)? as usize, u32_at(b, g + 0x14)? as usize);
                let f = |o: usize| u32_at(b, o).map(f32::from_bits);
                let mut mesh = ModelMesh::default();
                for i in 0..n {
                    mesh.vertices.push(ModelVertex {
                        pos: [f(vert + i * 12)?, f(vert + i * 12 + 4)?, f(vert + i * 12 + 8)?],
                        mat_a: u32::from(*b.get(mat + i * 2)?),
                        normal: [f(norm + i * 12)?, f(norm + i * 12 + 4)?, f(norm + i * 12 + 8)?],
                        mat_b: u32::from(*b.get(mat + i * 2 + 1)?),
                        uv: [u16_at(b, tex + i * 4)?, u16_at(b, tex + i * 4 + 2)?],
                        h: u32::from(u16_at(b, matw + i * 2)?),
                    });
                }
                let mut left = n as u32;
                while left > 0 {
                    let k = left.min(24);
                    mesh.batches.push(k);
                    left -= k;
                }
                out.push(Group { part, texture: (b[g + 2], b[g + 3]), mesh });
            }
        }
        Some(out)
    }
    read(b).unwrap_or_default()
}

/// A mesh that draws nothing (one triangle with no area): GPU buffers
/// cannot be empty.
fn nothing(like: &ModelMesh) -> ModelMesh {
    let v = like.vertices.first().copied().unwrap_or_default();
    let vs = [ModelVertex { h: 0x800, ..v }, ModelVertex { h: 0x800, ..v }, ModelVertex { h: 0, ..v }];
    ModelMesh { vertices: vs.to_vec(), batches: vec![3] }
}

/// Original group mesh (by hash) -> detailed mesh, for one edited model.
/// `notes`: what could not be carried over.
pub fn pair(original: &[u8], rebuilt: &[u8], notes: &mut Vec<String>) -> Vec<(u64, ModelMesh)> {
    let old = groups(original);
    let new = groups(rebuilt);
    let mut out = Vec::new();
    let parts = old.iter().chain(&new).map(|g| g.part + 1).max().unwrap_or(0);
    for part in 0..parts {
        let o: Vec<&Group> = old.iter().filter(|g| g.part == part).collect();
        let n: Vec<&Group> = new.iter().filter(|g| g.part == part).collect();
        let same = o.len() == n.len() && o.iter().zip(&n).all(|(a, b)| a.texture == b.texture && a.mesh == b.mesh);
        if same {
            continue;
        }
        // The new part's geometry per texture (groups of one texture
        // joined: batch boundaries restart strips, so they join cleanly).
        let mut by_tex: HashMap<(u8, u8), ModelMesh> = HashMap::new();
        for g in &n {
            let m = by_tex.entry(g.texture).or_default();
            m.vertices.extend_from_slice(&g.mesh.vertices);
            m.batches.extend_from_slice(&g.mesh.batches);
        }
        for g in &o {
            let m = by_tex.remove(&g.texture).filter(|m| m.vertices.len() >= 3).unwrap_or_else(|| nothing(&g.mesh));
            out.push((hdmesh::hash(&g.mesh), m));
        }
        for t in by_tex.keys() {
            notes.push(format!("part{part:02}: texture {}/{} is not one the original part uses: left out", t.0, t.1));
        }
    }
    out
}

/// What [`build`] did.
#[derive(Debug, Default, Clone)]
pub struct Outcome {
    pub written: usize,
    pub log: Vec<String>,
    pub errors: Vec<String>,
}

/// Builds the `.mesh` files for every edited model in `swaps` into `out`.
/// `files`, `read`, `names`: as for [`crate::swap::build`].
pub fn build(
    names: &[String],
    files: &[usize],
    read: &mut dyn FnMut(usize) -> Option<Vec<u8>>,
    swaps: &[Swap],
    out: &Path,
    progress: &mut dyn FnMut(usize, usize),
) -> Outcome {
    let mut o = Outcome::default();
    if swaps.is_empty() {
        return o;
    }
    let norm = |s: &str| s.replace('\\', "/").to_ascii_lowercase().trim_matches('/').to_string();
    let wanted: Vec<String> = swaps.iter().map(|s| norm(&s.model)).collect();
    let stem = |m: &str| m.rsplit('/').next().unwrap_or(m).to_string();
    let mut data: HashMap<String, (Vec<u8>, Option<Vec<u8>>)> = HashMap::new();
    let r = models::scan(names, files, read, progress, &mut |f| {
        let m = f.entry.model.to_ascii_lowercase();
        if wanted.iter().any(|w| *w == m || *w == stem(&m)) {
            data.entry(m).or_insert_with(|| (f.link.data.clone(), f.texture.map(|t| t.data.clone())));
        }
        Ok(())
    });
    if let Err(e) = r {
        o.errors.push(e);
        return o;
    }
    if let Err(e) = std::fs::create_dir_all(out) {
        o.errors.push(format!("{}: {e}", out.display()));
        return o;
    }
    for (sw, w) in swaps.iter().zip(&wanted) {
        let mut cands: Vec<String> = data.keys().filter(|m| *m == w).cloned().collect();
        if cands.is_empty() {
            cands = data.keys().filter(|m| stem(m) == *w).cloned().collect();
        }
        cands.sort();
        let model = match cands.len() {
            1 => cands.remove(0),
            0 => {
                o.errors.push(format!("{}: no game model is called {w} (use the name and folder the export gave it)", sw.gltf.display()));
                continue;
            }
            _ => {
                o.errors.push(format!("{}: {w} is the name of several models ({}); put it in the same folder the export did", sw.gltf.display(), cands.join(", ")));
                continue;
            }
        };
        let (raw, tex) = &data[&model];
        let rebuilt = match import::rebuild(raw, tex.as_deref(), &sw.gltf) {
            Ok((b, rep)) => {
                for n in rep.notes {
                    o.log.push(format!("detailed models: {model}: {n}"));
                }
                b
            }
            Err(e) => {
                o.errors.push(format!("{}: {e}", sw.gltf.display()));
                continue;
            }
        };
        let mut notes = Vec::new();
        let pairs = pair(raw, &rebuilt, &mut notes);
        for n in notes {
            o.log.push(format!("detailed models: {model}: {n}"));
        }
        let mut verts = 0;
        for (h, m) in &pairs {
            let p = out.join(hdmesh::file_name(*h));
            match std::fs::write(&p, hdmesh::encode(m)) {
                Ok(()) => {
                    o.written += 1;
                    verts += m.vertices.len();
                }
                Err(e) => o.errors.push(format!("{}: {e}", p.display())),
            }
        }
        o.log.push(format!("detailed models: {model} <- {}: {} group mesh(es), {verts} vertices", sw.gltf.display(), pairs.len()));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-part, one-group model file: 30 vertices, picture 2 palette 0.
    fn file(shift: f32) -> Vec<u8> {
        let n = 30usize;
        let mut b = vec![0u8; 0x10 + 0x50];
        b[0..2].copy_from_slice(&1u16.to_le_bytes());
        b[6] = 1;
        b[0x10 + 0x1a] = 0;
        let gt = b.len();
        b[0x10 + 0x20..0x10 + 0x24].copy_from_slice(&(gt as u32).to_le_bytes());
        b[0x10 + 0x24] = 1;
        b.resize(gt + 0x1c, 0);
        b[gt..gt + 2].copy_from_slice(&(n as u16).to_le_bytes());
        b[gt + 2] = 2;
        let put = |b: &mut Vec<u8>, slot: usize, bytes: Vec<u8>| {
            let at = b.len();
            b[gt + slot..gt + slot + 4].copy_from_slice(&(at as u32).to_le_bytes());
            b.extend(bytes);
        };
        put(&mut b, 4, (0..n).flat_map(|i| [i as f32 + shift, 1.0, 2.0]).flat_map(f32::to_le_bytes).collect());
        put(&mut b, 8, (0..n).flat_map(|_| [0.0f32, 1.0, 0.0]).flat_map(f32::to_le_bytes).collect());
        put(&mut b, 0xc, (0..n).flat_map(|i| [(i * 100) as u16, 7]).flat_map(u16::to_le_bytes).collect());
        put(&mut b, 0x10, (0..n).flat_map(|i| [(i % 3 * 4) as u8, 0]).collect());
        put(&mut b, 0x14, (0..n).flat_map(|i| (if i % 3 == 2 { 0u16 } else { 0x800 }).to_le_bytes()).collect());
        b
    }

    #[test]
    fn groups_read_like_the_native_hook() {
        let g = groups(&file(0.0));
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].texture, (2, 0));
        assert_eq!(g[0].mesh.batches, vec![24, 6]);
        assert_eq!(g[0].mesh.vertices[5].pos, [5.0, 1.0, 2.0]);
        assert_eq!(g[0].mesh.vertices[5].mat_a, 8);
        assert_eq!(g[0].mesh.vertices[4].h, 0x800);
        assert_eq!(g[0].mesh.vertices[5].h, 0);
    }

    #[test]
    fn pairs_changed_parts_by_original_hash() {
        let (a, b) = (file(0.0), file(0.5));
        let mut notes = Vec::new();
        assert!(pair(&a, &a, &mut notes).is_empty());
        let p = pair(&a, &b, &mut notes);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].0, hdmesh::hash(&groups(&a)[0].mesh));
        assert_eq!(p[0].1, groups(&b)[0].mesh);
        assert!(notes.is_empty());
    }
}
