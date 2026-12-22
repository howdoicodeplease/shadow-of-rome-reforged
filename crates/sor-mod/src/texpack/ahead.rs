//! Reading texture packs for areas the game may go to next, on one thread
//! of its own: nothing of the current area ever waits behind it, and it is
//! not counted in [`super::reading`]. What it has read is kept up to a
//! memory cap until it is needed ([`Ahead::take`]) or no longer wanted.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use sor_gs::tex::{Replacement, Texture};

use super::Plan;

/// The most memory replacements read ahead may hold (`SOR_AHEAD_MB`).
pub(super) fn cap() -> usize {
    std::env::var("SOR_AHEAD_MB").ok().and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(1024) << 20
}

fn bytes(r: &Replacement) -> usize {
    4 * (r.texels.len() + r.maps.iter().map(|m| m.texels.len()).sum::<usize>())
}

#[derive(Default)]
struct State {
    jobs: VecDeque<Plan>,
    /// Asked for by the area itself meanwhile: read there, not here.
    skip: HashSet<u64>,
    /// Counts [`Ahead::clear`]s: results of an older one are dropped.
    gen: u64,
    /// Bytes read and not taken yet.
    held: usize,
    /// No longer wanted: freed on the thread (hundreds of MB at times).
    old: Vec<Arc<Replacement>>,
    /// What is left of the lists, freed there too.
    rest: Vec<Vec<Texture>>,
    stop: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub(super) struct Ahead {
    shared: Arc<Shared>,
    rx: Mutex<Receiver<(u64, u64, Arc<Replacement>)>>,
    done: HashMap<u64, Arc<Replacement>>,
    gen: u64,
}

impl Ahead {
    pub(super) fn new(cap: usize) -> Option<Ahead> {
        let shared = Arc::new(Shared { state: Mutex::default(), wake: Condvar::new() });
        let (tx, rx) = channel();
        let s = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("texture packs ahead".into())
            .spawn(move || loop {
                let mut st = s.lock();
                while !st.stop && st.old.is_empty() && st.rest.is_empty() && (st.jobs.is_empty() || st.held >= cap) {
                    st = s.wake.wait(st).unwrap_or_else(|e| e.into_inner());
                }
                if st.stop {
                    break;
                }
                let old = (std::mem::take(&mut st.old), std::mem::take(&mut st.rest));
                let job = if st.held < cap { st.jobs.pop_front() } else { None };
                let gen = st.gen;
                let job = job.filter(|j| !st.skip.contains(&j.id));
                drop(st);
                drop(old);
                let Some(plan) = job else { continue };
                if let Some(r) = plan.run(false) {
                    let mut st = s.lock();
                    if st.gen != gen {
                        continue;
                    }
                    st.held += bytes(&r);
                    drop(st);
                    if tx.send((gen, plan.id, r)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Ahead { shared, rx: Mutex::new(rx), done: HashMap::new(), gen: 0 })
    }

    /// The new list, most wanted first: what is not on it is dropped
    /// (`rest`: what the list was made from, to be freed).
    pub(super) fn want(&mut self, plans: Vec<Plan>, rest: Vec<Texture>) {
        self.finished();
        let ids: HashSet<u64> = plans.iter().map(|p| p.id).collect();
        let gone: Vec<u64> = self.done.keys().copied().filter(|id| !ids.contains(id)).collect();
        let gone: Vec<Arc<Replacement>> = gone.iter().filter_map(|id| self.done.remove(id)).collect();
        let mut st = self.shared.lock();
        st.jobs = plans.into_iter().filter(|p| !self.done.contains_key(&p.id)).collect();
        st.skip.clear();
        st.held = st.held.saturating_sub(gone.iter().map(|r| bytes(r)).sum());
        st.old.extend(gone);
        st.rest.push(rest);
        drop(st);
        self.shared.wake.notify_one();
    }

    /// The area itself has asked for `id`.
    pub(super) fn skip(&self, id: u64) {
        self.shared.lock().skip.insert(id);
    }

    /// The replacement of `id` if it has been read, handed over.
    pub(super) fn take(&mut self, id: u64) -> Option<Arc<Replacement>> {
        self.finished();
        let r = self.done.remove(&id)?;
        let mut st = self.shared.lock();
        st.held = st.held.saturating_sub(bytes(&r));
        drop(st);
        self.shared.wake.notify_one();
        Some(r)
    }

    /// Drops everything (another texture set was picked).
    pub(super) fn clear(&mut self) {
        self.finished();
        self.gen += 1;
        let mut st = self.shared.lock();
        st.gen = self.gen;
        st.jobs.clear();
        st.held = 0;
        st.old.extend(self.done.drain().map(|(_, r)| r));
        drop(st);
        self.shared.wake.notify_one();
    }

    fn finished(&mut self) {
        let rx = self.rx.lock().unwrap_or_else(|e| e.into_inner());
        for (gen, id, r) in rx.try_iter() {
            if gen != self.gen {
                continue;
            }
            // Read twice (a new list came while it was being read).
            if let Some(twice) = self.done.insert(id, r) {
                let mut st = self.shared.lock();
                st.held = st.held.saturating_sub(bytes(&twice));
            }
        }
    }

    #[cfg(test)]
    pub(super) fn ready(&mut self) -> usize {
        self.finished();
        self.done.len()
    }
}

impl Drop for Ahead {
    fn drop(&mut self) {
        self.shared.lock().stop = true;
        self.shared.wake.notify_one();
    }
}
