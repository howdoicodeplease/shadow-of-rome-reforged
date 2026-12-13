//! Hand ports of `c_water` functions the translator could not draft.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// `classWATER_SURFACE` members.
const LAYERS: u32 = 0x3;
const GRID_W: u32 = 0x28;
const GRID_H: u32 = 0x2a;
const CUR_W: u32 = 0x234;
const CUR_H: u32 = 0x238;
/// Row length and row count with the border.
const ROW: u32 = 0x23c;
const ROWS: u32 = 0x240;
/// The four float grids, two copies each (see `handasm::water`).
const GRID_A: u32 = 0x244;
const GRID_B: u32 = 0x24c;
const GRID_C: u32 = 0x254;
const GRID_D: u32 = 0x25c;
/// The vertex index array (8 bytes per vertex).
const INDEX: u32 = 0x264;
/// Four colour layers, and two more per-layer words cleared on release.
const LAYER: u32 = 0x268;
const INDEX2: u32 = 0x284;
const LAYER_B: u32 = 0x288;
const LAYER_C: u32 = 0x298;

/// The heap the surface allocates from, its `malloc`, and the list of
/// blocks (each starts with a 16-byte header: "WMCB", next, heap).
const HEAP: u32 = 0x004b_d6c0;
const HEAP_MALLOC: u32 = 0x0012_c6c0;
const BLOCK_LIST: u32 = 0x0055_58a0;
/// Debug print and its messages.
const PRINT: u32 = 0x0012_6f60;
const FREE_MSG: u32 = 0x004a_0d70;
const ALLOC_MSG: u32 = 0x004a_0d90;
const RESIZE_MSG: u32 = 0x004a_0e40;
const MEMSET: u32 = 0x0012_5d58;
const RELEASE: u32 = 0x0030_6810;
/// The colour a new layer starts with.
const LAYER_FILL: u32 = 0x8060_6060;

/// `release__18classWATER_SURFACEFv` at `0x306810` (360 bytes), decomp `c_water/306810_release.cpp`.
pub fn release_306810(g: &mut dyn Guest, p0: u32) -> u32 {
    let r = run_306810(g, &[sx(p0)], &[]);
    r.0 as u32
}

pub(super) fn run_306810(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let this = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    release(m, this);
    (1, Ps2F32::ZERO)
}

/// Frees a block: marks its header with '-' and reports it.
fn free(m: &mut Mem<'_>, p: u32) {
    if p != 0 {
        let blk = p.wrapping_sub(0x10);
        m.w_u8(blk, b'-');
        m.call(PRINT, &[sx(FREE_MSG), sx(blk)], &[]);
    }
}

/// Frees the block whose pointer is at `slot`.
fn free_at(m: &mut Mem<'_>, slot: u32) {
    let p = m.r_u32(slot);
    free(m, p);
}

/// Allocates `size` bytes behind a block header; 0 when the heap is full.
fn alloc(m: &mut Mem<'_>, size: u32) -> u32 {
    let (blk, _) = m.call(
        HEAP_MALLOC,
        &[sx(HEAP), sx(size.wrapping_add(0x10)), 0x10],
        &[],
    );
    if blk == 0 {
        return 0;
    }
    let blk = blk as u32;
    for (i, b) in b"WMCB".iter().enumerate() {
        m.w_u8(blk.wrapping_add(i as u32), *b);
    }
    let head = m.r_u32(BLOCK_LIST);
    m.w_u32(blk.wrapping_add(4), head);
    m.w_u32(blk.wrapping_add(8), HEAP);
    m.w_u32(BLOCK_LIST, blk);
    m.call(PRINT, &[sx(ALLOC_MSG), sx(blk), sx(size)], &[]);
    blk.wrapping_add(0x10)
}

fn release(m: &mut Mem<'_>, this: u32) {
    let at = |o: u32| this.wrapping_add(o);
    for copy in 0..2u32 {
        let c = |o: u32| at(o + 4 * copy);
        for grid in [GRID_A, GRID_B, GRID_C, GRID_D] {
            free_at(m, c(grid));
        }
        for grid in [GRID_A, GRID_B, GRID_C, GRID_D] {
            m.w_u32(c(grid), 0);
        }
    }
    free_at(m, at(INDEX));
    m.w_u32(at(INDEX), 0);
    free_at(m, at(INDEX2));
    m.w_u32(at(INDEX2), 0);
    for l in 0..4u32 {
        free_at(m, at(LAYER + 4 * l));
        m.w_u32(at(LAYER + 4 * l), 0);
        m.w_u32(at(LAYER_B + 4 * l), 0);
        m.w_u32(at(LAYER_C + 4 * l), 0);
    }
}

