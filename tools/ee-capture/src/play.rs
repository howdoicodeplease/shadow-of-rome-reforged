//! "Record while I play": hooks that stay out of the player's way.
//!
//! The player starts PCSX2 and plays; this loop runs beside it. It keeps
//! as many targets hooked as the cave has slots, captures a hit only now
//! and then (one capture at most every `global_gap`, and a function at
//! most every `target_gap`), and between captures sets the mailbox to
//! *disabled*, so a hooked function costs a handful of instructions a call
//! and the game runs at its normal speed. A function is unhooked for good
//! once it has `per_target` distinct cases, and its slot goes to the next
//! waiting target; a target nothing has called for `rotate_after` makes
//! way for one that waits.
//!
//! Loading a state or resetting puts back whatever RAM the state had: the
//! loop checks every `check_every` that its code and sites are what it
//! expects and puts them right, unhooking stale sites before it rewrites
//! the trampolines they point to. The hook's spin limit makes a hit with
//! nobody listening cost one short pause (then every hook is disabled),
//! so a state saved by the player during a session is safe to load later.

use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};
use std::time::{Duration, Instant, SystemTime};

use crate::hook::{self, Hit, Hook, Plan};
use crate::pine::{Cmd, Pine};
use crate::session::{self, Captured, States, Target};

/// `classSYSTEM::init` stores a stream handle here (`Cms_OpenStream`, after
/// the IOP modules load, a few calls before it returns). It is in `.bss`,
/// so 0 from load until then; non-zero in every save state seen.
pub const BOOT_DONE: u32 = 0x004b_e2d4;

#[derive(Debug, Clone)]
pub struct PlayOptions {
    /// Distinct cases wanted per target.
    pub per_target: usize,
    /// Least time between two captures of anything.
    pub global_gap: Duration,
    /// Least time between two captures of one target.
    pub target_gap: Duration,
    /// Swap out a hooked target nothing has called for this long, when
    /// others wait for a slot.
    pub rotate_after: Duration,
    /// How often to check the hooks are still in RAM.
    pub check_every: Duration,
    /// A freed slot is reused only after this long (a thread may still be
    /// inside the old trampoline).
    pub slot_cooldown: Duration,
    pub slot: u8,
    pub game_id: String,
    pub state_timeout: Duration,
    /// A word the game sets late in its boot (`classSYSTEM::init`, the
    /// cave, must have run before the cave is overwritten). Nothing is
    /// written while it reads 0, and until it has read non-zero for
    /// `boot_settle`. `None`: no wait (tests).
    pub ready_addr: Option<u32>,
    pub boot_settle: Duration,
    /// Stop after this long (tests); `None`: until PCSX2 goes away.
    pub max_time: Option<Duration>,
}

impl Default for PlayOptions {
    fn default() -> PlayOptions {
        PlayOptions {
            per_target: 5,
            global_gap: Duration::from_secs(4),
            target_gap: Duration::from_secs(10),
            rotate_after: Duration::from_secs(180),
            check_every: Duration::from_secs(2),
            slot_cooldown: Duration::from_secs(2),
            slot: 77,
            game_id: "SLES-52950".into(),
            state_timeout: Duration::from_secs(60),
            ready_addr: Some(BOOT_DONE),
            boot_settle: Duration::from_secs(3),
            max_time: None,
        }
    }
}

/// What the sink made of a hit.
pub enum Outcome {
    /// A new distinct case; the line to print.
    New(String),
    /// Same inputs as a case already kept.
    Duplicate,
}

#[derive(Debug, Default, Clone)]
pub struct PlayTally {
    pub hits: BTreeMap<u32, usize>,
    pub new: BTreeMap<u32, usize>,
    pub duplicates: usize,
    pub failed_saves: usize,
    pub reinstalls: usize,
    /// Why the loop ended.
    pub ended: String,
}

#[derive(Clone, Copy)]
struct Active {
    target: usize,
    since: Instant,
    last_hit: Option<Instant>,
}

/// PINE trouble that means PCSX2 went away (as opposed to refusing a
/// command for a moment).
fn gone(e: &str) -> bool {
    e.starts_with("PINE read") || e.starts_with("PINE write") || e.contains("bad reply size")
}

