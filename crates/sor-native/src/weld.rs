//! Each different corner of a model mesh once.
//!
//! The game's meshes are triangle strips, and the detailed models are
//! written as one short strip per triangle: every triangle brings its own
//! three corners, and about three out of four are copies of another
//! triangle's. The copies fill video memory and each one is worked out
//! again in every pass. [`weld`] keeps the triangles as they are, in their
//! order, and points them at one copy of each corner.
//!
//! Only corners equal to the bit in everything a shader reads are joined,
//! so the picture cannot change.

use crate::items::{MeshKey, ModelVertex};

/// `SOR_MESH_WELD`, on by default. 0: meshes keep every copy of a corner.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_MESH_WELD").map_or(true, |v| v.trim() != "0"))
}

/// Meshes made anew every tick or picture (cloth): joining their corners
/// each time would cost more than it saves, and the number of different
/// corners may change from one to the next.
pub fn remade(key: MeshKey) -> bool {
    matches!(key.addr >> 16, 0xc10e | 0xc10f)
}

/// The mesh's triangles (`tris`: three vertex numbers each) over each
/// different corner once, in the order they come up. Corners are equal when
/// they are the same to the bit, with `h` cut to `h_bits` (what the reader
/// uses of it). Corners in no triangle are left out.
pub fn weld(vertices: &[ModelVertex], tris: &[u32], h_bits: u32) -> (Vec<ModelVertex>, Vec<u32>) {
    const NONE: u32 = u32::MAX;
    // Twice as many places as corners could be: short searches.
    let bits = (tris.len().min(vertices.len()) * 2).max(16).next_power_of_two().trailing_zeros();
    let mask = (1usize << bits) - 1;
    let mut table = vec![NONE; mask + 1];
    let mut at = vec![NONE; vertices.len()];
    let mut out: Vec<ModelVertex> = Vec::with_capacity(vertices.len() / 3 + 8);
    let idx = tris
        .iter()
        .map(|&i| {
            let to = &mut at[i as usize];
            if *to == NONE {
                let mut v = vertices[i as usize];
                v.h &= h_bits;
                let w: [u32; 10] = bytemuck::cast(v);
                let mut k = (hash(&w) >> (64 - bits)) as usize;
                *to = loop {
                    match table[k] {
                        NONE => {
                            table[k] = out.len() as u32;
                            out.push(v);
                            break table[k];
                        }
                        n if bytemuck::cast::<_, [u32; 10]>(out[n as usize]) == w => break n,
                        _ => k = (k + 1) & mask,
                    }
                };
            }
            *to
        })
        .collect();
    out.shrink_to_fit();
    (out, idx)
}

/// A quick hash whose top bits are good (the table is found by them).
fn hash(w: &[u32; 10]) -> u64 {
    const K: u64 = 0x9e37_79b9_7f4a_7c15;
    w.chunks_exact(2).fold(0u64, |h, p| {
        let x = u64::from(p[0]) | u64::from(p[1]) << 32;
        (h.rotate_left(23) ^ x).wrapping_mul(K)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(a: &ModelVertex, b: &ModelVertex, h_bits: u32) -> bool {
        let cut = |v: &ModelVertex| bytemuck::cast::<_, [u32; 10]>(ModelVertex { h: v.h & h_bits, ..*v });
        cut(a) == cut(b)
    }

    #[test]
    fn every_triangle_keeps_its_corners() {
        // A 40x40 net of squares, three corners of its own per triangle.
        let v = |x: u32, y: u32, t: u32| ModelVertex { pos: [x as f32, y as f32, 0.0], h: 31 | (t & 1) << 10 | 0x800, ..Default::default() };
        let mut vs = Vec::new();
        for y in 0..40 {
            for x in 0..40 {
                let t = x + y;
                vs.extend([v(x, y, t), v(x + 1, y, t), v(x, y + 1, t), v(x + 1, y, t), v(x + 1, y + 1, t), v(x, y + 1, t)]);
            }
        }
        let tris: Vec<u32> = (0..vs.len() as u32).collect();
        // (The four outer corners are in one square, so they turn one way.)
        for (bits, different) in [(0x3ff, 41 * 41), (0x7ff, 2 * 41 * 41 - 4)] {
            let (out, idx) = weld(&vs, &tris, bits);
            assert_eq!(idx.len(), tris.len());
            assert!(tris.iter().zip(&idx).all(|(&a, &b)| same(&vs[a as usize], &out[b as usize], bits)));
            assert_eq!(out.len(), different);
            assert!(out.iter().enumerate().all(|(i, a)| out[..i].iter().all(|b| !same(a, b, bits))));
        }
    }

    #[test]
    fn differences_in_any_part_keep_corners_apart() {
        let base = ModelVertex { pos: [1.0, 2.0, 3.0], mat_a: 4, normal: [0.0, 1.0, 0.0], mat_b: 8, uv: [5, 6], h: 30 };
        let mut vs = vec![base; 2];
        vs[1].h |= 0x800;
        for k in 0..10 {
            let mut w: [u32; 10] = bytemuck::cast(base);
            w[k] ^= 1;
            vs.push(bytemuck::cast(w));
        }
        // -0.0 is not 0.0: a shader could tell them apart.
        vs.push(ModelVertex { normal: [-0.0, 1.0, 0.0], ..base });
        // In no triangle.
        vs.push(ModelVertex { uv: [99, 99], ..base });
        let tris: Vec<u32> = (0..13).collect();
        let (out, idx) = weld(&vs, &tris, 0x7ff);
        assert_eq!((out.len(), idx[0], idx[1]), (12, 0, 0));
        assert_eq!(weld(&[], &[], 0x7ff).0.len(), 0);
    }
}
