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

use sor_native::items::{HudKind, HudList, HudRec, HudVert, UiList, UiOp};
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
    if this == pc::GAME_HUD && pc::on() {
        let recs = pc::records(g, this);
        pc::forget();
        match recs {
            Ok(recs) => {
                if why {
                    let mut by: std::collections::BTreeMap<u32, usize> = Default::default();
                    recs.iter().for_each(|r| *by.entry(r.elem).or_default() += 1);
                    eprintln!("hud-why ot {this:x}: PC HUD {} records by element {by:x?}", recs.len());
                }
                return Some(Built { item: Item::Hud(HudList { ot: this, recs }), claims: vec![start..end], meshes: Vec::new() });
            }
            Err(kind) if why => eprintln!("hud-why ot {this:x}: PC HUD left to the packet path (record kind {kind})"),
            Err(_) => {}
        }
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

/// The gameplay HUD the PC way (display.ini `hud_renderer = pc`): the
/// records of the HUD's list read straight from it, each tagged with the
/// game routine that entered it.
pub mod pc {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    use super::*;
    use crate::hooks::{Call, CallHook, HookCx};

    /// The gameplay HUD's list (life gauge, item box, crowd meter,
    /// numbers, icons). Menus, text and effects keep their register lists.
    pub const GAME_HUD: u32 = 0x4f0800;
    /// `classPRIM_OT::entry(this, prim, depth)` and `entry(this, prim)`.
    const ENTRY_DEPTH: u32 = 0x1378e0;
    const ENTRY: u32 = 0x137910;
    /// `classANM_SPR::spr_gp_disp`: the sprite drawer HUD code calls.
    const SPR: u32 = 0x334c00;
    /// The fog colour a fogged record sets first.
    const FOG_COLOUR: u32 = 0x4e4810;
    const MAX_RECS: usize = 1 << 16;

    static ON: AtomicBool = AtomicBool::new(false);

    /// Record address -> game routine that entered it.
    fn owners() -> &'static Mutex<HashMap<u32, u32>> {
        static M: std::sync::OnceLock<Mutex<HashMap<u32, u32>>> = std::sync::OnceLock::new();
        M.get_or_init(|| Mutex::new(HashMap::new()))
    }

    /// Turns the PC HUD on or off (the owner hook must be installed:
    /// [`install`]). `SOR_PC_HUD=0/1` overrides.
    pub fn set(on: bool) {
        ON.store(on, Ordering::Relaxed);
    }

    pub fn on() -> bool {
        static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
        let env = *ENV.get_or_init(|| std::env::var("SOR_PC_HUD").ok().map(|v| v.trim() != "0"));
        env.unwrap_or_else(|| ON.load(Ordering::Relaxed))
    }

    /// Records drawn: their owners are not needed again.
    pub fn forget() {
        owners().lock().unwrap().clear();
    }

    struct Owners {
        spr_caller: Option<u32>,
    }

    impl CallHook for Owners {
        fn name(&self) -> &str {
            "pc hud owners"
        }
        fn addrs(&self) -> Vec<u32> {
            vec![ENTRY_DEPTH, ENTRY, SPR]
        }
        fn before(&mut self, _cx: &mut HookCx<'_>, call: &mut Call) {
            if !on() {
                return;
            }
            match call.addr {
                SPR => self.spr_caller = Some(call.caller),
                _ => {
                    let rec = call.int.get(1).copied().unwrap_or(0) as u32;
                    let who = self.spr_caller.unwrap_or(call.caller);
                    owners().lock().unwrap().insert(rec, who);
                }
            }
        }
        fn after(&mut self, _cx: &mut HookCx<'_>, call: &mut Call) {
            if call.addr == SPR {
                self.spr_caller = None;
            }
        }
    }

    /// Adds the hook that notes which game routine entered each record.
    pub fn install(m: &mut crate::Machine) {
        m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new())).add(Box::new(Owners { spr_caller: None }));
    }

    /// The records of list `ot` (after `draw`, which leaves them in
    /// place), as `draw_tag_make` (0x133960) reads them. `Err(kind)` for a
    /// record kind not read here (the list then keeps the packet path).
    pub fn records(g: &mut dyn Guest, ot: u32) -> Result<Vec<HudRec>, u32> {
        let owners = owners().lock().unwrap().clone();
        let mut out = Vec::new();
        let mut p = g.read_u32(ot + 8);
        let mut n = 0;
        while p != 0 {
            n += 1;
            if n > MAX_RECS {
                return Err(u32::MAX);
            }
            let tag = g.read_u32(p);
            if tag & 0x8000_0000 == 0 {
                p = tag;
                continue;
            }
            let attr = g.read_u32(p + 4);
            let elem = owners.get(&p).copied().unwrap_or(0);
            let mut push = |kind: HudKind| out.push(HudRec { elem, kind });
            let ctx = ((attr >> 9) & 1) as u8;
            if attr & 0x40 != 0 {
                // ALPHA_1/2: the record's fixed alpha and blend.
                let value = (g.read_u8(p + 0xf) as u64) << 32 | ((attr >> 11) & 0xff) as u64;
                push(HudKind::Reg { reg: 0x42 + ctx, value });
            }
            if attr & 0x20 != 0 {
                push(HudKind::Reg { reg: 0x3d, value: g.read_u32(FOG_COLOUR) as u64 });
            }
            let prim = (attr & 0x7ff) as u16;
            let xyz = |g: &mut dyn Guest, o: u32| HudVert { xyz: g.read_u64(p + o), uv: 0 };
            let tex = |g: &mut dyn Guest| {
                let (t, pix, clut) = (g.read_u32(p + 0x10), g.read_u16(p + 0x14) as u32, g.read_u16(p + 0x16) as u32);
                sor_sim::gen::c_vram::get_tex0_12ea90(g, t, pix, clut)
            };
            // A corner `wh` (W + H << 15, as the game adds it) past `v`.
            let past = |v: HudVert, w: u16, h: u16| {
                let lo = (v.xyz as u32).wrapping_add((w as i32).wrapping_add((h as i32) << 15) as u32);
                HudVert { xyz: (v.xyz & !0xffff_ffff) | lo as u64, uv: 0 }
            };
            let rgba = g.read_u32(p + 8);
            let kind = attr >> 26;
            match kind {
                1 => push(HudKind::Reg { reg: (attr & 0xff) as u8, value: g.read_u64(p + 8) }),
                // TILE / TILE_WH.
                5 | 11 => {
                    let verts = vec![xyz(g, 0x10), xyz(g, 0x18)];
                    push(HudKind::Prim { prim, tex0: None, rgba, verts });
                }
                6 => {
                    let v0 = xyz(g, 0x10);
                    let v1 = past(v0, g.read_u16(p + 0x18), g.read_u16(p + 0x1a));
                    push(HudKind::Prim { prim, tex0: None, rgba, verts: vec![v0, v1] });
                }
                // SPRT_UV.
                8 => {
                    let tex0 = tex(g);
                    let mut v0 = xyz(g, 0x20);
                    v0.uv = g.read_u32(p + 0x18);
                    let mut v1 = past(v0, g.read_u16(p + 0x28), g.read_u16(p + 0x2a));
                    v1.uv = g.read_u32(p + 0x1c);
                    push(HudKind::Prim { prim, tex0: Some(tex0), rgba, verts: vec![v0, v1] });
                }
                // POLY_F3 / POLY_F4.
                12 | 13 => {
                    let n = if kind == 12 { 3 } else { 4 };
                    let verts = (0..n).map(|i| xyz(g, 0x10 + 8 * i)).collect();
                    push(HudKind::Prim { prim, tex0: None, rgba, verts });
                }
                // POLY_FT3_UV / POLY_FT4_UV.
                16 | 17 => {
                    let tex0 = tex(g);
                    let at = [(0x18, 0x20), (0x1c, 0x28), (0x30, 0x38), (0x34, 0x40)];
                    let n = if kind == 16 { 3 } else { 4 };
                    let verts = at[..n]
                        .iter()
                        .map(|&(u, x)| HudVert { xyz: g.read_u64(p + x), uv: g.read_u32(p + u) })
                        .collect();
                    push(HudKind::Prim { prim, tex0: Some(tex0), rgba, verts });
                }
                k => return Err(k),
            }
            p = tag & 0x7fff_ffff;
        }
        Ok(out)
    }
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
