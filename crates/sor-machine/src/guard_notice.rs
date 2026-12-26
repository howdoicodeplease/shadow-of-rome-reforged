//! Guards notice you gradually (F1 > Game > Story): a stealth guard of
//! Octavianus's missions who has the player in view takes about a second
//! to be sure, instead of raising the alarm in the same step.
//!
//! The game decides in one place: `Emc_env_sight_char_exact_search`
//! 0x290780, which a calm guard's AI calls once a step. It tests the view
//! over a few steps (eyes to six parts of the body) and then hands the AI
//! whom the guard has spotted; the AI answers with full alert at once. The
//! hook keeps a meter for each guard: it fills while the game's own test
//! finds the player, drains while it does not, and until it is full the AI
//! is told "nobody". What the guard sees, how far and through what stays
//! the game's own (or [`crate::guard_sight`]'s).
//!
//! Only guards that follow the stealth rules (`mCtrl_attr` +0x714 bit
//! 0x80), only while they are not alert yet, and only the player: a guard
//! already after the player, one called by another guard and one who is
//! bumped into behave as the game has it. Noise is untouched too, but a
//! guard who has just heard something makes up his mind faster.
//!
//! Only while Octavianus wears his own clothes. In a disguise the game has
//! a slower way of its own: a guard who sees him from afar grows
//! suspicious, and if he is gone two seconds later, turns to look round
//! and goes back. That starts with the very first look, so there nothing
//! is held back; hiding it would leave a guard in a doorway facing ahead
//! for ever, with no way past him.
//!
//! Off (the original) changes nothing: the game runs bit for bit as before.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::hooks::{Call, CallHook, HookCx};

const SIGHT_SEARCH: u32 = 0x0029_0780;
/// `classEM_CONTROLLER::mpObj`: the guard it steers.
const CTRL_OBJ: u32 = 0x640;
/// `classEMNPC_CORE::mCtrl_attr`, bit 0x80: a stealth-rules guard.
const CTRL_ATTR: u32 = 0x714;
/// How suspicious he is (0 calm, 1 heard something, 3 alarm).
const SUSPICION: u32 = 0x75f;
/// Set while he is alert.
const ALERT: u32 = 0x7d0;
const POS: u32 = 0x90;
/// `classPLAYER::mCondition`, and its bit for crouching.
const PL_CONDITION: u32 = 0x20;
const PL_CROUCHED: u64 = 0x80;
/// The player's routine number, and running's.
const PL_ROUTINE: u32 = 0x15;
const PL_RUNS: u8 = 0x17;
/// The game's step counter (`main_loop` adds one a step).
const STEPS: u32 = 0x0055_2658;
const RAM_END: u32 = 0x0200_0000;

/// A full meter.
const FULL: u32 = 60_000;
/// The game's test takes up to this many steps to answer again, so its
/// last "yes" holds this long.
const YES_HOLDS: u32 = 12;
/// Up to this many steps after a "yes" the meter stays where it is: one
/// missed test (half of the player behind a pillar) is no way out.
const YES_LINGERS: u32 = 24;
/// Steps from full back to empty once the player is out of sight.
const DRAIN: u32 = 150;
/// Not asked for this long (another area, a loaded save): forgotten.
const FORGET: u32 = 600;
/// Steps the marker stays, red, once he is sure.
const SURE_SHOWN: u32 = 60;

