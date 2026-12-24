//! Particles, blood decals and water (`System::Particles`, `Effects`,
//! `Water`): items read from the game's own effect data after its draw
//! call ran.
//!
//! Particles: `classPARTICLE::draw(this)` (0x3ba060) walks the headers
//! (`PARTICLE_HEADER`, linked from `this+4`) and links each header's packet
//! chain (`pStart`..`pEnd`, built by `tag_make`) into the display list or
//! the semi-transparent ordering table. Each header becomes one item, so it
//! is drawn where its chain sits in the frame. The particles themselves
//! come from the header's arrays (`pVertex` positions and sizes, `pColor`
//! texture cells, the colours, `pRotation`), the texture cells from the
//! table at `mAddr`, the billboard matrix from `mpMat`; only the per-header
//! GS state (`TEX0`, `ALPHA`) and the program's head word are taken from
//! the chain `tag_make` wrote, at fixed places checked against its layout.

use std::cell::RefCell;
use std::ops::Range;

use sor_native::fx::{FxDraw, FxSet, Particle, ParticleDraw};
use sor_native::items::*;
use sor_sim::guest::Guest;

use super::model::{mat4, SCENE_WC, SCENE_WS};
use super::{Built, Seen};

thread_local! {
    /// Items one call made beyond the first (one per particle header),
    /// collected by `Capture::end_built`.
    static MORE: RefCell<Vec<Built>> = const { RefCell::new(Vec::new()) };
}

/// Hands `Capture::end_built` more items from the running post-call
/// builder (each placed at its own first claimed packet).
pub(super) fn push_more(it: impl IntoIterator<Item = Built>) {
    MORE.with(|m| m.borrow_mut().extend(it));
}

/// Items a post-call builder made beyond the one it returned.
pub(super) fn take_more() -> Vec<Built> {
    MORE.with(|m| std::mem::take(&mut *m.borrow_mut()))
}

/// The sine/cosine table `tag_make` turns `pRotation` angles into (12-bit
/// angle, two 1.15 values per entry).
const SIN_COS: u32 = 0x560980;

fn qword(g: &mut dyn Guest, at: u32) -> [u32; 4] {
    [g.read_u32(at), g.read_u32(at + 4), g.read_u32(at + 8), g.read_u32(at + 12)]
}

/// The begin block's state, checked against `tag_make`'s layout: `TEX0`,
/// `ALPHA` and the program head (mode, `mParam`, depth factors).
struct Begin {
    tex0: u64,
    alpha: u64,
    head: [u32; 4],
}

fn begin_block(g: &mut dyn Guest, at: u32) -> Option<Begin> {
    // +0x30 TEST, +0x40 TEX0, +0x50 ALPHA (A+D), +0x60 the cell table's
    // ref and UNPACK V4-16 to 0, +0x70 the head's UNPACK to 0x23 and its
    // data at +0x80.
    let reg = |g: &mut dyn Guest, o: u32| (g.read_u64(at + o), g.read_u64(at + o + 8) & 0xff);
    let (test, r_test) = reg(g, 0x30);
    let (tex0, r_tex0) = reg(g, 0x40);
    let (alpha, r_alpha) = reg(g, 0x50);
    let cells = qword(g, at + 0x60);
    let head_tag = qword(g, at + 0x70);
    if r_test != 0x47 || r_tex0 != 0x06 || r_alpha != 0x42 || test != 0x51001 {
        return None;
    }
    if cells[2] != 0x0100_0404 || cells[3] >> 24 != 0x6d || head_tag[3] != 0x6c01_0023 {
        return None;
    }
    Some(Begin { tex0, alpha, head: qword(g, at + 0x80) })
}

