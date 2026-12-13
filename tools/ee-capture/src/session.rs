//! The live capture loop: install hooks over PINE, wait for hits, save a
//! state at each, hand it on, release the game.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::hook::{self, Hit, Hook, Plan};
use crate::pine::{Cmd, Pine};

/// One function to capture, at one site (its entry, or a point inside it).
#[derive(Debug, Clone)]
pub struct Target {
    pub func: u32,
    pub name: String,
    pub site: u32,
    pub orig: [u32; 2],
}

#[derive(Debug, Clone)]
pub struct Options {
    /// Hits to capture per target.
    pub per_target: usize,
    /// How long one batch of hooks stays installed.
    pub batch_time: Duration,
    /// Skip hits of the same target closer together than this (more
    /// varied inputs than consecutive calls).
    pub min_gap: Duration,
    /// Save-state slot the capture uses for its own states.
    pub slot: u8,
    /// Load this slot before every batch, so each batch starts from the
    /// same scene. `None`: keep running.
    pub reload: Option<u8>,
    /// Expected disc serial.
    pub game_id: String,
    /// Wait for a save state file this long.
    pub state_timeout: Duration,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            per_target: 8,
            batch_time: Duration::from_secs(60),
            min_gap: Duration::from_millis(250),
            slot: 77,
            reload: None,
            game_id: "SLES-52950".into(),
            state_timeout: Duration::from_secs(60),
        }
    }
}

/// Where save states come from once PINE asked for one.
pub trait States {
    /// The state saved to `slot` at or after `since`: its file and its EE
    /// RAM and scratchpad.
    fn wait(
        &mut self,
        slot: u8,
        since: SystemTime,
        timeout: Duration,
    ) -> Result<(PathBuf, Vec<u8>, Vec<u8>), String>;

    /// Called before each save is requested.
    fn before_save(&mut self, _slot: u8) -> Result<(), String> {
        Ok(())
    }
}

/// PCSX2's save-state folder.
pub struct StateDir(pub PathBuf);