/// Steps until a guard is sure of what he sees, `d` game units (100 = 1 m)
/// away.
fn steps_to_sure(d: f32, runs: bool, crouched: bool, wary: bool) -> f32 {
    // (metres, seconds): half a second at arm's length, a second at 10 m.
    const AT: [(f32, f32); 3] = [(300.0, 0.5), (1000.0, 1.0), (2000.0, 1.6)];
    let d = if d.is_finite() { d } else { 0.0 };
    let mut s = if d <= AT[0].0 { AT[0].1 } else { AT[2].1 };
    for w in AT.windows(2) {
        if d > w[0].0 && d <= w[1].0 {
            s = w[0].1 + (w[1].1 - w[0].1) * (d - w[0].0) / (w[1].0 - w[0].0);
        }
    }
    if runs {
        s *= 0.6;
    } else if crouched {
        s *= 1.5;
    }
    if wary {
        s *= 0.7;
    }
    s * 60.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Meter {
    guard: u32,
    /// 0..=[`FULL`].
    fill: u32,
    /// The step of the last question, and of the test's last "yes".
    asked: u32,
    seen: Option<u32>,
    /// The step he became sure.
    sure: Option<u32>,
}

impl Meter {
    /// Step `now`: the time since the last question goes by. `per_step` is
    /// how much a step of looking at the player fills.
    fn pass(&mut self, now: u32, per_step: u32) {
        // (A pause or a scripted moment does not count as looking away.)
        let steps = now.wrapping_sub(self.asked).min(4);
        self.asked = now;
        match self.seen.map(|s| now.wrapping_sub(s)) {
            Some(0..=YES_HOLDS) => self.fill = (self.fill + per_step * steps).min(FULL),
            Some(0..=YES_LINGERS) => {}
            _ => self.fill = self.fill.saturating_sub(FULL / DRAIN * steps),
        }
    }
}

/// A guard to mark on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Notice {
    /// The guard's work.
    pub guard: u32,
    /// How far along he is, 0..1.
    pub fill: f32,
    /// He is sure: the alarm is on.
    pub sure: bool,
}

#[derive(Default)]
struct Shared {
    on: AtomicBool,
    meters: Mutex<Vec<Meter>>,
}

/// On or off, and the meters; F1 changes it at once.
#[derive(Clone, Default)]
pub struct Handle(Arc<Shared>);

impl Handle {
    pub fn set(&self, on: bool) {
        if self.0.on.swap(on, Ordering::Relaxed) != on {
            self.meters().clear();
        }
    }
    pub fn on(&self) -> bool {
        self.0.on.load(Ordering::Relaxed)
    }
    fn meters(&self) -> MutexGuard<'_, Vec<Meter>> {
        self.0.meters.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The guards noticing the player now, the furthest along first, from
    /// main RAM.
    pub fn notices(&self, ram: &[u8]) -> Vec<Notice> {
        if !self.on() {
            return Vec::new();
        }
        let byte = |a: u32| ram.get(a as usize).copied().unwrap_or(0);
        let now = (0..4).fold(0u32, |v, i| v | (byte(STEPS + i) as u32) << (8 * i));
        let mut out: Vec<Notice> = self
            .meters()
            .iter()
            .filter_map(|m| {
                let sure = m.sure.is_some_and(|s| now.wrapping_sub(s) <= SURE_SHOWN);
                let calm = byte(m.guard + ALERT) == 0 && byte(m.guard + SUSPICION) < 3;
                let fresh = now.wrapping_sub(m.asked) <= SURE_SHOWN;
                (byte(m.guard) != 0 && (sure || calm && fresh && m.fill > 0)).then(|| Notice {
                    guard: m.guard,
                    fill: if sure { 1.0 } else { m.fill as f32 / FULL as f32 },
                    sure,
                })
            })
            .collect();
        out.sort_by(|a, b| (b.sure, b.fill).partial_cmp(&(a.sure, a.fill)).unwrap_or(std::cmp::Ordering::Equal));
        out
    }
}

/// The one the game and the marker share.
pub fn global() -> &'static Handle {
    static H: std::sync::OnceLock<Handle> = std::sync::OnceLock::new();
    H.get_or_init(Handle::default)
}

pub fn install(m: &mut crate::Machine, shared: Handle) {
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(NoticeHook { shared, trial: false }));
}

struct NoticeHook {
    shared: Handle,
    /// In a trial: the meters are read, never moved.
    trial: bool,
}

