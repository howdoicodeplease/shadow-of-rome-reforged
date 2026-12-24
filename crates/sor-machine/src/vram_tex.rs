//! Fills `sor_native::textab`, the textures loaded once from the game's
//! own texture files, by watching the game's VRAM manager.
//!
//! `classVRAM::alloc` (0x12f1d0) registers an OIM texture file: it gives
//! each picture a `TEX_INFO` (VRAM page, size, format, palette address,
//! `TEX0`) and copies pixels and palettes into the GS, once (mode 0) or as
//! a transfer the game repeats every frame (mode 1). After the call this
//! hook reads the file the same way and files every picture, with each of
//! its palettes, under the `TEX0` a draw uses for it (the one
//! `classTEX_HANDLE::get_tex0` 0x12ea90 builds). `frame_free` (0x12feb0),
//! `frame_init` (0x12ffa0) and `init` (0x1300f0) drop what they release.
//!
//! Read-only: it never writes guest memory, never changes an argument and
//! never answers a call, so the game runs exactly as without it.
//!
//! Files the table does not read yet are skipped (and counted): whole-page
//! transfers (OIM `Trans_flg`) and mode 2 files registered for the first
//! time without a copy. Their textures keep coming from the GS path.

use std::sync::{Arc, Mutex};

use sor_native::textab::{self, psm, Entry, Pixels};
use sor_platform::hw::TexSend;
use sor_platform::snapshot::{Reader, SnapError, Writer};
use sor_sim::guest::Guest;

use crate::hooks::{Call, CallHook, HookCx};

/// `classVRAM::alloc(this, oim, frame, kind, alloc_type)`.
pub const ALLOC: u32 = 0x0012_f1d0;
/// `classVRAM::frame_free(this, frame)`.
pub const FRAME_FREE: u32 = 0x0012_feb0;
/// `classVRAM::frame_init(this, frame)`.
pub const FRAME_INIT: u32 = 0x0012_ffa0;
/// `classVRAM::init(this, ...)`.
pub const VRAM_INIT: u32 = 0x0013_00f0;
/// `Mapping_oim_clut(image, v_adrs, num, mode)`: sends `num` palettes (mode
/// 1: 256 colours, 0: 16) from `image` to the palette area at `v_adrs`.
pub const MAPPING_OIM_CLUT: u32 = 0x0012_e850;
/// `classEFFANIM::load(this, data, kind, frame, tex_no, seq_max)`: takes a
/// texture already loaded (`alloc` mode 2) and sends the animation's own
/// palette over the picture's palette slot.
pub const EFFANIM_LOAD: u32 = 0x003e_5340;
const EW_FRAMES: u32 = 0x10;
/// `classEFFANIM::blt(this, no)`: sends animation frame `pix_no` of work
/// `no` into its texture.
pub const EFFANIM_BLT: u32 = 0x003e_5180;
/// `classVRAM::make_frame_reload_packet(this, Frame, ppEn)`: builds the
/// DMA packet that sends a VRAM frame's textures to the GS again (every
/// frame for the area's textures, whose GS space the screen effects reuse
/// on a PS2). Per `_TEX_TRANS_WK` it writes 0x80 bytes: a `cnt` tag with
/// the `sceGsLoadImage` set-up (`DIRECT` 6) and a `ref` tag to the image
/// data (`DIRECT` n) at +0x70.
pub const RELOAD: u32 = 0x0012_fcb0;
/// The frames whose re-sends may be left out: 4 and 5, the area's textures,
/// which only levels and characters draw with. Frames 6 to 9 (event
/// pictures, menus and their sub-screens) sit at the same GS addresses and
/// are read by 2D draws, some of them on the GS path.
const RELOAD_SKIP: std::ops::RangeInclusive<u8> = 4..=5;
const FI_TEX_TRANS_TOP: u32 = 0x34;
const TW_NEXT: u32 = 0x0;
const TW_BITBLTBUF: u32 = 0x30;
const TW_PACKET: u32 = 0x80;
// EFFANIM_WK (0x2c bytes each, from `this`)
const EW_SIZE: u32 = 0x2c;
const EW_DATA: u32 = 0x0;
const EW_TEX: u32 = 0x4;
const EW_TEX_NO: u32 = 0x8;
const EW_PIX: u32 = 0x10;
const EW_PIX_NO: u32 = 0x20;
/// `blt` sends nothing while this flag word has bit 28.
const BLT_OFF: u32 = 0x004e_a170;