struct Loop<'a, S> {
    pine: &'a mut Pine<S>,
    plan: &'a Plan,
    targets: &'a [Target],
    o: &'a PlayOptions,
    count: Vec<usize>,
    pending: VecDeque<usize>,
    slots: Vec<Option<Active>>,
    free_at: Vec<Instant>,
    /// Earliest time each target may be armed again.
    rearm_at: Vec<Instant>,
    /// Hook armed (site patched) for each slot.
    armed: Vec<bool>,
}

impl<S: Read + Write> Loop<'_, S> {
    fn hook(&self, slot: usize) -> Option<Hook> {
        let a = self.slots[slot]?;
        let t = &self.targets[a.target];
        Some(Hook {
            func: t.func,
            site: t.site,
            orig: t.orig,
            tramp: self.plan.slots[slot],
        })
    }

    fn done(&self, ti: usize) -> bool {
        self.count[ti] >= self.o.per_target
    }

    /// Hooks that should be patched in now.
    fn wanted(&self, now: Instant) -> Vec<Hook> {
        (0..self.slots.len())
            .filter(|&i| self.slots[i].is_some_and(|a| self.rearm_at[a.target] <= now))
            .filter_map(|i| self.hook(i))
            .collect()
    }

    /// Make RAM match what the loop wants: code in place, armed sites
    /// patched, every other target site original. Unhooks first, then
    /// writes code, then hooks, so no site ever points at a trampoline
    /// that is not its own.
    fn sync(&mut self, now: Instant, log: &mut dyn FnMut(&str)) -> Result<bool, String> {
        let plan = self.plan;
        let wanted = self.wanted(now);
        let mut reads: Vec<Cmd> = plan
            .s_code
            .iter()
            .enumerate()
            .map(|(i, _)| Cmd::Read32(plan.s_addr + 4 * i as u32))
            .collect();
        let n_s = reads.len();
        reads.extend(self.targets.iter().map(|t| Cmd::Read32(t.site)));
        for h in &wanted {
            reads.extend((0..7).map(|i| Cmd::Read32(h.tramp + 4 * i)));
        }
        let r = self.pine.batch(&reads)?;
        let s_ok = r[..n_s]
            .iter()
            .zip(&plan.s_code)
            .all(|(x, &w)| x.u32() == w);
        let sites = &r[n_s..n_s + self.targets.len()];
        let tramps = &r[n_s + self.targets.len()..];
        let mut unhook = Vec::new();
        let mut code = Vec::new();
        let mut patch = Vec::new();
        for (ti, t) in self.targets.iter().enumerate() {
            let want = wanted.iter().find(|h| h.site == t.site);
            let have = sites[ti].u32();
            let tramp_ok = want.is_some_and(|h| {
                let k = wanted.iter().position(|x| x.site == h.site).unwrap_or(0);
                tramps[7 * k..7 * k + 7]
                    .iter()
                    .zip(h.tramp_code(plan.s_addr))
                    .all(|(x, w)| x.u32() == w)
            });
            match want {
                Some(h) if s_ok && tramp_ok && have == h.patch()[0] => {}
                Some(h) => {
                    if have != t.orig[0] {
                        unhook.push(t);
                    }
                    code.push(h.clone());
                    patch.push(h.clone());
                }
                None if have != t.orig[0] => unhook.push(t),
                None => {}
            }
        }
        if s_ok && unhook.is_empty() && code.is_empty() {
            return Ok(false);
        }
        let mut cmds: Vec<Cmd> = vec![Cmd::Write32(
            plan.mailbox + hook::MB_STATE,
            hook::STATE_DISABLED,
        )];
        for t in &unhook {
            cmds.extend(session::write_pair(t.site, t.orig));
        }
        if !s_ok {
            for i in (4..hook::MB_SIZE).step_by(4) {
                cmds.push(Cmd::Write32(plan.mailbox + i, 0));
            }
            for (i, &w) in plan.s_code.iter().enumerate() {
                cmds.push(Cmd::Write32(plan.s_addr + 4 * i as u32, w));
            }
        }
        for h in &code {
            for (i, &w) in h.tramp_code(plan.s_addr).iter().enumerate() {
                cmds.push(Cmd::Write32(h.tramp + 4 * i as u32, w));
            }
        }
        self.pine.batch(&cmds)?;
        let cmds: Vec<Cmd> = patch
            .iter()
            .flat_map(|h| session::write_pair(h.site, h.patch()))
            .collect();
        self.pine.batch(&cmds)?;
        for (i, a) in self.armed.iter_mut().enumerate() {
            *a = self.slots[i].is_some_and(|x| self.rearm_at[x.target] <= now);
        }
        if !s_ok {
            log(&format!(
                "hook code written ({} functions hooked)",
                wanted.len()
            ));
        }
        Ok(!s_ok)
    }

    /// Give free slots to waiting targets, and swap out idle ones.
    fn assign(&mut self, now: Instant) {
        for i in 0..self.slots.len() {
            if let Some(a) = self.slots[i] {
                let idle = now.duration_since(a.last_hit.unwrap_or(a.since));
                if !self.pending.is_empty() && idle >= self.o.rotate_after {
                    self.slots[i] = None;
                    self.free_at[i] = now + self.o.slot_cooldown;
                    self.pending.push_back(a.target);
                }
            }
        }
        for i in 0..self.slots.len() {
            if self.slots[i].is_none() && self.free_at[i] <= now {
                if let Some(ti) = self.pending.pop_front() {
                    self.slots[i] = Some(Active {
                        target: ti,
                        since: now,
                        last_hit: None,
                    });
                }
            }
        }
    }
}

