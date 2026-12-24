//! Loads that arrive while the game runs, kept off the render thread
//! (hitch-free-loads-v1):
//!
//! - [`LoadBudget`]: texture packs' results (a pack colour's upload, its
//!   material layers, ray tracing's maps, a parallax variant) are turned
//!   into GPU data on the render thread a few at a time: once a frame has
//!   spent `SOR_PACK_BUDGET_MS` (default 2 ms; 0 = no limit, the old way) on
//!   them, the rest wait for the next frame and draw with the game's own
//!   texture meanwhile, exactly as while a pack is still being read.
//! - [`HdLoader`]: detailed and look meshes (`sor_native::hdmesh` files)
//!   read and decoded on worker threads; the game's mesh is drawn until
//!   the detailed one is ready (`SOR_HD_SYNC=1`: read on the render thread
//!   as before).

use sor_fast::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use sor_native::items::{MeshKey, ModelMesh};

/// `SOR_PACK_BUDGET_MS` (default 2.0): None = no limit.
fn budget_limit() -> Option<Duration> {
    static L: std::sync::OnceLock<Option<Duration>> = std::sync::OnceLock::new();
    *L.get_or_init(|| parse_budget(std::env::var("SOR_PACK_BUDGET_MS").ok().as_deref()))
}

fn parse_budget(v: Option<&str>) -> Option<Duration> {
    let ms = v.and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(2.0);
    (ms.is_finite() && ms > 0.0).then(|| Duration::from_secs_f64(ms / 1000.0))
}

/// What kind of load a time is charged to (for the stats line).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Load {
    Pack,
    Hd,
}

#[derive(Default, Clone, Copy, Debug)]
struct Tally {
    items: u64,
    time: Duration,
    worst: Duration,
}

impl Tally {
    fn add(&mut self, d: Duration) {
        self.items += 1;
        self.time += d;
        self.worst = self.worst.max(d);
    }
}

/// The render thread's per-frame time for turning loads into GPU data.
#[derive(Default)]
pub(crate) struct LoadBudget {
    frame: u64,
    spent: Duration,
    /// Tests: the limit regardless of `SOR_PACK_BUDGET_MS`.
    limit: Option<Option<Duration>>,
    pack: Tally,
    hd: Tally,
    deferred: u64,
    stats_frames: u64,
}

impl LoadBudget {
    fn limit(&self) -> Option<Duration> {
        // A load warm-up (`sor_native::warm`): the picture is held, so the
        // packs' results all go to the GPU at once.
        if self.limit.is_none() && sor_native::warm::warming() {
            return None;
        }
        self.limit.unwrap_or_else(budget_limit)
    }

    fn at(&mut self, frame: u64) {
        if frame != self.frame {
            self.frame = frame;
            self.spent = Duration::ZERO;
        }
    }

    /// Whether new work may start in `frame`. False: the frame's budget is
    /// spent; the caller does nothing now (keeps no state) and is asked
    /// again next frame.
    pub(crate) fn open(&mut self, frame: u64) -> bool {
        self.at(frame);
        match self.limit() {
            Some(l) if self.spent >= l => {
                self.deferred += 1;
                false
            }
            _ => true,
        }
    }

    /// Work that ran in `frame` since `t0`.
    pub(crate) fn charge(&mut self, frame: u64, kind: Load, t0: Instant) {
        let d = t0.elapsed();
        self.at(frame);
        self.spent += d;
        match kind {
            Load::Pack => self.pack.add(d),
            Load::Hd => self.hd.add(d),
        }
        crate::prof::load(matches!(kind, Load::Hd) as usize, d.as_nanos() as u64);
    }

    /// Every 120 calls (frames): the stats line, then the counts restart.
    pub(crate) fn stats_line(&mut self) -> Option<String> {
        self.stats_frames += 1;
        if self.stats_frames < 120 {
            return None;
        }
        self.stats_frames = 0;
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let line = format!(
            "loads on render thread: pack {} items {:.1} ms (worst {:.1}), hd {} items {:.1} ms (worst {:.1}), deferred by budget {}",
            self.pack.items,
            ms(self.pack.time),
            ms(self.pack.worst),
            self.hd.items,
            ms(self.hd.time),
            ms(self.hd.worst),
            self.deferred
        );
        self.pack = Tally::default();
        self.hd = Tally::default();
        self.deferred = 0;
        Some(line)
    }
}

