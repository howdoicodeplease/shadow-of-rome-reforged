//! Parrying (F1 > Extras > Combat > "Parry"): raise your guard just as an
//! enemy's blow lands and the blow is knocked back, leaving the attacker
//! open.
//!
//! # What the game already has
//!
//! Shadow of Rome already knocks attackers back off some guards; it just
//! never lets the player choose when. Each frame
//! `classPLAYER::player_after_main` (0x14cea0) writes the player's guard
//! into its first hit work's `attack_attr` (`HIT_WORK` +0x70): the guard
//! level (bits 0x20/0x40/0x80 << 48, from `guard_attr_get` 0x1b7640) and
//! bit `0x8_0000_0000_0000`, "this guard does not knock blows back" (set
//! for every guard but a few shields). When a blow touches the player,
//! `classHIT_MAN::set_param` copies that into the attacker's hit work, and
//! the attacker's `emnpc_attack_result_check` (0x24a630) asks
//! `Attack_result_check` (0x1b37b0, table 0x437870: blow level 0-5 x guard
//! level 0-3 -> 0 clean block, 1 block with a shove, 2 goes through).
//! A clean block of a guard *without* the "no knock back" bit starts the
//! attacker's own knock-back damage (`damage_start` 7/6, the game's
//! `Com_damage_haziki`: sparks, clang, a stagger), unless the blow can
//! never be knocked back (attack bit `0x1000_0000_0000`).
//!
//! # What this does
//!
//! A guard press (the game's guard key, `mPad_on` +0x7ec bit 0x100_0000,
//! going down) opens a short window. While it is open and the player is
//! guarding, the hook, after `player_after_main`, makes that guard the
//! best one (level 3) and clears the "no knock back" bit: blows of levels
//! 0-2 are blocked clean and knocked back by the game's own code, levels
//! 3-4 (heavy blows, which break an ordinary guard) are knocked back too
//! (`Attack_result_check`'s "block with a shove" answered as a clean
//! block while that attacker's check runs), level 5 (unblockable) still
//! goes through. A parried blow also costs the
//! weapon or shield no durability (restored around
//! `Pl_damage_result_check` 0x15a460).
//!
//! Holding the guard is the original guard. Pressing again too soon after
//! a window that missed opens no new window (no mashing).
//!
//! With the option Off nothing is written: the game runs exactly as on
//! the PS2.
//!
//! # For other input (VR shield swing)
//!
//! [`Handle::press`] opens a window as if the guard key had just gone
//! down, for input that is not a button (a VR motion swing). The game's
//! guard must still be up (the guard key held, or mapped to the raised
//! shield) for the window to do anything.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::hooks::{Call, CallHook, HookCx};

/// `classPLAYER::player_after_main(this)`: writes the guard into the hit
/// work each frame.
pub const PL_AFTER: u32 = 0x0014_cea0;
/// `Pl_damage_result_check(pPl)`: blocks (guard reaction, weapon wear) or
/// takes the hits of this frame.
pub const PL_DAMAGE_RESULT: u32 = 0x0015_a460;
/// `classEMNPC_CORE::emnpc_attack_result_check(pEm)`: the attacker's side
/// of a blow that touched something (blocked, knocked back, landed).
pub const EM_ATTACK_RESULT: u32 = 0x0024_a630;
/// `Attack_result_check(attack_attr, guard_attr, flag)`: 0 clean block,
/// 1 block with a shove, 2 goes through.
pub const ATTACK_RESULT_CHECK: u32 = 0x001b_37b0;

// classPLAYER / classCHARACTER
const RNO: u32 = 0x14;
const HIT: u32 = 0x430;
const WEAPON_RH: u32 = 0x51c;
const WEAPON_LH: u32 = 0x520;
const PAD_ON: u32 = 0x7ec;
const PAD_GUARD: u32 = 0x0100_0000;
const LIFE: u32 = 0x382;
/// classCHARACTER::mGuard_flag (0 = not guarding).
const GUARD_FLAG: u32 = 0x4c9;
/// classWEAPON::mLife.
const WEP_LIFE: u32 = 0x382;
/// classPLAYER::mAttribute: 0xc0 = cut-scene / scripted player.
const ATTRIBUTE: u32 = 0x448;