/// One header's item, or `None` when it stays on the GS path.
fn header(g: &mut dyn Guest, this: u32, h: u32) -> Option<Built> {
    let num = g.read_u32(h + 0xc);
    let (start, end) = (g.read_u32(h + 0x2c), g.read_u32(h + 0x30));
    if num == 0 || num > 0x4000 || start == 0 || end <= start {
        return None;
    }
    // pStart: call pTag_begin, call pTag_draw, ..., end tag at pEnd.
    let first = qword(g, start);
    let second = qword(g, start + 0x10);
    if first[0] != 0x5000_0000 || second[0] != 0x5000_0000 {
        return None;
    }
    let (tag_begin, tag_draw) = (first[1], second[1]);
    if !(tag_begin < tag_draw && tag_draw < start && start - tag_begin < 0x10_0000) {
        return None;
    }
    let b = begin_block(g, tag_begin)?;
    let mode = match b.head[0] {
        1..=3 => b.head[0] as u8,
        _ => 0,
    };
    let (vert, cell_ix, rgba_at, rot_at) = (g.read_u32(h + 0x10), g.read_u32(h + 0x14), g.read_u32(h + 0x18), g.read_u32(h + 0x1c));
    let (cells, ncells) = (g.read_u32(h + 0x20), g.read_u8(h + 0x24) as u32);
    if vert == 0 || cell_ix == 0 || rgba_at == 0 || (mode >= 2 && rot_at == 0) {
        return None;
    }
    let mpmat = g.read_u32(this);
    let mut particles = Vec::with_capacity(num as usize);
    for i in 0..num {
        let f = |g: &mut dyn Guest, o: u32| f32::from_bits(g.read_u32(vert + i * 16 + o));
        let pos = [f(g, 0), f(g, 4), f(g, 8), f(g, 12)];
        let ix = g.read_u8(cell_ix + i) as u32;
        if ix >= 128 || ix >= ncells.max(1) && ncells != 0 {
            return None;
        }
        let c = cells + ix * 8;
        let uv = [g.read_u16(c), g.read_u16(c + 2), g.read_u16(c + 4), g.read_u16(c + 6)];
        let rgba = g.read_u32(rgba_at + i * 4).to_le_bytes();
        let rot = if mode >= 2 {
            let angle = g.read_u16(rot_at + i * 2) as u32 & 0xfff;
            let sc = g.read_u32(SIN_COS + angle * 4);
            [sc as u16 as i16, (sc >> 16) as u16 as i16]
        } else {
            [0, 0]
        };
        particles.push(Particle { pos, rot, uv, rgba });
    }
    let tex0 = b.tex0;
    let material = Material {
        texture: Some(TexRef::Gs { tex0, texa: 0 }),
        filter: Filter::Linear,
        tfx: match (tex0 >> 35) & 3 {
            0 => TexFunc::Modulate,
            1 => TexFunc::Decal,
            2 => TexFunc::Highlight,
            _ => TexFunc::Highlight2,
        },
        tcc: (tex0 >> 34) & 1 != 0,
        blend: Blend::Alpha,
        // TEST 0x51001: Z test GEQUAL; the alpha test always fails with
        // AFAIL = FB_ONLY, so colour is written and depth never.
        depth_test: DepthTest::GreaterEqual,
        depth_write: false,
        alpha_ref: None,
        fog: None,
        repeat: false,
        alpha_fail: false,
    };
    let draw = ParticleDraw {
        camera: Camera { wc: mat4(g, SCENE_WC), ws: mat4(g, SCENE_WS), offset: [0.0; 2], fog_scale: 0.0 },
        billboard: mat4(g, mpmat),
        mode,
        param: b.head[1] as i32,
        depth: [f32::from_bits(b.head[2]), f32::from_bits(b.head[3])],
        particles,
        material,
        gs_alpha: Some(b.alpha),
    };
    // The chain's tags: the begin and draw blocks, then pStart..pEnd and
    // the end tag.
    let claims: Vec<Range<u32>> = vec![tag_begin..start, start..end + 0x10];
    Some(Built {
        item: Item::Fx(FxSet {
            instance: h,
            draws: vec![FxDraw::Particles(draw)],
            target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
        }),
        claims,
        meshes: Vec::new(),
    })
}

/// `classPARTICLE::draw(this)` at 0x3ba060, after it ran.
pub(super) fn particles(g: &mut dyn Guest, int: &[u64], _seen: &Seen) -> Option<Built> {
    let this = *int.first()? as u32;
    if g.read_u32(this) == 0 {
        return None;
    }
    let trace = super::env_set!("SOR_NATIVE_FX_TRACE");
    let mut built = Vec::new();
    let mut h = g.read_u32(this + 4);
    let mut guard = 0;
    while h != 0 && guard < 4096 {
        guard += 1;
        let b = header(g, this, h);
        if trace {
            eprintln!(
                "fx particles {h:#x}: flag {:#x} num {} alpha {:#x} -> {}",
                g.read_u8(h + 8),
                g.read_u32(h + 0xc),
                g.read_u16(h + 0xa),
                if b.is_some() { "native" } else { "gs" }
            );
        }
        built.extend(b);
        h = g.read_u32(h);
    }
    let mut it = built.into_iter();
    let first = it.next();
    MORE.with(|m| m.borrow_mut().extend(it));
    first
}

