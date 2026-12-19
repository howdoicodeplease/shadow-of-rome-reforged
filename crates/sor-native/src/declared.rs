//! Items that need no VU1/GS run of the data they own (`SOR_PS2_VU1_OFF`).
//!
//! An item normally gets its textures, target and depth buffer from the GS
//! model running its packets with drawing off (`NativeCtx`). An item that
//! names its own textures (the `TEX0`s of its materials) does not need that:
//! the front end then skips the VU1 unpacks and programs of its packets and
//! the GS model only resolves the named textures at the item's mark. The
//! runtime (`sor-machine` `take_frame`) declares those items here; the front
//! end (`sor-gfx`, possibly on another thread) reads them when the claims
//! arrive and at the mark. Keyed by capture frame and anchor.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::items::{Item, ModelProgram, TexRef};

/// What an item declared: its textures, and whether the GS model may skip
/// its packets entirely and resolve the textures at the mark (items that
/// carry all their own draw state). Items that still take some state from
/// the GS context (TEX1, CLAMP, FBMSK: blood and particles) keep the
/// register writes of their packets.
#[derive(Debug, Clone, Default)]
pub struct Declared {
    pub tex0s: Vec<u64>,
    pub own_state: bool,
    /// The item's materials say their own wrap mode and filter; false: they
    /// take `TEX1`/`CLAMP` from the GS context at the mark (blood and
    /// particle packets leave those to whatever was drawn before them).
    pub own_sampler: bool,
    /// Also resolve the textures the GS context names at the mark (2D
    /// lists start from whatever `TEX0` the packets before them left).
    pub env_tex: bool,
    /// 2D lists: their register writes other than vertices (packed, reg,
    /// lo, hi), in order. The GS context takes them at the mark, so what
    /// comes after the list sees the state it leaves (as on a PS2), and
    /// each `TEX0` write resolves its texture with the palette it loads.
    pub regs: Vec<(bool, u8, u64, u64)>,
    /// Frame clear/copy: how many of `regs` precede the sprite (its target
    /// is the context then).
    pub regs_before: Option<usize>,
}

type Map = HashMap<(u64, u32), Arc<Declared>>;

fn map() -> &'static Mutex<Map> {
    static M: OnceLock<Mutex<Map>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Whether items may skip the VU1/GS run of their data: on by default,
/// `SOR_PS2_VU1_OFF=0` turns it off (everything goes through VU1 and the GS
/// model as before).
pub fn enabled() -> bool {
    static E: OnceLock<bool> = OnceLock::new();
    *E.get_or_init(|| std::env::var("SOR_PS2_VU1_OFF").map_or(true, |v| v != "0"))
}

/// Whether a declared item's textures are resolved at its mark and its own
/// packets kept from the GS model entirely (no virtual kicks, no register
/// writes): on by default, `SOR_PS2_MARK_RESOLVE=0` = the kick-by-kick way.
pub fn at_mark() -> bool {
    static E: OnceLock<bool> = OnceLock::new();
    *E.get_or_init(|| enabled() && std::env::var("SOR_PS2_MARK_RESOLVE").map_or(true, |v| v != "0"))
}

/// No VU1 at all while native items are routed: on with [`at_mark`] by
/// default, `SOR_PS2_VU1_RUN=1` runs the kept VU1 work as before (the
/// census measures what that work still draws: it must be nothing).
pub fn vu1_off() -> bool {
    static E: OnceLock<bool> = OnceLock::new();
    *E.get_or_init(|| at_mark() && std::env::var("SOR_PS2_VU1_RUN").map_or(true, |v| v != "1"))
}

/// The `TEX0`s an item draws with, when it can do without the VU1/GS run of
/// its data (levels and characters); `None` for every other item.
pub fn textures(item: &Item) -> Option<Vec<u64>> {
    let mut out = Vec::new();
    let mut add = |t: &Option<TexRef>| {
        if let Some(TexRef::Gs { tex0, .. }) = t {
            if !out.contains(tex0) {
                out.push(*tex0);
            }
        }
    };
    match item {
        // Shiny parts (model[12]/[13]) are free too: the front end sends
        // the GS their two passes' A+D blocks in place of the VU1 run. Other
        // effect programs (model[10]/[11]/[14]/[15]/[16]) keep the VU1 run.
        Item::Models(m) if m.draws.iter().any(|d| !matches!(d.program, ModelProgram::Base | ModelProgram::NoReject | ModelProgram::BackFace | ModelProgram::Clipped { .. } | ModelProgram::Unlit | ModelProgram::World | ModelProgram::LightMap | ModelProgram::LightMapClipped)) => return None,
        Item::Models(m) => m.draws.iter().for_each(|d| add(&d.material.texture)),
        Item::Stage(s) => s.draws.iter().flat_map(|d| d.groups.iter()).for_each(|m| add(&m.texture)),
        Item::Fx(f) => f.draws.iter().for_each(|d| add(&d.material().texture)),
        // 2D lists: textures come from their TEX0 writes (`Declared::
        // regs`); TEX2 changes a TEX0 in part: such lists keep the GS run.
        Item::Ui(u) if ui_own() => {
            if u.ops.iter().any(|o| {
                let r = if o.packed && o.reg == 0xe { (o.hi & 0xff) as u8 } else { o.reg };
                matches!(r, 0x16 | 0x17)
            }) {
                return None;
            }
        }
        // The PC HUD: TEX0s only, from its records (`HudList::ops`).
        Item::Hud(_) if ui_own() => {}
        Item::Frame(f) if own_state(item) && !f.regs.is_empty() => {}
        // Water: its texture is the one the draw packet's own A+D writes
        // leave in the context at the mark (`Declared::env_tex`).
        Item::Water(_) if own_state(item) => {}
        Item::Post(_) if own_state(item) => {}
        // Planar shadows: the casters again through model[0] with the
        // shadow matrices (cut-out parts keep their texture).
        Item::Shadows(s) => s.casters.iter().for_each(|c| add(&c.draw.material.texture)),
        _ => return None,
    }
    Some(out)
}