/// `array_resize__18classWATER_SURFACEFv` at `0x307300` (2096 bytes), decomp `c_water/307300_array_resize.cpp`.
pub fn array_resize_307300(g: &mut dyn Guest, p0: u32) -> u32 {
    let r = run_307300(g, &[sx(p0)], &[]);
    r.0 as u32
}

pub(super) fn run_307300(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let this = int.first().copied().unwrap_or(0) as u32;
    let m = &mut Mem::with_args(g, int, float);
    let ok = array_resize(m, this);
    if !ok {
        m.call(RELEASE, &[sx(this)], &[]);
    }
    (u64::from(ok), Ps2F32::ZERO)
}

/// Bytes of one grid: (row length * rows) words, as stored.
fn grid_bytes(m: &mut Mem<'_>, this: u32) -> u32 {
    let row = m.r_u32(this.wrapping_add(ROW));
    let rows = m.r_u32(this.wrapping_add(ROWS));
    row.wrapping_mul(rows) << 2
}

/// Reallocates every array for the grid size at +0x28; false when an
/// allocation failed (the caller then releases everything).
fn array_resize(m: &mut Mem<'_>, this: u32) -> bool {
    let at = |o: u32| this.wrapping_add(o);
    let w = u32::from(m.r_u16(at(GRID_W)));
    let h = u32::from(m.r_u16(at(GRID_H)));
    m.w_u32(at(ROW), w + 8);
    m.w_u32(at(ROWS), h + 2);
    m.call(PRINT, &[sx(RESIZE_MSG), u64::from(w), u64::from(h)], &[]);

    // The vertex index: (x, 0, y, x == 0) as halfwords.
    free_at(m, at(INDEX));
    let p = alloc(m, (w * h) << 3);
    m.w_u32(at(INDEX), p);
    if m.r_u32(at(INDEX)) == 0 {
        return false;
    }
    for y in 0..h {
        for x in 0..w {
            let e = (x + y * w) << 3;
            let fields = [x, 0, y, u32::from(x == 0)];
            for (i, v) in fields.into_iter().enumerate() {
                let base = m.r_u32(at(INDEX));
                m.w_u16(base.wrapping_add(e + 2 * i as u32), v as u16);
            }
        }
    }

    // Colour layers: the old ones are kept until the new one is filled.
    let mut old = [0u32; 4];
    for (l, o) in old.iter_mut().enumerate() {
        let slot = at(LAYER + 4 * l as u32);
        *o = m.r_u32(slot);
        m.w_u32(slot, 0);
    }
    let mut l = 0u32;
    while i32::from(m.r_i8(at(LAYERS))) > l as i32 {
        let slot = at(LAYER + 4 * l);
        let gw = u32::from(m.r_u16(at(GRID_W)));
        let gh = u32::from(m.r_u16(at(GRID_H)));
        let p = alloc(m, gw.wrapping_mul(gh) << 2);
        m.w_u32(slot, p);
        if m.r_u32(slot) == 0 {
            for o in old {
                free(m, o);
            }
            return false;
        }
        for y in 0..h {
            for x in 0..w {
                let base = m.r_u32(slot);
                m.w_u32(base.wrapping_add((x + y * w) << 2), LAYER_FILL);
            }
        }
        // Past the fourth layer the original reads its stack frame beyond
        // the saved array; the seeded layer counts never get there.
        if let Some(o) = old.get_mut(l as usize) {
            free(m, *o);
            *o = 0;
        }
        l += 1;
    }

    // The height-field grids, both copies, cleared.
    for copy in 0..2u32 {
        let c = |o: u32| at(o + 4 * copy);
        for grid in [GRID_B, GRID_A, GRID_C, GRID_D] {
            free_at(m, c(grid));
        }
        for grid in [GRID_B, GRID_A, GRID_C, GRID_D] {
            let size = grid_bytes(m, this);
            let p = alloc(m, size);
            m.w_u32(c(grid), p);
        }
        for grid in [GRID_B, GRID_A, GRID_C, GRID_D] {
            if m.r_u32(c(grid)) == 0 {
                return false;
            }
        }
        for grid in [GRID_B, GRID_A, GRID_C, GRID_D] {
            let size = grid_bytes(m, this);
            let p = m.r_u32(c(grid));
            m.call(MEMSET, &[sx(p), 0, sx(size)], &[]);
        }
    }
    m.w_u32(at(CUR_W), w);
    m.w_u32(at(CUR_H), h);
    true
}
