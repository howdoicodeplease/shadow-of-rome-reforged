//! Boss Rush: every boss fight of the story in a row, against the clock,
//! for one player.
//!
//! A fight is an area, a door and a scene ([`BOSSES`]): the scene is the
//! fight itself, so the story's cutscene before it is not played. Once a
//! frame the game asks `classGAME_TASK::game_clear_check` whether the
//! level is over; while a rush is on this hook answers first:
//!
//! - the area's script ends the fight (scene cleared, door jump, script
//!   end), or every boss has been down for [`BOSS_DOWN_GAP`] frames: won.
//!   After [`WON_GAP`] frames the run moves on to the next boss with full
//!   life and fresh gear, as a door jump of the game's own;
//! - the player dies or the fight is failed or restarted: the same boss
//!   again, the clock still running;
//! - quit from the pause menu or the soft reset: left to the game.
//!
//! The clock counts frames the fight is played (60 a second): not loads
//! and not the pause menu.
//! - Off: nothing is touched.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::enemies::{EM_LIST, NPC_LIST};
use crate::hooks::{Call, CallHook, HookCx};
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

/// `classGAME_TASK::game_clear_check`: once a frame in play.
const GAME_CLEAR_CHECK: u32 = 0x0014_0c10;
/// `classWORK_MAN::player_move`: once a frame while playing (not paused).
const PLAYER_MOVE: u32 = 0x0016_e870;
/// `classAREA::area_init`: a new area (or the same one again).
const AREA_INIT: u32 = 0x001e_7250;
/// `Pl_wep_set(player, part, weapon id)`: gear for the next area.
const PL_WEP_SET: u32 = 0x001e_6230;

/// `classCHARACTER::Com_damage_life_set(this, damage)`.
const COM_DAMAGE_LIFE_SET: u32 = 0x001b_8bc0;

const GLOBAL: u32 = 0x004b_e200;
const AREA: u32 = 0x004e_a0d0;
const PLAYER: u32 = 0x004e_6e60;
/// Why the level ends, one bit per reason (`game_clear_check` reads them).
pub(crate) const LEAVE: u32 = 0x004e_a16c;
/// Leave for a reason given by [`REASON`].
pub(crate) const LEAVE_REASON: u32 = 0x800;
/// A door jump.
const LEAVE_DOOR: u32 = 0x100_0000;
/// Scene cleared, and the scripts' other ways out.
const LEAVE_CLEAR: u32 = 0x8000 | 0x1000 | 0x80 | 0x20;
/// `Global` +0xf8: what a [`LEAVE_REASON`] means.
pub(crate) const REASON: u32 = GLOBAL + 0xf8;
/// Reasons that mean the player fell or the fight was failed.
pub(crate) const FAILED: [u8; 2] = [2, 13];
/// Player data carried between areas: life, life max, vital, vital max
/// (i16 each), then the 13 gear slots.
const CARRY_LIFE: u32 = 0x004b_e348;
const CARRY_GEAR: u32 = 0x004b_e354;
const LIFE: u32 = 0x382;
const EM_ID: u32 = 0x2;
const EM_GONE: u8 = 8;

/// Frames every boss must be down before the fight counts as won without
/// the area's script saying so.
pub const BOSS_DOWN_GAP: u32 = 240;
/// Frames between a win and the move to the next boss.
pub const WON_GAP: u32 = 150;
/// Frames the end card stays before the title comes back by itself.
pub const DONE_GAP: u32 = 30 * 60;

/// One fight of the rush.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Boss {
    pub name: &'static str,
    pub area: u16,
    pub door: u8,
    pub scene: u8,
    /// `Global.Area_type` (1: chariot race).
    pub area_type: u8,
    /// Character ids of the bosses; all of them must fall.
    pub ids: &'static [u8],
    /// Weapon in the right and left hand, `NONE` = empty (`None`: the area hands out its
    /// own, or takes everything away as the story does).
    pub gear: Option<[u8; 2]>,
}

// Weapon ids (an area only shows those its own packs hold).
const GLADIUS: u8 = 0;
const HALBERD: u8 = 3;
const DAGGER: u8 = 6;
const SPEAR: u8 = 10;
const PARMA: u8 = 32;
const GUARDIAN_SHIELD: u8 = 36;
const NONE: u8 = 0xff;

const fn boss(name: &'static str, area: u16, scene: u8, ids: &'static [u8], gear: [u8; 2]) -> Boss {
    Boss { name, area, door: 0, scene, area_type: 0, ids, gear: Some(gear) }
}