// FRAME_INFO
const FRAME_INFO_SIZE: u32 = 0x70;
const FRAMES: u32 = 10;
const FI_BE_FLG: u32 = 0x0;
const FI_ID: u32 = 0x1;
const FI_FIRST_HEAD: u32 = 0x2c;
// _TEX_INFO_HEAD
const HEAD_KIND: u32 = 0x0;
const HEAD_NEXT: u32 = 0x14;
// TEX_INFO
const TEX_INFO_SIZE: u32 = 0x18;
const TI_TEX0: u32 = 0x0;
const TI_PSM: u32 = 0xa;
const TI_WIDTH: u32 = 0xb;
const TI_HEIGHT: u32 = 0xc;
const TI_CLUT_NUM: u32 = 0xd;
const TI_CLUT_ADR: u32 = 0xe;
// OIM_HEADER, PIX_HEADER, CLUT_HEADER
const OH_PIX_NUM: u32 = 0xb;
const OH_TRANS_FLG: u32 = 0xd;
const OIM_HEADER_SIZE: u32 = 0x10;
const PIX_HEADER_SIZE: u32 = 0x10;
const PH_OFS: u32 = 0x0;
const PH_WIDTH: u32 = 0x8;
const PH_HEIGHT: u32 = 0x9;
const PH_DEPTH: u32 = 0xa;
const PH_MIPMAP_LEVEL: u32 = 0xb;
const PH_USE_CLUT_GROUP: u32 = 0xc;
const CLUT_HEADER_SIZE: u32 = 0x10;
const CH_OFS: u32 = 0x0;
const CH_HEIGHT: u32 = 0x9;

const RAM_END: u32 = 0x0200_0000;
/// Largest picture side the game's files hold (2^10).
const MAX_SIDE_BITS: u8 = 10;

/// A call to `alloc` in flight: its arguments and whether the frame held
/// the file already (then `alloc` re-sends it with `reload`, which pairs
/// pictures and records in order).
struct Pending {
    vram: u32,
    oim: u32,
    frame: u8,
    alloc_type: u32,
    reload: bool,
}

#[derive(Default)]
pub struct VramTexHook {
    pending: Vec<Pending>,
    /// `classEFFANIM::blt` in progress: where its send will be built
    /// (`classSYSTEM::packet_malloc`'s next block) and the texture.
    blt: Option<(u32, u64)>,
}

/// Installs the hook (always: it only reads, and only on texture loads).
pub fn install(m: &mut crate::Machine) {
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(VramTexHook::default()));
}

fn in_ram(a: u32, len: u32) -> bool {
    a >= 0x1000 && a < RAM_END && RAM_END - a >= len
}

fn read_bytes(g: &mut dyn Guest, addr: u32, len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len + 4);
    let mut a = addr;
    if a & 3 == 0 {
        while out.len() + 4 <= len {
            out.extend_from_slice(&g.read_u32(a).to_le_bytes());
            a = a.wrapping_add(4);
        }
    }
    while out.len() < len {
        out.push(g.read_u8(a));
        a = a.wrapping_add(1);
    }
    out
}

/// The `FRAME_INFO` with id `frame` (as `classVRAM::frame_search`).
fn frame_info(g: &mut dyn Guest, vram: u32, frame: u8) -> Option<u32> {
    (0..FRAMES).map(|i| vram.wrapping_add(i * FRAME_INFO_SIZE)).find(|&fi| {
        g.read_u8(fi.wrapping_add(FI_BE_FLG)) != 0 && g.read_u8(fi.wrapping_add(FI_ID)) == frame
    })
}

/// Whether the frame already holds a file of kind `kind`.
fn holds(g: &mut dyn Guest, vram: u32, frame: u8, kind: u32) -> bool {
    let Some(fi) = frame_info(g, vram, frame) else { return false };
    let mut head = g.read_u32(fi.wrapping_add(FI_FIRST_HEAD));
    for _ in 0..256 {
        if head == 0 || !in_ram(head, 0x18) {
            return false;
        }
        if g.read_u32(head.wrapping_add(HEAD_KIND)) & 0x00ff_ffff == kind {
            return true;
        }
        head = g.read_u32(head.wrapping_add(HEAD_NEXT));
    }
    false
}

/// `classTEX_HANDLE::get_tex0`'s palette address for palette `clut_no` of
/// a picture whose first palette is at `cbp`.
pub fn clut_adr(cbp: u16, clut_no: u32, eight: bool) -> u16 {
    let cbp = u32::from(cbp);
    if clut_no == 0 {
        return cbp as u16;
    }
    if eight {
        let mut n = clut_no << 2;
        if cbp < 0x1da0 {
            n += (cbp & 0xf8) >> 1;
            (if n >= 128 { n + 0x1d20 } else { ((n << 1) & 0xfff8) + 0x1d04 }) as u16
        } else {
            (cbp + n) as u16
        }
    } else if cbp < 0x1da0 {
        let ofs = clut_no + (((cbp & 0xf8) >> 1) | (cbp & 3));
        (if ofs >= 128 { ofs + 0x1d20 } else { ((ofs << 1) & 0xfff8) + 0x1d04 + (ofs & 3) }) as u16
    } else {
        (cbp + clut_no) as u16
    }
}

/// The palette at `base` (CT32 colours, index order). 256-colour
/// palettes are stored as the GS's CSM1 layout keeps them (index bits 3 and
/// 4 swapped).
fn palette(g: &mut dyn Guest, base: u32, eight: bool) -> textab::Palette {
    let (n, size) = if eight { (256u32, 0x400u32) } else { (16, 0x40) };
    let raw = read_bytes(g, base, size as usize);
    let at = |j: u32| {
        let o = (j * 4) as usize;
        u32::from_le_bytes([raw[o], raw[o + 1], raw[o + 2], raw[o + 3]])
    };
    (0..n).map(|i| if eight { at((i & 0xe7) | ((i & 0x08) << 1) | ((i & 0x10) >> 1)) } else { at(i) }).collect()
}