/// Declares an item (see [`textures`]).
pub fn put(frame: u64, anchor: u32, item: &Item, tex0s: Vec<u64>) {
    let hud_ops = match item {
        Item::Hud(h) => Some(h.ops().0),
        _ => None,
    };
    let regs = match item {
        Item::Ui(_) | Item::Hud(_) => match item {
            Item::Ui(u) => &u.ops,
            _ => hud_ops.as_ref().unwrap(),
        }
            .iter()
            .filter(|o| {
                let r = if o.packed && o.reg == 0xe { (o.hi & 0xff) as u8 } else { o.reg };
                !matches!(r, 0x04 | 0x05 | 0x0c | 0x0d)
            })
            .map(|o| (o.packed, o.reg, o.lo, o.hi))
            .collect(),
        Item::Frame(f) => f.regs.iter().map(|&(r, v)| (false, r, v, 0)).collect(),
        _ => Vec::new(),
    };
    let regs_before = match item {
        Item::Frame(f) => Some(f.regs_before as usize),
        _ => None,
    };
    let d = Declared { tex0s, own_state: own_state(item), own_sampler: own_sampler(item), env_tex: matches!(item, Item::Ui(_) | Item::Hud(_) | Item::Water(_)), regs, regs_before };
    map().lock().unwrap().insert((frame, anchor), Arc::new(d));
}

/// 2D lists resolved at the mark: on by default, `SOR_PS2_UI_OWN=0` keeps
/// their packets running through the GS model.
fn ui_own() -> bool {
    static E: OnceLock<bool> = OnceLock::new();
    *E.get_or_init(|| std::env::var("SOR_PS2_UI_OWN").map_or(true, |v| v != "0"))
}

/// Whether an item's materials carry their own wrap mode and filter.
pub fn own_sampler(item: &Item) -> bool {
    !matches!(item, Item::Fx(_) | Item::Water(_))
}

/// Whether an item carries all its own draw state (see [`Declared`]).
pub fn own_state(item: &Item) -> bool {
    // Blood and particles: their packets set no register the native draw
    // needs (TEX1/CLAMP come from the context at the mark, which their own
    // packets do not change); `SOR_PS2_FX_OWN=0` keeps their writes.
    static FX: OnceLock<bool> = OnceLock::new();
    match item {
        Item::Models(_) | Item::Stage(_) | Item::Shadows(_) => true,
        Item::Fx(_) => *FX.get_or_init(|| std::env::var("SOR_PS2_FX_OWN").map_or(true, |v| v != "0")),
        // 2D lists: the renderer assembles them from the register state at
        // the mark and their own writes (`sor-render` native_ui).
        Item::Ui(_) | Item::Hud(_) => ui_own(),
        // Frame clear and display copy: target from the context after
        // their own register writes (`FrameOp::regs`).
        Item::Frame(_) => {
            static F: OnceLock<bool> = OnceLock::new();
            *F.get_or_init(|| std::env::var("SOR_PS2_FRAME_OWN").map_or(true, |v| v != "0"))
        }
        // Screen effects: the native passes work from the effect's own
        // work slot and the frame at the mark (`sor-render` native_post).
        // Water surfaces: the mesh from the game's structures, the
        // texture and its sampler from the context at the mark (the draw
        // packet's own A+D writes come before the mesh chain);
        // `SOR_PS2_WATER_OWN=0` keeps their VU1/GS run.
        Item::Water(_) => {
            static W: OnceLock<bool> = OnceLock::new();
            *W.get_or_init(|| std::env::var("SOR_PS2_WATER_OWN").map_or(true, |v| v != "0"))
        }
        Item::Post(p) if p.draw => {
            static P: OnceLock<bool> = OnceLock::new();
            *P.get_or_init(|| std::env::var("SOR_PS2_POST_OWN").map_or(true, |v| v != "0"))
        }
        _ => false,
    }
}

/// The textures to resolve at an item's mark, when its packets are kept
/// from the GS model entirely ([`at_mark`] and the item carries its own
/// state).
pub fn at_mark_textures(frame: u64, anchor: u32) -> Option<Arc<Declared>> {
    if !at_mark() {
        return None;
    }
    get(frame, anchor).filter(|d| d.own_state)
}

/// The textures an item declared, if it did.
pub fn get(frame: u64, anchor: u32) -> Option<Arc<Declared>> {
    map().lock().unwrap().get(&(frame, anchor)).cloned()
}

/// Forgets items of capture frames before `frame`.
pub fn retire_before(frame: u64) {
    map().lock().unwrap().retain(|k, _| k.0 >= frame);
}
