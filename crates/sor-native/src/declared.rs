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

type Map = HashMap<(u64, u32), Arc<Vec<u64>>>;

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
        Item::Fx(_) => {}
        // Planar shadows: the casters again through model[0] with the
        // shadow matrices (cut-out parts keep their texture).
        Item::Shadows(s) => s.casters.iter().for_each(|c| add(&c.draw.material.texture)),
        _ => return None,
    }
    Some(out)
}

/// Declares an item (see [`textures`]).
pub fn put(frame: u64, anchor: u32, tex0s: Vec<u64>) {
    map().lock().unwrap().insert((frame, anchor), Arc::new(tex0s));
}

/// The textures an item declared, if it did.
pub fn get(frame: u64, anchor: u32) -> Option<Arc<Vec<u64>>> {
    map().lock().unwrap().get(&(frame, anchor)).cloned()
}

/// Forgets items of capture frames before `frame`.
pub fn retire_before(frame: u64) {
    map().lock().unwrap().retain(|k, _| k.0 >= frame);
}