/// The fights, in story order.
pub const BOSSES: [Boss; 12] = [
    boss("Barca", 0x056, 2, &[0x20], [GLADIUS, NONE]),
    boss("Barca Returns", 0x077, 1, &[0x20], [GLADIUS, PARMA]),
    boss("Arcanas", 0x107, 2, &[0x2e], [GLADIUS, PARMA]),
    Boss { area_type: 1, gear: None, ..boss("Narclastese", 0x036, 1, &[0x2f], [NONE; 2]) },
    Boss { gear: None, ..boss("Claudia", 0x010, 23, &[0x35], [NONE; 2]) },
    boss("Askari", 0x117, 1, &[0x30, 0x42], [HALBERD, NONE]),
    boss("Decius", 0x08b, 1, &[0x22], [SPEAR, PARMA]),
    Boss { gear: None, ..boss("Decius Unbound", 0x08b, 3, &[0x22], [NONE; 2]) },
    Boss { gear: None, ..boss("Antonius", 0x08c, 0, &[0xfa], [NONE; 2]) },
    boss("Zedo and Gedo", 0x0c1, 1, &[0x31, 0x32], [SPEAR, GUARDIAN_SHIELD]),
    boss("Sextus", 0x0cf, 0, &[0xf2], [SPEAR, GUARDIAN_SHIELD]),
    boss("Antonius Returns", 0x0c9, 1, &[0x23], [DAGGER, GUARDIAN_SHIELD]),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Off,
    /// On the way to the boss (loading).
    Moving,
    /// In the boss's area.
    Fight,
    /// The boss is down: a breather before the next one.
    Won,
    /// Every boss is down: the end card.
    Done,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rush {
    pub phase: Phase,
    /// Boss being fought ([`BOSSES`] index).
    pub at: usize,
    /// The clock, in frames.
    pub clock: u32,
    /// The clock when this boss was first reached.
    since: u32,
    /// Frames each beaten boss took, tries included.
    pub splits: Vec<u32>,
    /// Tries lost.
    pub falls: u32,
    /// Frames in this phase (Won, Done) or with every boss down (Fight).
    timer: u32,
    /// The boss has been seen standing in this try.
    seen: bool,
    /// The move to `at` has not been asked for yet.
    ask: bool,
    /// Done: the player wants the title now.
    pub leave: bool,
    pub log: Vec<String>,
    /// Headless tests: the bosses take a deadly blow every this many
    /// frames of a fight.
    pub test_slay: Option<u32>,
    /// Headless tests: the player falls this many frames into the first
    /// try at each boss.
    pub test_die: Option<u32>,
}

impl Rush {
    /// Starts a run at boss `at`. `ask`: jump there from the area being
    /// played; else the new game being started goes there itself.
    pub fn start(&mut self, at: usize, ask: bool) {
        *self = Rush { phase: Phase::Moving, at: at.min(BOSSES.len() - 1), ask, test_slay: self.test_slay, test_die: self.test_die, ..Default::default() };
    }

    pub fn stop(&mut self) {
        *self = Rush::default();
    }

    /// Frames spent on the current boss.
    pub fn split(&self) -> u32 {
        self.clock - self.since
    }

    fn won(&mut self, how: &str) {
        let t = self.split();
        self.splits.push(t);
        self.since = self.clock;
        self.timer = 0;
        self.log.push(format!("RUSH {} beaten in {t} frames ({how})", BOSSES[self.at].name));
        self.phase = if self.at + 1 == BOSSES.len() { Phase::Done } else { Phase::Won };
    }

    fn lost(&mut self, why: u8) {
        self.falls += 1;
        self.log.push(format!("RUSH {} lost (reason {why})", BOSSES[self.at].name));
        self.go();
    }

    fn go(&mut self) {
        self.phase = Phase::Moving;
        self.ask = true;
        self.timer = 0;
        self.seen = false;
    }
}

/// `1:23.45` (or `1:02:03.45`) for a number of frames.
pub fn clock_text(frames: u32) -> String {
    let (s, c) = (frames / 60, frames % 60 * 100 / 60);
    match s / 3600 {
        0 => format!("{}:{:02}.{c:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}.{c:02}", s / 60 % 60, s % 60),
    }
}

pub type Handle = Arc<Mutex<Rush>>;

pub fn lock(h: &Handle) -> MutexGuard<'_, Rush> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

/// Bosses of `b` on the field: (there, standing).
fn field(g: &mut dyn Guest, b: &Boss) -> (usize, usize) {
    let (mut there, mut up) = (0, 0);
    for head in [EM_LIST, NPC_LIST] {
        let mut p = g.read_u32(head);
        let mut guard = 0;
        while p != 0 && guard < 512 {
            let w = g.read_u32(p + 4);
            if w != 0 && b.ids.contains(&g.read_u8(w + EM_ID)) {
                there += 1;
                if g.read_u8(w) & EM_GONE == 0 && g.read_i16(w + LIFE) > 0 {
                    up += 1;
                }
            }
            p = g.read_u32(p);
            guard += 1;
        }
    }
    (there, up)
}

/// Headless tests: a deadly blow to every standing boss, as a hit's damage
/// is taken.
fn slay(g: &mut dyn Guest, b: &Boss) {
    for w in crate::trial::standing_enemies(g) {
        if b.ids.contains(&g.read_u8(w + EM_ID)) {
            g.call(COM_DAMAGE_LIFE_SET, &[w as u64, 30000], &[]);
        }
    }
}

/// The game's own door jump to `b`, as `classAREA::area_main` makes it.
fn jump(g: &mut dyn Guest, b: &Boss) {
    g.write_u8(AREA + 0x65, 0);
    g.write_u8(AREA + 0x35, 1);
    g.write_u8(AREA + 0x36, 0);
    g.write_u8(AREA + 0x37, 0);
    g.write_u16(GLOBAL + 0xea, b.area);
    g.write_u8(GLOBAL + 0xf5, b.door);
    g.write_u16(GLOBAL + 0xe4, b.scene as u16);
    g.write_u8(GLOBAL + 0xfa, 1);
    g.write_u8(GLOBAL + 0xfd, b.area_type);
    let v = g.read_u32(LEAVE);
    g.write_u32(LEAVE, v & !(LEAVE_REASON | LEAVE_CLEAR) | LEAVE_DOOR);
}

struct RushHook {
    st: Handle,
}

impl RushHook {
    /// Before `game_clear_check`; true: nothing is over this frame.
    fn check(&mut self, g: &mut dyn Guest) -> bool {
        let mut s = lock(&self.st);
        let (bits, why) = (g.read_u32(LEAVE), g.read_u8(REASON));
        let reason = bits & LEAVE_REASON != 0;
        // The pause menu's way out and the soft reset are the game's.
        if reason && matches!(why, 0 | 9) {
            return false;
        }
        let failed = reason && FAILED.contains(&why);
        let cleared = (reason && !failed) || bits & (LEAVE_CLEAR | LEAVE_DOOR) != 0;
        match s.phase {
            Phase::Off => return false,
            Phase::Moving if !s.ask => return false,
            Phase::Moving => {}
            // The boss went down first (or with the player): beaten.
            Phase::Fight if failed && s.timer > 0 => s.won("down, and the player after it"),
            Phase::Fight if failed => s.lost(why),
            Phase::Fight if cleared => s.won("script"),
            Phase::Fight => {}
            Phase::Won | Phase::Done => {
                s.timer += 1;
                if s.phase == Phase::Won && s.timer >= WON_GAP {
                    s.at += 1;
                    s.go();
                } else if s.phase == Phase::Done && (s.leave || s.timer >= DONE_GAP) {
                    s.phase = Phase::Off;
                    g.write_u8(REASON, 0);
                    g.write_u8(GLOBAL + 0xfa, 1);
                    g.write_u32(LEAVE, bits & !(LEAVE_CLEAR | LEAVE_DOOR) | LEAVE_REASON);
                    return false;
                }
            }
        }
        if s.ask {
            s.ask = false;
            jump(g, &BOSSES[s.at]);
            return false;
        }
        if failed || cleared {
            g.write_u32(LEAVE, bits & !(LEAVE_REASON | LEAVE_CLEAR | LEAVE_DOOR));
        }
        true
    }

    /// Full life and the fight's gear for the area about to start.
    fn arrive(&mut self, g: &mut dyn Guest) {
        let mut s = lock(&self.st);
        let b = &BOSSES[s.at];
        if s.phase != Phase::Moving || s.ask || g.read_u16(GLOBAL + 0xe8) != b.area {
            return;
        }
        let max = g.read_u16(CARRY_LIFE + 2);
        g.write_u16(CARRY_LIFE, max);
        let vital = g.read_u16(CARRY_LIFE + 6);
        g.write_u16(CARRY_LIFE + 4, vital);
        if let Some(gear) = b.gear {
            for k in 0..13 {
                g.write_u16(CARRY_GEAR + 8 * k, 0xffff);
                g.write_u16(CARRY_GEAR + 8 * k + 2, 0);
                g.write_u16(CARRY_GEAR + 8 * k + 6, 0xffff);
            }
            for (k, id) in gear.into_iter().enumerate().filter(|g| g.1 != NONE) {
                g.call(PL_WEP_SET, &[0, k as u64, id as u64], &[]);
            }
        }
        s.phase = Phase::Fight;
        s.timer = 0;
        s.seen = false;
        s.log.push(format!("RUSH at {} (area {:03x})", b.name, b.area));
    }

    /// Once a frame in play: the clock, and bosses down.
    fn frame(&mut self, g: &mut dyn Guest) {
        let mut s = lock(&self.st);
        if s.phase != Phase::Fight || g.read_u32(PLAYER) == 0 {
            return;
        }
        if g.read_u16(GLOBAL + 0xe8) != BOSSES[s.at].area {
            // Somewhere else (a save was loaded): the run is over.
            s.stop();
            return;
        }
        let (there, up) = field(g, &BOSSES[s.at]);
        s.seen |= up > 0;
        if !s.seen {
            return;
        }
        if there > 0 && up == 0 {
            // Down: the clock stands still while the last blow plays out.
            s.timer += 1;
            if s.timer >= BOSS_DOWN_GAP {
                s.won("down");
            }
            return;
        }
        s.timer = 0;
        s.clock += 1;
        if s.test_die == Some(s.split()) {
            crate::coop::fall(g);
        }
        if s.test_slay.is_some_and(|n| s.split() % n.max(1) == 0) {
            slay(g, &BOSSES[s.at]);
        }
    }
}

impl CallHook for RushHook {
    fn name(&self) -> &str {
        "boss rush"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![GAME_CLEAR_CHECK, PLAYER_MOVE, AREA_INIT]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if lock(&self.st).phase == Phase::Off {
            return;
        }
        let g = cx.guest();
        match call.addr {
            GAME_CLEAR_CHECK => {
                if self.check(g) {
                    call.ret = Some((0, Ps2F32::ZERO));
                }
            }
            AREA_INIT => self.arrive(g),
            PLAYER_MOVE => self.frame(g),
            _ => {}
        }
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let s = lock(&self.st);
        w.u8(match s.phase {
            Phase::Off => 0,
            Phase::Moving => 1,
            Phase::Fight => 2,
            Phase::Won => 3,
            Phase::Done => 4,
        });
        w.u8(s.at as u8);
        for v in [s.clock, s.since, s.falls, s.timer] {
            w.u32(v);
        }
        w.len(s.splits.len());
        for &v in &s.splits {
            w.u32(v);
        }
        for v in [s.seen, s.ask, s.leave] {
            w.bool(v);
        }
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let phase = match r.u8()? {
            1 => Phase::Moving,
            2 => Phase::Fight,
            3 => Phase::Won,
            4 => Phase::Done,
            _ => Phase::Off,
        };
        let at = (r.u8()? as usize).min(BOSSES.len() - 1);
        let (clock, since, falls, timer) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?);
        let n = r.len(BOSSES.len())?;
        let splits = (0..n).map(|_| r.u32()).collect::<Result<_, _>>()?;
        let (seen, ask, leave) = (r.bool()?, r.bool()?, r.bool()?);
        let mut s = lock(&self.st);
        let log = std::mem::take(&mut s.log);
        *s = Rush { phase, at, clock, since, splits, falls, timer, seen, ask, leave, log, test_slay: s.test_slay, test_die: s.test_die };
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        Some(Box::new(Rush { log: Vec::new(), ..lock(&self.st).clone() }))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<Rush>() {
            let mut st = lock(&self.st);
            let log = std::mem::take(&mut st.log);
            *st = Rush { log, ..s.clone() };
        }
    }
}

/// Installs the hook (off until [`Rush::start`]).
pub fn install(m: &mut crate::Machine) -> Handle {
    let st = Handle::default();
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(RushHook { st: st.clone() }));
    st
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_reads_as_minutes_and_hundredths() {
        assert_eq!(clock_text(0), "0:00.00");
        assert_eq!(clock_text(83 * 60 + 27), "1:23.45");
        assert_eq!(clock_text(3723 * 60), "1:02:03.00");
    }

    #[test]
    fn splits_add_up_to_the_clock() {
        let mut s = Rush::default();
        s.start(0, false);
        for k in 0..BOSSES.len() {
            s.phase = Phase::Fight;
            s.clock += 100 + k as u32;
            s.lost(2);
            s.phase = Phase::Fight;
            s.clock += 50;
            s.won("test");
            if s.phase == Phase::Won {
                s.at += 1;
            }
        }
        assert_eq!(s.phase, Phase::Done);
        assert_eq!(s.splits.iter().sum::<u32>(), s.clock);
        assert_eq!(s.falls as usize, BOSSES.len());
    }
}
