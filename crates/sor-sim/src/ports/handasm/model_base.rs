//! `classMODEL_BASE::shape_move_parts` (0x221360): hand-written assembly
//! that applies shape (morph) keys to every part of a model.
//!
//! For each part and each of its meshes, the vertex block is rebuilt as
//! `out = base + w0 * key0`, then `out = out + wk * keyk` for each further
//! key with a non-zero weight `wk`. Whole quadwords go through VU0
//! (`vaddax` + `vmaddq`, one rounding for the multiply-add); the last one to
//! three floats of a block go through the FPU (`mul.s` then `add.s`, two
//! roundings). The first key always runs, even at weight zero, because it
//! is the one that starts from the base block.
//!
//! Layout as the code reads it (offsets in bytes; names are descriptive):
//!
//! ```text
//! this+0x68  u16   part count            (the loop runs at least once)
//! this+0x78  ptr   part table; part i at +0x10 + 0x50*i:
//!                    +0x20 ptr  mesh list (0x1c bytes per mesh):
//!                                 +0x04 ptr base vertices
//!                                 +0x18 ptr key list; key count at -8
//!                    +0x24 u8   mesh count   (the loop runs at least once)
//! this+0x7c  ptr   part state; part i at +0x180*i:
//!                    +0x14 ptr  mesh slots, 8 bytes per mesh, two buffers
//!                               (selected by the byte at 0x4ea14a)
//!                    +0x8c ptr  key weights (f32 per key)
//! slot -> shape:  +0x00 u16 vertex count (xyz each)
//!                 +0x04 ptr output vertices
//!                 +0x18 ptr key delta table (one pointer per key)
//! ```

use sor_ps2::Ps2F32;

use super::vu::{each, f, lq, sq, VF0};
use crate::gen::GenPort;
use crate::guest::Guest;

/// Byte selecting which of the two mesh-slot buffers is current.
const BUFFER_SELECT: u32 = 0x004e_a14a;

/// `shape_move_parts__15classMODEL_BASEFUi` (0x221360). The second
/// argument is not read.
pub fn shape_move_parts(g: &mut dyn Guest, this: u32) {
    let zero = Ps2F32::ZERO; // $f2
    let parts = g.read_u32(this.wrapping_add(0x78));
    let n_parts = u32::from(g.read_u16(this.wrapping_add(0x68)));
    let mut part = parts.wrapping_add(0x10); // t7
    let mut i = 0u32; // t0
    loop {
        let mut mesh = g.read_u32(part.wrapping_add(0x20)); // t5
        let keys = g.read_u32(mesh.wrapping_add(0x18));
        if keys != 0 {
            let n_keys = g.read_u32(keys.wrapping_sub(8)); // a1
            if n_keys != 0 {
                let state_tbl = g.read_u32(this.wrapping_add(0x7c));
                let n_meshes = u32::from(g.read_u8(part.wrapping_add(0x24))); // a3
                let state = state_tbl.wrapping_add(i.wrapping_mul(3) << 7); // t8
                let mut j = 0u32; // a2
                loop {
                    let sel = u32::from(g.read_u8(BUFFER_SELECT));
                    let slots = g.read_u32(state.wrapping_add(0x14));
                    let mut src = g.read_u32(mesh.wrapping_add(4)); // t3
                    let mut weights = g.read_u32(state.wrapping_add(0x8c)); // t2
                    let slot = slots.wrapping_add(j << 3).wrapping_add(sel << 2);
                    let shape = g.read_u32(slot); // t6
                    let mut dst = g.read_u32(shape.wrapping_add(4)); // t4
                    let mut k = 0u32; // v1
                    loop {
                        let w = g.read_f32(weights); // $f3
                        weights = weights.wrapping_add(4);
                        if !w.ps2_eq(zero) || k == 0 {
                            apply_key(g, shape, k, w, &mut src, &mut dst);
                            src = g.read_u32(shape.wrapping_add(4));
                        }
                        k = k.wrapping_add(1);
                        dst = g.read_u32(shape.wrapping_add(4));
                        if k >= n_keys {
                            break;
                        }
                    }
                    j = j.wrapping_add(1);
                    mesh = mesh.wrapping_add(0x1c);
                    if j >= n_meshes {
                        break;
                    }
                }
            }
        }
        i = i.wrapping_add(1);
        part = part.wrapping_add(0x50);
        if i >= n_parts {
            break;
        }
    }
}

/// One key: `dst = src + w * delta` over `3 * count` floats.
fn apply_key(g: &mut dyn Guest, shape: u32, k: u32, w: Ps2F32, src: &mut u32, dst: &mut u32) {
    let q = w; // ctc2 $f3 -> Q, raw bits
    let count = u32::from(g.read_u16(shape));
    let table = g.read_u32(shape.wrapping_add(0x18));
    let mut delta = g.read_u32(table.wrapping_add(k << 2)); // s2
    let floats = (count << 1).wrapping_add(count);
    let mut quads = floats >> 2;
    let rest = floats & 3;
    while quads != 0 {
        let a = lq(g, *src); // vf1
        let d = lq(g, delta); // vf2
        quads -= 1;
        *src = src.wrapping_add(16);
        delta = delta.wrapping_add(16);
        // vaddax.xyzw ACC, vf1, vf0x ; vmaddq.xyzw vf3, vf2, Q
        let acc = [0, 1, 2, 3].map(|l| f(a, l) + f(VF0, 0));
        let r = each(|l| f(d, l).mul_add(q, acc[l]));
        sq(g, *dst, r);
        *dst = dst.wrapping_add(16);
    }
    let mut n = 0u32;
    while n < rest {
        n += 1;
        let d = g.read_f32(delta);
        let a = g.read_f32(*src);
        let p = d * w;
        delta = delta.wrapping_add(4);
        *src = src.wrapping_add(4);
        g.write_f32(*dst, a + p);
        *dst = dst.wrapping_add(4);
    }
}

fn run_shape_move_parts(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    shape_move_parts(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// This module's ports.
pub const PORTS: &[GenPort] = &[GenPort {
    addr: 0x221360,
    name: "shape_move_parts__15classMODEL_BASEFUi",
    run: run_shape_move_parts,
}];