/// The fog scale the per-frame VU1 header copies to 0x3ee.w (as in
/// `stage.rs`).
const FOG_SCALE: u32 = 0x4e4818;

/// Blood decals: `classSCR_BLOOD::draw(this)` at 0x384880, after it ran.
///
/// The decals are level-surface quads the game keeps per part
/// (`_SCRB_P_WK`), in chunks of up to 20 vertices (`_SCRB_C_WK`: positions
/// at +0x10, S T at +0x100, colour and flag at +0x150). `draw` picks each
/// part's program: none when the part is outside the view (flag bit 0),
/// 0x40c4f0 (full clipping) when it crosses the guard band (flag bit 1),
/// otherwise 0x40c4e0 (both done natively, see `sor_native::fx`). The
/// visible parts become one item, anchored at the decal header (`buf`), which
/// sets the GS state they share (`TEST` 0x5320b, `ALPHA` 0x44, fogged
/// textured strips, `ZBUF` with writes masked).
pub(super) fn blood(g: &mut dyn Guest, int: &[u64], seen: &Seen) -> Option<Built> {
    blood_parts(g, int, seen, false)
}

thread_local! {
    /// The decal parts' packets an item of this frame holds (frame, pkts).
    static BLOOD_DONE: std::cell::RefCell<(u64, std::collections::HashSet<u32>)> = Default::default();
}

/// `classSCR_BLOOD::entry(this, pEntry, type)` at 0x384f10, after it ran:
/// a decal made after `draw` (a splash, `efc2301_splash`) is linked into
/// the packet `draw` already built, so the GS would draw it this frame.
/// The parts no item of this frame holds become one more item.
/// `SOR_NATIVE_BLOOD_ENTRY=0` leaves them on the GS path.
pub(super) const BLOOD_ENTRY: u32 = 0x384f10;

pub(super) fn blood_entry(g: &mut dyn Guest, int: &[u64], seen: &Seen) -> Option<Built> {
    if super::env_is!("SOR_NATIVE_BLOOD_ENTRY", "0") {
        return None;
    }
    blood_parts(g, int, seen, true)
}

fn blood_parts(g: &mut dyn Guest, int: &[u64], seen: &Seen, entry: bool) -> Option<Built> {
    let this = *int.first()? as u32;
    let drawn = BLOOD_DONE.with(|d| d.borrow().0 == seen.frame);
    // Before `draw` this frame: `draw` takes the new decal itself.
    if entry && !drawn {
        return None;
    }
    let mut done = BLOOD_DONE.with(|d| if drawn { d.borrow().1.clone() } else { Default::default() });
    if g.read_u32(this + 0x38) == 0 {
        return None;
    }
    let trace = super::env_set!("SOR_NATIVE_FX_TRACE");
    let wb = g.read_u8(this + 0x2b0) as u32 & 1;
    let buf = this + 0x50 + wb * 0xf0;
    // The header as `init` laid it out: TEST, ALPHA and PRIM checked.
    let reg = |g: &mut dyn Guest, o: u32| (g.read_u64(buf + o), g.read_u64(buf + o + 8) & 0xff);
    let (test, alpha, prim) = (reg(g, 0x40), reg(g, 0x50), reg(g, 0x60));
    if test != (0x5320b, 0x47) || alpha.1 != 0x42 || prim.1 != 0 || prim.0 & 0x7 != 4 {
        if trace {
            eprintln!("fx blood {this:#x}: header not as expected {test:x?} {alpha:x?} {prim:x?}");
        }
        return None;
    }
    let camera = Camera {
        wc: mat4(g, SCENE_WC),
        ws: mat4(g, SCENE_WS),
        offset: [0.0; 2],
        fog_scale: f32::from_bits(g.read_u32(FOG_SCALE)),
    };
    let fogged = (prim.0 >> 5) & 1 != 0;
    let mut draws = Vec::new();
    let mut claims: Vec<Range<u32>> = Vec::new();
    let n = g.read_u32(this + 0x34).min(4096);
    let mut part = g.read_u32(this + 0x30);
    let (mut gs_parts, mut hidden) = (0, 0);
    for _ in 0..n {
        if part == 0 {
            break;
        }
        let flag = g.read_u16(part + 0x16);
        let pkt = part + 0x30 + wb * 0x70;
        if entry && done.contains(&pkt) {
            part = g.read_u32(part);
            continue;
        }
        if flag & 1 != 0 {
            hidden += 1;
        } else if let Some((d, mut c)) = blood_part(g, pkt, wb, camera, fogged, alpha.0, flag & 2 != 0) {
            done.insert(pkt);
            claims.push(pkt..pkt + 0x70);
            claims.append(&mut c);
            draws.push(FxDraw::Strip(d));
        } else {
            gs_parts += 1;
        }
        part = g.read_u32(part);
    }
    if trace {
        eprintln!("fx blood {this:#x}: {} native parts, {gs_parts} on GS, {hidden} hidden", draws.len());
    }
    BLOOD_DONE.with(|d| *d.borrow_mut() = (seen.frame, done));
    if draws.is_empty() {
        return None;
    }
    // The header is `draw`'s.
    if !entry {
        claims.push(buf..buf + 0xf0);
    }
    claims.sort_by_key(|r| r.start);
    let instance = if entry { this | 0x4000_0000 } else { this };
    Some(Built {
        item: Item::Fx(FxSet { instance, draws, target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None } }),
        claims,
        meshes: Vec::new(),
    })
}