// classEMNPC_CORE
const EM_HIT: u32 = 0x430;
const EM_ATTACK_WORK_NO: u32 = 0x63d;
/// classWEAPON::mHit.
const WEP_HIT: u32 = 0x4b0;

// HIT_WORK
const HW_SIZE: u32 = 192;
/// `pDamage_work`: what this hit work touched (the defender).
const HW_TOUCHED: u32 = 0x88;
const HW_ATTACK_ATTR: u32 = 0x70;
const HW_DAMAGE_ATTR: u32 = 0x78;
/// Guard level bits (1, 2, 3).
const GUARD_LEVELS: u64 = 0x00e0_0000_0000_0000;
const GUARD_BEST: u64 = 0x0080_0000_0000_0000;
/// "This guard does not knock blows back."
const NO_KNOCK_BACK: u64 = 0x0008_0000_0000_0000;
/// Set in `damage_attr` when something hit this frame.
const HIT_THIS_FRAME: u64 = 0x8000_0000_0000_0000;
/// Guard reaction routine (mRno1).
const RNO1_GUARD: u8 = 0x30;

/// How strict the timing is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Timing {
    Off = 0,
    /// 12 game frames (0.2 s).
    Generous = 1,
    /// 8 frames (0.13 s).
    Normal = 2,
    /// 5 frames (0.08 s).
    Strict = 3,
}

impl Timing {
    pub fn from_u32(v: u32) -> Timing {
        match v {
            1 => Timing::Generous,
            2 => Timing::Normal,
            3 => Timing::Strict,
            _ => Timing::Off,
        }
    }
    /// Window length in game frames (60 a second).
    pub fn frames(self) -> u32 {
        match self {
            Timing::Off => 0,
            Timing::Generous => 12,
            Timing::Normal => 8,
            Timing::Strict => 5,
        }
    }
}

/// Frames after a missed window before a new press opens another.
pub const COOLDOWN: u32 = 20;

/// Frames a parry still counts for the attacker's own check.
const LINGER: u32 = 3;

#[derive(Debug, Default)]
struct Shared {
    /// This PC's own setting.
    timing: AtomicU32,
    /// Online: the host's setting as this frame's input carries it, + 1
    /// (0: no session, the own setting counts).
    session: AtomicU32,
    /// Gladiator's Trial, Parry Master: this timing instead, + 1 (0: not).
    /// Part of the game's state (rewind, joining players).
    forced: AtomicU32,
    /// External presses waiting (bit per player slot 0..3).
    presses: AtomicU32,
    /// Blows parried since start.
    parried: AtomicU32,
    /// Windows opened since start.
    windows: AtomicU32,
    log: Mutex<Vec<String>>,
    log_on: AtomicU32,
}

/// The host's handle: setting, external presses, counters.
#[derive(Clone, Default)]
pub struct Handle(Arc<Shared>);

