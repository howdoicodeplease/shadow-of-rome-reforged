//! Co-op looks: a colour per player on their armour.
//!
//! Each model part's work (`MD_PARTS_WORK`, `PART_STRIDE` apart from
//! `classMODEL::mpParts` +0x7c, `mParts_num` +0x68) has a base colour at
//! +0xf0/+0xf4/+0xf8 (f32 RGB) that the part's lighting is multiplied by,
//! in the game's VU1 path and the native one alike. Before
//! `classMODEL::draw_entry` 0x1526f0 of a player's own model (player +0x50)
//! the armour parts get the player's colour, and after it the game's own
//! colour goes back: only drawing sees the tint, never the game's state.
//! (It used to stay in memory, so two PCs online with different colour
//! settings, or setting them a frame apart, no longer matched.)

use std::sync::{Arc, Mutex};


use crate::hooks::{Call, CallHook, HookCx};

/// `classMODEL::draw_entry` (this = the model).
pub const DRAW_ENTRY: u32 = 0x0015_26f0;
/// `classOBJ_MODEL::mModel` (the player's own model inside its work).
const OWN_MODEL: u32 = 0x50;
const PARTS_NUM: u32 = 0x68;
const PARTS: u32 = 0x7c;
/// `MD_PARTS_WORK` size (as `native::model`).
const PART_STRIDE: u32 = 0x180;
const BASE: u32 = 0xf0;

/// Agrippa's armour parts (his 30-part model, picked from headless
/// shots one part at a time): leg wraps 13, kilt 14, belt 16, right sleeve
/// 17 and 19. Skin, hair and harness stay as they are.
pub const AGRIPPA_ARMOUR: u64 = 1 << 13 | 1 << 14 | 1 << 16 | 1 << 17 | 1 << 19;
/// Parts in the model the armour mask is for; other models (other outfits
/// or characters) are left alone.
pub const AGRIPPA_PARTS: u16 = 30;

/// How much of the colour goes on (0 = none, 1 = the colour itself).
const STRENGTH: f32 = 0.85;

#[derive(Debug, Clone, Default)]
pub struct LookState {
    /// Colour per player (RGB 0..1); None = the game's own.
    pub colour: [Option<[f32; 3]>; 4],
    /// Which parts of the player model count as armour (bit per part
    /// index; parts past 63 are never tinted).
    pub parts: u64,
}

pub type LookHandle = Arc<Mutex<LookState>>;

pub fn lock(h: &LookHandle) -> std::sync::MutexGuard<'_, LookState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

/// The tinted base colour: the original's brightness, moved toward the
/// colour by `STRENGTH`.
pub fn tint(base: [f32; 3], col: [f32; 3]) -> [f32; 3] {
    let lum = |c: [f32; 3]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    let lb = lum(base);
    let lc = lum(col).max(0.05);
    let mut out = [0.0; 3];
    for i in 0..3 {
        let want = col[i] / lc * lb;
        out[i] = base[i] + (want - base[i]) * STRENGTH;
        out[i] = out[i].max(0.0);
    }
    out
}

struct LookHooks {
    st: LookHandle,
    /// Per running `draw_entry`: the parts tinted for it, with the game's
    /// colour (bits) and the tint written (bits), to put back after.
    saved: Vec<(u32, Vec<(u32, [u32; 3], [u32; 3])>)>,
}

impl CallHook for LookHooks {
    fn name(&self) -> &str {
        "coop-look"
    }

    // Nothing of the game's state is kept here between calls, so online
    // hand-overs and rewinds carry nothing (an empty list keeps the
    // hand-over layout of older builds).
    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        w.len(0);
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let n = r.len(1 << 16)?;
        for _ in 0..n * 4 {
            r.u32()?;
        }
        self.saved.clear();
        Ok(())
    }

    fn addrs(&self) -> Vec<u32> {
        vec![DRAW_ENTRY]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let (colour, mask) = {
            let s = lock(&self.st);
            (s.colour, s.parts)
        };
        let teams = crate::coop_modes::TEAMS.load(std::sync::atomic::Ordering::Relaxed);
        if !teams && colour.iter().all(Option::is_none) {
            return;
        }
        let this = call.int.first().copied().unwrap_or(0) as u32;
        let g = cx.guest();
        let ps = crate::coop::real_players(g);
        let (col, mask) = match ps.iter().position(|&p| p != 0 && p + OWN_MODEL == this) {
            Some(k) => {
                let n16 = g.read_u16(this + PARTS_NUM);
                // The armour mask fits one model; any other is left as it
                // is (and given back its first colours if it had some).
                (colour[k], if n16 == AGRIPPA_PARTS || mask == u64::MAX { mask } else { 0 })
            }
            None => {
                // Starting gear (helmet, shoulder guard, shield) hanging on
                // a player: all of it takes the colour.
                let Some(work) = this.checked_sub(OWN_MODEL) else { return };
                let id = g.read_u16(work + crate::coop::GEAR_ID);
                if !crate::coop::is_gear(id) && !(teams && crate::team_fights::WORN.contains(&id)) {
                    return;
                }
                let owner = g.read_u32(work + crate::coop::GEAR_OWNER);
                // Team Fights: a computer fighter's armour in its team's
                // colour (the players' is in `colour` already).
                let team = if teams && crate::team_fights::WORN.contains(&id) { crate::team_fights::team_colour(g, &ps, owner) } else { None };
                if let Some(c) = team {
                    (Some(c), u64::MAX)
                } else {
                let Some(k) = ps.iter().position(|&p| p != 0 && owner >= p && owner < p + 0x1000) else { return };
                (colour[k], u64::MAX)
                }
            }
        };
        let n16 = g.read_u16(this + PARTS_NUM);
        let n = (n16 as u32).min(64);
        let parts = g.read_u32(this + PARTS);
        if parts == 0 {
            return;
        }
        let mut saved = Vec::new();
        for p in 0..n {
            if mask & 1 << p == 0 {
                continue;
            }
            let Some(col) = col else { break };
            let part = parts + p * PART_STRIDE;
            let at = |i: u32| part + BASE + 4 * i;
            let o = [0, 1, 2].map(|i| g.read_u32(at(i)));
            let t = tint(o.map(f32::from_bits), col).map(f32::to_bits);
            for i in 0..3 {
                g.write_u32(at(i), t[i as usize]);
            }
            saved.push((part, o, t));
        }
        if !saved.is_empty() {
            self.saved.push((this, saved));
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let this = call.int.first().copied().unwrap_or(0) as u32;
        if call.addr != DRAW_ENTRY || self.saved.last().is_none_or(|s| s.0 != this) {
            return;
        }
        let Some((_, saved)) = self.saved.pop() else { return };
        let g = cx.guest();
        for (part, o, t) in saved {
            for i in 0..3u32 {
                let a = part + BASE + 4 * i;
                // Put the game's colour back unless the game itself
                // changed it meanwhile.
                if g.read_u32(a) == t[i as usize] {
                    g.write_u32(a, o[i as usize]);
                }
            }
        }
    }
}

/// Installs the hook (does nothing until a colour is set).
pub fn install(m: &mut crate::Machine) -> LookHandle {
    let st: LookHandle = Arc::new(Mutex::new(LookState::default()));
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(LookHooks { st: st.clone(), saved: Vec::new() }));
    st
}