/// Files the pictures of the OIM file at `oim`, whose first `TEX_INFO` is
/// `first`. Returns the pictures filed, or `None` when the file was skipped.
fn file(g: &mut dyn Guest, p: &Pending, first: u32) -> Option<usize> {
    let mode = p.alloc_type & 0xf;
    let clut_pack = p.alloc_type & 0xf0 != 0;
    if mode == 2 && p.reload {
        // Takes a file already loaded: nothing new is sent.
        return Some(0);
    }
    // Packed palettes (`Injection_clut`) are copied into the picture's own
    // pages; the palette rectangles are still the clut groups' images.
    let _ = clut_pack;
    if mode == 2 || (mode == 1 && g.read_u8(p.oim.wrapping_add(OH_TRANS_FLG)) != 0) {
        return None;
    }
    if !in_ram(p.oim, OIM_HEADER_SIZE) || !in_ram(first, TEX_INFO_SIZE) {
        return None;
    }
    let pix_num = u32::from(g.read_u8(p.oim.wrapping_add(OH_PIX_NUM)));
    if pix_num == 0 {
        return Some(0);
    }
    let pix_headers = p.oim.wrapping_add(OIM_HEADER_SIZE);
    let clut_headers = pix_headers.wrapping_add(pix_num * PIX_HEADER_SIZE);
    // Which record each picture went to: `reload` walks them in order;
    // `alloc` puts top-level pictures at the start of the run and mipmap
    // levels from its end backwards.
    let mut next_top = first;
    let mut next_mip = first.wrapping_add((pix_num - 1) * TEX_INFO_SIZE);
    let mut plan: Vec<Plan> = Vec::new();
    for i in 0..pix_num {
        let ph = pix_headers.wrapping_add(i * PIX_HEADER_SIZE);
        let mip = g.read_u8(ph.wrapping_add(PH_MIPMAP_LEVEL)) != 0;
        let ti = if p.reload || !mip {
            let t = next_top;
            next_top = next_top.wrapping_add(TEX_INFO_SIZE);
            t
        } else {
            let t = next_mip;
            next_mip = next_mip.wrapping_sub(TEX_INFO_SIZE);
            t
        };
        // Mipmap levels' records hold MIPTBP values, not a TEX0.
        if mip {
            continue;
        }
        let (wb, hb) = (g.read_u8(ph.wrapping_add(PH_WIDTH)), g.read_u8(ph.wrapping_add(PH_HEIGHT)));
        let depth = g.read_u8(ph.wrapping_add(PH_DEPTH));
        if wb > MAX_SIDE_BITS || hb > MAX_SIDE_BITS {
            continue;
        }
        // The record must say what was sent.
        if g.read_u8(ti.wrapping_add(TI_PSM)) != depth
            || g.read_u8(ti.wrapping_add(TI_WIDTH)) != wb
            || g.read_u8(ti.wrapping_add(TI_HEIGHT)) != hb
        {
            continue;
        }
        let (w, h) = (1u32 << wb, 1u32 << hb);
        let Some(bytes) = Pixels::bytes(depth, w, h) else { continue };
        let src = p.oim.wrapping_add(g.read_u32(ph.wrapping_add(PH_OFS)));
        if !in_ram(src, bytes as u32) {
            continue;
        }
        let tex0 = g.read_u64(ti.wrapping_add(TI_TEX0));
        // The fields the key holds must be the picture's own.
        let tex_psm = (tex0 >> 20 & 0x3f) as u8;
        if tex_psm != depth || (tex0 >> 26 & 0xf) as u8 != wb || (tex0 >> 30 & 0xf) as u8 != hb {
            continue;
        }
        if !psm::palettized(depth) {
            if detail() {
                eprintln!("texture table:   pic {i} ti {ti:#x} key {:#x} {}x{} psm {depth:#x} pixels {src:#x}", tex0 & textab::KEY, w, h);
            }
            plan.push(Plan { key: tex0, ti, clut_no: 0, psm: depth, w, h, src, bytes, palette: None });
            continue;
        }
        // CT32 palettes, stored whole (CPSM 0, CSM 0, CSA 0).
        if tex0 >> 51 & 0x3ff != 0 {
            continue;
        }
        let cbp = (tex0 >> 37 & 0x3fff) as u16;
        if cbp != g.read_u16(ti.wrapping_add(TI_CLUT_ADR)) {
            continue;
        }
        let group = u32::from(g.read_u8(ph.wrapping_add(PH_USE_CLUT_GROUP)));
        let ch = clut_headers.wrapping_add(group * CLUT_HEADER_SIZE);
        let image = p.oim.wrapping_add(g.read_u32(ch.wrapping_add(CH_OFS)));
        let num = u32::from(g.read_u8(ch.wrapping_add(CH_HEIGHT)));
        if num == 0 || num != u32::from(g.read_u8(ti.wrapping_add(TI_CLUT_NUM))) {
            continue;
        }
        let eight = psm::eight(depth);
        let size = if eight { 0x400 } else { 0x40 };
        for k in 0..num {
            let at = image.wrapping_add(k * size);
            if !in_ram(at, size) {
                break;
            }
            let key = (tex0 & !(0x3fffu64 << 37)) | u64::from(clut_adr(cbp, k, eight)) << 37;
            if detail() {
                eprintln!(
                    "texture table:   pic {i} ti {ti:#x} key {:#x} {}x{} psm {depth:#x} pixels {src:#x} group {group}/{num} palette {k} at {at:#x}",
                    key & textab::KEY, w, h
                );
            }
            plan.push(Plan { key, ti, clut_no: k, psm: depth, w, h, src, bytes, palette: Some((at, eight)) });
        }
    }
    let n = plan.len();
    let entries = read(g, &Planned { frame: p.frame, oim: p.oim, pics: plan });
    textab::update(|t| {
        for (k, e) in entries {
            if let Some(pal) = &e.palette {
                t.send_palette((k >> 37 & 0x3fff) as u16, send_of(pal));
            }
            t.insert(k, e);
        }
    });
    Some(n)
}

