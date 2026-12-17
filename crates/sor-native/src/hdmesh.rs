//! Detailed model meshes drawn by the renderer only ("Detailed models",
//! F1 > Display): a model part's group mesh, as the native hook reads it
//! from the game (`ModelMesh`), is swapped for a higher-detail one when a
//! mod's `hd-meshes` folder holds one for it. The game itself still loads,
//! animates and collides with its own model; only the picture changes, so
//! a detailed model costs no guest memory (model swaps through the game's
//! files are limited by the PS2's 32 MB).
//!
//! A replacement is found by the original mesh's content ([`hash`]), the
//! same whether it was read from guest memory or from the model file
//! (`sor-extract --hd` builds them from edited glTF exports). Files are
//! `<hash as 16 hex digits>.mesh` in [`encode`]'s format. The detailed mesh
//! is in the game's own vertex format (two joints per vertex as VU matrix
//! addresses, strips in batches), so every native path draws it unchanged.

use crate::items::{ModelMesh, ModelVertex};

const MAGIC: &[u8; 8] = b"SORHDM1\0";

/// FNV-1a over the mesh's batches and vertices (little-endian, the
/// vertex layout as [`ModelVertex`] has it).
pub fn hash(m: &ModelMesh) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: &[u8]| {
        for &x in b {
            h = (h ^ u64::from(x)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    eat(&(m.batches.len() as u32).to_le_bytes());
    for b in &m.batches {
        eat(&b.to_le_bytes());
    }
    for v in &m.vertices {
        for f in v.pos {
            eat(&f.to_bits().to_le_bytes());
        }
        eat(&v.mat_a.to_le_bytes());
        for f in v.normal {
            eat(&f.to_bits().to_le_bytes());
        }
        eat(&v.mat_b.to_le_bytes());
        eat(&v.uv[0].to_le_bytes());
        eat(&v.uv[1].to_le_bytes());
        eat(&v.h.to_le_bytes());
    }
    h
}

/// A `.mesh` file: magic, batch count, vertex count (u32 LE each), the
/// batches, then the vertices (40 bytes each, [`ModelVertex`] order).
pub fn encode(m: &ModelMesh) -> Vec<u8> {
    let mut b = Vec::with_capacity(16 + m.batches.len() * 4 + m.vertices.len() * 40);
    b.extend_from_slice(MAGIC);
    b.extend_from_slice(&(m.batches.len() as u32).to_le_bytes());
    b.extend_from_slice(&(m.vertices.len() as u32).to_le_bytes());
    for x in &m.batches {
        b.extend_from_slice(&x.to_le_bytes());
    }
    for v in &m.vertices {
        for f in v.pos {
            b.extend_from_slice(&f.to_le_bytes());
        }
        b.extend_from_slice(&v.mat_a.to_le_bytes());
        for f in v.normal {
            b.extend_from_slice(&f.to_le_bytes());
        }
        b.extend_from_slice(&v.mat_b.to_le_bytes());
        b.extend_from_slice(&v.uv[0].to_le_bytes());
        b.extend_from_slice(&v.uv[1].to_le_bytes());
        b.extend_from_slice(&v.h.to_le_bytes());
    }
    b
}

/// Reads [`encode`]'s format. `None` if damaged or if the batches do not
/// add up to the vertices.
pub fn decode(b: &[u8]) -> Option<ModelMesh> {
    if b.get(..8)? != MAGIC {
        return None;
    }
    let u32_at = |o: usize| -> Option<u32> { Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?)) };
    let nb = u32_at(8)? as usize;
    let nv = u32_at(12)? as usize;
    if b.len() != 16 + nb * 4 + nv * 40 {
        return None;
    }
    let batches: Vec<u32> = (0..nb).map(|i| u32_at(16 + i * 4)).collect::<Option<_>>()?;
    if batches.iter().map(|&x| x as usize).sum::<usize>() != nv {
        return None;
    }
    let f = |o: usize| u32_at(o).map(f32::from_bits);
    let base = 16 + nb * 4;
    let mut vertices = Vec::with_capacity(nv);
    for i in 0..nv {
        let o = base + i * 40;
        let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
        vertices.push(ModelVertex {
            pos: [f(o)?, f(o + 4)?, f(o + 8)?],
            mat_a: u32_at(o + 12)?,
            normal: [f(o + 16)?, f(o + 20)?, f(o + 24)?],
            mat_b: u32_at(o + 28)?,
            uv: [u16_at(o + 32), u16_at(o + 34)],
            h: u32_at(o + 36)?,
        });
    }
    Some(ModelMesh { vertices, batches })
}

/// The file name a replacement for a mesh with this hash has.
pub fn file_name(hash: u64) -> String {
    format!("{hash:016x}.mesh")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh() -> ModelMesh {
        let v = |i: u32| ModelVertex { pos: [i as f32, -1.5, 2.0], mat_a: 4 * i, normal: [0.0, 1.0, 0.0], mat_b: 0, uv: [i as u16 * 7, 300], h: 0x800 | i };
        ModelMesh { vertices: (0..30).map(v).collect(), batches: vec![24, 6] }
    }

    #[test]
    fn round_trip() {
        let m = mesh();
        let b = encode(&m);
        assert_eq!(b.len(), 16 + 8 + 30 * 40);
        assert_eq!(decode(&b), Some(m.clone()));
        assert!(decode(&b[..b.len() - 1]).is_none());
        let mut bad = m.clone();
        bad.batches = vec![24, 5];
        assert!(decode(&encode(&bad)).is_none());
    }

    #[test]
    fn hash_follows_content() {
        let a = mesh();
        let mut b = mesh();
        assert_eq!(hash(&a), hash(&b));
        b.vertices[3].uv[1] += 1;
        assert_ne!(hash(&a), hash(&b));
        let mut c = mesh();
        c.batches = vec![6, 24];
        assert_ne!(hash(&a), hash(&c));
        assert_eq!(file_name(0xab), "00000000000000ab.mesh");
    }
}
