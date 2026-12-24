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
    let why = super::env_set!("SOR_HUD_WHY");
    if end <= start || end - start > 0x10_0000 {
        if why {
            eprintln!("hud-why ot {this:x}: buffer {start:x}..{end:x} rejected");
        }
        return None;
    }
    if pc::LISTS.contains(&this) && pc::on() {
        let recs = pc::records_and_labels(g, this);
        match recs {
            Ok((recs, labels)) => {
                if why {
                    let mut by: std::collections::BTreeMap<u32, usize> = Default::default();
                    recs.iter().for_each(|r| *by.entry(r.elem).or_default() += 1);
                    eprintln!("hud-why ot {this:x}: PC HUD {} records by element {by:x?} crowd {:?}", recs.len(), pc::crowd());
                    if super::env_set!("SOR_HUD_PARTS") {
                        for r in &recs {
                            if let HudKind::Prim { verts, tex0, rgba, prim } = &r.kind {
                                let xs = verts.iter().map(|v| (v.xyz & 0xffff) as f32 / 16.0);
                                let ys = verts.iter().map(|v| ((v.xyz >> 16) & 0xffff) as f32 / 16.0);
                                let (x0, x1) = xs.fold((f32::MAX, f32::MIN), |a, x| (a.0.min(x), a.1.max(x)));
                                let (y0, y1) = ys.fold((f32::MAX, f32::MIN), |a, y| (a.0.min(y), a.1.max(y)));
                                let uv: Vec<(u32, u32)> = verts.iter().map(|v| ((v.uv & 0x3fff) / 16, (v.uv >> 16 & 0x3fff) / 16)).collect();
                                eprintln!("  part {:x} {:>3} prim {prim:x} tex {:x} rgba {rgba:08x} x {x0:.1}..{x1:.1} y {y0:.1}..{y1:.1} uv {uv:?}", r.elem, r.part, tex0.unwrap_or(0) & 0x3fff);
                            }
                        }
                    }
                }
                pc::note(this, &recs, labels);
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

    use sor_native::live_hud::{Label, Lists};

    use super::*;
    use crate::hooks::{Call, CallHook, HookCx};

    /// The gameplay HUD's list (life gauge, item box, crowd meter,
    /// numbers, icons; also the title, menus and fades).
    pub const GAME_HUD: u32 = 0x4f0800;
    /// The 2D lists read as records: the HUD's and the two after it
    /// (menus, message windows, text). 0x4f07f0 (effects) keeps its
    /// register list.
    pub const LISTS: [u32; 3] = [GAME_HUD, 0x4f0810, 0x4f0820];
    /// `classPRIM_OT::entry(this, prim, depth)` and `entry(this, prim)`.
    const ENTRY_DEPTH: u32 = 0x1378e0;
    const ENTRY: u32 = 0x137910;
    /// `classANM_SPR::spr_gp_disp`: the sprite drawer HUD code calls.
    const SPR: u32 = 0x334c00;
    /// `classCOCKPIT::level_disp_trans(this)`: the crowd meter's drawer.
    const LEVEL_DISP: u32 = 0x207490;
    /// `classGAUGE::entry00_life_gauge(this, ...)`: the player's life bar.
    const LIFE_GAUGE: u32 = 0x20f400;
    /// `classITEM_DISP::entry_arrow_icon(this, icon, pos, ...)`: the label
    /// or arrow over a thing, and `classANM_SPR`'s size of a sprite, which
    /// it asks for the label's width.
    const LABEL: u32 = sor_native::live_hud::LABEL;
    const SPR_SIZE: u32 = 0x334a40;
    /// The effects' list: a label's pointer line goes there.
    const EFFECTS: u32 = 0x4f07f0;
    /// The fog colour a fogged record sets first.
    const FOG_COLOUR: u32 = 0x4e4810;
    const MAX_RECS: usize = 1 << 16;

    static ON: AtomicBool = AtomicBool::new(false);

    /// Record address -> (game routine that entered it, sprite number + 1
    /// or 0).
    fn owners() -> &'static Mutex<HashMap<u32, (u32, u32)>> {
        static M: std::sync::OnceLock<Mutex<HashMap<u32, (u32, u32)>>> = std::sync::OnceLock::new();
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

    static MODERN: AtomicBool = AtomicBool::new(true);

    /// HUD style with the PC HUD: Modern (true: the crowd meter shows its
    /// exact value, moves smoothly and lights up as the crowd gets going)
    /// or Exact (false: as the game draws it). `SOR_HUD_STYLE=exact|modern`
    /// overrides.
    pub fn set_modern(on: bool) {
        MODERN.store(on, Ordering::Relaxed);
    }

    pub fn modern() -> bool {
        static ENV: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
        let env = *ENV.get_or_init(|| std::env::var("SOR_HUD_STYLE").ok().map(|v| v.trim() != "exact"));
        env.unwrap_or_else(|| MODERN.load(Ordering::Relaxed))
    }

    /// Records drawn: their owners are not needed again (only this
    /// list's: the other lists are drawn after it).
    fn forget(recs: &[u32]) {
        let mut o = owners().lock().unwrap();
        if o.len() > 1 << 16 {
            o.clear();
        }
        recs.iter().for_each(|r| {
            o.remove(r);
        });
        let mut l = label_recs().lock().unwrap();
        if !l.is_empty() {
            recs.iter().for_each(|r| {
                l.remove(r);
            });
        }
    }

    struct Owners {
        spr_caller: Option<(u32, u32)>,
        /// The label being drawn.
        label: Option<Label>,
        width: u32,
    }

    /// Record address -> the label it is part of.
    fn label_recs() -> &'static Mutex<HashMap<u32, Label>> {
        static M: std::sync::OnceLock<Mutex<HashMap<u32, Label>>> = std::sync::OnceLock::new();
        M.get_or_init(|| Mutex::new(HashMap::new()))
    }

    impl CallHook for Owners {
        fn name(&self) -> &str {
            "pc hud owners"
        }
        fn addrs(&self) -> Vec<u32> {
            vec![ENTRY_DEPTH, ENTRY, SPR, LEVEL_DISP, LIFE_GAUGE, LABEL, SPR_SIZE]
        }
        fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
            if !on() {
                return;
            }
            match call.addr {
                SPR_SIZE => {}
                LABEL => {
                    let pos = call.int.get(2).copied().unwrap_or(0) as u32;
                    self.label = WATCH.load(Ordering::Relaxed).then(|| {
                        let g = cx.guest();
                        Label { at: std::array::from_fn(|i| f32::from_bits(g.read_u32(pos + 4 * i as u32))), text: None }
                    });
                }
                LEVEL_DISP => COCKPIT.store(call.int.first().copied().unwrap_or(0) as u32, Ordering::Relaxed),
                LIFE_GAUGE => GAUGE.store(call.int.first().copied().unwrap_or(0) as u32, Ordering::Relaxed),
                SPR => self.spr_caller = Some((call.caller, call.int.get(1).copied().unwrap_or(0) as u32 + 1)),
                _ => {
                    let rec = call.int.get(1).copied().unwrap_or(0) as u32;
                    let who = self.spr_caller.unwrap_or((call.caller, 0));
                    owners().lock().unwrap().insert(rec, who);
                    if let Some(l) = self.label.as_mut() {
                        if call.int.first().copied().unwrap_or(0) as u32 == EFFECTS {
                            // The line from the point to its label.
                            let xy = cx.guest().read_u32(rec + 0x10);
                            l.text = Some(([(xy & 0xffff) as i32, (xy >> 16) as i32], self.width));
                        } else if who.0 == LABEL {
                            label_recs().lock().unwrap().insert(rec, *l);
                        }
                    }
                }
            }
        }
        fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
            match call.addr {
                SPR => self.spr_caller = None,
                LABEL => self.label = None,
                // (Its later ones are other sprites'.)
                SPR_SIZE if self.label.is_some_and(|l| l.text.is_none()) => {
                    self.width = cx.guest().read_u32(call.int.get(1).copied().unwrap_or(0) as u32 + 8);
                }
                _ => {}
            }
        }
    }

    static WATCH: AtomicBool = AtomicBool::new(false);
    static NEWEST: Mutex<Option<Lists>> = Mutex::new(None);

    /// Whether to keep each list's newest records for [`newest`]
    /// (pictures between steps).
    pub fn watch(on: bool) {
        WATCH.store(on, Ordering::Relaxed);
        if !on {
            *NEWEST.lock().unwrap() = None;
            label_recs().lock().unwrap().clear();
        }
    }

    pub(super) fn note(ot: u32, recs: &[HudRec], labels: Vec<Option<Label>>) {
        if !WATCH.load(Ordering::Relaxed) {
            return;
        }
        let mut n = NEWEST.lock().unwrap();
        let n = n.get_or_insert_default();
        if ot == GAME_HUD {
            n.labels = std::sync::Arc::new(labels);
        }
        match n.lists.iter_mut().find(|l| l.0 == ot) {
            Some(l) => l.1 = std::sync::Arc::new(recs.to_vec()),
            None => n.lists.push((ot, std::sync::Arc::new(recs.to_vec()))),
        }
    }

    /// The lists as the game last drew them. Each time it does makes a new
    /// one, the same or not: that tells the steps apart.
    pub(crate) fn newest() -> Lists {
        NEWEST.lock().unwrap().clone().unwrap_or_default()
    }

    /// Adds the hook that notes which game routine entered each record.
    pub fn install(m: &mut crate::Machine) {
        m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new())).add(Box::new(Owners { spr_caller: None, label: None, width: 0 }));
    }

    /// The records of list `ot` (after `draw`, which leaves them in
    /// place), as `draw_tag_make` (0x133960) reads them. `Err(kind)` for a
    /// record kind not read here (the list then keeps the packet path).
    pub fn records(g: &mut dyn Guest, ot: u32) -> Result<Vec<HudRec>, u32> {
        records_and_labels(g, ot).map(|r| r.0)
    }

    /// [`records`], and of each shape of a label which label it is.
    pub(super) fn records_and_labels(g: &mut dyn Guest, ot: u32) -> Result<(Vec<HudRec>, Vec<Option<Label>>), u32> {
        let mut seen = Vec::new();
        let mut labels = Vec::new();
        let r = read_records(g, ot, &mut seen, &mut labels);
        forget(&seen);
        r.map(|r| (r, labels))
    }

    /// One record at `p`, into what it does. `Err(kind)`: not read here.
    pub(crate) fn record(g: &mut dyn Guest, p: u32, elem: u32, part: u32, out: &mut Vec<HudRec>) -> Result<(), u32> {
        let attr = g.read_u32(p + 4);
        let mut push = |kind: HudKind| out.push(HudRec { elem, part, kind });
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
        let xyz = |g: &mut dyn Guest, o: u32| HudVert::at(g.read_u64(p + o));
        let tex = |g: &mut dyn Guest| {
            let (t, pix, clut) = (g.read_u32(p + 0x10), g.read_u16(p + 0x14) as u32, g.read_u16(p + 0x16) as u32);
            sor_sim::gen::c_vram::get_tex0_12ea90(g, t, pix, clut)
        };
        // A corner `wh` (W + H << 15, as the game adds it) past `v`.
        let past = |v: HudVert, w: u16, h: u16| {
            let lo = (v.xyz as u32).wrapping_add((w as i32).wrapping_add((h as i32) << 15) as u32);
            HudVert { xyz: (v.xyz & !0xffff_ffff) | lo as u64, ..HudVert::at(0) }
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
                    .map(|&(u, x)| HudVert { uv: g.read_u32(p + u), ..HudVert::at(g.read_u64(p + x)) })
                    .collect();
                push(HudKind::Prim { prim, tex0: Some(tex0), rgba, verts });
            }
            // POLY_FT3_ST / POLY_FT4_ST: `ST` and `Q` of their own.
            14 | 15 => {
                let tex0 = tex(g);
                let at = [(0x18, 0x20, 0x28), (0x30, 0x24, 0x38), (0x40, 0x48, 0x50), (0x58, 0x4c, 0x60)];
                let n = if kind == 14 { 3 } else { 4 };
                let verts = at[..n]
                    .iter()
                    .map(|&(st, q, x)| HudVert { st: Some(g.read_u64(p + st)), q: Some(g.read_u32(p + q)), ..HudVert::at(g.read_u64(p + x)) })
                    .collect();
                push(HudKind::Prim { prim, tex0: Some(tex0), rgba, verts });
            }
            // SPRT_ST: a sprite with float texture coordinates.
            7 => {
                let tex0 = tex(g);
                let mut v0 = xyz(g, 0x20);
                v0.st = Some(g.read_u64(p + 0x18));
                let mut v1 = past(v0, g.read_u16(p + 0x30), g.read_u16(p + 0x32));
                v1.st = Some(g.read_u64(p + 0x28));
                v0.q = Some(0x3f80_0000);
                push(HudKind::Prim { prim, tex0: Some(tex0), rgba, verts: vec![v0, v1] });
            }
            // LINE_G2.
            18 => {
                let mut v0 = xyz(g, 0x10);
                v0.rgba = Some(g.read_u32(p + 0x20));
                let mut v1 = xyz(g, 0x18);
                v1.rgba = Some(g.read_u32(p + 0x24));
                push(HudKind::Prim { prim, tex0: None, rgba: v0.rgba.unwrap_or(0), verts: vec![v0, v1] });
            }
            // POLY_G3 / POLY_G4.
            19 | 20 => {
                let at: &[(u32, u32)] = if kind == 19 { &[(0x8, 0x18), (0x10, 0x20), (0x14, 0x28)] } else { &[(0x10, 0x18), (0x14, 0x20), (0x28, 0x30), (0x2c, 0x38)] };
                let verts: Vec<HudVert> = at.iter().map(|&(c, x)| HudVert { rgba: Some(g.read_u32(p + c)), ..HudVert::at(g.read_u64(p + x)) }).collect();
                let first = verts[0].rgba.unwrap_or(0);
                push(HudKind::Prim { prim, tex0: None, rgba: first, verts });
            }
            // POLY_GT3_UV / POLY_GT4_UV.
            21 | 22 => {
                let tex0 = tex(g);
                let n = if kind == 21 { 3 } else { 4 };
                let verts: Vec<HudVert> = (0..n)
                    .map(|i| {
                        let b = p + 0x18 + 0x10 * i;
                        HudVert { rgba: Some(g.read_u32(b)), uv: g.read_u32(b + 4), ..HudVert::at(g.read_u64(b + 8)) }
                    })
                    .collect();
                let first = verts[0].rgba.unwrap_or(0);
                push(HudKind::Prim { prim, tex0: Some(tex0), rgba: first, verts });
            }
            // Strips: their length in the attributes.
            23 | 24 | 27 | 28 | 25 | 26 | 29 | 30 => {
                let n = (attr >> 19) & 127;
                let (tex0, first, step, count) = match kind {
                    23 | 24 => (None, 0x10, 8, n),
                    27 | 28 => (None, 0x10, 0x10, n),
                    25 => (Some(tex(g)), 0x18, 0x10, n),
                    26 | 30 => (Some(tex(g)), 0x18, 0x18, n >> 1),
                    _ => (Some(tex(g)), 0x18, 0x10, n >> 1),
                };
                if count == 0 || count > 64 {
                    return Err(kind);
                }
                let verts: Vec<HudVert> = (0..count)
                    .map(|i| {
                        let b = p + first + step * i;
                        let mut v = HudVert::at(g.read_u64(b));
                        match kind {
                            27 | 28 => v.rgba = Some(g.read_u32(b + 8)),
                            25 => v.uv = g.read_u32(b + 0xc),
                            26 => {
                                v.q = Some(g.read_u32(b + 0xc));
                                v.st = Some(g.read_u64(b + 0x10));
                                v.rgba = Some(rgba);
                            }
                            29 => {
                                v.uv = g.read_u32(b + 0xc);
                                v.rgba = Some(g.read_u32(b + 8));
                            }
                            30 => {
                                let rq = g.read_u64(b + 8);
                                v.rgba = Some(rq as u32);
                                v.q = Some((rq >> 32) as u32);
                                v.st = Some(g.read_u64(b + 0x10));
                            }
                            _ => {}
                        }
                        v
                    })
                    .collect();
                push(HudKind::Prim { prim, tex0, rgba, verts });
            }
            k => return Err(k),
        }
        Ok(())
    }

    fn read_records(g: &mut dyn Guest, ot: u32, seen: &mut Vec<u32>, labels: &mut Vec<Option<Label>>) -> Result<Vec<HudRec>, u32> {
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
            seen.push(p);
            let (elem, part) = owners.get(&p).copied().unwrap_or((0, 0));
            let first = out.len();
            record(g, p, elem, part, &mut out)?;
            if elem == LABEL {
                let l = label_recs().lock().unwrap().get(&p).copied();
                labels.extend(out[first..].iter().filter(|r| matches!(r.kind, HudKind::Prim { .. })).map(|_| l));
            }
            p = tag & 0x7fff_ffff;
        }
        if ot == GAME_HUD && modern() {
            modern_crowd::apply(g, &mut out);
            modern_life::apply(g, &mut out);
        }
        Ok(out)
    }

    /// The Modern crowd meter (HUD style Modern): the game's own meter
    /// (horn, fill, "Total", the salvo count and the chain-timer bar,
    /// all `classCOCKPIT::level_disp_trans` records below y 164 of the
    /// 224-line field) is left out, and the game's numbers go to the PC,
    /// which draws its own meter ([`crowd`]). Display only: nothing in
    /// the game changes.
    mod modern_crowd {
        use super::*;

        /// classAUDIENCE state (+0xc54 of 0x4fe920): 0 filling, 1 full,
        /// 2-3 a weapon thrown in, 4 the player holds it.
        const STATE: u32 = 0x4ff574;
        /// `classCOCKPIT` fields (sor-types).
        const DISP_TOTAL: u32 = 0x4448;
        const DISP_SALVO: u32 = 0x444c;
        const METER: u32 = 0x4458;
        const METER_MAX: u32 = 0x445c;
        /// The meter's records: y (1/16 px, with the screen offset) at or
        /// below this. The salvo banners sit far above (y < 2020).
        const LOW: u64 = 2100 * 16;

        pub(super) fn apply(g: &mut dyn Guest, recs: &mut Vec<HudRec>) {
            let low = |r: &HudRec| match &r.kind {
                HudKind::Prim { verts, .. } => verts.iter().all(|v| (v.xyz >> 16) & 0xffff >= LOW),
                HudKind::Reg { .. } => false,
            };
            let ours = |r: &HudRec| r.elem == 0x207490 && low(r);
            if !recs.iter().any(ours) {
                return;
            }
            let cockpit = COCKPIT.load(Ordering::Relaxed);
            if cockpit == 0 {
                return;
            }
            let view = Crowd {
                meter: g.read_u32(cockpit + METER) as i32,
                max: g.read_u32(cockpit + METER_MAX) as i32,
                state: g.read_u8(STATE),
                total: g.read_u32(cockpit + DISP_TOTAL) as i32,
                salvo: g.read_u32(cockpit + DISP_SALVO) as i32,
                seq: 0,
            };
            recs.retain(|r| !ours(r));
            let mut c = crowd_slot().lock().unwrap();
            let seq = c.as_ref().map_or(0, |v| v.seq) + 1;
            *c = Some(Crowd { seq, ..view });
        }
    }

    /// The player's `classGAUGE` (the `this` of its last life-bar draw).
    static GAUGE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

    /// The Modern life bar: the game's fill (a yellow picture strip inside
    /// its frame) drawn as a shape with a gold gradient instead, its width
    /// eased so a hit slides it down behind the game's red trail, and a
    /// red glow that beats while life is under a sixth. The frame, trail
    /// and everything else stay the game's.
    mod modern_life {
        use super::*;

        const YELLOW: u32 = 0x7f00_7f7f;
        /// `classGAUGE`: mOrg (life) +0x10, mMax +0x18.
        const ORG: u32 = 0x10;
        const MAX: u32 = 0x18;

        #[derive(Default)]
        struct Ease {
            w: Option<f32>,
            t: u32,
        }

        fn ease() -> &'static Mutex<Ease> {
            static E: std::sync::OnceLock<Mutex<Ease>> = std::sync::OnceLock::new();
            E.get_or_init(|| Mutex::new(Ease::default()))
        }

        pub(super) fn apply(g: &mut dyn Guest, recs: &mut Vec<HudRec>) {
            let Some(i) = recs.iter().position(|r| {
                r.elem == LIFE_GAUGE && r.part == 0 && matches!(&r.kind, HudKind::Prim { tex0: Some(_), rgba, verts, .. } if *rgba == YELLOW && verts.len() == 2)
            }) else {
                return;
            };
            let HudKind::Prim { prim, verts, .. } = recs[i].kind.clone() else { return };
            let gauge = GAUGE.load(Ordering::Relaxed);
            let (life, max) = if gauge != 0 { (g.read_u32(gauge + ORG) as i32, g.read_u32(gauge + MAX) as i32) } else { (1, 1) };
            let (x0, y0) = ((verts[0].xyz & 0xffff) as f32, ((verts[0].xyz >> 16) & 0xffff) as f32);
            let (x1, y1) = ((verts[1].xyz & 0xffff) as f32, ((verts[1].xyz >> 16) & 0xffff) as f32);
            let want = x1 - x0;
            let mut e = ease().lock().unwrap();
            e.t = e.t.wrapping_add(1);
            let w = match e.w {
                Some(w) if (w - want).abs() < 2400.0 => w + (want - w) * 0.22,
                _ => want,
            };
            e.w = Some(w);
            let t = e.t as f32;
            drop(e);
            let z = verts[0].xyz & !0xffff_ffff;
            let at = |x: f32, y: f32, c: u32| HudVert { rgba: Some(c), ..HudVert::at(z | (y.round() as u64 & 0xffff) << 16 | (x.round() as u64 & 0xffff)) };
            let xe = x0 + w.max(0.0);
            // Light gold above, deep amber below (untextured: 0..255).
            let (top, bottom) = (0x80_68_f4_ffu32, 0x80_10_a0_e8u32);
            // Untextured, Gouraud, triangle strip; blending and context kept.
            let shape = (prim & (0x40 | 0x200)) as u16 | 4 | 8;
            let bar = vec![at(x0, y0, top), at(xe, y0, top), at(x0, y1, bottom), at(xe, y1, bottom)];
            recs[i].kind = HudKind::Prim { prim: shape, tex0: None, rgba: top, verts: bar };
            // Low life: a red glow round the bar, beating.
            if max > 0 && life * 6 < max && life > 0 {
                let beat = 0.5 + 0.5 * (t * 0.18).sin();
                let a = (beat * 0x60 as f32) as u32;
                let red = a << 24 | 0x00_20_30_ff;
                let ctx = ((prim >> 9) & 1) as u8;
                let pad = 48.0;
                let glow = vec![at(x0 - pad, y0 - pad, red), at(xe + pad, y0 - pad, red), at(x0 - pad, y1 + pad, red), at(xe + pad, y1 + pad, red)];
                let elem = recs[i].elem;
                // Additive: Cs * As + Cd; the bar's own blend after it.
                let blend = recs[..i].iter().rev().find_map(|r| match r.kind {
                    HudKind::Reg { reg, value } if reg == 0x42 + ctx => Some(value),
                    _ => None,
                });
                let mut add = vec![
                    HudRec { elem, part: 0, kind: HudKind::Reg { reg: 0x42 + ctx, value: 0x48 } },
                    HudRec { elem, part: 0, kind: HudKind::Prim { prim: 4 | 8 | 0x40 | (ctx as u16) << 9, tex0: None, rgba: red, verts: glow } },
                ];
                if let Some(v) = blend {
                    add.push(HudRec { elem, part: 0, kind: HudKind::Reg { reg: 0x42 + ctx, value: v } });
                }
                recs.splice(i..i, add);
            }
        }
    }

    /// `classCOCKPIT` (the `this` of its last `level_disp_trans`).
    static COCKPIT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

    /// What the game's crowd meter showed in the last frame it drew one
    /// (HUD style Modern). `seq` counts the frames it was drawn in.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct Crowd {
        /// Excitement and its maximum (`classCOCKPIT::mMeter`/`mMeter_max`).
        pub meter: i32,
        pub max: i32,
        /// classAUDIENCE state: 0 filling, 1 full, 2-3 weapon thrown, 4 held.
        pub state: u8,
        /// Salvos in total and the last salvo, as the game counts them up.
        pub total: i32,
        pub salvo: i32,
        pub seq: u64,
    }

    fn crowd_slot() -> &'static Mutex<Option<Crowd>> {
        static C: std::sync::OnceLock<Mutex<Option<Crowd>>> = std::sync::OnceLock::new();
        C.get_or_init(|| Mutex::new(None))
    }

    /// The crowd meter the game last drew (Modern style), for the PC's own.
    pub fn crowd() -> Option<Crowd> {
        *crowd_slot().lock().unwrap()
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
    let why = super::env_set!("SOR_HUD_WHY");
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
