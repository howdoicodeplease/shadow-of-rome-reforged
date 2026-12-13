//! `c_heap.cpp`: `classHEAP`, the game's first-fit block allocator.
//!
//! A heap header is `{ size, first_block }`; each block has a 0x20-byte
//! header `{ prev_phys, next_phys, next_free, prev_free, used, free, base }`
//! sized in 16-byte units. Pointers are 32-bit guest addresses.

use sor_ps2::Ps2F32;

use super::abi::{a, r32, void};
use crate::gen::GenPort;
use crate::guest::Guest;

/// `classHEAP::get_left_space` (0x12c530): largest free block, in bytes.
pub fn get_left_space(g: &mut dyn Guest, this: u32) -> u32 {
    let mut p = g.read_u32(this.wrapping_add(4));
    let mut best = 0u32;
    loop {
        let s = g.read_u32(p.wrapping_add(0x14));
        if best < s {
            best = s;
        }
        p = g.read_u32(p);
        if p == 0 {
            break;
        }
    }
    best << 4
}

/// `classHEAP::free` (0x12c5c0): returns a block to its physical
/// predecessor and relinks the free list.
pub fn free(g: &mut dyn Guest, this: u32, ptr: u32) {
    if ptr == 0 {
        return;
    }
    let prev = g.read_u32(ptr.wrapping_sub(0x1c));
    if prev == 0 {
        return;
    }
    let blk = ptr.wrapping_sub(0x20);
    let used = g.read_u32(blk.wrapping_add(0x10));
    let free = g.read_u32(blk.wrapping_add(0x14));
    let pf = g.read_u32(prev.wrapping_add(0x14));
    g.write_u32(
        prev.wrapping_add(0x14),
        pf.wrapping_add(used.wrapping_add(free)),
    );
    g.write_u32(blk.wrapping_add(4), 0);
    let next = g.read_u32(blk);
    if next == 0 {
        g.write_u32(prev, 0);
    } else {
        g.write_u32(prev, next);
        g.write_u32(next.wrapping_add(4), prev);
    }
    let prev_link = g.read_u32(prev.wrapping_add(0xc));
    let nf = g.read_u32(blk.wrapping_add(8));
    let pl = g.read_u32(blk.wrapping_add(0xc));
    if prev_link != 0 {
        if pl != 0 {
            g.write_u32(prev.wrapping_add(8), nf);
            if nf != 0 {
                g.write_u32(nf.wrapping_add(0xc), prev);
            }
        }
        return;
    }
    if pl != 0 {
        g.write_u32(pl.wrapping_add(8), prev);
        g.write_u32(prev.wrapping_add(0xc), pl);
        g.write_u32(prev.wrapping_add(8), nf);
        if nf != 0 {
            g.write_u32(nf.wrapping_add(0xc), prev);
        }
        return;
    }
    let mut anchor = this.wrapping_add(8);
    let mut p = g.read_u32(prev.wrapping_add(4));
    while p != 0 {
        if g.read_u32(p.wrapping_add(0xc)) != 0 {
            anchor = p;
            break;
        }
        p = g.read_u32(p.wrapping_add(4));
    }
    let old = g.read_u32(anchor.wrapping_add(8));
    g.write_u32(anchor.wrapping_add(8), prev);
    g.write_u32(prev.wrapping_add(0xc), anchor);
    g.write_u32(prev.wrapping_add(8), old);
    if old != 0 {
        g.write_u32(old.wrapping_add(0xc), prev);
    }
}

