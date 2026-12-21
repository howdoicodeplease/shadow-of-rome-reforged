//! Debug: a rollback check of the whole game on one PC (`SOR_SELFCHECK`).
//!
//! Plays alone, as online play would: a rewind point after every frame,
//! and every `every` frames it goes back `back` frames and plays them
//! again with the same inputs. Each frame played again must come out as
//! the first time: main RAM, the platform and IOP state and where every
//! guest thread is parked. The first difference is written down (and RAM
//! of both plays dumped) so what the rewind misses can be found without a
//! second PC.

use std::collections::{BTreeMap, VecDeque};

use sor_machine::rewind::Rewind;
use sor_machine::{Boot, FrameOut};

use crate::input::{apply, NetInput};

pub struct SelfCheck {
    rw: Rewind,
    back: u64,
    every: u64,
    /// Frame number (own count) -> rewind key.
    keys: BTreeMap<u64, u64>,
    /// Inputs played, by frame.
    inputs: VecDeque<(u64, NetInput)>,
    /// First play of each recent frame: (hash parts, RAM copy).
    first: BTreeMap<u64, ([u64; 4], Vec<u8>, String, Vec<u8>, Vec<u8>)>,
    frame: u64,
    since: u64,
    pub log: Vec<String>,
    pub checked: u64,
    pub bad: u64,
    /// State at the end of the last step, to see the PC change it between
    /// steps (outside any frame, so outside the rewind).
    after: Option<([u64; 4], Vec<u8>, String)>,
}

fn hash(b: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut s = std::collections::hash_map::DefaultHasher::new();
    b.hash(&mut s);
    s.finish()
}

fn parts(boot: &mut Boot) -> ([u64; 4], Vec<u8>, String) {
    let (h, ram, chains, _, _) = parts_full(boot);
    (h, ram, chains)
}

fn parts_full(boot: &mut Boot) -> ([u64; 4], Vec<u8>, String, Vec<u8>, Vec<u8>) {
    let chains = boot.chains_text();
    let Some(m) = boot.machine() else { return ([0; 4], Vec::new(), chains, Vec::new(), Vec::new()) };
    let mut w = sor_platform::Writer::new();
    m.plat.save_state(&mut w);
    let pb = w.buf;
    let plat = hash(&pb);
    let mut w = sor_platform::Writer::new();
    m.plat.iop.save_state(&mut w);
    let ib = w.buf;
    let iop = hash(&ib);
    ([hash(&m.ram.main), plat, iop, hash(chains.as_bytes())], m.ram.main.clone(), chains, pb, ib)
}

impl SelfCheck {
    /// From `SOR_SELFCHECK=BACK[:EVERY]` (default 2:4).
    pub fn from_env() -> Option<SelfCheck> {
        let v = std::env::var("SOR_SELFCHECK").ok()?;
        let mut it = v.split(':').map(|x| x.trim().parse::<u64>().ok());
        let back = it.next().flatten().unwrap_or(2).max(1);
        let every = it.next().flatten().unwrap_or(4).max(1);
        Some(SelfCheck { rw: Rewind::new(back as usize + 4), back, every, keys: BTreeMap::new(), inputs: VecDeque::new(), first: BTreeMap::new(), frame: 0, since: 0, log: Vec::new(), checked: 0, bad: 0, after: None })
    }

    fn play(&mut self, boot: &mut Boot, f: u64, input: NetInput) -> FrameOut {
        if std::env::var_os("SOR_SPIN_LOG").is_some() {
            eprintln!("selfcheck: play {f} (boot {})", boot.frames);
        }
        if let Some(m) = boot.machine() {
            apply(m, &[Some(input)]);
        }
        let out = boot.frame();
        match self.rw.save(boot) {
            Ok(()) => {
                self.keys.insert(f, boot.frames);
            }
            Err(_) => {
                self.keys.remove(&f);
            }
        }
        out
    }

