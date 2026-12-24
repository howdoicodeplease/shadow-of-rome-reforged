//! Persistent bodies (F1 > Display > "Persistent bodies", display.ini
//! `persistent_bodies`): dead enemies stay on the ground instead of fading
//! out. Render side only: the game still fades and frees the enemy exactly
//! as before (same RAM, same enemy slots, same spawns); this keeps drawing
//! the body's last pose as native model draws.
//!
//! How the game removes a body (`Emnpc_dead` 0x24d0e0, and the same in
//! `emf0`): while the body lies there `mCondition2` (+0x30) has bit
//! 0x10_0000_0000 and `mRno2` (+0x16) is below 10. When it is its turn
//! (`classENEMY_MAN::mpVanish` 0x4e7d08 = the enemy), `mRno2` goes to 10..12:
//! the model (+0x50) and its held weapons (`mpWeapon` +0x51c, 13 slots, model
//! at weapon +0x50) fade with `mFlag` 0x100000, then the enemy is freed.
//!
//! So each frame, for every native model whose owner lies dead and is not
//! fading yet, the draws of the model, its attached models (0x2000 with
//! `mpOya` +0x120 = it) and its held weapons are copied. When the game
//! starts that enemy's fade, the last copy is kept, the fading draws are
//! emptied (their packets stay claimed, so the GS path does not draw them
//! either), and every kept body is added to one opaque model item of the
//! frame, so it is drawn where characters are, with the current camera
//! (`late_camera`), into ray tracing and in-between frames like any model.
//! Bodies are forgotten on an area change and beyond the cap (oldest first).
//!
//! Reads go straight to RAM (never through the guest bus), so the game sees
//! nothing: RAM hashes are identical with this on or off.
//!
//! Not kept (first version): blood decals, dropped weapons lying apart from
//! the body, shadows under kept bodies.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};

use sor_native::items::{Blend, ModelDraw};
use sor_native::{Item, NativeFrame};

use crate::mem::{Ram, RAM_SIZE};

/// `classENEMY_MAN::mpVanish`: the enemy whose body is fading now.
const VANISH: u32 = 0x4e7ce0 + 0x28;
/// `Global.Area_no` (u16).
const AREA_NO: u32 = 0x4be200 + 0xe8;
/// Kept bodies' part keys: their own instance range, so motion vectors and
/// in-between frames never mix them up with a new enemy in the same slot.
const KEPT_INSTANCE: u32 = 0xf000_0000;

/// The cap choices the menu cycles through (0 = off).
pub const CAPS: [u32; 6] = [0, 8, 16, 32, 64, 128];

static CAP: AtomicU32 = AtomicU32::new(u32::MAX);

/// Sets how many bodies are kept (0 = off, the game's own fade).
pub fn set_cap(n: u32) {
    CAP.store(n.min(1024), Ordering::Relaxed);
}

/// The cap: [`set_cap`], else `SOR_BODIES` (a number), else 0.
pub fn cap() -> u32 {
    match CAP.load(Ordering::Relaxed) {
        u32::MAX => {
            let n = std::env::var("SOR_BODIES").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
            CAP.store(n, Ordering::Relaxed);
            n
        }
        n => n,
    }
}

struct Body {
    draws: Vec<ModelDraw>,
}

#[derive(Default)]
pub struct Bodies {
    /// Lying, not yet fading: enemy -> its draws this frame.
    lying: HashMap<u32, Vec<ModelDraw>>,
    kept: VecDeque<Body>,
    /// The enemy fading now and the model instances to hide while it does.
    fading: Option<(u32, HashSet<u32>)>,
    next_id: u32,
    area: Option<u16>,
}

fn phys(addr: u32) -> Option<usize> {
    let a = (addr & 0x1fff_ffff) as usize;
    (a + 8 <= RAM_SIZE && a >= 0x1000).then_some(a)
}

pub(super) fn rd32(ram: &Ram, addr: u32) -> u32 {
    phys(addr).map_or(0, |a| u32::from_le_bytes(ram.main[a..a + 4].try_into().unwrap()))
}

fn rd64(ram: &Ram, addr: u32) -> u64 {
    phys(addr).map_or(0, |a| u64::from_le_bytes(ram.main[a..a + 8].try_into().unwrap()))
}

fn rd8(ram: &Ram, addr: u32) -> u8 {
    phys(addr).map_or(0, |a| ram.main[a])
}

fn rd16(ram: &Ram, addr: u32) -> u16 {
    phys(addr).map_or(0, |a| u16::from_le_bytes(ram.main[a..a + 2].try_into().unwrap()))
}

/// The enemy owning model `inst` lies dead and has not started fading.
fn lying(ram: &Ram, inst: u32) -> bool {
    let em = inst.wrapping_sub(0x50);
    inst > 0x1000
        && rd64(ram, em + 0x30) & 0x10_0000_0000 != 0
        && rd8(ram, em + 0x16) < 10
        && rd32(ram, inst) & 0x10_0000 == 0
}

