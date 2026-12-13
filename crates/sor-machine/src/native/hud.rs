//! HUD, menus, text, fades and screen-space effects (`System::Hud`): one
//! [`UiList`] per `classPRIM_OT::draw(this, dspl_lv)` call (0x137850).
//!
//! Every 2D thing the game draws is a primitive in one of four ordering
//! tables (`classPRIM_OT` at 0x4f07f0, 0x4f0800, 0x4f0810, 0x4f0820),
//! entered by `classPRIM_OT::entry` from the HUD, menus, message and print
//! code, fades, the letterbox and 2D effects. `draw` turns the table into
//! one packet with `draw_tag_make` (0x133960) and links it into the display
//! list. Many primitive kinds compute their corners with VU0 maths
//! (rotated and scaled sprites), so the item is the register stream that
//! builder wrote, read after the call, in order. The renderer assembles it
//! from the GS state at the item's mark, which is exactly what the packet
//! would have drawn, and the packet itself is never fed to the GS for
//! drawing.
//!
//! A list the item cannot hold is left to the GS path whole: links to
//! packets outside the builder's buffer (`DMA_SEND`), VIF data other than
//! `DIRECT`, GIF image transfers, or a malformed chain.

use std::ops::Range;

use sor_native::items::{UiList, UiOp};
use sor_native::Item;
use sor_sim::guest::Guest;

use super::{Built, Seen};

/// `classPRIM_OT::draw`.
pub const DRAW: u32 = 0x137850;
/// The packet buffer's write pointer `draw` builds at (16-byte aligned)
/// and moves past its packet.
const BUFFER_PTR: u32 = 0x4ecd3c;

/// Read before `draw` runs: where its packet will start.
pub fn packet_start(g: &mut dyn Guest) -> u64 {
    (g.read_u32(BUFFER_PTR).wrapping_add(15) & !15) as u64
}

/// Most DMA tags / GIF tags read from one list (a guard against a
/// malformed chain).
const MAX_TAGS: usize = 1 << 16;

/// After `draw(this, dspl_lv)` returned; the last of `int` is
/// [`packet_start`] (see `native::pre_peek`).
pub fn entry(g: &mut dyn Guest, int: &[u64], _seen: &Seen) -> Option<Built> {
    let this = *int.first()? as u32;
    let start = *int.last()? as u32;
    let end = g.read_u32(BUFFER_PTR);
    if end <= start || end - start > 0x10_0000 {
        return None;
    }
    let data = chain_data(g, start, end)?;
    let ops = gif_ops(&data)?;
    if ops.is_empty() {
        return None;
    }
    let claims: Vec<Range<u32>> = vec![start..end];
    Some(Built { item: Item::Ui(UiList { ot: this, ops }), claims, meshes: Vec::new() })
}

/// The GIF data of the DMA chain the builder wrote at `start`, in order:
/// `NEXT`/`CNT` tags whose VIF words are `DIRECT`/`DIRECTHL` (or nothing),
/// ending at the closing tag in the buffer's last quadword. `None` when the chain leaves the buffer or
/// carries anything else.
fn chain_data(g: &mut dyn Guest, start: u32, end: u32) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut p = start;
    for _ in 0..MAX_TAGS {
        if p < start || p + 16 > end || p % 16 != 0 {
            return None;
        }
        let tag = g.read_u64(p);
        let qwc = (tag & 0xffff) as u32;
        let id = (tag >> 28) & 7;
        let addr = ((tag >> 32) as u32) & 0x7fff_fff0;
        let vif0 = g.read_u32(p + 8);
        let vif1 = g.read_u32(p + 12);
        // A VIF NOP, then DIRECT / DIRECTHL with the same size (or 0).
        if vif0 != 0 {
            return None;
        }
        match vif1 >> 24 {
            0 if qwc == 0 => {}
            0x50 | 0x51 if vif1 & 0xffff == qwc => {}
            _ => return None,
        }
        // The builder's closing tag (END, no data), which `draw` then
        // rewrites into a link to the rest of the display list.
        if p + 16 == end && qwc == 0 {
            return Some(out);
        }
        let data = p + 16;
        if data + qwc * 16 > end {
            return None;
        }
        for i in 0..qwc * 4 {
            out.extend_from_slice(&g.read_u32(data + i * 4).to_le_bytes());
        }
        match id {
            // CNT: the next tag follows the data.
            1 => p = data + qwc * 16,
            // NEXT: the next tag is at ADDR.
            2 => p = addr,
            // END.
            7 => return Some(out),
            _ => return None,
        }
    }
    None
}