    /// One frame with `input` (player 1); may play earlier frames again
    /// first. The last output is the new frame.
    pub fn step(&mut self, boot: &mut Boot, input: NetInput) -> Vec<FrameOut> {
        if let Some(was) = self.after.take() {
            let now = parts(boot);
            if now.0 != was.0 {
                let what: Vec<&str> = ["ram", "plat", "iop", "chains"].iter().zip(now.0.iter().zip(was.0.iter())).filter(|(_, (a, b))| a != b).map(|(n, _)| *n).collect();
                let pages: Vec<String> = now.1.chunks(4096).zip(was.1.chunks(4096)).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| format!("{:#x}", i * 4096)).take(8).collect();
                self.log.push(format!("selfcheck: the PC changed the game between frames {} and {}: {} (pages {})", self.frame.saturating_sub(1), self.frame, what.join(", "), pages.join(" ")));
            }
        }
        let outs = self.step_inner(boot, input);
        self.after = Some(parts(boot));
        outs
    }

    fn step_inner(&mut self, boot: &mut Boot, input: NetInput) -> Vec<FrameOut> {
        let mut outs = Vec::new();
        let f = self.frame;
        self.frame += 1;
        self.inputs.push_back((f, input));
        while self.inputs.len() as u64 > self.back + 2 {
            self.inputs.pop_front();
        }
        outs.push(self.play(boot, f, input));
        self.first.insert(f, parts_full(boot));
        while self.first.len() as u64 > self.back + 2 {
            self.first.pop_first();
        }
        self.since += 1;
        if self.since < self.every || f < self.back {
            return outs;
        }
        self.since = 0;
        // Back to the point after frame f - back, then play the frames
        // after it again.
        let t = f - self.back;
        let Some(&key) = self.keys.get(&t) else { return outs };
        if !self.rw.frames().any(|k| k == key) {
            return outs;
        }
        if let Err(e) = self.rw.load(boot, key) {
            self.log.push(format!("selfcheck: load failed: {e}"));
            return outs;
        }
        if std::env::var_os("SOR_SPIN_LOG").is_some() {
            let now = boot.chains_text();
            let was = self.first.get(&t).map(|x| x.2.clone()).unwrap_or_default();
            if now != was {
                eprintln!("selfcheck: chains after loading {t} differ from its first play:\n{was}---\n{now}");
            } else {
                eprintln!("selfcheck: loaded {t}");
            }
        }
        let again: Vec<(u64, NetInput)> = self.inputs.iter().filter(|(g, _)| *g > t).copied().collect();
        // The first play's output stays first (its leftovers are handed
        // on); the last replay is the frame shown.
        for (g, i) in again {
            outs.push(self.play(boot, g, i));
            let now = parts_full(boot);
            let Some(was) = self.first.get(&g) else { continue };
            self.checked += 1;
            if now.0 != was.0 {
                self.bad += 1;
                let what: Vec<&str> = ["ram", "plat", "iop", "chains"].iter().zip(now.0.iter().zip(was.0.iter())).filter(|(_, (a, b))| a != b).map(|(n, _)| *n).collect();
                let lines = now.1.chunks(16).zip(was.1.chunks(16)).filter(|(a, b)| a != b).count();
                self.log.push(format!("selfcheck: frame {g} (boot {}) differs when played again {} frames after a rewind: {} ({lines} RAM lines)", boot.frames, g - t, what.join(", ")));
                if now.2 != was.2 {
                    self.log.push(format!("selfcheck: chains first:\n{}selfcheck: chains again:\n{}", was.2, now.2));
                }
                if self.bad <= 12 {
                    let pid = std::process::id();
                    let _ = std::fs::write(format!("selfcheck-{pid}-{g}-first.bin"), &was.1);
                    let _ = std::fs::write(format!("selfcheck-{pid}-{g}-again.bin"), &now.1);
                    let _ = std::fs::write(format!("selfcheck-{pid}-{g}-first.plat"), &was.3);
                    let _ = std::fs::write(format!("selfcheck-{pid}-{g}-again.plat"), &now.3);
                    let _ = std::fs::write(format!("selfcheck-{pid}-{g}-first.iop"), &was.4);
                    let _ = std::fs::write(format!("selfcheck-{pid}-{g}-again.iop"), &now.4);
                }
                // Carry on from what the replay made (the first play's
                // future is gone).
            }
            self.first.insert(g, now);
        }
        outs
    }
}