/// The enemy `em` is fading (or being freed) now.
fn fading(ram: &Ram, em: u32) -> bool {
    rd32(ram, VANISH) == em && (10..=12).contains(&rd8(ram, em + 0x16))
}

impl Bodies {
    fn clear(&mut self) {
        self.lying.clear();
        self.kept.clear();
        self.fading = None;
    }

    /// Runs once per frame on the frame's items, before they are sent.
    pub fn apply(&mut self, frame: &mut NativeFrame, ram: &Ram) {
        let cap = cap() as usize;
        if cap == 0 {
            if !self.kept.is_empty() || !self.lying.is_empty() || self.fading.is_some() {
                self.clear();
            }
            return;
        }
        let area = rd16(ram, AREA_NO);
        if self.area != Some(area) {
            self.area = Some(area);
            self.clear();
        }

        // Model instances drawn this frame, with their entries.
        let mut by_inst: HashMap<u32, Vec<usize>> = HashMap::new();
        for (i, e) in frame.entries.iter().enumerate() {
            if let Item::Models(m) = &e.item {
                by_inst.entry(m.instance).or_default().push(i);
            }
        }
        let group = |inst: u32| -> HashSet<u32> {
            let em = inst.wrapping_sub(0x50);
            let mut set: HashSet<u32> = HashSet::from([inst]);
            for &j in by_inst.keys() {
                if rd32(ram, j) & 0x2000 != 0 && rd32(ram, j + 0x120) == inst {
                    set.insert(j);
                }
            }
            for w in 0..13 {
                let wep = rd32(ram, em + 0x51c + w * 4);
                if wep != 0 && by_inst.contains_key(&wep.wrapping_add(0x50)) {
                    set.insert(wep + 0x50);
                }
            }
            set
        };

        // Bodies lying this frame: copy their draws.
        let mut now: HashMap<u32, Vec<ModelDraw>> = HashMap::new();
        for &inst in by_inst.keys() {
            if !lying(ram, inst) {
                continue;
            }
            let mut members: Vec<u32> = group(inst).into_iter().collect();
            members.sort_unstable();
            let mut draws = Vec::new();
            for (k, m) in members.iter().enumerate() {
                for &i in &by_inst[m] {
                    if let Item::Models(set) = &frame.entries[i].item {
                        draws.extend(set.draws.iter().cloned().map(|mut d| {
                            d.part.instance = k as u32;
                            d
                        }));
                    }
                }
            }
            if !draws.is_empty() {
                now.insert(inst.wrapping_sub(0x50), draws);
            }
        }

        // A lying body whose fade starts now: keep its last copy.
        let vanish = rd32(ram, VANISH);
        if vanish != 0 && fading(ram, vanish) && self.fading.as_ref().map(|f| f.0) != Some(vanish) {
            if let Some(mut draws) = self.lying.remove(&vanish) {
                let id = self.next_id & 0xf_ffff;
                self.next_id = self.next_id.wrapping_add(1);
                for d in draws.iter_mut() {
                    d.part.instance = KEPT_INSTANCE | id << 8 | (d.part.instance & 0xff);
                }
                if super::env_set!("SOR_BODIES_TRACE") {
                    eprintln!("bodies: kept enemy {vanish:#x} ({} draws), {} kept", draws.len(), self.kept.len() + 1);
                }
                self.kept.push_back(Body { draws });
                self.fading = Some((vanish, group(vanish.wrapping_add(0x50))));
            }
        }
        while self.kept.len() > cap {
            self.kept.pop_front();
        }
        // Lying out of the picture: the copy from when it was last seen
        // stays, or a body whose time came while the camera looked
        // elsewhere was gone when it looked back.
        for (em, draws) in std::mem::take(&mut self.lying) {
            if !now.contains_key(&em) && lying(ram, em.wrapping_add(0x50)) {
                now.insert(em, draws);
            }
        }
        self.lying = now;

        // Hide the fading body (the kept copy stands in for it).
        let mut hidden: HashSet<u32> = HashSet::new();
        if let Some((em, insts)) = &self.fading {
            if fading(ram, *em) {
                hidden = insts.clone();
            } else {
                self.fading = None;
            }
        }
        let mut first_hidden = None;
        for (i, e) in frame.entries.iter_mut().enumerate() {
            if let Item::Models(m) = &mut e.item {
                if hidden.contains(&m.instance) {
                    m.draws.clear();
                    first_hidden.get_or_insert(i);
                }
            }
        }
        if self.kept.is_empty() {
            return;
        }

        // Add the kept bodies to an opaque character item.
        let host = frame
            .entries
            .iter()
            .position(|e| match &e.item {
                Item::Models(m) => {
                    !m.draws.is_empty()
                        // Not a floor reflection (`shadow::reflect`).
                        && m.instance & 0x8000_0000 == 0
                        && !hidden.contains(&m.instance)
                        // Not the near-camera fade (drawn into a side buffer).
                        && rd32(ram, m.instance) & 0x8000_0000 == 0
                        && m.draws.iter().all(|d| d.material.blend == Blend::Opaque)
                }
                _ => false,
            })
            .or(first_hidden);
        let Some(h) = host else { return };
        if let Item::Models(m) = &mut frame.entries[h].item {
            for b in &self.kept {
                m.draws.extend(b.draws.iter().cloned());
            }
        }
    }