impl Handle {
    pub fn set(&self, t: Timing) {
        self.0.timing.store(t as u32, Ordering::Relaxed);
    }
    /// The timing in force: Parry Master's, else the online host's, else
    /// this PC's setting.
    pub fn timing(&self) -> Timing {
        match (self.0.forced.load(Ordering::Relaxed), self.0.session.load(Ordering::Relaxed)) {
            (0, 0) => self.setting(),
            (0, s) => Timing::from_u32(s - 1),
            (f, _) => Timing::from_u32(f - 1),
        }
    }
    /// This PC's own setting (what the online host sends).
    pub fn setting(&self) -> Timing {
        Timing::from_u32(self.0.timing.load(Ordering::Relaxed))
    }
    /// Online: the host's setting for the coming frame, the same on every
    /// PC (`None`: no session).
    pub fn set_session(&self, t: Option<Timing>) {
        self.0.session.store(t.map_or(0, |t| t as u32 + 1), Ordering::Relaxed);
    }
    /// What [`Handle::set_session`] set last.
    pub fn session(&self) -> Option<Timing> {
        self.0.session.load(Ordering::Relaxed).checked_sub(1).map(Timing::from_u32)
    }
    /// Parry Master (`None`: back to the setting).
    pub fn force(&self, t: Option<Timing>) {
        self.0.forced.store(t.map_or(0, |t| t as u32 + 1), Ordering::Relaxed);
    }
    /// Opens a parry window for player `slot` (0 = player 1) as if the
    /// guard key had just gone down (VR motion input).
    pub fn press(&self, slot: u8) {
        self.0.presses.fetch_or(1 << (slot & 3), Ordering::Relaxed);
    }
    /// Blows parried so far (the host watches it for feedback).
    pub fn parried(&self) -> u32 {
        self.0.parried.load(Ordering::Relaxed)
    }
    pub fn windows(&self) -> u32 {
        self.0.windows.load(Ordering::Relaxed)
    }
    /// Keeps a line per window / parry (tests).
    pub fn set_log(&self, on: bool) {
        self.0.log_on.store(on as u32, Ordering::Relaxed);
    }
    pub fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.log.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// The game's handle (the settings menu sets it, VR input presses it).
pub fn global() -> &'static Handle {
    static H: std::sync::OnceLock<Handle> = std::sync::OnceLock::new();
    H.get_or_init(Handle::default)
}

/// `SOR_PARRY_DEBUG=1`: logs every attacker check (tests).
fn debug_on() -> bool {
    static D: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *D.get_or_init(|| std::env::var_os("SOR_PARRY_DEBUG").is_some())
}

/// One player's window.
#[derive(Debug, Default, Clone, Copy)]
struct Player {
    /// Guard key held last frame.
    held: bool,
    /// Frames left in the open window (0 = shut).
    open: u32,
    /// Frames left before a new press counts.
    cooldown: u32,
    /// This window parried something.
    hit: bool,
    /// Frames the attacker side still sees this player as parrying after
    /// a parry (the attacker checks its blow a frame after it lands).
    linger: u32,
    /// Frames seen (for the log).
    tick: u64,
}

struct ParryHook {
    sh: Handle,
    players: HashMap<u32, Player>,
    /// Weapon lives saved before `Pl_damage_result_check` (player, rh, lh,
    /// rno before).
    saved: Vec<(u32, [(u32, i16); 2], u32)>,
    /// Players guarding inside an open window this frame.
    parrying: Vec<u32>,
    /// An attacker's result check runs against a parrying player.
    em_parry: u32,
    /// Heavy blows turned into knock-backs.
    pub heavy: u32,
    /// The player whose blocks run now (`Pl_damage_result_check`), when
    /// inside a window: heavy blows are blocked clean, without the shove.
    pl_parry: u32,
}

/// Installs the hook (it does nothing while the setting is Off).
pub fn install(m: &mut crate::Machine, sh: Handle) {
    let set = m
        .hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(ParryHook { sh, players: HashMap::new(), saved: Vec::new(), parrying: Vec::new(), em_parry: 0, heavy: 0, pl_parry: 0 }));
}

/// The guard attr a parry window turns `attr` into (unchanged when it
/// holds no guard).
pub fn parry_attr(attr: u64) -> u64 {
    if attr & GUARD_LEVELS == 0 {
        return attr;
    }
    (attr & !(GUARD_LEVELS | NO_KNOCK_BACK)) | GUARD_BEST
}

impl ParryHook {
    fn log(&self, s: String) {
        if self.sh.0.log_on.load(Ordering::Relaxed) != 0 {
            self.sh.0.log.lock().unwrap_or_else(|e| e.into_inner()).push(s);
        }
    }

