//! `SOR_HUD_CENSUS=1`: which 2D record kinds (`PRIM_BASE` attribute >> 26)
//! each ordering table draws, and which game routine entered them (the
//! caller of `classPRIM_OT::entry`, or of `classANM_SPR::spr_gp_disp` for
//! its sprites). A read-only look for the PC HUD work.

use std::collections::{BTreeMap, HashMap};

use crate::hooks::{Call, CallHook, HookCx};

const ENTRY_DEPTH: u32 = 0x1378e0;
const ENTRY: u32 = 0x137910;
const SPR: u32 = 0x334c00;
const DRAW: u32 = 0x137850;

#[derive(Default)]
struct Census {
    spr_caller: Option<u32>,
    owner: HashMap<u32, u32>,
    /// (ot, kind, owner) -> count since the last print.
    tally: BTreeMap<(u32, u32, u32), u64>,
    draws: u64,
}

impl CallHook for Census {
    fn name(&self) -> &str {
        "hud census"
    }
    fn addrs(&self) -> Vec<u32> {
        vec![ENTRY_DEPTH, ENTRY, SPR, DRAW]
    }
    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0) as u32;
        match call.addr {
            SPR => self.spr_caller = Some(call.caller),
            ENTRY_DEPTH | ENTRY => {
                let who = self.spr_caller.unwrap_or(call.caller);
                self.owner.insert(arg(1), who);
            }
            DRAW => {
                let ot = arg(0);
                let g = cx.guest();
                let mut p = g.read_u32(ot + 8);
                for _ in 0..100_000 {
                    if p == 0 {
                        break;
                    }
                    let tag = g.read_u32(p);
                    if tag & 0x8000_0000 != 0 {
                        let kind = g.read_u32(p + 4) >> 26;
                        let who = self.owner.get(&p).copied().unwrap_or(0);
                        *self.tally.entry((ot, kind, who)).or_default() += 1;
                        p = tag & 0x7fff_ffff;
                    } else {
                        p = tag;
                    }
                }
                self.draws += 1;
                if self.draws % 240 == 0 {
                    eprintln!("hud-census after {} draws:", self.draws);
                    for ((ot, kind, who), n) in std::mem::take(&mut self.tally) {
                        eprintln!("  ot {ot:x} kind {kind:2} by {who:x}: {n}");
                    }
                    self.owner.clear();
                }
            }
            _ => {}
        }
    }
    fn after(&mut self, _cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr == SPR {
            self.spr_caller = None;
        }
    }
}

/// Adds the census when `SOR_HUD_CENSUS` is set.
pub fn install_from_env(m: &mut crate::Machine) {
    if std::env::var_os("SOR_HUD_CENSUS").is_none() {
        return;
    }
    m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new())).add(Box::new(Census::default()));
}
