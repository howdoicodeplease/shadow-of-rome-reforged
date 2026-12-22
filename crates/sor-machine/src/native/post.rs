//! Post effects (`classSCREFC`), by effect.
//!
//! Every frame `classSCREFC::move` (0x2e5460) walks the active effects in
//! priority order and calls `apply_effect(this, pWk)` (0x2e4960) for each.
//! `pWk` is the effect's work header (`SCREFC_HDR`): `id` names the effect
//! (`SCREFC_ID_*`), and `pModule` is its packet, built once and kept while
//! the effect's parameters hash the same. The call writes a DMA `call` tag
//! into the frame's packet; the draws themselves sit in the module
//! (`pData[buffer]`, `size` quadwords).
//!
//! So an effect's draws are its module. Claiming the module takes the whole
//! effect off the GS path: its work-buffer passes as well as the final pass
//! over the picture. The native post chain then draws the effect itself, or
//! nothing when it is switched off. What the call writes into the frame's
//! packet (the `call` tag and register set-up) carries no draws and stays.
//!
//! The shared helper modules (`call_module(this, id)`: depth to alpha, frame
//! capture) are left on the GS path here, because an effect that stays
//! there may read what they made.

use sor_native::items::{PostDraw, PostEffect, PostEnv, TargetKey};
use sor_native::Item;
use sor_sim::guest::Guest;

use super::{post_color, post_edge, post_focus, post_glow, post_misc, Built, Seen};

/// `classSCREFC::apply_effect`, and the game's one `classSCREFC`.
pub const APPLY_EFFECT: u32 = 0x2e4960;
const SCREFC: u32 = 0x0054_7280;
/// `classSCREFC::pkt.pCur`: where the effects write into the frame's
/// packet.
const PKT_CUR: u32 = 0x783c;

/// Before `apply_effect`: where the frame's packet stands (an effect with
/// attr 0x1000 keeps no module and writes its draws there directly).
pub fn packet_start(g: &mut dyn Guest) -> u64 {
    let tag = (g.read_u32(SCREFC + PKT_TAG) & 0x0fff_ffff) as u64;
    tag << 32 | (g.read_u32(SCREFC + PKT_CUR) & 0x0fff_ffff) as u64
}

/// Notes what the game set effect slot `wk` to when it is one the renderer
/// has a modern version of (`sor_native::areafx`). Reads RAM only. Called
/// where the game applies the effect, also when it is switched off there.
pub fn note_area_fx(g: &mut dyn Guest, wk: u32) {
    use sor_native::areafx::{note_dof, note_focus, note_mist, Dof, Focus, Mist};
    if wk == 0 {
        return;
    }
    // `power` rounds, each laying the blurred picture over the sharp one
    // with the colour's alpha: how much of the sharp one is gone.
    let cover = |colour: u32, rounds: u32| {
        let a = ((colour >> 24) as f32 / 128.0).min(1.0);
        1.0 - (1.0 - a).powi(rounds.min(64) as i32)
    };
    match g.read_u8(wk) {
        // SCREFC_DEPTH_OF_FIELD: start_z, end_z, power (two passes each),
        // colour. Some areas have the two distances swapped: the nearer one
        // is where the game's first step shows.
        3 => {
            let (a, b) = (float(g, wk + 0x10), float(g, wk + 0x14));
            let strength = cover(g.read_u32(wk + 0x1c), g.read_u32(wk + 0x18).saturating_mul(2));
            if strength > 0.0 {
                note_dof(Dof { start: a.min(b).max(0.0), end: a.max(b), strength });
            }
        }
        // SCREFC_FOCUS. Its other types (a target, a scope) are in no area.
        4 => {
            let far = [float(g, wk + 0x14), float(g, wk + 0x18)];
            let dist = float(g, wk + 0x34);
            let strength = cover(g.read_u32(wk + 0x28), g.read_u32(wk + 0x24));
            if strength > 0.0 && g.read_u32(wk + 0x3c) == 0 {
                note_focus(Focus { dist, far, strength });
            }
        }
        // SCREFC_PROCEDURAL_MIST: colour keys, alpha keys; each effect lays
        // two layers.
        19 => {
            let (cn, an) = (g.read_u32(wk + 0x64).min(16), g.read_u32(wk + 0x88).min(16));
            if cn < 2 || an < 2 {
                return;
            }
            let mut rgb = |k: u32| {
                let c = g.read_u32(wk + 0x14 + k * 4);
                [c & 255, c >> 8 & 255, c >> 16 & 255].map(|v| v as f32 / 255.0)
            };
            let (thin, thick) = (rgb(0), rgb(cn - 1));
            let alpha = (0..an).map(|k| g.read_u8(wk + 0x68 + k) as f32).sum::<f32>() / an as f32 / 128.0;
            note_mist(wk, Mist { thin, thick, cover: alpha * 2.0 });
        }
        _ => {}
    }
}

