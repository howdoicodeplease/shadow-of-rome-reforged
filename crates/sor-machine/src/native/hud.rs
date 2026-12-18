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
    let why = std::env::var_os("SOR_HUD_WHY").is_some();
    if end <= start || end - start > 0x10_0000 {
        if why {
            eprintln!("hud-why ot {this:x}: buffer {start:x}..{end:x} rejected");
        }
        return None;
    }
    let Some((data, spans)) = chain_data(g, start, end) else {
        if why {
            eprintln!("hud-why ot {this:x}: chain {start:x}..{end:x} rejected");
            let mut p = start;
            for _ in 0..64 {
                let tag = g.read_u64(p);
                eprintln!("  tag @{p:x} {tag:016x} vif {:08x} {:08x}", g.read_u32(p + 8), g.read_u32(p + 12));
                let qwc = (tag & 0xffff) as u32;
                match (tag >> 28) & 7 { 1 => p = p + 16 + qwc * 16, 3 | 4 => p += 16, 2 | 5 => p = ((tag >> 32) as u32) & 0x7fff_fff0, _ => break }
            }
        }
        return None;
    };
    let Some(ops) = gif_ops(&data) else {
        if why {
            eprintln!("hud-why ot {this:x}: gif ops rejected ({} bytes)", data.len());
        }
        return None;
    };
    // A list with no primitives (only the VU1 microcode switch the
    // builder puts in front: MPG uploads and an init MSCAL) is still
    // claimed: an empty item, so its program run is skipped too.
    let mut claims: Vec<Range<u32>> = vec![start..end];
    // Called packets outside the builder's buffer (merged when adjacent).
    let mut extra: Vec<Range<u32>> = spans.into_iter().filter(|r| r.start < start || r.end > end).collect();
    extra.sort_by_key(|r| r.start);
    for r in extra {
        match claims.last_mut() {
            Some(l) if l.end == r.start && l.start != start => l.end = r.end,
            _ => claims.push(r),
        }
    }
    if why {
        eprintln!("hud-why ot {this:x}: claims {:x?} ops {}", claims, ops.len());
    }
    Some(Built { item: Item::Ui(UiList { ot: this, ops }), claims, meshes: Vec::new() })
}

/// The GIF data of the DMA chain the builder wrote at `start`, in order,
/// and the guest ranges it read outside the builder's buffer (for the
/// claims). The chain ends at the closing tag in the buffer's last
/// quadword. GIF data comes from `DIRECT`/`DIRECTHL`; other VIF codes are
/// VU1 state the list carries along (the forest's HUD sets up a VU1
/// header between its 2D parts) and are skipped here: the item stays owned
/// data, which the front end still runs through VIF1 with drawing off. A
/// list that starts a VU1 program (`MSCAL`/`MSCNT`), or anything else the
/// walk does not know, is `None` (left to the GS path).
fn chain_data(g: &mut dyn Guest, start: u32, end: u32) -> Option<(Vec<u8>, Vec<Range<u32>>)> {
    let why = std::env::var_os("SOR_HUD_WHY").is_some();
    let stop = |p: u32, what: &str| {
        if why {
            eprintln!("  chain stop @{p:x}: {what}");
        }
    };
    let mut out = Vec::new();
    let mut spans: Vec<Range<u32>> = Vec::new();
    let mut stack: Vec<u32> = Vec::new();
    let mut vif = VifWalk::default();
    let mut p = start;
    // Main RAM, where DMA can reach.
    const RAM: u32 = 0x0200_0000;
    for _ in 0..MAX_TAGS {
        let inside = p >= start && p + 16 <= end;
        if p % 16 != 0 || p < 0x10_0000 || p + 16 > RAM {
            stop(p, "tag address");
            return None;
        }
        let tag = g.read_u64(p);
        let qwc = (tag & 0xffff) as u32;
        let id = (tag >> 28) & 7;
        let addr = ((tag >> 32) as u32) & 0x7fff_fff0;
        // The builder's closing tag (END, no data), which `draw` then
        // rewrites into a link to the rest of the display list.
        if stack.is_empty() && p + 16 == end && qwc == 0 {
            spans.push(p..p + 16);
            return vif.done().then_some((out, spans));
        }
        // Where this tag's data is (REF/REFS: at ADDR).
        let data = if matches!(id, 3 | 4) { addr } else { p + 16 };
        if data + qwc * 16 > RAM || (inside && !matches!(id, 3 | 4) && data + qwc * 16 > end) {
            stop(p, "data range");
            return None;
        }
        if let Err(e) = vif.walk(g, p + 8, data, qwc, &mut out) {
            stop(p, e);
            return None;
        }
        if !inside {
            spans.push(p..p + 16);
        }
        if !inside || matches!(id, 3 | 4) {
            if qwc > 0 {
                spans.push(data..data + qwc * 16);
            }
        }
        match id {
            // CNT: the next tag follows the data.
            1 => p = data + qwc * 16,
            // NEXT: the next tag is at ADDR.
            2 => p = addr,
            // REF/REFS: data at ADDR, the next tag follows this one.
            3 | 4 => p += 16,
            // CALL: ADDR, then back after the data.
            5 if stack.len() < 2 => {
                stack.push(data + qwc * 16);
                p = addr;
            }
            // RET.
            6 => match stack.pop() {
                Some(r) => p = r,
                None => {
                    stop(p, "RET without CALL");
                    return None;
                }
            },
            // END.
            7 if stack.is_empty() => {
                spans.push(p..p + 16);
                return vif.done().then_some((out, spans));
            }
            _ => {
                stop(p, "tag id");
                return None;
            }
        }
    }
    None
}