/// The rectangle a palette (index order) was sent as: 256 colours as 16x16
/// in the GS's CSM1 order (index bits 3 and 4 swapped), 16 as 8x2.
fn send_of(pal: &[u32]) -> textab::PaletteSend {
    let eight = pal.len() == 256;
    let mut data = vec![0u32; pal.len()];
    for (i, &c) in pal.iter().enumerate() {
        let j = if eight { (i & 0xe7) | ((i & 0x08) << 1) | ((i & 0x10) >> 1) } else { i };
        data[j] = c;
    }
    let (width, height) = if eight { (16, 16) } else { (8, 2) };
    textab::PaletteSend { ct16: false, width, height, data: data.into() }
}

/// A texture a file holds.
struct Plan {
    key: u64,
    ti: u32,
    clut_no: u32,
    psm: u8,
    w: u32,
    h: u32,
    src: u32,
    bytes: usize,
    /// First colour's address, 256 colours or 16.
    palette: Option<(u32, bool)>,
}

struct Planned {
    frame: u8,
    oim: u32,
    pics: Vec<Plan>,
}

/// `classEFFANIM::blt` sends this frame: (`TEX0`, pixels address).
static ANIM: Mutex<Vec<(u64, u32)>> = Mutex::new(Vec::new());
/// Frames between `blt` and the first draws that show its pixels: the
/// display list it joins goes out during the next frame (census: lag 1
/// matches the GS path in every frame, lag 0 does not).
const ANIM_LAG: usize = 1;
static ANIM_DELAY: Mutex<Vec<Vec<(u64, u32)>>> = Mutex::new(Vec::new());

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

use textab::PIXEL_KEY;

/// Reads a file's pictures and palettes. `alloc` sends them to the GS
/// before it returns (`sceGsExecLoadImage` + `sceGsSyncPath`), so what RAM
/// holds right after the call is what the GS got.
fn read(g: &mut dyn Guest, f: &Planned) -> Vec<(u64, Entry)> {
    let mut entries: Vec<(u64, Entry)> = Vec::new();
    let mut read: Vec<(u32, Arc<Pixels>)> = Vec::new();
    for p in &f.pics {
        let pixels = match read.iter().find(|r| r.0 == p.src) {
            Some(r) => r.1.clone(),
            None => {
                let px = Arc::new(Pixels { psm: p.psm, width: p.w, height: p.h, data: read_bytes(g, p.src, p.bytes).into() });
                read.push((p.src, px.clone()));
                px
            }
        };
        let pal = p.palette.map(|(at, eight)| palette(g, at, eight));
        if detail() {
            if let Some(pal) = &pal {
                eprintln!("texture table:   file {:#x} key {:#x} palette first {:08x}", f.oim, p.key & textab::KEY, pal[0]);
            }
        }
        entries.push((p.key, Entry::new(pixels, pal, f.frame, p.ti, p.clut_no)));
    }
    entries
}

/// Palettes sent over slots the table already keys on: textures using
/// that slot now show the new colours, as the GS would.
fn repaint(sent: &[(u16, textab::Palette)], eight: bool, from: u32) {
    if sent.is_empty() {
        return;
    }
    let n = if eight { 256 } else { 16 };
    textab::update(|t| {
        for (cbp, pal) in sent {
            t.send_palette(*cbp, send_of(pal));
        }
        let hit: Vec<(u64, Arc<Entry>)> = t
            .entries()
            .filter(|(k, e)| e.palette.as_ref().is_some_and(|p| p.len() == n) && sent.iter().any(|s| u64::from(s.0) == k >> 37 & 0x3fff))
            .map(|(k, e)| (k, e.clone()))
            .collect();
        for (k, e) in hit {
            let cbp = (k >> 37 & 0x3fff) as u16;
            let Some((_, pal)) = sent.iter().find(|s| s.0 == cbp) else { continue };
            if e.palette.as_deref() == Some(&pal[..]) {
                continue;
            }
            if textab::logging() {
                eprintln!("texture table: palette {cbp:#x} sent again from {from:#x}: key {k:#x} takes the new colours");
            }
            textab::count(|s| s.repaints += 1);
            t.insert(k, Entry::new(e.pixels.clone(), Some(pal.clone()), e.frame, e.tex_info, e.clut_no));
        }
    });
}

