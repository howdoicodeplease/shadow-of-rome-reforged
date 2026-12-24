//! How the alarm spreads (F1 > Game > Story): a stealth guard of
//! Octavianus's missions learns that the player was seen from another
//! guard, not out of the air.
//!
//! The game keeps one level for the whole area: `suspicion_check` 0x1d37d0
//! takes the highest of all stealth guards (`mSuspicion`), and every
//! guard's AI reads that level as its parameter 124 (`Em_parameter_read`
//! 0x235860). At 3 it joins the hunt, so one guard's alarm reached all of
//! them in the next step, through walls and at any distance. The hook
//! answers with the guard's own level until word has reached him:
//!
//! - the guard who raises the alarm shouts, and those within earshot hear
//!   it: [`SHOUT_CLEAR`] with nothing in between, [`SHOUT_WALL`] through
//!   walls. Half a second later they join in;
//! - a guard who knows tells whoever he comes near ([`TELL`]).
//!
//! Some guards also call their own kind (`Emc_env_char_call` 0x291400),
//! which has no limit in the game; that carries no further
//! than a shout through a wall now, or a word from one who was told.
//!
//! Those who were told do not shout again, or one shout would still run
//! through the whole house. Whoever knows does so until the alarm is over
//! for everyone. A guard nobody told keeps his round; his own eyes and
//! ears work as ever. The area's level itself is left alone (music, the
//! alarm bar, doors and story events go by it).
//!
//! Off (the original) changes nothing: the game runs bit for bit as before.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use sor_sim::guest::Guest;

use crate::hooks::{Call, CallHook, HookCx};

const PARAMETER_READ: u32 = 0x0023_5860;
const CHAR_CALL: u32 = 0x0029_1400;
/// The parameter that is the area's level.
const AREA_LEVEL: u32 = 124;
/// `classEM_CTRLCODE::mpReleation_adr`: the guard's controller.
const CODE_CTRL: u32 = 0;
/// `classEM_CONTROLLER`: what it steers (1: a character, 0: a guard too
/// far away to have a model), and that object.
const CTRL_KIND: u32 = 0x63c;
const CTRL_OBJ: u32 = 0x640;
/// A character's stealth rules bit, own level and place.
const CTRL_ATTR: u32 = 0x714;
const SUSPICION: u32 = 0x75f;
const LIFE: u32 = 0x382;
const POS: u32 = 0x90;
/// The same of one without a model (`classEMNPC_UNIT`).
const UNIT_SUSPICION: u32 = 0xcc0;
const UNIT_POS: u32 = 0x50;
/// The game's lists of characters `suspicion_check` goes through.
const LISTS: [u32; 2] = [0x004e_69e8, 0x004e_69e4];
/// The level at which everybody hunts.
const ALARM: i32 = 3;
/// Where the eyes are: the joint of `EM_RES_INFO` +0x0a, of the matrices
/// at +0xe0.
const RES_TBL: u32 = 0x0043_2c40;
const RES_EYE: u32 = 0x0a;
const MTX: u32 = 0xe0;
/// `Obstruct_check(work, from, to, flags)`, as the game's sight test asks
/// it: nonzero when something is in between.
const OBSTRUCT: u32 = 0x0027_6c40;
const OBSTRUCT_SIGHT: u64 = 0x105;
/// The game's step counter.
const STEPS: u32 = 0x0055_2658;
const RAM_END: u32 = 0x0200_0000;

/// Game units, 100 a metre.
const SHOUT_CLEAR: f32 = 1200.0;
const SHOUT_WALL: f32 = 600.0;
const TELL: f32 = 500.0;
/// Another floor is this much higher or lower: heard as through a wall.
const FLOOR: f32 = 250.0;
/// Steps a shout can be heard for, and from hearing to joining in.
const SHOUT_LASTS: u32 = 45;
const REACTS: u32 = 30;

/// A guard who knows about the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Knows {
    guard: u32,
    /// The step he joins in (the one he was first seen alarmed at, for one
    /// who found out by himself).
    from: u32,
    /// By himself: he shouts.
    shouts: bool,
}

#[derive(Default)]
struct Shared {
    on: AtomicBool,
    knows: Mutex<Vec<Knows>>,
}

/// On or off, and who knows; F1 changes it at once.
#[derive(Clone, Default)]
pub struct Handle(Arc<Shared>);

impl Handle {
    pub fn set(&self, on: bool) {
        if self.0.on.swap(on, Ordering::Relaxed) != on {
            self.knows().clear();
        }
    }
    pub fn on(&self) -> bool {
        self.0.on.load(Ordering::Relaxed)
    }
    fn knows(&self) -> MutexGuard<'_, Vec<Knows>> {
        self.0.knows.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The one the game uses.
pub fn global() -> &'static Handle {
    static H: std::sync::OnceLock<Handle> = std::sync::OnceLock::new();
    H.get_or_init(Handle::default)
}