    pub fn kept(&self) -> usize {
        self.kept.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_native::items::*;
    use sor_native::System;

    fn draw(inst: u32) -> ModelDraw {
        ModelDraw {
            part: PartKey { instance: inst, part: 0 },
            mesh: MeshKey { addr: inst, generation: 1 },
            program: ModelProgram::Base,
            joints: Vec::new().into(),
            camera: Camera { wc: [[0.0; 4]; 4], ws: [[0.0; 4]; 4], offset: [0.0; 2], fog_scale: 0.0 },
            lights: ModelLights { lv: [[0.0; 4]; 4], lc: [[0.0; 4]; 4] },
            alpha: 0,
            material: Material::default(),
            target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
        }
    }

    fn frame(insts: &[u32]) -> NativeFrame {
        let mut f = NativeFrame::default();
        for &i in insts {
            f.push(System::Model, 0x1526f0, Item::Models(ModelSet { instance: i, draws: vec![draw(i)] }));
        }
        f
    }

    fn w32(ram: &mut Ram, a: u32, v: u32) {
        ram.main[a as usize..a as usize + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// (Run by the test below: they share the cap setting.)
    fn a_body_that_fades_out_of_view_is_kept() {
        let mut ram = Ram::new();
        let (player, em) = (0x10_0000u32, 0x20_0000u32);
        let body = em + 0x50;
        ram.main[(em + 0x34) as usize] = 0x10;
        ram.main[(em + 0x16) as usize] = 1;
        let mut b = Bodies::default();
        b.apply(&mut frame(&[player, body]), &ram);
        // The camera turns away, then its fade starts.
        b.apply(&mut frame(&[player]), &ram);
        w32(&mut ram, VANISH, em);
        ram.main[(em + 0x16) as usize] = 11;
        let mut f = frame(&[player]);
        b.apply(&mut f, &ram);
        assert_eq!(b.kept(), 1);
        let Item::Models(p) = &f.entries[0].item else { panic!() };
        assert_eq!(p.draws.len(), 2, "player + kept body");
    }

    #[test]
    fn a_fading_body_is_kept_and_drawn_after_it_is_gone() {
        set_cap(4);
        let mut ram = Ram::new();
        let (player, em) = (0x10_0000u32, 0x20_0000u32);
        let body = em + 0x50;
        // Lying dead.
        ram.main[(em + 0x34) as usize] = 0x10;
        ram.main[(em + 0x16) as usize] = 1;
        let mut b = Bodies::default();
        let mut f = frame(&[player, body]);
        b.apply(&mut f, &ram);
        assert_eq!(b.kept(), 0);
        // Fade starts.
        w32(&mut ram, VANISH, em);
        ram.main[(em + 0x16) as usize] = 11;
        w32(&mut ram, body, 0x10_0000);
        let mut f = frame(&[player, body]);
        b.apply(&mut f, &ram);
        assert_eq!(b.kept(), 1);
        let Item::Models(p) = &f.entries[0].item else { panic!() };
        assert_eq!(p.draws.len(), 2, "player + kept body");
        assert!(p.draws[1].part.instance & KEPT_INSTANCE != 0);
        let Item::Models(h) = &f.entries[1].item else { panic!() };
        assert!(h.draws.is_empty(), "fading draw hidden");
        // Freed: the enemy slot is reused by a new enemy.
        w32(&mut ram, VANISH, 0);
        ram.main[(em + 0x16) as usize] = 0;
        ram.main[(em + 0x34) as usize] = 0;
        w32(&mut ram, body, 0);
        let mut f = frame(&[player, body]);
        b.apply(&mut f, &ram);
        let Item::Models(p) = &f.entries[0].item else { panic!() };
        assert_eq!(p.draws.len(), 2);
        let Item::Models(h) = &f.entries[1].item else { panic!() };
        assert_eq!(h.draws.len(), 1, "new enemy in the slot drawn");
        // Area change forgets them.
        ram.main[AREA_NO as usize] = 7;
        let mut f = frame(&[player]);
        b.apply(&mut f, &ram);
        assert_eq!(b.kept(), 0);
        a_body_that_fades_out_of_view_is_kept();
        set_cap(0);
    }
}