/// After `classEFFANIM::load`: its palette went to the slot of the
/// picture's `TEX0` (16x16 CT32 for 8-bit pictures, 8x2 for 4-bit).
fn effanim_load(g: &mut dyn Guest, call: &Call) {
    let arg = |i: usize| call.int.get(i).copied().unwrap_or(0) as u32;
    let (this, data, tex_no) = (arg(0), arg(1), arg(4) & 0xff);
    if !in_ram(data, 0x44) {
        return;
    }
    let frames = data.wrapping_add(g.read_u32(data.wrapping_add(0x10)));
    // The work `load` took: the one now pointing at this animation's frames.
    let Some(w) = (0..3).map(|i| this.wrapping_add(i * EW_SIZE)).find(|&w| {
        in_ram(w, EW_SIZE) && g.read_u32(w.wrapping_add(EW_FRAMES)) == frames && g.read_u32(w.wrapping_add(EW_TEX_NO)) == tex_no
    }) else {
        return;
    };
    let tex = g.read_u32(w.wrapping_add(EW_TEX)).wrapping_add(tex_no * TEX_INFO_SIZE);
    if !in_ram(tex, 8) {
        return;
    }
    let tex0 = g.read_u64(tex);
    if tex0 >> 51 & 0x3f != 0 {
        return;
    }
    let eight = tex0 >> 20 & 0x3f == u64::from(psm::T8);
    let clut = data.wrapping_add(g.read_u32(data.wrapping_add(0x40))).wrapping_add(0x20);
    if !in_ram(clut, if eight { 0x400 } else { 0x40 }) {
        return;
    }
    let cbp = (tex0 >> 37 & 0x3fff) as u16;
    repaint(&[(cbp, palette(g, clut, eight))], eight, clut);
}

/// Runs `f` on guest RAM read straight from the machine. The table only
/// reads, and its reads must not count towards the game's spin detection:
/// a big texture file is hundreds of thousands of reads, which would end
/// the game thread's turn early and move where its frames end.
fn quiet<R>(cx: &mut HookCx<'_>, f: impl FnOnce(&mut dyn Guest) -> R) -> R {
    cx.with_machine(|mut m| {
        let r = f(&mut crate::debug::RamGuest(&mut m.ram));
        (m, r)
    })
}

/// Frames seen (for log lines).
static FRAME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Frame end, after the frame's items took the table: effect animations
/// (`classEFFANIM::blt`) queue their pixels on a display list that goes
/// out one frame later, so they reach the table [`ANIM_LAG`] frames on.
pub fn settle(g: &mut dyn Guest) {
    FRAME.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let anim = {
        let mut q = lock(&ANIM_DELAY);
        q.push(std::mem::take(&mut *lock(&ANIM)));
        if q.len() > ANIM_LAG { q.remove(0) } else { Vec::new() }
    };
    if anim.is_empty() {
        return;
    }
    // Effect animation frames: new pixels under every palette of that
    // texture (the last send of the frame is what the GS holds).
    textab::update(|t| {
        for &(tex0, src) in &anim {
            let want = tex0 & PIXEL_KEY;
            let hits: Vec<(u64, Arc<Entry>)> =
                t.entries().filter(|(k, _)| k & PIXEL_KEY == want).map(|(k, e)| (k, e.clone())).collect();
            let Some((_, first)) = hits.first() else {
                textab::count(|s| s.anim_missing += 1);
                continue;
            };
            let p = &first.pixels;
            if !in_ram(src, p.data.len() as u32) {
                continue;
            }
            let px = Arc::new(Pixels { psm: p.psm, width: p.width, height: p.height, data: read_bytes(g, src, p.data.len()).into() });
            for (k, e) in hits {
                t.insert(k, Entry::new(px.clone(), e.palette.clone(), e.frame, e.tex_info, e.clut_no));
            }
            textab::count(|s| s.anim += 1);
        }
    });
}