    /// The player's slot (0..3) in `classWORK_MAN::mpPlayer_work`.
    fn slot(g: &mut dyn sor_sim::guest::Guest, pl: u32) -> Option<u8> {
        (0..4u32).find(|i| g.read_u32(crate::coop::PLAYER_SLOTS + 4 * i) == pl).map(|i| i as u8)
    }

    fn after_main(&mut self, cx: &mut HookCx<'_>, pl: u32, frames: u32) {
        let g = cx.guest();
        let Some(slot) = Self::slot(g, pl) else { return };
        let held = g.read_u32(pl + PAD_ON) & PAD_GUARD != 0;
        let ext = self.sh.0.presses.fetch_and(!(1 << slot), Ordering::Relaxed) & (1 << slot) != 0;
        let scripted = g.read_u64(pl + ATTRIBUTE) & 0xc0 != 0;
        let mut p = self.players.get(&pl).copied().unwrap_or_default();
        p.tick += 1;
        let pressed = (held && !p.held) || ext;
        p.held = held;
        if p.open > 0 {
            p.open -= 1;
            if p.open == 0 && !p.hit {
                p.cooldown = COOLDOWN;
            }
        } else if p.cooldown > 0 {
            p.cooldown -= 1;
        }
        if pressed && p.open == 0 && p.cooldown == 0 && !scripted {
            p.open = frames;
            p.hit = false;
            self.sh.0.windows.fetch_add(1, Ordering::Relaxed);
            self.log(format!("t{} p{} window {}", p.tick, slot + 1, frames));
        }
        self.parrying.retain(|&x| x != pl);
        let guarding = g.read_i8(pl + GUARD_FLAG) != 0;
        if p.linger > 0 {
            p.linger -= 1;
            self.parrying.push(pl);
        } else if p.open > 0 && guarding {
            self.parrying.push(pl);
        }
        if p.open > 0 && guarding {
            let base = g.read_u32(pl + HIT + 4);
            if base != 0 {
                let a = g.read_u64(base + HW_ATTACK_ATTR);
                let n = parry_attr(a);
                if n != a {
                    g.write_u64(base + HW_ATTACK_ATTR, n);
                }
            }
        }
        self.players.insert(pl, p);
    }

    fn damage_before(&mut self, cx: &mut HookCx<'_>, pl: u32) {
        let Some(p) = self.players.get(&pl) else { return };
        if p.open == 0 {
            return;
        }
        let g = cx.guest();
        let mut lives = [(0u32, 0i16); 2];
        for (i, off) in [WEAPON_RH, WEAPON_LH].into_iter().enumerate() {
            let w = g.read_u32(pl + off);
            if w != 0 {
                lives[i] = (w, g.read_i16(w + WEP_LIFE));
            }
        }
        let rno = g.read_u32(pl + RNO);
        self.saved.push((pl, lives, rno));
    }

    fn damage_after(&mut self, cx: &mut HookCx<'_>, pl: u32) {
        let Some(i) = self.saved.iter().rposition(|s| s.0 == pl) else { return };
        let (_, lives, rno_before) = self.saved.remove(i);
        let g = cx.guest();
        let rno = g.read_u32(pl + RNO);
        let base = g.read_u32(pl + HIT + 4);
        let hit = base != 0 && g.read_u64(base + HW_DAMAGE_ATTR) & HIT_THIS_FRAME != 0;
        let guard_now = (rno >> 8) as u8 == RNO1_GUARD && (rno >> 16) as u8 == 0;
        if !(hit && guard_now && rno != rno_before) || g.read_i16(pl + LIFE) < 0 {
            return;
        }
        // Blocked inside the window: a parry. The weapon/shield takes no wear.
        for (w, life) in lives {
            if w != 0 && g.read_i16(w + WEP_LIFE) < life && life >= 0 {
                g.write_u16(w + WEP_LIFE, life as u16);
            }
        }
        let tick = self.players.get(&pl).map_or(0, |p| p.tick);
        if let Some(p) = self.players.get_mut(&pl) {
            p.hit = true;
            p.linger = LINGER;
        }
        if !self.parrying.contains(&pl) {
            self.parrying.push(pl);
        }
        self.sh.0.parried.fetch_add(1, Ordering::Relaxed);
        self.log(format!("t{} parry by {pl:x} (rno {:08x}, reaction {:x})", tick, rno, rno >> 24));
    }
}