/// One decal part: its strip and the chunk tag blocks its packet calls.
fn blood_part(
    g: &mut dyn Guest,
    pkt: u32,
    wb: u32,
    camera: Camera,
    fogged: bool,
    alpha: u64,
    clip: bool,
) -> Option<(sor_native::fx::StripDraw, Vec<Range<u32>>)> {
    use sor_native::fx::{StripDraw, StripVertex};
    // q1: `call` (id 5) of 4 qwords (TEX0, MIPTBP1, TEX1) into the chunks.
    let call = g.read_u64(pkt + 0x10);
    if (call >> 28) & 7 != 5 || call & 0xffff != 4 || g.read_u64(pkt + 0x38) & 0xff != 6 {
        return None;
    }
    let tex0 = g.read_u64(pkt + 0x30);
    let mut blk = ((call >> 32) as u32) & 0x0fff_ffff;
    let mut verts = Vec::new();
    let mut claims = Vec::new();
    for _ in 0..256 {
        let chank = blk.wrapping_sub(0x1a0 + wb * 0x70);
        let n = (g.read_u64(blk + 0x20) & 0x7fff) as u32;
        if n > 20 {
            return None;
        }
        for i in 0..n {
            let f = |g: &mut dyn Guest, o: u32| f32::from_bits(g.read_u32(chank + 0x10 + i * 12 + o));
            verts.push(StripVertex {
                pos: [f(g, 0), f(g, 4), f(g, 8)],
                st: [g.read_u16(chank + 0x100 + i * 4), g.read_u16(chank + 0x100 + i * 4 + 2)],
                rgbf: g.read_u32(chank + 0x150 + i * 4).to_le_bytes(),
            });
        }
        claims.push(blk..blk + 0x70);
        let next = g.read_u64(blk + 0x60);
        match (next >> 28) & 7 {
            6 => break,
            2 => blk = ((next >> 32) as u32) & 0x0fff_ffff,
            _ => return None,
        }
    }
    let material = Material {
        texture: Some(TexRef::Gs { tex0, texa: 0 }),
        filter: Filter::Linear,
        tfx: match (tex0 >> 35) & 3 {
            0 => TexFunc::Modulate,
            1 => TexFunc::Decal,
            2 => TexFunc::Highlight,
            _ => TexFunc::Highlight2,
        },
        tcc: (tex0 >> 34) & 1 != 0,
        blend: Blend::Alpha,
        depth_test: DepthTest::GreaterEqual,
        // ZBUF.ZMSK is set by the header; the renderer takes it from the
        // GS context at the mark.
        depth_write: true,
        // TEST: alpha GEQUAL 0x20 but AFAIL = RGB_ONLY, so failing pixels
        // still get their colour: no discard.
        alpha_ref: None,
        fog: fogged.then_some([0; 3]),
        repeat: true,
        alpha_fail: false,
    };
    Some((StripDraw { camera, material, gs_alpha: Some(alpha), alpha_rgb_only: Some(0x20), clip, verts }, claims))
}

/// Header `h`'s particles as they stand ([`crate::live_fx`]).
pub(crate) fn particle_draw(g: &mut dyn Guest, this: u32, h: u32) -> Option<ParticleDraw> {
    match header(g, this, h)?.item {
        Item::Fx(s) => s.draws.into_iter().find_map(|d| if let FxDraw::Particles(p) = d { Some(p) } else { None }),
        _ => None,
    }
}