impl CallHook for VramTexHook {
    fn name(&self) -> &str {
        "texture table"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![ALLOC, FRAME_FREE, FRAME_INIT, VRAM_INIT, EFFANIM_BLT, MAPPING_OIM_CLUT, EFFANIM_LOAD, RELOAD]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0) as u32;
        if call.addr == ALLOC {
            // Always paired with `after`, even when the table is off.
            let (vram, oim, frame, kind, alloc_type) = (arg(0), arg(1), arg(2) as u8, arg(3), arg(4));
            let reload = textab::enabled()
                && in_ram(vram, FRAMES * FRAME_INFO_SIZE)
                && quiet(cx, |g| holds(g, vram, frame, kind & 0x00ff_ffff));
            self.pending.push(Pending { vram, oim, frame, alloc_type, reload });
            return;
        }
        if !textab::enabled() {
            return;
        }
        match call.addr {
            MAPPING_OIM_CLUT => {
                // Palettes sent over ones the table already holds (a file
                // registered without pictures, mode 2, can share a
                // palette slot): textures keyed on that slot now show the
                // new colours, as the GS would.
                let (image, v_adrs, num, eight) = (arg(0), arg(1) as u16, arg(2), arg(3) != 0);
                if detail() {
                    eprintln!("texture table:   palettes from {image:#x} to {v_adrs:#x} x{num} {}", if eight { 256 } else { 16 });
                }
                let size = if eight { 0x400 } else { 0x40 };
                let sent = quiet(cx, |g| {
                    let mut sent: Vec<(u16, textab::Palette)> = Vec::new();
                    for k in 0..num.min(64) {
                        let at = image.wrapping_add(k * size);
                        if !in_ram(at, size) {
                            break;
                        }
                        sent.push((clut_adr(v_adrs, k, eight), palette(g, at, eight)));
                    }
                    sent
                });
                repaint(&sent, eight, image);
            }
            EFFANIM_BLT => {
                let (this, no) = (arg(0), arg(1));
                let sent = quiet(cx, |g| {
                    let w = this.wrapping_add(no.wrapping_mul(EW_SIZE));
                    if g.read_u32(BLT_OFF) & 0x1000_0000 != 0 || !in_ram(w, EW_SIZE) || g.read_u32(w + EW_DATA) == 0 {
                        return None;
                    }
                    let tex = g.read_u32(w + EW_TEX).wrapping_add(g.read_u32(w + EW_TEX_NO).wrapping_mul(TEX_INFO_SIZE));
                    let pix = g.read_u32(w + EW_PIX).wrapping_add(g.read_u32(w + EW_PIX_NO).wrapping_mul(4));
                    if !in_ram(tex, 8) || !in_ram(pix, 4) {
                        return None;
                    }
                    Some((g.read_u64(tex), g.read_u32(pix) & 0x0fff_ffff))
                });
                if let Some(s) = sent {
                    lock(&ANIM).push(s);
                    if reload_elide_on() && anim_elide_on() {
                        let at = quiet(cx, |g| g.read_u32(SYS_MALLOC).wrapping_add(15) & !15);
                        self.blt = Some((at, s.0));
                    }
                }
            }
            FRAME_FREE | FRAME_INIT => {
                let frame = arg(1) as u8;
                textab::update(|t| {
                    let n = t.drop_frame(frame);
                    if textab::logging() && n > 0 {
                        eprintln!("texture table: frame {frame} released ({n} textures)");
                    }
                });
            }
            VRAM_INIT => {
                textab::update(|t| t.clear());
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr == EFFANIM_BLT {
            if let Some((at, tex0)) = self.blt.take() {
                if call.ret.is_some_and(|r| r.0 as u32 == 1) {
                    quiet(cx, |g| anim_send(g, at, tex0));
                }
            }
            return;
        }
        if call.addr == RELOAD {
            let top = call.ret.map_or(0, |r| r.0 as u32);
            if top != 0 && textab::enabled() && reload_elide_on() {
                let (this, frame) = (call.int.first().copied().unwrap_or(0) as u32, call.int.get(1).copied().unwrap_or(0) as u8);
                let tags = if RELOAD_SKIP.contains(&frame) { quiet(cx, |g| reload_tags(g, this, frame, top)) } else { Vec::new() };
                let now = FRAME.load(std::sync::atomic::Ordering::Relaxed);
                let mut r = lock(&RELOADS);
                r.0.retain(|(f, ..)| *f + 1 >= now);
                r.0.extend(tags.into_iter().map(|(a, s)| (now, a, s)));
                r.1 = true;
                RELOADS_SEEN.store(u64::MAX, std::sync::atomic::Ordering::Relaxed);
            }
            return;
        }
        if call.addr == EFFANIM_LOAD {
            if textab::enabled() && call.ret.is_some_and(|r| r.0 as u32 != 0) {
                quiet(cx, |g| effanim_load(g, call));
            }
            return;
        }
        if call.addr != ALLOC {
            return;
        }
        let Some(p) = self.pending.pop() else { return };
        let first = call.ret.map_or(0, |r| r.0 as u32);
        if first == 0 || !textab::enabled() {
            return;
        }
        let _ = p.vram;
        match quiet(cx, |g| file(g, &p, first)) {
            Some(n) => {
                textab::count(|s| {
                    s.files += 1;
                    s.pictures += n as u64;
                });
                if textab::logging() {
                    eprintln!("texture table: f{} file {:#x} frame {} ({}) -> {n} textures", FRAME.load(std::sync::atomic::Ordering::Relaxed), p.oim, p.frame, if p.reload { "reload" } else { "new" });
                }
            }
            None => {
                textab::count(|s| s.skipped += 1);
                if textab::logging() {
                    eprintln!("texture table: file {:#x} frame {} type {:#x} skipped (layout not read yet)", p.oim, p.frame, p.alloc_type);
                }
            }
        }
    }
}

/// Texture re-sends (frame they were built in, address of the first tag,
/// the send), and whether they changed since [`take_reload_tags`].
static RELOADS: Mutex<(Vec<(u64, u32, TexSend)>, bool)> = Mutex::new((Vec::new(), false));

/// The frame [`take_reload_tags`] last found nothing new in (`u64::MAX`:
/// it has to look): it is asked after every call inside a native item.
static RELOADS_SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);