impl ParryHook {
    /// Whether one of the attacker's current hit works touched a parrying
    /// player.
    fn em_touched_parry(&self, cx: &mut HookCx<'_>, em: u32) -> Option<u32> {
        if self.parrying.is_empty() || em == 0 {
            return None;
        }
        let g = cx.guest();
        let no = g.read_u8(em + EM_ATTACK_WORK_NO) as u32;
        let mut hits = vec![em + EM_HIT];
        for off in [WEAPON_RH, WEAPON_LH] {
            let w = g.read_u32(em + off);
            if w != 0 {
                hits.push(w + WEP_HIT);
            }
        }
        for h in hits {
            let num = g.read_i32(h);
            let base = g.read_u32(h + 4);
            if base == 0 || no as i32 >= num {
                continue;
            }
            let hw = base + no * HW_SIZE;
            if g.read_u8(hw) == 0 {
                continue;
            }
            let t = g.read_u32(hw + HW_TOUCHED);
            if self.parrying.contains(&t) {
                return Some(t);
            }
        }
        None
    }
}

impl CallHook for ParryHook {
    fn name(&self) -> &str {
        "parry"
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let mut v: Vec<_> = self.players.iter().collect();
        v.sort_unstable_by_key(|x| *x.0);
        w.len(v.len());
        for (a, p) in v {
            w.u32(*a);
            w.bool(p.held);
            w.u32(p.open);
            w.u32(p.cooldown);
            w.bool(p.hit);
            w.u32(p.linger);
            w.u64(p.tick);
        }
        w.len(self.parrying.len());
        for a in &self.parrying {
            w.u32(*a);
        }
        w.u32(self.em_parry);
        w.u32(self.heavy);
        w.u32(self.pl_parry);
        w.u32(self.sh.0.parried.load(Ordering::Relaxed));
        w.u32(self.sh.0.windows.load(Ordering::Relaxed));
        w.u32(self.sh.0.forced.load(Ordering::Relaxed));
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let n = r.len(1024)?;
        let mut players = HashMap::with_capacity(n);
        for _ in 0..n {
            let a = r.u32()?;
            let p = Player { held: r.bool()?, open: r.u32()?, cooldown: r.u32()?, hit: r.bool()?, linger: r.u32()?, tick: r.u64()? };
            players.insert(a, p);
        }
        let n = r.len(1024)?;
        let mut parrying = Vec::with_capacity(n);
        for _ in 0..n {
            parrying.push(r.u32()?);
        }
        let (em, heavy, pl, parried, windows, forced) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
        self.sh.0.forced.store(forced, Ordering::Relaxed);
        self.players = players;
        self.parrying = parrying;
        self.em_parry = em;
        self.heavy = heavy;
        self.pl_parry = pl;
        self.sh.0.parried.store(parried, Ordering::Relaxed);
        self.sh.0.windows.store(windows, Ordering::Relaxed);
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        let counts = (self.sh.0.parried.load(Ordering::Relaxed), self.sh.0.windows.load(Ordering::Relaxed));
        let forced = self.sh.0.forced.load(Ordering::Relaxed);
        Some(Box::new((self.players.clone(), self.parrying.clone(), self.em_parry, self.heavy, self.pl_parry, counts, forced)))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        type S = (HashMap<u32, Player>, Vec<u32>, u32, u32, u32, (u32, u32), u32);
        if let Some((players, parrying, em, heavy, pl, counts, forced)) = state.downcast_ref::<S>() {
            self.players = players.clone();
            self.parrying = parrying.clone();
            self.em_parry = *em;
            self.heavy = *heavy;
            self.pl_parry = *pl;
            self.sh.0.parried.store(counts.0, Ordering::Relaxed);
            self.sh.0.windows.store(counts.1, Ordering::Relaxed);
            self.sh.0.forced.store(*forced, Ordering::Relaxed);
        }
    }