pub fn install(m: &mut crate::Machine, shared: Handle) {
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(AlarmHook { shared, trial: false }));
}

struct AlarmHook {
    shared: Handle,
    /// In a trial: who knows is read, never changed.
    trial: bool,
}

fn ok(a: u32) -> bool {
    a != 0 && a < RAM_END
}

fn pos(g: &mut dyn Guest, a: u32) -> [f32; 3] {
    std::array::from_fn(|i| f32::from_bits(g.read_u32(a + 4 * i as u32)))
}

/// Whether word gets across: `d` between them, `dy` up or down, `shout` or
/// only told, and `clear` whether nothing is in between (asked last).
fn reaches(d: f32, dy: f32, shout: bool, clear: impl FnOnce() -> bool) -> bool {
    let level = dy.abs() < FLOOR;
    if shout {
        d <= SHOUT_WALL || level && d <= SHOUT_CLEAR && clear()
    } else {
        level && d <= TELL && clear()
    }
}

/// The address of a character's eye position.
fn eye(g: &mut dyn Guest, em: u32) -> Option<u32> {
    let (grp, id) = (g.read_u8(em + 8) as u32, g.read_u8(em + 9) as u32);
    let t = Some(g.read_u32(RES_TBL + 4 * grp)).filter(|&a| ok(a))?;
    let info = Some(g.read_u32(t + 4 * id)).filter(|&a| ok(a))?;
    let joint = g.read_u8(info + RES_EYE) as u32;
    let m = Some(g.read_u32(em + MTX)).filter(|&a| ok(a))?;
    Some(m + joint * 0x40 + 0x30)
}

/// The stealth guards with a model who are alarmed themselves.
fn alarmed(g: &mut dyn Guest) -> Vec<u32> {
    let mut out = Vec::new();
    for head in LISTS {
        let mut p = g.read_u32(head);
        let mut n = 0;
        while ok(p) && n < 512 {
            n += 1;
            let em = g.read_u32(p + 4);
            p = g.read_u32(p);
            if ok(em)
                && g.read_u8(em) & 8 == 0
                && g.read_u32(em + CTRL_ATTR) & 0x80 != 0
                && g.read_u16(em + LIFE) as i16 > 0
                && g.read_u8(em + SUSPICION) as i8 as i32 >= ALARM
            {
                out.push(em);
            }
        }
    }
    out
}

impl CallHook for AlarmHook {
    fn name(&self) -> &str {
        "guard alarm"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![PARAMETER_READ, CHAR_CALL]
    }