/// The register writes of a GIF stream (PACKED and REGLIST packets).
/// `None` for IMAGE packets or image-transfer registers, which the item
/// does not hold.
fn gif_ops(data: &[u8]) -> Option<Vec<UiOp>> {
    let q = |i: usize| -> Option<(u64, u64)> {
        let b = data.get(i..i + 16)?;
        Some((u64::from_le_bytes(b[0..8].try_into().ok()?), u64::from_le_bytes(b[8..16].try_into().ok()?)))
    };
    // BITBLTBUF, TRXPOS, TRXREG, TRXDIR, HWREG.
    let transfer = |r: u8| (0x50..=0x54).contains(&r);
    let mut ops = Vec::new();
    let mut at = 0usize;
    let mut tags = 0usize;
    while at + 16 <= data.len() {
        tags += 1;
        if tags > MAX_TAGS {
            return None;
        }
        let (lo, regs) = q(at)?;
        at += 16;
        let nloop = (lo & 0x7fff) as usize;
        let pre = (lo >> 46) & 1 != 0;
        let prim = (lo >> 47) & 0x7ff;
        let flg = (lo >> 58) & 3;
        let nreg = match ((lo >> 60) & 15) as usize {
            0 => 16,
            n => n,
        };
        let reg = |k: usize| ((regs >> (4 * k)) & 15) as u8;
        match flg {
            0 => {
                if pre {
                    ops.push(UiOp { packed: true, reg: 0, lo: prim, hi: 0 });
                }
                for _ in 0..nloop {
                    for k in 0..nreg {
                        let (dl, dh) = q(at)?;
                        at += 16;
                        let r = reg(k);
                        // A+D: the register is in the high half.
                        if r == 0xe && transfer((dh & 0xff) as u8) {
                            return None;
                        }
                        ops.push(UiOp { packed: true, reg: r, lo: dl, hi: dh });
                    }
                }
            }
            1 => {
                let n = nloop * nreg;
                for i in 0..n {
                    let b = data.get(at + i * 8..at + i * 8 + 8)?;
                    let v = u64::from_le_bytes(b.try_into().ok()?);
                    let r = reg(i % nreg);
                    // REGLIST takes register numbers 0x0..=0xd only; A+D
                    // and NOP descriptors write nothing.
                    if r < 0xe {
                        ops.push(UiOp { packed: false, reg: r, lo: v, hi: 0 });
                    }
                }
                at += (n * 8).div_ceil(16) * 16;
            }
            // IMAGE (or disabled): an image transfer.
            _ => {
                if nloop != 0 {
                    return None;
                }
            }
        }
    }
    Some(ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(nloop: u64, eop: bool, pre: bool, prim: u64, flg: u64, nreg: u64, regs: u64) -> [u8; 16] {
        let lo = nloop | (eop as u64) << 15 | (pre as u64) << 46 | prim << 47 | flg << 58 | nreg << 60;
        let mut b = [0u8; 16];
        b[..8].copy_from_slice(&lo.to_le_bytes());
        b[8..].copy_from_slice(&regs.to_le_bytes());
        b
    }

    #[test]
    fn reglist_sprite_as_draw_tag_make_writes_it() {
        // SPRT_UV: tag 0x7400000000008001, regs 0x4343160 (PRIM, TEX0_1,
        // RGBAQ, UV, XYZF2, UV, XYZF2) then 7 u64 values (+ 1 pad).
        let mut d = Vec::new();
        d.extend_from_slice(&tag(1, true, false, 0, 1, 7, 0x4343160));
        for v in [0x156u64, 0x1234, 0x8080_8080, 0x10_0010, 0x9000_8000, 0x100_0100, 0x9100_8100, 0] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        let ops = gif_ops(&d).unwrap();
        let regs: Vec<u8> = ops.iter().map(|o| o.reg).collect();
        assert_eq!(regs, vec![0, 6, 1, 3, 4, 3, 4]);
        assert_eq!(ops[4].lo, 0x9000_8000);
        assert!(ops.iter().all(|o| !o.packed));
    }

    #[test]
    fn packed_ad_and_prim_pre() {
        let mut d = Vec::new();
        d.extend_from_slice(&tag(1, false, true, 0x6, 0, 1, 0xe));
        d.extend_from_slice(&0x44u64.to_le_bytes());
        d.extend_from_slice(&0x42u64.to_le_bytes());
        let ops = gif_ops(&d).unwrap();
        assert_eq!(ops.len(), 2);
        assert_eq!((ops[0].reg, ops[0].lo), (0, 6));
        assert_eq!((ops[1].reg, ops[1].lo, ops[1].hi), (0xe, 0x44, 0x42));
    }

    #[test]
    fn image_transfers_are_not_held() {
        let mut d = Vec::new();
        d.extend_from_slice(&tag(1, false, false, 0, 0, 1, 0xe));
        d.extend_from_slice(&0u64.to_le_bytes());
        d.extend_from_slice(&0x53u64.to_le_bytes());
        assert!(gif_ops(&d).is_none());
        let mut d = Vec::new();
        d.extend_from_slice(&tag(2, true, false, 0, 2, 0, 0));
        d.extend_from_slice(&[0; 32]);
        assert!(gif_ops(&d).is_none());
    }
}