/// `SOR_HD_SYNC=1`: detailed meshes read on the render thread (old way).
pub(crate) fn hd_sync() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var("SOR_HD_SYNC").is_ok_and(|v| v.trim() == "1"))
}

/// `SOR_HD_MADE=0`: a detailed mesh is turned into the graphics card's
/// layout and ray tracing's lists on the render thread (the old way).
fn made_on() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var("SOR_HD_MADE").as_deref() != Ok("0"))
}

/// A detailed mesh with the processor's part of its upload done on the
/// worker that read it: 6 to 12 ms of the picture it arrived in before.
pub(crate) struct HdMade {
    /// The mesh it was made from (compared by address).
    pub mesh: Arc<ModelMesh>,
    pub rhi: sor_native_rhi::MadeMesh,
    /// None: ray tracing was off when it was read.
    pub rt: Option<sor_native::rt::game::PreparedModel>,
}

/// One mesh to read: the game's mesh under `key` (content hash `hash`) and
/// the files a mod has for it.
pub(crate) struct HdJob {
    pub key: MeshKey,
    pub ticket: u64,
    pub hash: u64,
    pub looks: u32,
    pub game: Arc<ModelMesh>,
    pub hd: Option<PathBuf>,
    pub has_look: bool,
    pub look: Option<PathBuf>,
    /// Detailed meshes are drawn (a look's is in any case), and ray
    /// tracing wants them too: what [`HdMade`] is made for.
    pub hd_on: bool,
    pub rt_on: bool,
}

/// A finished [`HdJob`].
pub(crate) struct HdDone {
    pub key: MeshKey,
    pub ticket: u64,
    pub hash: u64,
    pub looks: u32,
    pub game: Arc<ModelMesh>,
    pub hd: Option<Arc<ModelMesh>>,
    pub has_look: bool,
    pub look: Option<Arc<ModelMesh>>,
    /// The one of the two that will be drawn, made ready.
    pub made: Option<Arc<HdMade>>,
}

/// Decoded mesh files by path (None: unreadable or damaged), shared by the
/// workers so a mesh sent again is not read again.
type FileCache = Arc<Mutex<HashMap<PathBuf, Option<Arc<ModelMesh>>>>>;

/// What was made of them, by the mesh's address (kept alive by `mesh`).
type MadeCache = Arc<Mutex<HashMap<usize, Arc<HdMade>>>>;

fn make(cache: &MadeCache, mesh: &Arc<ModelMesh>, rt_on: bool) -> Arc<HdMade> {
    let at = Arc::as_ptr(mesh) as usize;
    let lock = || cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(m) = lock().get(&at).filter(|m| m.rt.is_some() || !rt_on) {
        return Arc::clone(m);
    }
    let m = Arc::new(HdMade {
        mesh: Arc::clone(mesh),
        rhi: sor_native_rhi::make_mesh(mesh),
        rt: rt_on.then(|| sor_native::rt::game::prepare_model_mesh(mesh)),
    });
    lock().insert(at, Arc::clone(&m));
    m
}

fn read_mesh(cache: &FileCache, p: &PathBuf) -> Option<Arc<ModelMesh>> {
    if let Some(m) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(p) {
        return m.clone();
    }
    let m = match std::fs::read(p) {
        Ok(b) => match sor_native::hdmesh::decode(&b).filter(|m| m.vertices.len() >= 3) {
            Some(m) => Some(Arc::new(m)),
            None => {
                eprintln!("detailed models: {} is damaged", p.display());
                None
            }
        },
        Err(e) => {
            eprintln!("mods: {}: {e}", p.display());
            None
        }
    };
    cache.lock().unwrap_or_else(|e| e.into_inner()).insert(p.clone(), m.clone());
    m
}

fn run(job: HdJob, cache: &FileCache, made: &MadeCache) -> HdDone {
    let hd = job.hd.as_ref().and_then(|p| read_mesh(cache, p));
    let look = job.look.as_ref().and_then(|p| read_mesh(cache, p));
    let drawn = look.as_ref().or(hd.as_ref().filter(|_| job.hd_on)).filter(|_| made_on());
    let made = drawn.map(|m| make(made, m, job.rt_on));
    HdDone { made, key: job.key, ticket: job.ticket, hash: job.hash, looks: job.looks, game: job.game, hd, has_look: job.has_look, look }
}