/// `classSYSTEM::mMalloc` (`0x4ea140 + 0x2bfc`): where
/// `classSYSTEM::packet_malloc` hands out its next block.
const SYS_MALLOC: u32 = 0x004e_a140 + 0x2bfc;
/// The block `classEFFANIM::blt` takes for its send (`LOADIMAGE_WK`).
const BLT_BLOCK: u32 = 0x90;

/// `SOR_ANIM_ELIDE=0` captures the effect animations' picture sends.
fn anim_elide_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_ANIM_ELIDE").map_or(true, |v| v != "0"))
}

/// After `classEFFANIM::blt`: its send (built at `at`, the block
/// `packet_malloc` handed out) is left out of the capture like the area's
/// re-sends, when the texture table holds that texture: the table takes
/// the new frame's pixels from main memory itself ([`settle`]).
fn anim_send(g: &mut dyn Guest, at: u32, tex0: u64) {
    if g.read_u32(SYS_MALLOC) != at.wrapping_add(BLT_BLOCK) || !in_ram(at, BLT_BLOCK) {
        return;
    }
    let want = tex0 & PIXEL_KEY;
    if !textab::current().entries().any(|(k, _)| k & PIXEL_KEY == want) {
        return;
    }
    let send = TexSend::read(at, |a| g.read_u64(a));
    let now = FRAME.load(std::sync::atomic::Ordering::Relaxed);
    let mut r = lock(&RELOADS);
    r.0.push((now, at, send));
    r.1 = true;
    RELOADS_SEEN.store(u64::MAX, std::sync::atomic::Ordering::Relaxed);
}

/// `SOR_DMA_ELIDE=0` captures the texture re-sends too.
fn reload_elide_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_DMA_ELIDE").map_or(true, |v| v != "0"))
}

/// The re-sends of this frame and the one before, when they changed
/// (see `sor_platform::hw::Elide::set_direct`).
pub fn take_reload_tags() -> Option<Vec<(u32, TexSend)>> {
    use std::sync::atomic::Ordering::Relaxed;
    let now = FRAME.load(Relaxed);
    if RELOADS_SEEN.load(Relaxed) == now {
        return None;
    }
    let mut r = lock(&RELOADS);
    RELOADS_SEEN.store(now, Relaxed);
    let before = r.0.len();
    r.0.retain(|(f, ..)| *f + 1 >= now);
    if !std::mem::take(&mut r.1) && r.0.len() == before {
        return None;
    }
    Some(r.0.iter().map(|&(_, a, s)| (a, s)).collect())
}

/// The sends of a re-send packet built at `top` for VRAM frame `frame`
/// whose every picture the texture table holds (as filed from the same
/// frame at the same GS address); none when any is missing.
fn reload_tags(g: &mut dyn Guest, vram: u32, frame: u8, top: u32) -> Vec<(u32, TexSend)> {
    let Some(fi) = frame_info(g, vram, frame) else { return Vec::new() };
    let table = textab::current();
    let held: std::collections::HashSet<u16> = table
        .entries()
        .filter(|(_, e)| e.frame == frame)
        .map(|(k, _)| (k & 0x3fff) as u16)
        .collect();
    let mut out = Vec::new();
    let mut wk = g.read_u32(fi.wrapping_add(FI_TEX_TRANS_TOP));
    let mut at = top;
    for _ in 0..512 {
        if wk == 0 {
            return out;
        }
        if !in_ram(wk, TW_PACKET + 0x10) || !in_ram(at, TW_PACKET) {
            break;
        }
        let dbp = (g.read_u64(wk.wrapping_add(TW_BITBLTBUF)) >> 32 & 0x3fff) as u16;
        if !held.contains(&dbp) {
            if textab::logging() {
                eprintln!("texture table: re-send of frame {frame} to {dbp:#x} not in the table: captured");
            }
            return Vec::new();
        }
        out.push((at, TexSend::read(at, |a| g.read_u64(a))));
        at = at.wrapping_add(TW_PACKET);
        wk = g.read_u32(wk.wrapping_add(TW_NEXT));
    }
    Vec::new()
}

/// `SOR_TEX_TABLE_LOG=2`: a line per texture filed.
fn detail() -> bool {
    static D: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *D.get_or_init(|| std::env::var("SOR_TEX_TABLE_LOG").is_ok_and(|v| v.trim() == "2"))
}

/// Writes the table into a snapshot: pictures once each (palettes of one
/// picture share them), then every key, in key order.
pub fn save(w: &mut Writer) {
    let t = textab::current();
    let mut keys: Vec<(u64, &Arc<Entry>)> = t.entries().collect();
    keys.sort_unstable_by_key(|k| k.0);
    let mut pics: Vec<&Arc<Pixels>> = Vec::new();
    let mut index = Vec::with_capacity(keys.len());
    for (_, e) in &keys {
        let i = pics.iter().position(|p| Arc::ptr_eq(p, &e.pixels)).unwrap_or_else(|| {
            pics.push(&e.pixels);
            pics.len() - 1
        });
        index.push(i);
    }
    w.len(pics.len());
    for p in &pics {
        w.u8(p.psm);
        w.u32(p.width);
        w.u32(p.height);
        w.bytes(&p.data);
    }
    w.len(keys.len());
    for ((k, e), i) in keys.iter().zip(index) {
        w.u64(*k);
        w.len(i);
        w.u8(e.frame);
        w.u32(e.tex_info);
        w.u32(e.clut_no);
        match &e.palette {
            Some(p) => {
                w.len(p.len());
                for &c in p.iter() {
                    w.u32(c);
                }
            }
            None => w.len(0),
        }
    }
}