/// A float of an effect's parameters (0 when it is not a number).
fn float(g: &mut dyn Guest, at: u32) -> f32 {
    let v = f32::from_bits(g.read_u32(at));
    if v.is_finite() { v } else { 0.0 }
}

/// True when `tag` is an A+D GIF tag a little before `start` and the
/// qwords between set only registers that draw nothing.
fn open_state_only(g: &mut dyn Guest, tag: u32, start: u32) -> bool {
    if tag == 0 || tag >= start || start - tag > 0x400 {
        return false;
    }
    // NREG 1, REGS 0xe (A+D).
    if (g.read_u32(tag + 4) >> 28) != 1 || g.read_u32(tag + 8) & 0xf != 0xe {
        return false;
    }
    let mut a = tag + 16;
    while a < start {
        if matches!(g.read_u8(a + 8), 0x00 | 0x04 | 0x05 | 0x0c | 0x0d) {
            return false;
        }
        a += 16;
    }
    true
}

/// `classSCREFC::pkt.pTag`: the open GIF tag in the frame's packet.
const PKT_TAG: u32 = 0x7830;
/// `classSCREFC::pkt.pTop`: the frame packet's DMA tag (`begin_packet`).
const PKT_TOP: u32 = 0x7834;

/// `classSCREFC::mFrame`: which of the two packet buffers this frame uses.
const SCREFC_BUFFER: u32 = 0x7848;
/// `SCREFC_HDR::pModule`, `SCREFC_MODULE::pData` and `size`.
const HDR_MODULE: u32 = 0xc;
const MODULE_SIZE: u32 = 0xc;
/// A work slot's size (`SCREFC_WORK`: 16-byte header, `data_size` words
/// of parameters, then whatever the effect keeps).
const WK_MAX: u32 = 0x200;

/// Copies `len` guest bytes from `addr`.
fn copy(g: &mut dyn Guest, addr: u32, len: u32) -> Vec<u8> {
    (0..len).map(|i| g.read_u8(addr.wrapping_add(i))).collect()
}