/// Worker threads reading mesh files, plus which keys still wait for
/// them: a key sent again or forgotten before its answer comes drops the
/// late answer.
#[derive(Default)]
pub(crate) struct HdLoader {
    tx: Option<Sender<HdJob>>,
    rx: Option<Receiver<HdDone>>,
    /// Keys waiting for an answer, with the ticket they wait for.
    waiting: HashMap<MeshKey, u64>,
    next: u64,
    /// Tests: run jobs on the calling thread.
    inline: bool,
    inline_done: Vec<HdDone>,
    cache: FileCache,
    made: MadeCache,
}

const HD_THREADS: usize = 2;

impl HdLoader {
    fn start(&mut self) -> bool {
        if self.tx.is_some() {
            return true;
        }
        let (tx, jobs) = channel::<HdJob>();
        let (done_tx, rx) = channel();
        let jobs = Arc::new(Mutex::new(jobs));
        for i in 0..HD_THREADS {
            let jobs = Arc::clone(&jobs);
            let done = done_tx.clone();
            let (cache, made) = (Arc::clone(&self.cache), Arc::clone(&self.made));
            let ok = std::thread::Builder::new()
                .name(format!("detailed models {i}"))
                .spawn(move || loop {
                    let job = jobs.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    let Ok(job) = job else { break };
                    if done.send(run(job, &cache, &made)).is_err() {
                        break;
                    }
                })
                .is_ok();
            if !ok && i == 0 {
                return false;
            }
        }
        self.tx = Some(tx);
        self.rx = Some(rx);
        true
    }

    /// Queues `key`'s files; a later answer for the same key replaces an
    /// earlier one still out. Gives the job back when no thread can run it.
    pub(crate) fn ask(&mut self, mut job: HdJob) -> Result<(), HdJob> {
        self.next += 1;
        job.ticket = self.next;
        let key = job.key;
        if self.inline {
            self.waiting.insert(key, job.ticket);
            let d = run(job, &self.cache, &self.made);
            self.inline_done.push(d);
            return Ok(());
        }
        if !self.start() {
            return Err(job);
        }
        let ticket = job.ticket;
        match self.tx.as_ref().map(|tx| tx.send(job)) {
            Some(Ok(())) => {
                self.waiting.insert(key, ticket);
                Ok(())
            }
            Some(Err(e)) => Err(e.0),
            None => unreachable!("started above"),
        }
    }

    /// The mesh under `key` is gone (or replaced by one with no files):
    /// an answer still out for it is dropped.
    pub(crate) fn forget(&mut self, key: &MeshKey) {
        self.waiting.remove(key);
    }

    /// Whether `key` waits for an answer.
    #[cfg(test)]
    pub(crate) fn is_waiting(&self, key: &MeshKey) -> bool {
        self.waiting.contains_key(key)
    }

    /// Lets go of the decoded meshes nothing uses any more.
    pub(crate) fn trim(&mut self) {
        let mut made = self.made.lock().unwrap_or_else(|e| e.into_inner());
        made.retain(|_, m| Arc::strong_count(m) > 1);
        drop(made);
        let mut files = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        files.retain(|_, m| m.as_ref().is_none_or(|m| Arc::strong_count(m) > 1));
    }

    /// Bytes of the decoded meshes and what was made of them (about: twice
    /// the vertices for the graphics card's and ray tracing's copies).
    pub(crate) fn bytes(&self) -> usize {
        let one = |m: &ModelMesh| m.vertices.len() * std::mem::size_of::<sor_native::items::ModelVertex>();
        let files: usize = self.cache.lock().unwrap_or_else(|e| e.into_inner()).values().flatten().map(|m| one(m)).sum();
        files + self.made.lock().unwrap_or_else(|e| e.into_inner()).values().map(|m| 2 * one(&m.mesh)).sum::<usize>()
    }

    /// Answers that arrived for keys still waiting for them.
    /// Meshes being read now.
    pub(crate) fn busy(&self) -> usize {
        self.waiting.len()
    }