    fn addrs(&self) -> Vec<u32> {
        vec![PL_AFTER, PL_DAMAGE_RESULT, EM_ATTACK_RESULT, ATTACK_RESULT_CHECK]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if self.sh.timing().frames() == 0 {
            return;
        }
        let a0 = call.int.first().copied().unwrap_or(0) as u32;
        match call.addr {
            PL_DAMAGE_RESULT => {
                self.pl_parry = if self.parrying.contains(&a0) { a0 } else { 0 };
                self.damage_before(cx, a0)
            }
            EM_ATTACK_RESULT => {
                self.em_parry = self.em_touched_parry(cx, a0).unwrap_or(0);
                if debug_on() {
                    let g = cx.guest();
                    let no = g.read_u8(a0 + EM_ATTACK_WORK_NO) as u32;
                    let mut d = format!("em {a0:x} no {no} res {:02x}", g.read_u8(a0 + 0x71d));
                    for h in [a0 + EM_HIT, g.read_u32(a0 + WEAPON_RH) + WEP_HIT, g.read_u32(a0 + WEAPON_LH) + WEP_HIT] {
                        if h == WEP_HIT { continue; }
                        let num = g.read_i32(h);
                        let base = g.read_u32(h + 4);
                        for k in 0..num.clamp(0, 8) as u32 {
                            let hw = base + k * HW_SIZE;
                            d += &format!(" [{h:x}#{k} be{} t{:x} da{:016x}]", g.read_u8(hw), g.read_u32(hw + HW_TOUCHED), g.read_u64(hw + HW_DAMAGE_ATTR));
                        }
                    }
                    self.log(d);
                }
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let frames = self.sh.timing().frames();
        let pl = call.int.first().copied().unwrap_or(0) as u32;
        if frames == 0 {
            if !self.players.is_empty() {
                self.players.clear();
                self.saved.clear();
                self.parrying.clear();
            }
            self.em_parry = 0;
            self.pl_parry = 0;
            self.sh.0.presses.store(0, Ordering::Relaxed);
            return;
        }
        match call.addr {
            PL_AFTER => self.after_main(cx, pl, frames),
            PL_DAMAGE_RESULT => {
                self.pl_parry = 0;
                self.damage_after(cx, pl)
            }
            EM_ATTACK_RESULT => {
                if self.em_parry != 0 {
                    let rno = cx.guest().read_u32(pl + RNO);
                    self.log(format!("attacker {pl:x} checked against parry, rno now {rno:08x}"));
                }
                self.em_parry = 0;
            }
            ATTACK_RESULT_CHECK if self.pl_parry != 0 => {
                if let Some((v, f)) = call.ret {
                    if v as i32 == 1 {
                        call.ret = Some((0, f));
                    }
                }
            }
            ATTACK_RESULT_CHECK if self.em_parry != 0 => {
                // A heavy blow on a parrying guard: knocked back like a
                // light one (unblockable blows, 2, stay as they are).
                if let Some((v, f)) = call.ret {
                    if v as i32 == 1 {
                        call.ret = Some((0, f));
                        self.heavy += 1;
                        self.log(format!("heavy blow on {:x} knocked back", self.em_parry));
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attr() {
        // Sword guard that does not knock back -> best, knocks back.
        let a = 0x0c00_0000_0000_0000 | 0x0040_0000_0000_0000 | NO_KNOCK_BACK;
        assert_eq!(parry_attr(a), 0x0c00_0000_0000_0000 | GUARD_BEST);
        // No guard: untouched.
        assert_eq!(parry_attr(0x0c00_0000_0000_0000), 0x0c00_0000_0000_0000);
        assert_eq!(Timing::from_u32(9), Timing::Off);
        assert_eq!(Timing::Normal.frames(), 8);
    }
}
