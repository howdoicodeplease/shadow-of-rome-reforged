//! Reading texture packs for areas the game may go to next, on one thread
//! of its own: nothing of the current area ever waits behind it, and it is
//! not counted in [`super::reading`]. What it has read is kept up to a
//! memory cap until it is needed ([`Ahead::take`]) or no longer wanted.
//!
//! The first time a file is opened it costs far more than decoding it
//! (measured on the PC, Dec 22: 32 ms a PNG against 5 ms once the system has
//! it), so [`TOUCHERS`] threads read the files of the whole list ahead of
//! the decoding, only to have the system keep them. They mostly wait for the
//! disk, and go on past the memory cap: what is not decoded in time is then
//! read quickly by the area itself.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Instant;

use sor_gs::tex::{Replacement, Texture};

use super::Plan;

/// The most memory replacements read ahead may hold (`SOR_AHEAD_MB`).
pub(super) fn cap() -> usize {
    std::env::var("SOR_AHEAD_MB").ok().and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(1024) << 20
}

/// Threads reading the files so that the system has them.
const TOUCHERS: usize = 4;

/// `SOR_AREA_AHEAD_LOG`: says when a list has been read.
fn log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SOR_AREA_AHEAD_LOG").is_some())
}

/// Reads a replacement's files, for the system to keep; how many.
fn touch(colour: Option<&PathBuf>, extra: &[PathBuf], buf: &mut Vec<u8>) -> usize {
    use std::io::Read;
    let beside = colour.map(|c| super::material_map_files(c)).unwrap_or_default();
    let extra = extra.iter().filter(|p| !super::map_kind(p).is_some_and(super::unread));
    let all = colour.into_iter().chain(beside.iter().filter(|m| !super::unread(m.0)).map(|(_, p)| p)).chain(extra);
    all.filter(|p| {
        buf.clear();
        std::fs::File::open(p).and_then(|mut f| f.read_to_end(buf)).is_ok()
    })
    .count()
}

#[derive(Default)]
struct State {
    jobs: VecDeque<Plan>,
    /// The same list's files still to be touched.
    files: VecDeque<(Option<PathBuf>, Vec<PathBuf>)>,
    /// Files touched of this list, how many touchers are at one, since when.
    touched: usize,
    touching: usize,
    since: Option<Instant>,
    /// Asked for by the area itself meanwhile: read there, not here.
    skip: HashSet<u64>,
    /// Counts [`Ahead::clear`]s: results of an older one are dropped.
    gen: u64,
    /// Bytes read and not taken yet, and the most of them.
    held: usize,
    cap: usize,
    /// No longer wanted: freed on the thread (hundreds of MB at times).
    old: Vec<Arc<Replacement>>,
    /// What is left of the lists, freed there too.
    rest: Vec<Vec<Texture>>,
    stop: bool,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    /// For the touchers.
    wake_touch: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn toucher(s: &Shared) {
    let mut buf = Vec::new();
    let mut st = s.lock();
    loop {
        while !st.stop && st.files.is_empty() {
            st = s.wake_touch.wait(st).unwrap_or_else(|e| e.into_inner());
        }
        if st.stop {
            return;
        }
        let Some((colour, extra)) = st.files.pop_front() else { continue };
        st.touching += 1;
        drop(st);
        let n = touch(colour.as_ref(), &extra, &mut buf);
        st = s.lock();
        st.touching -= 1;
        st.touched += n;
        if st.files.is_empty() && st.touching == 0 && log() {
            if let Some(t) = st.since.take() {
                eprintln!(
                    "texture packs ahead: {} files read in {:.0} ms; {} textures still to decode, {} MB decoded",
                    st.touched,
                    t.elapsed().as_secs_f64() * 1000.0,
                    st.jobs.len(),
                    st.held >> 20
                );
            }
        }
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
        let shared = Arc::new(Shared { state: Mutex::new(State { cap, ..State::default() }), wake: Condvar::new(), wake_touch: Condvar::new() });
        let (tx, rx) = channel();
        let s = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("texture packs ahead".into())
            .spawn(move || loop {
                let mut st = s.lock();
                while !st.stop && st.old.is_empty() && st.rest.is_empty() && (st.jobs.is_empty() || st.held >= st.cap) {
                    st = s.wake.wait(st).unwrap_or_else(|e| e.into_inner());
                }
                if st.stop {
                    break;
                }
                let old = (std::mem::take(&mut st.old), std::mem::take(&mut st.rest));
                let job = if st.held < st.cap { st.jobs.pop_front() } else { None };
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
                    st.held += r.bytes();
                    drop(st);
                    if tx.send((gen, plan.id, r)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        for i in 0..TOUCHERS {
            let s = Arc::clone(&shared);
            // Fewer (or none) only makes it slower.
            let _ = std::thread::Builder::new().name(format!("texture files ahead {i}")).spawn(move || toucher(&s));
        }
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
        st.files = st.jobs.iter().map(|p| (p.colour.as_ref().map(|c| c.0.clone()), p.extra.clone().unwrap_or_default())).collect();
        st.touched = 0;
        st.since = Some(Instant::now());
        st.skip.clear();
        st.held = st.held.saturating_sub(gone.iter().map(|r| r.bytes()).sum());
        st.old.extend(gone);
        st.rest.push(rest);
        drop(st);
        self.shared.wake.notify_one();
        self.shared.wake_touch.notify_all();
    }

    /// The most memory it may hold from now on.
    pub(super) fn set_cap(&self, cap: usize) {
        self.shared.lock().cap = cap;
        self.shared.wake.notify_one();
    }

    /// Bytes read and not taken yet.
    pub(super) fn held(&self) -> usize {
        self.shared.lock().held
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
        st.held = st.held.saturating_sub(r.bytes());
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
        st.files.clear();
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
                st.held = st.held.saturating_sub(twice.bytes());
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
        self.shared.wake_touch.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touching_reads_the_colour_its_maps_and_the_extra_ones() {
        let dir = std::env::temp_dir().join(format!("sor-mod-touch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["1.png", "1_normal.png", "2_roughness.png"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let (c, extra) = (dir.join("1.png"), [dir.join("2_roughness.png"), dir.join("gone.png")]);
        assert_eq!(touch(Some(&c), &extra, &mut Vec::new()), 3);
        assert_eq!(touch(None, &extra, &mut Vec::new()), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