    /// A trial must hear the same answer, or a guard would start running
    /// in the pictures between two steps.
    fn trial(&self) -> bool {
        true
    }
    fn trial_begin(&mut self) {
        self.trial = true;
    }
    fn trial_end(&mut self) {
        self.trial = false;
    }
    fn beside(&self) -> Option<Box<dyn CallHook>> {
        Some(Box::new(AlarmHook { shared: self.shared.clone(), trial: true }))
    }
    fn resting(&self) -> bool {
        !self.shared.on()
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr != CHAR_CALL || !self.shared.on() || call.float.is_empty() || !ok(call.int[0] as u32) {
            return;
        }
        let g = cx.guest();
        let ctrl = call.int[0] as u32;
        let guard = g.read_u32(ctrl + CTRL_OBJ);
        if !ok(guard) || g.read_u8(ctrl + CTRL_KIND) != 1 || g.read_u32(guard + CTRL_ATTR) & 0x80 == 0 {
            return;
        }
        let told = self.shared.knows().iter().any(|k| k.guard == guard && !k.shouts);
        let most = if told { TELL } else { SHOUT_WALL };
        // (0: everybody, wherever they are. That is what the game asks for.)
        let asked = f32::from_bits(call.float[0].to_bits());
        if asked <= 0.0 || asked > most {
            call.float[0] = sor_ps2::Ps2F32::from_bits(most.to_bits());
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr != PARAMETER_READ || call.int.get(3).map(|&v| v as u32) != Some(AREA_LEVEL) || !self.shared.on() {
            return;
        }
        let g = cx.guest();
        let (code, buff) = (call.int[0] as u32, call.int[1] as u32);
        // (The answer goes to the caller's stack, which is above main memory.)
        if !ok(code) || buff == 0 {
            return;
        }
        let ctrl = g.read_u32(code + CODE_CTRL);
        if !ok(ctrl) {
            return;
        }
        let guard = g.read_u32(ctrl + CTRL_OBJ);
        let model = g.read_u8(ctrl + CTRL_KIND) == 1;
        if !ok(guard) || model && g.read_u32(guard + CTRL_ATTR) & 0x80 == 0 {
            return;
        }
        let level = g.read_u64(buff) as i64 as i32;
        if level < ALARM {
            // Over, or never begun: everybody forgets.
            if !self.trial {
                self.shared.knows().clear();
            }
            return;
        }
        let own = g.read_u8(guard + if model { SUSPICION } else { UNIT_SUSPICION }) as i8 as i32;
        if own >= ALARM {
            return;
        }
        let now = g.read_u32(STEPS);
        let mut knows = self.shared.knows();
        if !self.trial {
            // (A loaded save: steps that have not been yet.)
            knows.retain(|k| now.wrapping_sub(k.from) < u32::MAX / 2 || k.from.wrapping_sub(now) <= REACTS);
            for em in alarmed(g) {
                if !knows.iter().any(|k| k.guard == em) {
                    knows.push(Knows { guard: em, from: now, shouts: true });
                }
            }
            if !knows.iter().any(|k| k.guard == guard) {
                let here = pos(g, guard + if model { POS } else { UNIT_POS });
                let told = knows.iter().any(|k| {
                    let since = now.wrapping_sub(k.from);
                    if since > u32::MAX / 2 {
                        return false; // Heard it himself this moment.
                    }
                    if g.read_u16(k.guard + LIFE) as i16 <= 0 || g.read_u32(k.guard + CTRL_ATTR) & 0x80 == 0 {
                        return false;
                    }
                    let there = pos(g, k.guard + POS);
                    let d = (0..3).map(|i| (here[i] - there[i]).powi(2)).sum::<f32>().sqrt();
                    let dy = here[1] - there[1];
                    let mut clear = || {
                        let (Some(a), Some(b)) = (eye(g, k.guard), if model { eye(g, guard) } else { None }) else { return false };
                        g.call(OBSTRUCT, &[k.guard as u64, a as u64, b as u64, OBSTRUCT_SIGHT], &[]).0 as u32 == 0
                    };
                    k.shouts && since <= SHOUT_LASTS && reaches(d, dy, true, &mut clear) || reaches(d, dy, false, &mut clear)
                });
                if told {
                    knows.push(Knows { guard, from: now.wrapping_add(REACTS), shouts: false });
                }
            }
        }
        let joins = knows.iter().any(|k| k.guard == guard && now.wrapping_sub(k.from) < u32::MAX / 2);
        if !joins {
            g.write_u64(buff, own as i64 as u64);
        }
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let knows = self.shared.knows();
        w.u32(knows.len() as u32);
        for k in knows.iter() {
            w.u32(k.guard);
            w.u32(k.from);
            w.u32(k.shouts as u32);
        }
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let mut new = Vec::new();
        for _ in 0..r.u32()? {
            new.push(Knows { guard: r.u32()?, from: r.u32()?, shouts: r.u32()? != 0 });
        }
        *self.shared.knows() = new;
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        Some(Box::new(self.shared.knows().clone()))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<Vec<Knows>>() {
            self.shared.knows().clone_from(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shout_carries_further_than_a_word() {
        let (open, wall) = (|| true, || false);
        assert!(reaches(1100.0, 0.0, true, open));
        assert!(!reaches(1100.0, 0.0, true, wall));
        assert!(reaches(550.0, 0.0, true, wall));
        assert!(!reaches(1300.0, 0.0, true, open));
        // The floor above hears it as through a wall.
        assert!(!reaches(1100.0, 400.0, true, open));
        assert!(reaches(400.0, 0.0, false, open));
        assert!(!reaches(400.0, 0.0, false, wall));
        assert!(!reaches(550.0, 0.0, false, open));
    }

    #[test]
    fn a_joining_player_and_a_rewind_get_who_knows() {
        let of = |h: &Handle| AlarmHook { shared: h.clone(), trial: false };
        let a = Handle::default();
        a.knows().push(Knows { guard: 0x1000, from: 7, shouts: true });
        a.knows().push(Knows { guard: 0x2000, from: 37, shouts: false });
        let kept = a.knows().clone();
        let mut w = sor_platform::Writer::new();
        assert!(of(&a).net_save(&mut w));
        let b = Handle::default();
        of(&b).net_load(&mut sor_platform::Reader::new(&w.buf)).unwrap();
        assert_eq!(*b.knows(), kept);
        let state = of(&a).rewind_save().unwrap();
        a.knows().clear();
        of(&a).rewind_load(&*state);
        assert_eq!(*a.knows(), kept);
    }
}