/// Reads what [`save`] wrote (checked; applied by [`reset_to`]).
pub fn load(r: &mut Reader) -> Result<Vec<(u64, Entry)>, SnapError> {
    let n = r.len(1 << 16)?;
    let mut pics = Vec::with_capacity(n);
    for _ in 0..n {
        let psm = r.u8()?;
        let (width, height) = (r.u32()?, r.u32()?);
        let data = r.bytes()?;
        if width == 0 || height == 0 || width > 1 << MAX_SIDE_BITS || height > 1 << MAX_SIDE_BITS || Pixels::bytes(psm, width, height) != Some(data.len()) {
            return Err(SnapError::Invalid("texture table picture"));
        }
        pics.push(Arc::new(Pixels { psm, width, height, data: data.into() }));
    }
    let n = r.len(1 << 20)?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let key = r.u64()?;
        let i = r.len(pics.len().saturating_sub(1))?;
        let pixels = pics.get(i).cloned().ok_or(SnapError::Invalid("texture table picture index"))?;
        let (frame, tex_info, clut_no) = (r.u8()?, r.u32()?, r.u32()?);
        let colours = r.len(256)?;
        let palette = if colours == 0 {
            None
        } else {
            let mut p = Vec::with_capacity(colours);
            for _ in 0..colours {
                p.push(r.u32()?);
            }
            Some(p.into())
        };
        out.push((key, Entry::new(pixels, palette, frame, tex_info, clut_no)));
    }
    Ok(out)
}

/// After a snapshot load: the table becomes the snapshot's (empty for
/// snapshots taken before the table existed: it then fills as the game
/// loads textures again, and until then the GS path serves them).
pub fn reset_to(entries: Vec<(u64, Entry)>) {
    lock(&ANIM).clear();
    lock(&ANIM_DELAY).clear();
    // The re-sends of the run being replaced are not in the loaded memory.
    *lock(&RELOADS) = (Vec::new(), true);
    RELOADS_SEEN.store(u64::MAX, std::sync::atomic::Ordering::Relaxed);
    textab::update(|t| {
        t.clear();
        for (k, e) in entries {
            // Palette slots as the textures' palettes left them.
            if let Some(pal) = &e.palette {
                t.send_palette((k >> 37 & 0x3fff) as u16, send_of(pal));
            }
            t.insert(k, e);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::clut_adr;
    use std::sync::Arc;

    #[test]
    fn table_goes_through_a_snapshot() {
        use sor_native::textab::{self, Entry, Pixels};
        use sor_platform::snapshot::{Reader, Writer};
        let px = Arc::new(Pixels { psm: 0x14, width: 4, height: 2, data: vec![0x10, 0x32, 0x54, 0x76].into() });
        let pal: textab::Palette = (0..16u32).map(|i| 0x8000_0000 | i * 0x0101_01).collect();
        let pal2: textab::Palette = (0..16u32).map(|i| 0x8000_0000 | i).collect();
        super::reset_to(vec![
            (0x3b76_0000_0000 | 0x31e0, Entry::new(px.clone(), Some(pal), 3, 0x4ee120, 0)),
            (0x3b78_0000_0000 | 0x31e0, Entry::new(px, Some(pal2), 3, 0x4ee120, 1)),
        ]);
        let before = textab::current();
        let mut w = Writer::new();
        super::save(&mut w);
        let mut r = Reader::new(&w.buf);
        let back = super::load(&mut r).expect("reads back");
        assert!(r.is_empty());
        assert_eq!(back.len(), 2);
        // The two palettes share one picture.
        assert!(Arc::ptr_eq(&back[0].1.pixels, &back[1].1.pixels));
        super::reset_to(back);
        let after = textab::current();
        for (k, e) in before.entries() {
            let a = after.get(k).expect("same keys");
            assert_eq!(a.pixels, e.pixels);
            assert_eq!(a.palette, e.palette);
            assert_eq!((a.frame, a.tex_info, a.clut_no), (e.frame, e.tex_info, e.clut_no));
            assert_eq!(a.texture(textab::Texa(0)).id, e.texture(textab::Texa(0)).id);
        }
        super::reset_to(Vec::new());
    }

    #[test]
    fn palette_addresses_follow_get_tex0() {
        // Values from classTEX_HANDLE::get_tex0's formula, worked by hand.
        assert_eq!(clut_adr(0x1d04, 0, false), 0x1d04);
        assert_eq!(clut_adr(0x1d04, 1, false), 0x1d05);
        assert_eq!(clut_adr(0x1d04, 4, false), 0x1d0c);
        assert_eq!(clut_adr(0x1d04, 1, true), 0x1d0c);
        assert_eq!(clut_adr(0x1e00, 3, false), 0x1e03);
        assert_eq!(clut_adr(0x1e00, 3, true), 0x1e0c);
    }
}