/// A VIF1 code stream walked across DMA transfers: `DIRECT` payloads are
/// collected; VU1 state codes are stepped over.
#[derive(Default)]
struct VifWalk {
    /// Bytes of the current code's payload still to come, and whether it
    /// is GIF data (`DIRECT`).
    left: usize,
    direct: bool,
    cl: u32,
    wl: u32,
}

impl VifWalk {
    /// Whether the stream ended between codes.
    fn done(&self) -> bool {
        self.left == 0
    }

    /// The two VIF words of the tag at `tag_hi` (its upper half), then
    /// `qwc` quadwords at `data`.
    fn walk(&mut self, g: &mut dyn Guest, tag_hi: u32, data: u32, qwc: u32, out: &mut Vec<u8>) -> Result<(), &'static str> {
        // (address, bytes) pieces of this transfer, in stream order.
        let pieces = [(tag_hi, 8u32), (data, qwc * 16)];
        for (base, len) in pieces {
            let mut a = base;
            let end = base + len;
            while a < end {
                if self.left > 0 {
                    let n = (self.left as u32).min(end - a);
                    if self.direct {
                        for k in 0..n / 4 {
                            out.extend_from_slice(&g.read_u32(a + k * 4).to_le_bytes());
                        }
                    }
                    a += n;
                    self.left -= n as usize;
                    continue;
                }
                let code = g.read_u32(a);
                a += 4;
                let cmd = (code >> 24) & 0x7f;
                let imm = code & 0xffff;
                let num = (code >> 16) & 0xff;
                match cmd {
                    // NOP, STCYCL, OFFSET, BASE, ITOP, STMOD, MSKPATH3, MARK,
                    // FLUSHE, FLUSH, FLUSHA.
                    0x00 | 0x02..=0x07 | 0x10 | 0x11 | 0x13 => {}
                    0x01 => {
                        self.cl = imm & 0xff;
                        self.wl = (imm >> 8) & 0xff;
                    }
                    // VU1 program runs: the forest's HUD loads the VU1
                    // header between its 2D parts (no GIF output). The
                    // front end still runs them (the item is not VU1-free).
                    0x14 | 0x15 | 0x17 => {}
                    0x20 => self.left = 4,
                    0x30 | 0x31 => self.left = 16,
                    // MPG: num * 8 bytes (0 = 256).
                    0x4a => {
                        self.left = if num == 0 { 256 * 8 } else { num as usize * 8 };
                        self.direct = false;
                        continue;
                    }
                    0x50 | 0x51 => {
                        // The payload starts at the next quadword.
                        if a % 16 != 0 {
                            return Err("DIRECT not quadword aligned");
                        }
                        self.left = if imm == 0 { 65536 * 16 } else { imm as usize * 16 };
                        self.direct = true;
                        continue;
                    }
                    0x60..=0x7f => self.left = unpack_bytes(cmd, num, self.cl, self.wl),
                    _ => return Err("unknown VIF code"),
                }
                self.direct = false;
            }
        }
        Ok(())
    }
}

/// Payload bytes of an UNPACK (`cmd`, NUM `num`) under CL/WL `cl`/`wl`
/// (as `sor_vu1`'s VIF does).
fn unpack_bytes(cmd: u32, num: u32, cl: u32, wl: u32) -> usize {
    let vn = (cmd >> 2) & 3;
    let vl = cmd & 3;
    let n = if num == 0 { 256 } else { num };
    let (cl1, wl1) = (cl.max(1), wl.max(1));
    let elems = if cl1 >= wl1 { n } else { (0..n).filter(|k| k % wl1 < cl1).count() as u32 };
    let vbits = if vl == 3 { 16 } else { (32 >> vl) * (vn + 1) };
    (elems as usize * vbits as usize).div_ceil(32) * 4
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
