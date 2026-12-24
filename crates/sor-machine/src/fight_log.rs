//! Fight log for tests (`sor-boot --fight-log FILE`): what happens in a
//! fight and when, in 60ths of a second of game time, so a run at another
//! frame rate can be compared with the fixed 60 event by event.
//!
//! Read only: nothing is written to the game and no call is changed, so a
//! run with the log hashes the same as one without.
//!
//! | Line | Where |
//! |---|---|
//! | `attack CHR id type timer` | `com_attack_init` 0x1b9f40 |
//! | `hurt CHR id type timer` | `com_damage_init` 0x1b95e0 |
//! | `life CHR change left` | `com_damage_life_set` 0x1b8bc0, `Pl_life_set` 0x159420 |
//! | `block attr guard result` | `Attack_result_check` 0x1b37b0 (0 clean, 1 shove, 2 through) |
//! | `stop CHR stop slow` | `hit_stop_init` 0x1b3fe0 |
//! | `kill CHR` | `classENEMY_MAN::kill_set` 0x1d3140 |
//! | `state CHR ...` | routine numbers, guard, hit stop and life, when they change |
//! | `crowd N` | the crowd meter, when it changes |

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::hooks::{Call, CallHook, HookCx};

const ATTACK_INIT: u32 = 0x1b9f40;
const DAMAGE_INIT: u32 = 0x1b95e0;
const LIFE_SET: u32 = 0x1b8bc0;
const PL_LIFE_SET: u32 = 0x159420;
const RESULT_CHECK: u32 = 0x1b37b0;
const HIT_STOP_INIT: u32 = 0x1b3fe0;
const KILL_SET: u32 = 0x1d3140;
/// `classAUDIENCE::mGauge`: this 0x4fe920 + 0xc98.
const CROWD: u32 = 0x4ff5b8;
const LIFE: u32 = 0x382;

#[derive(Default)]
pub struct Log {
    /// Game time in 60ths, set by the host before each step.
    pub time: f64,
    pub lines: Vec<String>,
    last: BTreeMap<u32, String>,
    crowd: Option<i32>,
}

impl Log {
    fn push(&mut self, s: &str) {
        self.lines.push(format!("{:.3} {s}", self.time));
    }
}

pub type Handle = Arc<Mutex<Log>>;

pub fn lock(h: &Handle) -> std::sync::MutexGuard<'_, Log> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

struct FightLog(Handle);

pub fn install(m: &mut crate::Machine) -> Handle {
    let h = Handle::default();
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(FightLog(h.clone())));
    h
}

fn rd(m: &mut crate::Machine, a: u32, n: u32) -> u32 {
    (0..n).fold(0, |v, i| v | u32::from(m.ram.rd(a + i)) << (8 * i))
}

/// Notes what changed in the fighters' state since the last call. Call it
/// after a step that ended a whole 60th.
pub fn sample(m: &mut crate::Machine, h: &Handle) {
    let mut who: Vec<u32> = (0..4).map(|i| rd(m, crate::coop::PLAYER_SLOTS + 4 * i, 4)).filter(|&p| p != 0).collect();
    for head in [crate::enemies::EM_LIST, crate::enemies::WORK_MAN + 8] {
        who.extend(crate::enemies::works_in(m, head).iter().map(|w| w.0));
    }
    let crowd = rd(m, CROWD, 4) as i32;
    let mut l = lock(h);
    if l.crowd != Some(crowd) {
        l.crowd = Some(crowd);
        l.push(&format!("crowd {crowd}"));
    }
    for p in who {
        let s = format!(
            "rno {:08x} em {:08x} atk {:08x} dmg {:04x} guard {:02x} safe {:02x} stop {} slow {} life {}",
            rd(m, p + 0x14, 4),
            rd(m, p + 0x738, 4),
            rd(m, p + 0x624, 4),
            rd(m, p + 0x664, 2),
            rd(m, p + 0x4c9, 1),
            rd(m, p + 0x4cd, 1),
            rd(m, p + 0x5de, 2) as i16,
            rd(m, p + 0x5e2, 2) as i16,
            rd(m, p + LIFE, 2) as i16
        );
        if l.last.get(&p) != Some(&s) {
            l.push(&format!("state {p:x} {s}"));
            l.last.insert(p, s);
        }
    }
}

impl CallHook for FightLog {
    fn name(&self) -> &str {
        "fight-log"
    }
    fn addrs(&self) -> Vec<u32> {
        vec![ATTACK_INIT, DAMAGE_INIT, LIFE_SET, PL_LIFE_SET, RESULT_CHECK, HIT_STOP_INIT, KILL_SET]
    }
    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let a = |i: usize| call.int.get(i).copied().unwrap_or(0);
        let p = a(0) as u32;
        let s = match call.addr {
            ATTACK_INIT => format!("attack {p:x} {} {} {}", a(1) as i32, a(2) as i32, a(3) as i32),
            DAMAGE_INIT => format!("hurt {p:x} {} {} {}", a(1) as i32, a(2) as i32, a(3) as i32),
            LIFE_SET | PL_LIFE_SET => {
                format!("life {p:x} {} {}", a(1) as i32, cx.guest().read_u16(p.wrapping_add(LIFE)) as i16)
            }
            RESULT_CHECK => format!("block {:x} {:x} {}", a(0), a(1), call.ret.map_or(-1, |r| r.0 as i32)),
            HIT_STOP_INIT => format!("stop {p:x} {} {}", a(1) as i32, a(2) as i32),
            _ => format!("kill {:x}", a(1) as u32),
        };
        lock(&self.0).push(&s);
    }
}