/// Run beside a player until PCSX2 goes away (or `max_time`). `have`:
/// distinct cases already kept per function (targets with enough are not
/// hooked). The sink gets each hit after the game is released.
#[allow(clippy::too_many_arguments)]
pub fn run_play<S: Read + Write>(
    pine: &mut Pine<S>,
    states: &mut dyn States,
    pristine: &ee_oracle::Memory,
    plan: &Plan,
    targets: &[Target],
    have: &BTreeMap<u32, usize>,
    o: &PlayOptions,
    sink: &mut dyn FnMut(Captured<'_>) -> Result<Outcome, String>,
    log: &mut dyn FnMut(&str),
) -> Result<PlayTally, String> {
    let start = Instant::now();
    let count: Vec<usize> = targets
        .iter()
        .map(|t| have.get(&t.func).copied().unwrap_or(0))
        .collect();
    let pending: VecDeque<usize> = (0..targets.len())
        .filter(|&i| count[i] < o.per_target)
        .collect();
    let n_slots = plan.slots.len();
    let mut l = Loop {
        pine,
        plan,
        targets,
        o,
        count,
        pending,
        slots: vec![None; n_slots],
        free_at: vec![start; n_slots],
        rearm_at: vec![start; targets.len()],
        armed: vec![false; n_slots],
    };
    let all_sites: Vec<u32> = targets.iter().map(|t| t.site).collect();
    let mut tally = PlayTally::default();
    let mut in_game = false;
    let mut ready_since: Option<Instant> = None;
    let mut next_check = start;
    let mut last_capture: Option<Instant> = None;
    let mut errors = 0u32;
    log(&format!(
        "{} functions still need cases ({} hooked at a time)",
        l.pending.len(),
        n_slots
    ));
    let ended = loop {
        let now = Instant::now();
        if o.max_time.is_some_and(|m| now.duration_since(start) >= m) {
            break "time limit".to_string();
        }
        if l.pending.is_empty() && l.slots.iter().all(Option::is_none) {
            break "every function has its cases".to_string();
        }
        if now >= next_check || !in_game {
            next_check = now + o.check_every;
            match l.pine.game_id() {
                Err(e) if gone(&e) => break format!("PCSX2 stopped answering ({e})"),
                Ok(id) if id == o.game_id || o.game_id.is_empty() => {
                    // Never write before the game has booted past the
                    // cave's own code (a fresh boot or a reset).
                    let booted = match o.ready_addr.map(|a| l.pine.read32(a)) {
                        None => true,
                        Some(Ok(v)) => v != 0,
                        Some(Err(e)) if gone(&e) => break format!("PCSX2 stopped answering ({e})"),
                        Some(Err(_)) => false,
                    };
                    if !booted {
                        ready_since = None;
                    } else if ready_since.is_none() {
                        ready_since = Some(now);
                    }
                    let settled = o.ready_addr.is_none()
                        || ready_since.is_some_and(|t| now.duration_since(t) >= o.boot_settle);
                    if !settled {
                        if in_game {
                            log("game is booting; waiting before hooking");
                        }
                        in_game = false;
                        std::thread::sleep(Duration::from_millis(500));
                        continue;
                    }
                    if !in_game {
                        log("game is running; hooks going in");
                    }
                    in_game = true;
                }
                _ => {
                    if in_game {
                        log("game stopped; waiting for it to run again");
                    }
                    in_game = false;
                    std::thread::sleep(Duration::from_secs(1));
                    continue;
                }
            }
            l.assign(now);
            match l.sync(now, log) {
                Ok(true) => tally.reinstalls += 1,
                Ok(false) => {}
                Err(e) if gone(&e) => break format!("PCSX2 stopped answering ({e})"),
                Err(e) => {
                    log(&format!("PINE: {e}"));
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                }
            }
        }
        let open = last_capture.map_or(true, |c| now.duration_since(c) >= o.global_gap);
        let desired = if open {
            hook::STATE_IDLE
        } else {
            hook::STATE_DISABLED
        };
        let state = match l.pine.read32(plan.mailbox + hook::MB_STATE) {
            Ok(v) => {
                errors = 0;
                v
            }
            Err(e) if gone(&e) => break format!("PCSX2 stopped answering ({e})"),
            Err(_) => {
                errors += 1;
                std::thread::sleep(Duration::from_millis(250));
                if errors > 40 {
                    in_game = false;
                }
                continue;
            }
        };
        if state != hook::STATE_HIT {
            if state != desired && state != hook::STATE_SAVING {
                l.pine.write32(plan.mailbox + hook::MB_STATE, desired).ok();
            }
            std::thread::sleep(Duration::from_millis(if open { 1 } else { 20 }));
            continue;
        }
        let mb = match l.pine.read_bytes(plan.mailbox, hook::MB_SIZE) {
            Ok(b) => b,
            Err(e) => {
                session::release(l.pine, plan).ok();
                if gone(&e) {
                    break format!("PCSX2 stopped answering ({e})");
                }
                continue;
            }
        };
        let hit = Hit::from_mailbox(&mb);
        let slot = plan
            .slot_of(hit.hook_ra)
            .filter(|&i| i < n_slots && l.armed[i]);
        let Some((si, a)) = slot.and_then(|i| l.slots[i].map(|a| (i, a))) else {
            l.pine
                .write32(plan.mailbox + hook::MB_STATE, hook::STATE_IDLE)
                .ok();
            continue;
        };
        let t = &targets[a.target];
        *tally.hits.entry(t.func).or_default() += 1;
        if let Some(s) = l.slots[si].as_mut() {
            s.last_hit = Some(now);
        }
        if !open || l.done(a.target) {
            l.pine.write32(plan.mailbox + hook::MB_STATE, desired).ok();
            continue;
        }
        last_capture = Some(now);
        // Unhook this target until its gap has passed: a hot function
        // then costs nothing in between.
        l.rearm_at[a.target] = now + o.target_gap;
        let saved = (|| -> Result<(std::path::PathBuf, Vec<u8>, Vec<u8>), String> {
            if !session::hold(l.pine, plan)? {
                return Err("hit gave up waiting".into());
            }
            states.before_save(o.slot)?;
            let asked = SystemTime::now();
            l.pine.save_state(o.slot)?;
            let g = states.wait(o.slot, asked, o.state_timeout)?;
            if !session::still_held(l.pine, plan) {
                return Err("the game went on before the state was saved".into());
            }
            Ok(g)
        })();
        // Disabled until the gap is over; this also lets the game go on.
        let released = (0..40).any(|_| {
            l.pine
                .write32(plan.mailbox + hook::MB_STATE, hook::STATE_DISABLED)
                .is_ok()
                || {
                    std::thread::sleep(Duration::from_millis(250));
                    false
                }
        });
        if !released {
            break "could not let the game go on after a save".to_string();
        }
        // Take this site out now (it is re-armed after its gap).
        l.pine.batch(&session::write_pair(t.site, t.orig)).ok();
        l.armed[si] = false;
        next_check = Instant::now() + o.check_every;
        let (file, mut ram, spr) = match saved {
            Ok(g) => g,
            Err(e) => {
                tally.failed_saves += 1;
                log(&format!("{:#08x} {}: not saved: {e}", t.func, t.name));
                continue;
            }
        };
        hook::unpatch(&mut ram, pristine, plan, &all_sites);
        let n = l.count[a.target];
        let r = sink(Captured {
            target: t,
            hit,
            n,
            state_file: file,
            ram,
            spr,
            hooked_sites: all_sites.clone(),
        });
        match r {
            Ok(Outcome::New(line)) => {
                l.count[a.target] += 1;
                *tally.new.entry(t.func).or_default() += 1;
                log(&format!("[{}/{}] {line}", l.count[a.target], o.per_target));
            }
            Ok(Outcome::Duplicate) => tally.duplicates += 1,
            Err(e) => log(&format!("{:#08x} {}: {e}", t.func, t.name)),
        }
        if l.done(a.target) {
            l.slots[si] = None;
            l.free_at[si] = Instant::now() + o.slot_cooldown;
        }
    };
    // Leave the game clean if PCSX2 is still there, but only if our code
    // is in RAM now (never write into a game that is booting).
    let reads: Vec<Cmd> = (0..plan.s_code.len() as u32)
        .map(|i| Cmd::Read32(plan.s_addr + 4 * i))
        .collect();
    let ours = l
        .pine
        .batch(&reads)
        .is_ok_and(|r| r.iter().zip(&plan.s_code).all(|(x, &w)| x.u32() == w));
    if ours {
        let mut cmds = vec![Cmd::Write32(
            plan.mailbox + hook::MB_STATE,
            hook::STATE_DISABLED,
        )];
        for t in targets {
            cmds.extend(session::write_pair(t.site, t.orig));
        }
        l.pine.batch(&cmds).ok();
    }
    tally.ended = ended;
    Ok(tally)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pine::fake;
    use ee_oracle::Memory;
    use std::path::PathBuf;

    struct Fixed;
    impl States for Fixed {
        fn wait(
            &mut self,
            _: u8,
            _: SystemTime,
            _: Duration,
        ) -> Result<(PathBuf, Vec<u8>, Vec<u8>), String> {
            Ok((PathBuf::from("fake.p2s"), vec![0; 32 << 20], Vec::new()))
        }
    }

    #[test]
    fn rotates_unhooks_done_functions_and_repairs_stale_sites() {
        // A cave with room for exactly two trampolines.
        let probe = Plan::new(&[hook::DEFAULT_CAVE]).unwrap();
        let size = hook::MB_SIZE + 4 * probe.s_code.len() as u32 + 2 * hook::TRAMP_SIZE;
        let plan = Plan::new(&[(hook::DEFAULT_CAVE.0, size)]).unwrap();
        assert_eq!(plan.slots.len(), 2);
        let mut pristine = Memory::new();
        let mut ram = vec![0u8; 32 << 20];
        let targets: Vec<Target> = (0..3u32)
            .map(|i| {
                let site = 0x10_0000 + 0x100 * i;
                let orig = [hook::addiu(29, 29, -16), hook::addiu(4, 4, i as i32)];
                for (k, &w) in orig.iter().enumerate() {
                    let a = site + 4 * k as u32;
                    pristine.write_u32(a, w).unwrap();
                    ram[a as usize..a as usize + 4].copy_from_slice(&w.to_le_bytes());
                }
                Target {
                    func: site,
                    name: format!("f{i}"),
                    site,
                    orig,
                }
            })
            .collect();
        let [a, _b, c] = [&targets[0], &targets[1], &targets[2]];
        // A stale hook left in C's site by an earlier session.
        let stale = hook::j(plan.slots[1]);
        ram[c.site as usize..c.site as usize + 4].copy_from_slice(&stale.to_le_bytes());
        let hit = |a0: u32| {
            let mut img = vec![0u8; hook::MB_SIZE as usize];
            img[0..4].copy_from_slice(&1u32.to_le_bytes());
            img[8..12].copy_from_slice(&(plan.slots[0] + hook::TRAMP_RET).to_le_bytes());
            let g = (hook::MB_GPR + 16 * 4) as usize;
            img[g..g + 4].copy_from_slice(&a0.to_le_bytes());
            img
        };
        let gate = |t: &Target| Some((t.site, hook::j(plan.slots[0])));
        let mut server = fake::Server::new(ram);
        server.mailbox = plan.mailbox;
        server.hits = vec![hit(1), hit(1), hit(2), hit(5), hit(6)];
        server.gates = vec![gate(a), gate(a), gate(a), gate(c), gate(c)];
        let mut pine = Pine::new(server);
        let o = PlayOptions {
            per_target: 2,
            global_gap: Duration::from_millis(5),
            target_gap: Duration::from_millis(5),
            rotate_after: Duration::from_secs(60),
            check_every: Duration::from_millis(5),
            slot_cooldown: Duration::from_millis(5),
            ready_addr: None,
            max_time: Some(Duration::from_millis(1500)),
            ..PlayOptions::default()
        };
        let mut seen = std::collections::BTreeSet::new();
        let mut got = Vec::new();
        let mut sink = |c: Captured<'_>| -> Result<Outcome, String> {
            assert!(c.ram.iter().all(|&b| b == 0) || c.hooked_sites.len() == 3);
            let a0 = c.hit.gpr[4] as u32;
            got.push((c.target.func, a0));
            Ok(if seen.insert((c.target.func, a0)) {
                Outcome::New(format!("{:#x} a0={a0}", c.target.func))
            } else {
                Outcome::Duplicate
            })
        };
        let mut lines = Vec::new();
        let t = run_play(
            &mut pine,
            &mut Fixed,
            &pristine,
            &plan,
            &targets,
            &BTreeMap::new(),
            &o,
            &mut sink,
            &mut |l| lines.push(l.to_string()),
        )
        .unwrap();
        assert_eq!(
            got,
            [
                (a.func, 1),
                (a.func, 1),
                (a.func, 2),
                (c.func, 5),
                (c.func, 6)
            ],
            "{lines:?}"
        );
        assert_eq!(t.new.get(&a.func), Some(&2));
        assert_eq!(t.new.get(&c.func), Some(&2));
        assert_eq!(t.duplicates, 1);
        assert!(t.reinstalls >= 1);
        assert_eq!(t.ended, "time limit");
        // Every site is original again, and hooks are left disabled.
        for x in &targets {
            let w = pine.read_bytes(x.site, 8).unwrap();
            assert_eq!(w, pristine.read_bytes(x.site, 8).unwrap(), "{}", x.name);
        }
        assert_eq!(
            pine.read32(plan.mailbox + hook::MB_STATE).unwrap(),
            hook::STATE_DISABLED
        );
    }

    #[test]
    fn nothing_is_written_until_the_game_has_booted() {
        let plan = Plan::new(&[hook::DEFAULT_CAVE]).unwrap();
        let t = Target {
            func: 0x10_0000,
            name: "f".into(),
            site: 0x10_0000,
            orig: [hook::addiu(29, 29, -16), 0],
        };
        // Booting: the cave holds the game's own code, the marker is 0.
        let mut ram = vec![0u8; 32 << 20];
        let cave = hook::DEFAULT_CAVE.0 as usize;
        for b in &mut ram[cave..cave + hook::DEFAULT_CAVE.1 as usize] {
            *b = 0xa5;
        }
        ram[t.site as usize..t.site as usize + 4].copy_from_slice(&t.orig[0].to_le_bytes());
        let before = ram.clone();
        let mut pine = Pine::new(fake::Server::new(ram));
        let o = PlayOptions {
            check_every: Duration::from_millis(10),
            boot_settle: Duration::from_millis(200),
            max_time: Some(Duration::from_millis(600)),
            ..PlayOptions::default()
        };
        let run = |pine: &mut Pine<fake::Server>, o: &PlayOptions| {
            let mut lines = Vec::new();
            let r = run_play(
                pine,
                &mut Fixed,
                &Memory::new(),
                &plan,
                std::slice::from_ref(&t),
                &BTreeMap::new(),
                o,
                &mut |_| unreachable!(),
                &mut |l| lines.push(l.to_string()),
            )
            .unwrap();
            (r, lines)
        };
        let (_, lines) = run(&mut pine, &o);
        assert!(
            lines.iter().all(|l| !l.contains("hooks going in")),
            "{lines:?}"
        );
        let cave_now = pine.read_bytes(hook::DEFAULT_CAVE.0, 2680).unwrap();
        assert!(
            cave_now == before[cave..cave + 2680],
            "cave written while booting"
        );
        // Booted: the hooks go in once the marker has held for a while.
        pine.write32(BOOT_DONE, 0x5252e0).unwrap();
        let (_, lines) = run(&mut pine, &o);
        assert!(
            lines.iter().any(|l| l.contains("hooks going in")),
            "{lines:?}"
        );
    }

    #[test]
    fn already_complete_functions_are_never_hooked() {
        let plan = Plan::new(&[hook::DEFAULT_CAVE]).unwrap();
        let t = Target {
            func: 0x10_0000,
            name: "f".into(),
            site: 0x10_0000,
            orig: [0, 0],
        };
        let mut pine = Pine::new(fake::Server::new(vec![0; 32 << 20]));
        let have = BTreeMap::from([(t.func, 5)]);
        let r = run_play(
            &mut pine,
            &mut Fixed,
            &Memory::new(),
            &plan,
            &[t],
            &have,
            &PlayOptions::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(r.ended, "every function has its cases");
    }
}