impl CallHook for NoticeHook {
    fn name(&self) -> &str {
        "guards notice"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![SIGHT_SEARCH]
    }

    /// A trial must hear "nobody" too, or a guard would start his alarm in
    /// the pictures between two steps.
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
        Some(Box::new(NoticeHook { shared: self.shared.clone(), trial: true }))
    }
    fn resting(&self) -> bool {
        !self.shared.on()
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if !self.shared.on() || call.int.is_empty() {
            return;
        }
        let g = cx.guest();
        let ok = |a: u32| a != 0 && a < RAM_END;
        let ctrl = call.int[0] as u32;
        if !ok(ctrl) {
            return;
        }
        let guard = g.read_u32(ctrl + CTRL_OBJ);
        if !ok(guard) || g.read_u32(guard + CTRL_ATTR) & 0x80 == 0 {
            return;
        }
        let now = g.read_u32(STEPS);
        let found = call.ret.map_or(0, |r| r.0 as u32);
        let player = ok(found) && (0..4).any(|k| g.read_u32(crate::coop::PLAYER_SLOTS + 4 * k) == found);
        let who = if player { found } else { g.read_u32(crate::coop::PLAYER_SLOTS) };
        if crate::guard_sight::disguised(who, |a| g.read_u8(a)) {
            if !self.trial {
                self.shared.meters().retain(|m| m.guard != guard);
            }
            return;
        }
        let suspicion = g.read_u8(guard + SUSPICION);
        let after_him = g.read_u8(guard + ALERT) != 0 || suspicion >= 3;

        let mut meters = self.shared.meters();
        let at = meters.iter().position(|m| m.guard == guard);
        if self.trial {
            // The answer the next step would give, as far as it is known.
            if player && !after_him && !at.is_some_and(|i| meters[i].fill >= FULL) {
                call.ret = Some((0, call.ret.map_or(sor_ps2::Ps2F32::from_bits(0), |r| r.1)));
            }
            return;
        }
        if after_him {
            // The game's own from here; the next time starts from nothing.
            if let Some(i) = at {
                meters[i] = Meter { fill: 0, asked: now, seen: None, ..meters[i] };
            }
            return;
        }
        meters.retain(|m| m.guard == guard || now.wrapping_sub(m.asked) < FORGET);
        let new = Meter { guard, fill: 0, asked: now, seen: None, sure: None };
        let i = meters.iter().position(|m| m.guard == guard).unwrap_or_else(|| {
            meters.push(new);
            meters.len() - 1
        });
        let m = &mut meters[i];
        if now.wrapping_sub(m.asked) >= FORGET {
            *m = new;
        }
        let per_step = if ok(who) {
            let mut at = |w: u32, i: u32| f32::from_bits(g.read_u32(w + POS + 4 * i));
            let d = (0..3).map(|i| at(guard, i) - at(who, i)).map(|v| v * v).sum::<f32>().sqrt();
            let runs = g.read_u8(who + PL_ROUTINE) == PL_RUNS;
            let crouched = g.read_u64(who + PL_CONDITION) & PL_CROUCHED != 0;
            (FULL as f32 / steps_to_sure(d, runs, crouched, suspicion > 0)).ceil() as u32
        } else {
            0
        };
        m.pass(now, per_step);
        if player {
            m.seen = Some(now);
            if m.fill >= FULL {
                m.sure = Some(now);
            } else {
                call.ret = Some((0, call.ret.map_or(sor_ps2::Ps2F32::from_bits(0), |r| r.1)));
            }
        }
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let meters = self.shared.meters();
        w.u32(meters.len() as u32);
        for m in meters.iter() {
            for v in [m.guard, m.fill, m.asked, m.seen.is_some() as u32, m.seen.unwrap_or(0), m.sure.is_some() as u32, m.sure.unwrap_or(0)] {
                w.u32(v);
            }
        }
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let mut new = Vec::new();
        for _ in 0..r.u32()? {
            let mut v = [0u32; 7];
            for x in &mut v {
                *x = r.u32()?;
            }
            let opt = |has: u32, v: u32| (has != 0).then_some(v);
            new.push(Meter { guard: v[0], fill: v[1], asked: v[2], seen: opt(v[3], v[4]), sure: opt(v[5], v[6]) });
        }
        *self.shared.meters() = new;
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        Some(Box::new(self.shared.meters().clone()))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<Vec<Meter>>() {
            self.shared.meters().clone_from(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_and_running_is_faster_crouched_slower() {
        let t = |d, runs, crouched| steps_to_sure(d, runs, crouched, false);
        assert_eq!(t(1000.0, false, false), 60.0);
        assert!(t(200.0, false, false) < t(1000.0, false, false));
        assert!(t(1000.0, false, false) < t(1900.0, false, false));
        assert!(t(1000.0, true, false) < t(1000.0, false, false));
        assert!(t(1000.0, false, true) > t(1000.0, false, false));
        assert!(steps_to_sure(1000.0, false, false, true) < 60.0);
        // Never at once, whatever the numbers.
        assert!(steps_to_sure(f32::NAN, true, false, true) > 10.0);
    }

    #[test]
    fn it_fills_while_seen_and_drains_after() {
        let mut m = Meter { guard: 0x1000, fill: 0, asked: 100, seen: Some(100), sure: None };
        for now in 101..=160 {
            m.seen = Some(now / 8 * 8);
            m.pass(now, FULL / 60);
        }
        assert_eq!(m.fill, FULL);
        for now in 161..=160 + YES_LINGERS + DRAIN {
            m.pass(now, FULL / 60);
        }
        assert_eq!(m.fill, 0);
    }

    #[test]
    fn a_pause_neither_fills_nor_empties() {
        let mut m = Meter { guard: 0x1000, fill: FULL / 2, asked: 100, seen: Some(100), sure: None };
        m.pass(400, FULL / 60);
        assert!(m.fill > FULL / 2 - FULL / 30);
    }

    #[test]
    fn a_joining_player_and_a_rewind_get_the_meters() {
        let of = |h: &Handle| NoticeHook { shared: h.clone(), trial: false };
        let a = Handle::default();
        a.meters().push(Meter { guard: 0x1000, fill: 7, asked: 50, seen: Some(49), sure: None });
        a.meters().push(Meter { guard: 0x2000, fill: 0, asked: 51, seen: None, sure: Some(40) });
        let kept = a.meters().clone();
        let mut w = sor_platform::Writer::new();
        assert!(of(&a).net_save(&mut w));
        let b = Handle::default();
        of(&b).net_load(&mut sor_platform::Reader::new(&w.buf)).unwrap();
        assert_eq!(*b.meters(), kept);
        let state = of(&a).rewind_save().unwrap();
        a.meters().clear();
        of(&a).rewind_load(&*state);
        assert_eq!(*a.meters(), kept);
    }

    #[test]
    fn the_marker_goes_red_then_away() {
        let h = Handle::default();
        let mut ram = vec![0u8; STEPS as usize + 4];
        ram[0x1000] = 1;
        let step = |ram: &mut Vec<u8>, n: u32| ram[STEPS as usize..][..4].copy_from_slice(&n.to_le_bytes());
        h.set(true);
        h.meters().push(Meter { guard: 0x1000, fill: FULL / 2, asked: 50, seen: Some(50), sure: None });
        step(&mut ram, 50);
        assert_eq!(h.notices(&ram), [Notice { guard: 0x1000, fill: 0.5, sure: false }]);
        h.meters()[0].sure = Some(51);
        ram[0x1000 + ALERT as usize] = 1;
        step(&mut ram, 52);
        assert!(h.notices(&ram)[0].sure);
        step(&mut ram, 200);
        assert!(h.notices(&ram).is_empty());
        h.set(false);
        assert!(h.meters().is_empty());
    }
}