/// `classHEAP::malloc` (0x12c6c0): first fit from the free list, aligned
/// to `align` (a power of two), carved from the top of the free block.
pub fn malloc(g: &mut dyn Guest, this: u32, size: u32, align: u32) -> u32 {
    if size == 0 {
        return 0;
    }
    let mut anchor = this.wrapping_add(8);
    let units = size
        .wrapping_add(align.wrapping_add(0x20))
        .wrapping_add(0xf)
        >> 4;
    let mut blk = g.read_u32(this.wrapping_add(0x10));
    while blk != 0 {
        let free = g.read_u32(blk.wrapping_add(0x14));
        let used = g.read_u32(blk.wrapping_add(0x10));
        if free >= units {
            let base = g.read_u32(blk.wrapping_add(0x18));
            let used_bytes = used << 4;
            let next = g.read_u32(blk);
            let neg = align.wrapping_neg();
            let top = blk
                .wrapping_add(used_bytes)
                .wrapping_add(0x20)
                .wrapping_sub(base);
            let aligned = neg & (!neg).wrapping_add(top);
            g.write_u32(aligned.wrapping_sub(0x20), next);
            let nb = aligned.wrapping_sub(0x20);
            let nbase = base.wrapping_add(nb.wrapping_sub(blk).wrapping_sub(used_bytes));
            if next != 0 {
                g.write_u32(next.wrapping_add(4), nb);
            }
            g.write_u32(nb.wrapping_add(4), blk);
            g.write_u32(nb.wrapping_add(0x10), units);
            g.write_u32(nb.wrapping_add(0x18), nbase);
            let f = g.read_u32(blk.wrapping_add(0x14));
            g.write_u32(nb.wrapping_add(0x14), f.wrapping_sub(units));
            g.write_u32(blk, nb);
            g.write_u32(blk.wrapping_add(0x14), 0);
            g.write_u32(blk.wrapping_add(0xc), 0);
            let left = g.read_u32(nb.wrapping_add(0x14));
            let nf = g.read_u32(blk.wrapping_add(8));
            if left != 0 {
                g.write_u32(nb.wrapping_add(0xc), anchor);
                g.write_u32(anchor.wrapping_add(8), nb);
                g.write_u32(nb.wrapping_add(8), nf);
                if nf != 0 {
                    g.write_u32(nf.wrapping_add(0xc), nb);
                }
            } else {
                g.write_u32(nb.wrapping_add(8), 0);
                g.write_u32(nb.wrapping_add(0xc), 0);
                g.write_u32(anchor.wrapping_add(8), nf);
                if nf != 0 {
                    g.write_u32(nf.wrapping_add(0xc), anchor);
                }
            }
            return nb.wrapping_add(0x20);
        }
        anchor = blk;
        blk = g.read_u32(blk.wrapping_add(8));
    }
    0
}

/// `classHEAP::init` (0x12c7d0): one free block covering `size` bytes.
pub fn init(g: &mut dyn Guest, this: u32, mem: u32, size: u32) {
    g.write_u32(this, size);
    g.write_u32(this.wrapping_add(4), mem);
    let units = size.wrapping_sub(0x20) >> 4;
    for off in [0u32, 4, 8, 0xc, 0x18] {
        let b = g.read_u32(this.wrapping_add(4));
        g.write_u32(b.wrapping_add(off), 0);
    }
    let b = g.read_u32(this.wrapping_add(4));
    g.write_u32(b.wrapping_add(0x10), 2);
    let b = g.read_u32(this.wrapping_add(4));
    g.write_u32(b.wrapping_add(0x14), units);
    let b = g.read_u32(this.wrapping_add(4));
    g.write_u32(this.wrapping_add(0x10), b);
}

pub const PORTS: &[GenPort] = &[
    GenPort {
        addr: 0x12c5c0,
        name: "free__9classHEAPFPv",
        run: |g, i, _: &[Ps2F32]| {
            free(g, a(i, 0), a(i, 1));
            void()
        },
    },
    GenPort {
        addr: 0x12c7d0,
        name: "init__9classHEAPFPvUi",
        run: |g, i, _: &[Ps2F32]| {
            init(g, a(i, 0), a(i, 1), a(i, 2));
            void()
        },
    },
    GenPort {
        addr: 0x12c530,
        name: "get_left_space__9classHEAPFv",
        run: |g, i, _: &[Ps2F32]| r32(get_left_space(g, a(i, 0))),
    },
    GenPort {
        addr: 0x12c6c0,
        name: "malloc__9classHEAPFUii",
        run: |g, i, _: &[Ps2F32]| r32(malloc(g, a(i, 0), a(i, 1), a(i, 2))),
    },
];