impl StateDir {
    /// The capture's own files for `slot` (the state and PCSX2's backup).
    fn slot_files(&self, slot: u8) -> Vec<PathBuf> {
        let state = format!(".{slot:02}.p2s");
        let backup = format!(".{slot:02}.p2s.backup");
        std::fs::read_dir(&self.0)
            .map(|rd| {
                rd.filter_map(Result::ok)
                    .map(|e| e.path())
                    .filter(|p| {
                        let n = p
                            .file_name()
                            .map_or(String::new(), |n| n.to_string_lossy().into_owned());
                        n.starts_with("SLES-52950") && (n.ends_with(&state) || n.ends_with(&backup))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Remove the capture's own slot files, so the next save creates a new
    /// file instead of renaming over one (on Windows that rename fails while
    /// any process has the old file open).
    pub fn clear(&self, slot: u8) -> Result<(), String> {
        for p in self.slot_files(slot) {
            std::fs::remove_file(&p).map_err(|e| format!("cannot remove {}: {e}", p.display()))?;
        }
        Ok(())
    }
}

impl States for StateDir {
    fn wait(
        &mut self,
        slot: u8,
        _since: SystemTime,
        timeout: Duration,
    ) -> Result<(PathBuf, Vec<u8>, Vec<u8>), String> {
        // The caller cleared the slot before asking, so any state file
        // that appears is the new one. Read it only once PCSX2 has renamed
        // it into place and its size has stopped changing.
        let start = Instant::now();
        let suffix = format!(".{slot:02}.p2s");
        let mut last: Option<(PathBuf, u64)> = None;
        let mut last_err = String::from("no file yet");
        while start.elapsed() < timeout {
            std::thread::sleep(Duration::from_millis(250));
            let found = self
                .slot_files(slot)
                .into_iter()
                .find(|p| p.to_string_lossy().ends_with(&suffix));
            let Some(p) = found else { continue };
            let Ok(len) = std::fs::metadata(&p).map(|m| m.len()) else {
                continue;
            };
            if last.as_ref() != Some(&(p.clone(), len)) {
                last = Some((p, len));
                continue;
            }
            match crate::p2s::SaveState::open(&p).and_then(|s| s.ee_ram()) {
                Ok((ram, spr)) => return Ok((p, ram, spr)),
                Err(e) => last_err = e,
            }
        }
        Err(format!(
            "no save state in slot {slot} appeared in {} within {timeout:?} ({last_err})",
            self.0.display()
        ))
    }

    fn before_save(&mut self, slot: u8) -> Result<(), String> {
        self.clear(slot)
    }
}

/// What the loop hands over for every captured hit.
pub struct Captured<'a> {
    pub target: &'a Target,
    pub hit: Hit,
    pub n: usize,
    pub state_file: PathBuf,
    /// RAM with every hook taken out again.
    pub ram: Vec<u8>,
    pub spr: Vec<u8>,
    pub hooked_sites: Vec<u32>,
}

/// Counts per target after a run.
#[derive(Debug, Default, Clone)]
pub struct Tally {
    pub hits: BTreeMap<u32, usize>,
    pub captured: BTreeMap<u32, usize>,
    pub skipped_busy: usize,
}

pub fn install<S: Read + Write>(
    pine: &mut Pine<S>,
    plan: &Plan,
    hooks: &[Hook],
) -> Result<(), String> {
    // Disable first: a thread that reaches a half-written hook passes
    // through.
    pine.write32(plan.mailbox + hook::MB_STATE, hook::STATE_DISABLED)?;
    let mut cmds = Vec::new();
    for i in (4..hook::MB_SIZE).step_by(4) {
        cmds.push(Cmd::Write32(plan.mailbox + i, 0));
    }
    for (i, &w) in plan.s_code.iter().enumerate() {
        cmds.push(Cmd::Write32(plan.s_addr + 4 * i as u32, w));
    }
    for h in hooks {
        for (i, &w) in h.tramp_code(plan.s_addr).iter().enumerate() {
            cmds.push(Cmd::Write32(h.tramp + 4 * i as u32, w));
        }
    }
    pine.batch(&cmds)?;
    // Sites last, each as one 8-byte store where aligned.
    let mut cmds = Vec::new();
    for h in hooks {
        cmds.extend(write_pair(h.site, h.patch()));
    }
    pine.batch(&cmds)?;
    pine.write32(plan.mailbox + hook::MB_STATE, hook::STATE_IDLE)
}

pub(crate) fn write_pair(site: u32, w: [u32; 2]) -> Vec<Cmd> {
    if site % 8 == 0 {
        vec![Cmd::Write64(
            site,
            u64::from(w[0]) | (u64::from(w[1]) << 32),
        )]
    } else {
        vec![Cmd::Write32(site + 4, w[1]), Cmd::Write32(site, w[0])]
    }
}

/// Keep a paused game paused while a state is saved: give its spin a long
/// count. False if the hit already gave up (the game went on).
pub(crate) fn hold<S: Read + Write>(pine: &mut Pine<S>, plan: &Plan) -> Result<bool, String> {
    for _ in 0..4 {
        pine.write32(plan.mailbox + hook::MB_COUNT, hook::HOLD_COUNT)?;
        let r = pine.batch(&[
            Cmd::Read32(plan.mailbox + hook::MB_COUNT),
            Cmd::Read32(plan.mailbox + hook::MB_STATE),
        ])?;
        if r[1].u32() != hook::STATE_HIT {
            return Ok(false);
        }
        // The game's own count-down store can land over ours; try again.
        if r[0].u32() > hook::HOLD_COUNT / 2 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// True if the game is still paused in the hook after a save.
pub(crate) fn still_held<S: Read + Write>(pine: &mut Pine<S>, plan: &Plan) -> bool {
    for _ in 0..20 {
        match pine.read32(plan.mailbox + hook::MB_STATE) {
            Ok(v) => return v == hook::STATE_HIT,
            // PCSX2 refuses commands for a moment around a save.
            Err(_) => std::thread::sleep(Duration::from_millis(250)),
        }
    }
    false
}

/// Let a paused game go on, retrying while PCSX2 is busy.
pub(crate) fn release<S: Read + Write>(pine: &mut Pine<S>, plan: &Plan) -> Result<(), String> {
    let mut last = String::new();
    for _ in 0..40 {
        match pine.write32(plan.mailbox + hook::MB_STATE, hook::STATE_IDLE) {
            Ok(()) => return Ok(()),
            Err(e) => last = e,
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(format!("could not release the game: {last}"))
}

pub fn remove<S: Read + Write>(
    pine: &mut Pine<S>,
    plan: &Plan,
    hooks: &[Hook],
) -> Result<(), String> {
    pine.write32(plan.mailbox + hook::MB_STATE, hook::STATE_DISABLED)?;
    let cmds: Vec<Cmd> = hooks
        .iter()
        .flat_map(|h| write_pair(h.site, h.orig))
        .collect();
    pine.batch(&cmds).map(|_| ())
}

/// Run every target in batches of at most the plan's slot count. `sink`
/// gets each captured hit (after the game has been released) and returns a
/// line to print.
#[allow(clippy::too_many_arguments)]
pub fn run<S: Read + Write>(
    pine: &mut Pine<S>,
    states: &mut dyn States,
    pristine: &ee_oracle::Memory,
    plan: &Plan,
    targets: &[Target],
    o: &Options,
    sink: &mut dyn FnMut(Captured<'_>) -> Result<String, String>,
    log: &mut dyn FnMut(&str),
) -> Result<Tally, String> {
    let mut tally = Tally::default();
    let id = pine.game_id()?;
    if !o.game_id.is_empty() && id != o.game_id {
        return Err(format!("PCSX2 is running {id:?}, not {}", o.game_id));
    }
    let cap = plan.slots.len().max(1);
    let batches: Vec<&[Target]> = targets.chunks(cap).collect();
    for (bi, batch) in batches.iter().enumerate() {
        if let Some(s) = o.reload {
            pine.load_state(s)?;
            std::thread::sleep(Duration::from_secs(3));
        }
        let mut hooks: Vec<Hook> = batch
            .iter()
            .zip(&plan.slots)
            .map(|(t, &tramp)| Hook {
                func: t.func,
                site: t.site,
                orig: t.orig,
                tramp,
            })
            .collect();
        install(pine, plan, &hooks)?;
        log(&format!(
            "batch {}/{}: {} hooks installed",
            bi + 1,
            batches.len(),
            hooks.len()
        ));
        let sites: Vec<u32> = hooks.iter().map(|h| h.site).collect();
        let mut last: BTreeMap<usize, Instant> = BTreeMap::new();
        let mut done = vec![false; hooks.len()];
        let start = Instant::now();
        let mut pine_errors = 0;
        while start.elapsed() < o.batch_time && done.iter().any(|d| !d) {
            // PCSX2 answers a command with a failure while it is busy (a
            // state being written); wait and try again a few times.
            let state = match pine.read32(plan.mailbox + hook::MB_STATE) {
                Ok(v) => {
                    pine_errors = 0;
                    v
                }
                Err(e) => {
                    pine_errors += 1;
                    log(&format!("PINE: {e} (retry {pine_errors})"));
                    if pine_errors > 20 {
                        return Err(e);
                    }
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                }
            };
            if state != hook::STATE_HIT {
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
            let mb = pine.read_bytes(plan.mailbox, hook::MB_SIZE)?;
            let hit = Hit::from_mailbox(&mb);
            let Some(i) = plan.slot_of(hit.hook_ra).filter(|&i| i < hooks.len()) else {
                pine.write32(plan.mailbox + hook::MB_STATE, hook::STATE_IDLE)?;
                continue;
            };
            let t = &batch[i];
            *tally.hits.entry(t.func).or_default() += 1;
            let recent = last.get(&i).is_some_and(|l| l.elapsed() < o.min_gap);
            if done[i] || recent {
                pine.write32(plan.mailbox + hook::MB_STATE, hook::STATE_IDLE)?;
                continue;
            }
            if !hold(pine, plan)? {
                log(&format!("{:#08x} {}: hit gave up waiting", t.func, t.name));
                pine.write32(plan.mailbox + hook::MB_STATE, hook::STATE_IDLE)?;
                continue;
            }
            if let Err(e) = states.before_save(o.slot) {
                pine.write32(plan.mailbox + hook::MB_STATE, hook::STATE_IDLE)?;
                return Err(e);
            }
            let asked = SystemTime::now();
            let got = pine
                .save_state(o.slot)
                .and_then(|()| states.wait(o.slot, asked, o.state_timeout))
                .and_then(|g| {
                    if still_held(pine, plan) {
                        Ok(g)
                    } else {
                        Err("the game went on before the state was saved".into())
                    }
                });
            // Release the game whatever happened.
            release(pine, plan)?;
            let (file, mut ram, spr) = match got {
                Ok(g) => g,
                Err(e) => {
                    log(&format!(
                        "{:#08x} {}: no state for this hit: {e}",
                        t.func, t.name
                    ));
                    continue;
                }
            };
            hook::unpatch(&mut ram, pristine, plan, &sites);
            last.insert(i, Instant::now());
            let n = tally.captured.get(&t.func).copied().unwrap_or(0);
            let line = sink(Captured {
                target: t,
                hit,
                n,
                state_file: file,
                ram,
                spr,
                hooked_sites: sites.clone(),
            });
            match line {
                Ok(l) => {
                    *tally.captured.entry(t.func).or_default() += 1;
                    log(&l);
                }
                Err(e) => log(&format!("{:#08x} {}: {e}", t.func, t.name)),
            }
            if tally.captured.get(&t.func).copied().unwrap_or(0) >= o.per_target {
                done[i] = true;
                remove(pine, plan, &hooks[i..=i])?;
                pine.write32(plan.mailbox + hook::MB_STATE, hook::STATE_IDLE)?;
            }
        }
        remove(pine, plan, &hooks)?;
        hooks.clear();
    }
    Ok(tally)
}

/// Sidecar text for a kept state: what was patched, and the hit's
/// registers, so the state can be extracted again later.
pub fn sidecar(c: &Captured<'_>, plan: &Plan) -> String {
    let mut s = format!(
        "func {:#x}\nsite {:#x}\nname {}\nseq {}\n",
        c.target.func, c.target.site, c.target.name, c.hit.seq
    );
    for &(b, n) in &plan.caves {
        s += &format!("cave {b:#x} {n:#x}\n");
    }
    for &site in &c.hooked_sites {
        s += &format!("patched {site:#x}\n");
    }
    for (r, v) in c.hit.gpr.iter().enumerate() {
        s += &format!("gpr {r} {v:#x}\n");
    }
    for (r, v) in c.hit.fpr.iter().enumerate() {
        s += &format!("fpr {r} {v:#x}\n");
    }
    s
}

/// Parsed [`sidecar`].
pub struct Sidecar {
    pub func: u32,
    pub site: u32,
    pub name: String,
    pub caves: Vec<(u32, u32)>,
    pub patched: Vec<u32>,
    pub gpr: [u128; 32],
    pub fpr: [u32; 32],
}

pub fn parse_sidecar(text: &str) -> Result<Sidecar, String> {
    let num = |s: &str| -> Result<u128, String> {
        let s = s.trim();
        match s.strip_prefix("0x") {
            Some(h) => u128::from_str_radix(h, 16),
            None => s.parse(),
        }
        .map_err(|_| format!("bad number {s:?}"))
    };
    let mut c = Sidecar {
        func: 0,
        site: 0,
        name: String::new(),
        caves: Vec::new(),
        patched: Vec::new(),
        gpr: [0; 32],
        fpr: [0; 32],
    };
    for l in text.lines() {
        let mut w = l.split_whitespace();
        match (w.next(), w.next(), w.next()) {
            (Some("func"), Some(a), _) => c.func = num(a)? as u32,
            (Some("site"), Some(a), _) => c.site = num(a)? as u32,
            (Some("name"), Some(a), _) => c.name = a.to_string(),
            (Some("cave"), Some(a), Some(n)) => c.caves.push((num(a)? as u32, num(n)? as u32)),
            (Some("patched"), Some(a), _) => c.patched.push(num(a)? as u32),
            (Some("gpr"), Some(r), Some(v)) => {
                let r = num(r)? as usize;
                *c.gpr.get_mut(r).ok_or("gpr index")? = num(v)?;
            }
            (Some("fpr"), Some(r), Some(v)) => {
                let r = num(r)? as usize;
                *c.fpr.get_mut(r).ok_or("fpr index")? = num(v)? as u32;
            }
            _ => {}
        }
    }
    Ok(c)
}

/// `<dir>/<func:06x>/` for a function's captured cases.
pub fn case_dir(out: &Path, func: u32) -> PathBuf {
    out.join(format!("{func:06x}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_dir_clears_its_slot_and_waits_for_a_whole_new_file() {
        let dir = std::env::temp_dir().join(format!("ee-capture-sstates-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name = |s: &str| dir.join(format!("SLES-52950 (B1995E29).{s}"));
        std::fs::write(name("77.p2s"), b"old").unwrap();
        std::fs::write(name("77.p2s.backup"), b"old").unwrap();
        std::fs::write(name("02.p2s"), b"user's own slot").unwrap();
        let mut sd = StateDir(dir.clone());
        sd.before_save(77).unwrap();
        assert!(!name("77.p2s").exists() && !name("77.p2s.backup").exists());
        assert!(name("02.p2s").exists(), "other slots are never touched");
        let ram = vec![0x5au8; 32 << 20];
        let zip = crate::p2s::write_zip(&[(crate::p2s::EE_MEMORY, &ram, 0)]);
        let writer = {
            let p = name("77.p2s");
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(400));
                std::fs::write(p, zip).unwrap();
            })
        };
        let (p, got, spr) = sd
            .wait(77, SystemTime::now(), Duration::from_secs(10))
            .unwrap();
        writer.join().unwrap();
        assert_eq!(p, name("77.p2s"));
        assert_eq!(got.len(), 32 << 20);
        assert!(spr.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }
}