/// After `classSCREFC::apply_effect(this, pWk)`.
pub fn apply_effect(g: &mut dyn Guest, int: &[u64], _seen: &Seen) -> Option<Built> {
    let (this, wk) = (*int.first()? as u32, *int.get(1)? as u32);
    let id = g.read_u8(wk);
    let called = CALLED.with(|c| std::mem::take(&mut *c.borrow_mut()));
    if id != 0 && id < sor_native::post::EFFECT_IDS {
        SEEN.with(|m| m.set(m.get() | 1 << id));
    }
    if std::env::var_os("SOR_POST_HELPER_WHY").is_some() {
        eprintln!("post apply_effect id {id} own {:#x} drawn {:#x} module {:#x}", sor_native::post::own(), sor_native::post::drawn(), g.read_u32(wk.wrapping_add(HDR_MODULE)));
    }
    if id == 0 || id >= sor_native::post::EFFECT_IDS || sor_native::post::own() & (1 << id) == 0 {
        return None;
    }
    let mut claims = Vec::new();
    let module = g.read_u32(wk.wrapping_add(HDR_MODULE));
    if module != 0 {
        let buffer = g.read_u32(this.wrapping_add(SCREFC_BUFFER)) & 1;
        let data = g.read_u32(module.wrapping_add(buffer * 4)) & 0x0fff_ffff;
        let size = g.read_u16(module.wrapping_add(MODULE_SIZE)) as u32;
        if data != 0 && size != 0 {
            claims.push(data..data + size * 16);
        }
    }
    let mut called = called;
    called.extend(module_calls(g, this, module));
    // attr 0x1000: no module; the draws went straight into the frame's
    // packet (from before the call to where it stands now). They start
    // inside the A+D GIF tag that was open before the call: the claim
    // takes that tag too when only state (no draw) lies between it and
    // the effect's first qword (XYOFFSET from begin_packet), so the GS
    // path leaves the whole packet (its state still reaches the GS).
    let attr = g.read_u16(wk.wrapping_add(4));
    let mut direct = None;
    if module == 0 && attr & 0x1000 != 0 && this == SCREFC {
        if let Some(&start) = int.get(2) {
            let tag0 = (start >> 32) as u32;
            let (start, end) = (start as u32, g.read_u32(this + PKT_CUR) & 0x0fff_ffff);
            if start < end && end - start < 0x10_0000 {
                // The packet's DMA tag right before that GIF tag: the GS
                // path routes a whole DMA chunk by its tag.
                let top = g.read_u32(this + PKT_TOP) & 0x0fff_ffff;
                let from = if open_state_only(g, tag0, start) {
                    if top + 16 == tag0 { top } else { tag0 }
                } else {
                    start
                };
                claims.push(from..end);
                direct = Some((start, end));
            }
        }
    }
    claims.extend(helper_claims(g, &called, module));
    claims.sort_by_key(|r| r.start);
    // The parameters a native pass draws from (see `PostDraw`).
    let draw = sor_native::post::drawn() & (1 << id) != 0;
    let (wk, env, extra) = if draw {
        // The whole slot: some effects keep values past `data_size` (the
        // glow's light direction), out of the hash so they don't rebuild.
        let len = WK_MAX;
        let env = PostEnv {
            this,
            screfc: copy(g, this.wrapping_add(PostEnv::SCREFC_AT), 0x100),
            cam: copy(g, PostEnv::CAM_AT, PostEnv::CAM_LEN),
        };
        let extra = if post_glow::IDS & (1 << id) != 0 {
            post_glow::extra(g, this, wk, id)
        } else if post_color::IDS & (1 << id) != 0 {
            post_color::extra(g, this, wk, id)
        } else if post_edge::IDS & (1 << id) != 0 {
            post_edge::extra(g, this, wk, id)
        } else if post_focus::IDS & (1 << id) != 0 {
            post_focus::extra(g, this, wk, id)
        } else if post_misc::IDS & (1 << id) != 0 {
            post_misc::extra(g, this, wk, id, direct)
        } else {
            Vec::new()
        };
        (copy(g, wk, len), env, extra)
    } else {
        (Vec::new(), PostEnv::default(), Vec::new())
    };
    Some(Built {
        item: Item::Post(PostDraw {
            effect: PostEffect::Id(id),
            target: TargetKey { fbp: 0, fbw: 10, psm: 0, zbuf: None },
            draw,
            wk,
            env,
            extra,
        }),
        claims,
        meshes: Vec::new(),
    })
}

thread_local! {
    /// Every effect id `apply_effect` has run since start (bit per id).
    static SEEN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// `classSCREFC::call_module(this, pMod)` (0x2e2ae0) ran (seen by
/// `Capture::observe`, also inside an effect's call): the modules an effect
/// called, for [`apply_effect`].
pub fn note_module(int: &[u64]) {
    if let (Some(&this), Some(&module)) = (int.first(), int.get(1)) {
        CALLED.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() > 64 {
                c.clear();
            }
            c.push((this as u32, module as u32));
        });
    }
}