    /// The next one (the others stay for a later call).
    pub(crate) fn next_finished(&mut self) -> Option<HdDone> {
        loop {
            let d = if self.inline_done.is_empty() { self.rx.as_ref()?.try_recv().ok()? } else { self.inline_done.remove(0) };
            if self.waiting.get(&d.key) == Some(&d.ticket) {
                self.waiting.remove(&d.key);
                return Some(d);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn finished(&mut self) -> Vec<HdDone> {
        std::iter::from_fn(|| self.next_finished()).collect()
    }

    #[cfg(test)]
    pub(crate) fn inline_for_tests() -> HdLoader {
        HdLoader { inline: true, ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_native::items::ModelVertex;

    #[test]
    fn budget_parses_and_zero_is_unlimited() {
        assert_eq!(parse_budget(None), Some(Duration::from_millis(2)));
        assert_eq!(parse_budget(Some("0")), None);
        assert_eq!(parse_budget(Some(" 4 ")), Some(Duration::from_millis(4)));
        assert_eq!(parse_budget(Some("junk")), Some(Duration::from_millis(2)));
    }

    #[test]
    fn budget_defers_until_the_next_frame() {
        let mut b = LoadBudget { limit: Some(Some(Duration::from_millis(1))), ..Default::default() };
        assert!(b.open(1));
        let t0 = Instant::now() - Duration::from_millis(3);
        b.charge(1, Load::Pack, t0);
        assert!(!b.open(1), "spent: the rest waits");
        assert!(!b.open(1));
        assert!(b.open(2), "a new frame starts with a fresh budget");
        let line = (0..120).find_map(|_| b.stats_line()).expect("a line every 120 frames");
        assert!(line.contains("pack 1 items"), "{line}");
        assert!(line.contains("deferred by budget 2"), "{line}");
    }

    #[test]
    fn no_limit_never_defers() {
        let mut b = LoadBudget { limit: Some(None), ..Default::default() };
        b.charge(1, Load::Hd, Instant::now() - Duration::from_secs(1));
        assert!(b.open(1));
    }

    fn mesh(n: usize) -> ModelMesh {
        ModelMesh {
            batches: vec![n as u32],
            vertices: (0..n)
                .map(|i| ModelVertex { pos: [i as f32, 0.0, 0.0], ..Default::default() })
                .collect(),
            ..Default::default()
        }
    }

    fn key(a: u32) -> MeshKey {
        MeshKey { addr: a, generation: 0 }
    }

    fn job(k: MeshKey, hd: Option<PathBuf>) -> HdJob {
        HdJob { key: k, ticket: 0, hash: 7, looks: 0, game: Arc::new(mesh(3)), hd, has_look: false, look: None, hd_on: true, rt_on: true }
    }

    #[test]
    fn worker_reads_and_drops_stale_or_forgotten() {
        let dir = std::env::temp_dir().join(format!("sor-hd-load-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("0000000000000007.mesh");
        std::fs::write(&p, sor_native::hdmesh::encode(&mesh(12))).unwrap();
        let bad = dir.join("bad.mesh");
        std::fs::write(&bad, b"nope").unwrap();

        // Threads: the answer arrives.
        let mut l = HdLoader::default();
        l.ask(job(key(1), Some(p.clone()))).ok().unwrap();
        let t0 = Instant::now();
        let mut got = Vec::new();
        while got.is_empty() && t0.elapsed() < Duration::from_secs(10) {
            got = l.finished();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].hd.as_ref().map(|m| m.vertices.len()), Some(12));
        assert_eq!(got[0].game.vertices.len(), 3);
        let made = got[0].made.as_ref().expect("made on the worker");
        assert!(made.rt.is_some() && Arc::ptr_eq(&made.mesh, got[0].hd.as_ref().unwrap()));

        let mut l = HdLoader::inline_for_tests();
        // Forgotten before the answer is taken: dropped.
        l.ask(job(key(2), Some(p.clone()))).ok().unwrap();
        l.forget(&key(2));
        assert!(l.finished().is_empty());
        // Sent again: only the newest answer counts.
        l.ask(job(key(3), Some(bad.clone()))).ok().unwrap();
        l.ask(job(key(3), Some(p.clone()))).ok().unwrap();
        let d = l.finished();
        assert_eq!(d.len(), 1);
        assert!(d[0].hd.is_some(), "the newer job's file");
        assert!(!l.is_waiting(&key(3)));
        // A damaged file gives no mesh (the game's is kept).
        l.ask(job(key(4), Some(bad))).ok().unwrap();
        let d = l.finished();
        assert_eq!(d.len(), 1);
        assert!(d[0].hd.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
