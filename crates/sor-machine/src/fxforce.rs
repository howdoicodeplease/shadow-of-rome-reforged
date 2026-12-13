//! Test switch: forces the model effect passes the retail game never
//! turns on (refraction, mask, the one-pass light map, screen-UV
//! see-through, the near-camera stencil fade) onto ordinary characters, so
//! that the native versions of those passes can be compared against the
//! PS2 path in any scene.
//!
//! `SOR_FORCE_PART_FX=refract,mask,spec2,semi15,fade` (any subset) and
//! optionally `SOR_FORCE_PART_FX_PARTS=0,1,2` (the part numbers to change
//! on each character model; default 0-3). Only models with at least 12
//! parts (people) are changed. Off unless the variable is set; with it
//! set the game draws differently (and its RAM differs from a run
//! without it), but a PS2-path run and a native run with the same switch
//! must still match.
//!
//! The part flags are or-ed in just before `classMODEL_BASE::parts_tag_link`
//! (0x14ec60), which picks each part's VU program from them every frame:
//! 0x80 refraction (model[10]), 0x200 mask (model[14]), 0x400 screen-UV
//! see-through (model[15]); spec2 is the model flag 0x80, which the game
//! turns into part flag 0x100 (model[11]) for every part. The fade sets
//! model flag 0x80000000 and a fade alpha just before `parts_tag_link`
//! (after `parts_disp_set` decided it). spec2's model flag goes in at
//! `classMODEL::draw_entry_main` (0x151f20).

use crate::hooks::{Call, CallHook, HookCx};

const PARTS_TAG_LINK: u32 = 0x14ec60;
const DRAW_ENTRY_MAIN: u32 = 0x151f20;
const PART_STRIDE: u32 = 0x180;

#[derive(Clone, Copy, Default, Debug)]
pub struct Force {
    pub part_bits: u32,
    pub spec2: bool,
    pub fade: bool,
}

impl Force {
    /// From `SOR_FORCE_PART_FX`; `None` when unset or empty.
    pub fn from_env() -> Option<Force> {
        Force::parse(&std::env::var("SOR_FORCE_PART_FX").ok()?)
    }
    /// From a list like `refract,mask`; `None` when it names nothing.
    pub fn parse(v: &str) -> Option<Force> {
        let mut f = Force::default();
        for w in v.split(',').map(str::trim) {
            match w {
                "refract" => f.part_bits |= 0x80,
                "mask" => f.part_bits |= 0x200,
                "semi15" => f.part_bits |= 0x400,
                "spec2" => f.spec2 = true,
                "fade" => f.fade = true,
                _ => {}
            }
        }
        (f.part_bits != 0 || f.spec2 || f.fade).then_some(f)
    }
}

struct ForceHook {
    f: Force,
    parts: Vec<u32>,
}

fn is_person(g: &mut dyn sor_sim::guest::Guest, model: u32) -> bool {
    model != 0 && model < 0x0200_0000 && g.read_u16(model + 0x68) >= 12 && g.read_u32(model + 0x7c) != 0
}

impl CallHook for ForceHook {
    fn name(&self) -> &str {
        "force-part-fx"
    }
    fn addrs(&self) -> Vec<u32> {
        vec![PARTS_TAG_LINK, DRAW_ENTRY_MAIN]
    }
    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let Some(&this) = call.int.first() else { return };
        let this = this as u32;
        let g = cx.guest();
        if !is_person(g, this) {
            return;
        }
        if call.addr == DRAW_ENTRY_MAIN {
            let mut attr = g.read_u32(this);
            if self.f.spec2 {
                attr |= 0x80;
            }
            g.write_u32(this, attr);
            return;
        }
        // `draw_entry_main` sets or clears the fade flag in
        // `parts_disp_set`, then calls `parts_tag_link`, then reads it.
        if self.f.fade {
            let attr = g.read_u32(this);
            g.write_u32(this, attr | 0x8000_0000);
            g.write_u8(this + 0x130, 64);
        }
        if self.f.part_bits == 0 {
            return;
        }
        let n = g.read_u16(this + 0x68) as u32;
        let parts = g.read_u32(this + 0x7c);
        for &p in self.parts.iter().filter(|&&p| p < n) {
            let a = parts + p * PART_STRIDE + 4;
            let v = g.read_u32(a);
            g.write_u32(a, v | self.f.part_bits);
        }
    }
}

/// Installs the switch when `SOR_FORCE_PART_FX` asks for it.
pub fn install_from_env(m: &mut crate::Machine) -> bool {
    let Some(f) = Force::from_env() else { return false };
    let parts = std::env::var("SOR_FORCE_PART_FX_PARTS")
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
        .unwrap_or_else(|| vec![0, 1, 2, 3]);
    install(m, f, parts)
}

/// Installs the switch: `f` on the given part numbers of every character.
pub fn install(m: &mut crate::Machine, f: Force, parts: Vec<u32>) -> bool {
    eprintln!("force-part-fx: {f:?} on parts {parts:?}");
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(ForceHook { f, parts }));
    true
}