/// `classSCREFC::mpModule[]`: the shared helper modules by id.
const MP_MODULE: u32 = 0x7808;
const HELPER_MODULES: u32 = 6;

/// The helper modules effect module `module` calls from its packet: an
/// effect that builds its module with `call_module(this, id)` (0x2e29b0,
/// e.g. gamma's `rgb_to_alpha` channel moves) leaves a DMA `call` tag to
/// the helper's data in it, and runs no `call_module` itself on frames the
/// module is reused, so [`note_module`] never sees those.
fn module_calls(g: &mut dyn Guest, this: u32, module: u32) -> Vec<(u32, u32)> {
    if module == 0 {
        return Vec::new();
    }
    let buffer = g.read_u32(this.wrapping_add(SCREFC_BUFFER)) & 1;
    let helpers: Vec<(u32, u32)> = (0..HELPER_MODULES)
        .filter_map(|k| {
            let m = g.read_u32(this.wrapping_add(MP_MODULE + 4 * k)) & 0x0fff_ffff;
            if m == 0 || m == module {
                return None;
            }
            let data = g.read_u32(m.wrapping_add(buffer * 4)) & 0x0fff_ffff;
            (data != 0).then_some((m, data))
        })
        .collect();
    if helpers.is_empty() {
        return Vec::new();
    }
    let data = g.read_u32(module.wrapping_add(buffer * 4)) & 0x0fff_ffff;
    let size = (g.read_u16(module.wrapping_add(MODULE_SIZE)) as u32).min(0x4000);
    let mut out = Vec::new();
    for q in 0..size {
        let lo = g.read_u64(data + q * 16);
        // DMAtag id 5 = call.
        if (lo >> 28) & 7 != 5 {
            continue;
        }
        let addr = (lo >> 32) as u32 & 0x0fff_ffff;
        if let Some(&(m, _)) = helpers.iter().find(|&&(_, d)| d == addr) {
            if !out.iter().any(|&(_, x)| x == m) {
                out.push((this, m));
            }
        }
    }
    out
}

thread_local! {
    static CALLED: std::cell::RefCell<Vec<(u32, u32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The shared helper modules (`call_module(this, id)`: depth to alpha,
/// frame capture, reductions) an effect called leave the GS path with it
/// once every effect the game has run is taken over (drawn natively or
/// switched off): nothing on the GS path reads what they make then.
/// `SOR_NATIVE_POST_HELPERS=0` keeps them on the GS.
fn helper_claims(g: &mut dyn Guest, called: &[(u32, u32)], own_module: u32) -> Vec<std::ops::Range<u32>> {
    if std::env::var("SOR_NATIVE_POST_HELPERS").is_ok_and(|v| v == "0") {
        return Vec::new();
    }
    // BASE (1) draws nothing of its own.
    if SEEN.with(|m| m.get()) & !sor_native::post::own() & !(1 << 1) != 0 {
        if std::env::var_os("SOR_POST_HELPER_WHY").is_some() {
            eprintln!("post helpers kept on GS: seen {:#x} own {:#x} not owned {:#x}", SEEN.with(|m| m.get()), sor_native::post::own(), SEEN.with(|m| m.get()) & !sor_native::post::own() & !(1 << 1));
        }
        return Vec::new();
    }
    let mut out: Vec<std::ops::Range<u32>> = Vec::new();
    for &(this, module) in called {
        if module == 0 || module == own_module {
            continue;
        }
        let buffer = g.read_u32(this.wrapping_add(SCREFC_BUFFER)) & 1;
        let data = g.read_u32(module.wrapping_add(buffer * 4)) & 0x0fff_ffff;
        let size = g.read_u16(module.wrapping_add(MODULE_SIZE)) as u32;
        if data != 0 && size != 0 && !out.iter().any(|r| r.start == data) {
            out.push(data..data + size * 16);
        }
    }
    out
}
