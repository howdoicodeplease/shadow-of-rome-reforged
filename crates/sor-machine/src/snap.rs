//! Snapshot saves: the whole running game captured between two frames and
//! put back later, exactly (save anywhere, quick resume).
//!
//! A snapshot is guest memory (main RAM, scratchpad, the translated frames'
//! regions), the platform's state, the IOP services' state and, for every
//! guest thread, where it is parked. Translated code keeps a thread's call
//! chain on its host stack, so a thread is saved as that chain: each
//! function with the arguments it was entered with, plus what the innermost
//! wait was. Loading starts a new host thread per guest thread that rebuilds
//! its chain through the resume variants of `sor_sim::resume` and waits for
//! its turn where the original waited.
//!
//! A snapshot can only be taken when every parked chain has resume
//! variants, no movie is decoding (decoder state is host state) and the
//! memory cards are idle; [`Boot::snapshot`] says why not otherwise, and
//! the caller tries again on a later frame.

use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

use sor_platform::kernel::ThreadStatus;
use sor_platform::Platform;
use sor_platform::snapshot::{Reader, SnapError, Writer};
use sor_ps2::Ps2F32;

use crate::{describe, guest_thread, Boot, RunState, Sched, Start, HOST_STACK};

/// File magic and layout version.
const MAGIC: &[u8; 8] = b"SORSNAP\0";
const VERSION: u32 = 1;
const TAG_MACHINE: u32 = u32::from_le_bytes(*b"MCH1");
const TAG_THREADS: u32 = u32::from_le_bytes(*b"THR1");
const TAG_IOP: u32 = u32::from_le_bytes(*b"IOP1");
/// Optional last section: the texture table (`vram_tex`). Older snapshots
/// end before it.
const TAG_TEXTURES: u32 = u32::from_le_bytes(*b"TEX1");

/// Room for a snapshot (they are about 36.5 MB).
const SNAPSHOT_ROOM: usize = 40 << 20;

/// Memory for [`Boot::snapshot_into`], every page already handed over.
/// Takes tens of milliseconds: make it on another thread.
pub fn snapshot_room() -> Vec<u8> {
    let mut v = vec![1u8; SNAPSHOT_ROOM];
    v.clear();
    v
}

/// The arguments one guest call was entered with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Args {
    pub int: [u64; 8],
    pub float: [u32; 8],
    pub n_int: u8,
    pub n_float: u8,
}

impl Args {
    #[inline]
    pub fn new(int: &[u64], float: &[Ps2F32]) -> Args {
        // One value at a time: a copy of a length only known at run time is
        // a call to `memcpy`, and every game call comes through here.
        Args {
            int: std::array::from_fn(|i| int.get(i).copied().unwrap_or(0)),
            float: std::array::from_fn(|i| float.get(i).map_or(0, |f| f.to_bits())),
            n_int: int.len().min(8) as u8,
            n_float: float.len().min(8) as u8,
        }
    }
}

/// What a parked guest thread is waiting in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Park {
    /// Not started: waiting for its first turn.
    Fresh,
    /// In a kernel call that already ran and returned this value; the
    /// thread waits for the kernel to pick it again.
    Kernel(u64),
    /// In a spin wait on memory an interrupt sets (the innermost function
    /// is in a read-only loop).
    Spin,
    /// Anywhere else (no snapshot can be taken).
    Other,
}

/// A guest thread's parked call chain.
#[derive(Clone, Debug)]
pub struct Parked {
    pub gen: u32,
    /// Guest function addresses, outermost first; for a kernel wait the
    /// last one is the kernel call.
    pub frames: Vec<u32>,
    pub args: Vec<Args>,
    pub park: Park,
}

impl Parked {
    pub(crate) fn chain(&self) -> String {
        self.frames.iter().map(|&a| describe(a)).collect::<Vec<_>>().join(" > ")
    }

    /// Why this chain cannot be rebuilt, if it cannot.
    fn unresumable(&self) -> Option<String> {
        let n = self.frames.len();
        if n == 0 || self.args.len() != n {
            return Some("empty chain".into());
        }
        let pairs = match self.park {
            Park::Kernel(_) => n - 1,
            Park::Spin => n,
            Park::Fresh | Park::Other => return Some(format!("not at a wait: {}", self.chain())),
        };
        for i in 0..pairs {
            let callee = if i + 1 < n { self.frames[i + 1] } else { sor_sim::resume::SPIN };
            if sor_sim::resume::lookup(self.frames[i], callee).is_none() {
                return Some(format!("no resume variant for {} in {}", describe(self.frames[i]), self.chain()));
            }
        }
        None
    }
}

/// A snapshot failed to load.
#[derive(Debug)]
pub enum LoadError {
    NotASnapshot,
    Version(u32),
    Bad(SnapError),
    /// Taken with a different build: a parked chain names a function this
    /// build cannot resume.
    Incompatible(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::NotASnapshot => write!(f, "not a snapshot file"),
            LoadError::Version(v) => write!(f, "snapshot version {v} is not supported"),
            LoadError::Bad(e) => write!(f, "{e}"),
            LoadError::Incompatible(s) => write!(f, "snapshot from another build: {s}"),
        }
    }
}

impl From<SnapError> for LoadError {
    fn from(e: SnapError) -> Self {
        LoadError::Bad(e)
    }
}

fn save_parked(w: &mut Writer, tid: i32, p: &Parked) {
    w.i32(tid);
    w.u32(p.gen);
    w.len(p.frames.len());
    for (&f, a) in p.frames.iter().zip(&p.args) {
        w.u32(f);
        w.u8(a.n_int);
        w.u8(a.n_float);
        for &v in &a.int {
            w.u64(v);
        }
        for &v in &a.float {
            w.u32(v);
        }
    }
    match p.park {
        Park::Kernel(v) => {
            w.u8(1);
            w.u64(v);
        }
        Park::Spin => w.u8(2),
        Park::Fresh | Park::Other => unreachable!("only resumable chains are saved"),
    }
}

fn load_parked(r: &mut Reader<'_>) -> Result<(i32, Parked), SnapError> {
    let tid = r.i32()?;
    let gen = r.u32()?;
    let n = r.len(256)?;
    let mut frames = Vec::with_capacity(n);
    let mut args = Vec::with_capacity(n);
    for _ in 0..n {
        frames.push(r.u32()?);
        let mut a = Args { n_int: r.u8()?, n_float: r.u8()?, ..Args::default() };
        if a.n_int > 8 || a.n_float > 8 {
            return Err(SnapError::Invalid("argument count"));
        }
        for v in &mut a.int {
            *v = r.u64()?;
        }
        for v in &mut a.float {
            *v = r.u32()?;
        }
        args.push(a);
    }
    let park = match r.u8()? {
        1 => Park::Kernel(r.u64()?),
        2 => Park::Spin,
        _ => return Err(SnapError::Invalid("park")),
    };
    Ok((tid, Parked { gen, frames, args, park }))
}

impl Boot {
    /// Debug: each thread's parked chain as text (online dumps).
    pub fn chains_text(&self) -> String {
        match self.parked_chains() {
            Ok(v) => v.iter().map(|(t, p)| format!("{t}: {:?} gen {} {}\n", p.park, p.gen, p.chain())).collect(),
            Err(e) => format!("not parked: {e}\n"),
        }
    }

    /// Every started guest thread's parked chain, or why a snapshot
    /// (or a rewind point) cannot be taken at this frame.
    pub(crate) fn parked_chains(&self) -> Result<Vec<(i32, Parked)>, String> {
        if !matches!(self.state, RunState::Running) {
            return Err("the game is not running".into());
        }
        let m = self.m.as_deref().ok_or("machine not at the host")?;
        if !m.plat.mpeg.idle() {
            return Err("a movie is playing".into());
        }
        if !m.plat.cards_idle() {
            return Err("the memory card is busy".into());
        }
        if m.movie_forced.is_some() || m.skip_event {
            return Err("a skip is in progress".into());
        }
        if m.in_boot_check || m.quiet_messages {
            return Err("the save folder is being checked".into());
        }
        if m.pc_save.busy() {
            return Err("the game is saving or loading".into());
        }
        if m.difficulty_unsettled {
            return Err("the difficulty is being set up".into());
        }
        let host_threads = self.sched.threads.lock().expect("thread table");
        let parked = self.sched.parked.lock().expect("parked");
        let mut chains: Vec<(i32, Parked)> = Vec::new();
        for (&tid, t) in &m.plat.kernel.threads {
            if t.status == ThreadStatus::Dormant {
                continue;
            }
            // A thread whose host thread was never started (or was started
            // for an older run of it) starts at its entry, as it would.
            let started = host_threads.get(&tid).is_some_and(|(g, _)| *g == t.generation);
            if !started {
                continue;
            }
            let Some(p) = parked.get(&tid).filter(|p| p.gen == t.generation) else {
                return Err(format!("thread {tid} is not parked"));
            };
            if p.park == Park::Fresh {
                continue;
            }
            if let Some(why) = p.unresumable() {
                return Err(format!("thread {tid}: {why}"));
            }
            chains.push((tid, p.clone()));
        }
        drop(parked);
        drop(host_threads);
        Ok(chains)
    }

    /// Takes a snapshot now, between frames. `Err` says why it cannot be
    /// taken at this frame (try again on a later one).
    pub fn snapshot(&mut self) -> Result<Vec<u8>, String> {
        self.snapshot_into(Vec::with_capacity(SNAPSHOT_ROOM))
    }

    /// [`Boot::snapshot`] into memory made before ([`snapshot_room`]):
    /// most of a snapshot's time is the system handing over 36 MB of new
    /// memory page by page.
    pub fn snapshot_into(&mut self, mut buf: Vec<u8>) -> Result<Vec<u8>, String> {
        let chains = self.parked_chains()?;
        let m = self.m.as_deref().ok_or("machine not at the host")?;
        let t0 = std::time::Instant::now();
        buf.clear();
        let mut w = Writer { buf };
        w.buf.extend_from_slice(MAGIC);
        w.u32(VERSION);
        w.u64(self.frames);
        w.section(TAG_MACHINE);
        w.bytes(&m.ram.main);
        w.bytes(&m.ram.spr);
        let pages = m.ram.frame_pages();
        w.len(pages.len());
        for (a, p) in pages {
            w.u32(a);
            w.bytes(&p[..]);
        }
        for t in m.timers {
            w.u32(t);
        }
        let a0 = w.buf.len(); let t1 = t0.elapsed();
        m.plat.save_state(&mut w);
        let a1 = w.buf.len(); let t2 = t0.elapsed();
        w.section(TAG_IOP);
        let mut iop = Writer::new();
        m.plat.iop.save_state(&mut iop);
        w.bytes(&iop.buf);
        w.section(TAG_THREADS);
        w.len(chains.len());
        for (tid, p) in &chains {
            save_parked(&mut w, *tid, p);
        }
        if std::env::var_os("SOR_SNAP_PROF").is_some() { eprintln!("SNAPPROF save ram {a0} B {:?}, plat {} B {:?}, iop+thr {} B total {:?}", t1, a1-a0, t2-t1, w.buf.len()-a1, t0.elapsed()); }
        w.section(TAG_TEXTURES);
        crate::vram_tex::save(&mut w);
        Ok(w.buf)
    }

    /// Puts the game back where `data` was taken, memory cards included.
    /// On error nothing has changed.
    pub fn restore(&mut self, data: &[u8]) -> Result<(), LoadError> {
        self.restore_with(data, false)
    }

    /// Like [`Boot::restore`], but the memory cards keep what they hold
    /// now, so loading a snapshot never rolls back the game's own saves.
    pub fn restore_keep_cards(&mut self, data: &[u8]) -> Result<(), LoadError> {
        self.restore_with(data, true)
    }

    fn restore_with(&mut self, data: &[u8], keep_cards: bool) -> Result<(), LoadError> {
        let t0 = std::time::Instant::now();
        if data.len() < 12 || &data[..8] != MAGIC {
            return Err(LoadError::NotASnapshot);
        }
        let mut r = Reader::new(&data[8..]);
        let v = r.u32()?;
        if v != VERSION {
            return Err(LoadError::Version(v));
        }
        let frames = r.u64()?;
        r.section(TAG_MACHINE)?;
        let main = r.bytes()?;
        let spr = r.bytes()?;
        if main.len() != crate::mem::RAM_SIZE || spr.len() != crate::mem::SPR_SIZE {
            return Err(SnapError::Invalid("memory size").into());
        }
        let n = r.len(1 << 20)?;
        let mut pages = Vec::with_capacity(n);
        for _ in 0..n {
            let a = r.u32()?;
            let b = r.bytes()?;
            let page: Box<[u8; 4096]> = b
                .into_boxed_slice()
                .try_into()
                .map_err(|_| SnapError::Invalid("frame page"))?;
            pages.push((a, page));
        }
        let mut timers = [0u32; 4];
        for t in &mut timers {
            *t = r.u32()?;
        }
        // Everything is decoded and checked before anything is applied, so
        // a bad file leaves the running game alone.
        let mut plat_r = r.clone();
        Platform::new(crate::GAME_GP).load_state(&mut r)?;
        r.section(TAG_IOP)?;
        let iop = r.bytes()?;
        r.section(TAG_THREADS)?;
        let n = r.len(1024)?;
        let mut chains = Vec::with_capacity(n);
        for _ in 0..n {
            let (tid, p) = load_parked(&mut r)?;
            if let Some(why) = p.unresumable() {
                return Err(LoadError::Incompatible(why));
            }
            chains.push((tid, p));
        }
        let td = t0.elapsed();
        // Textures the game loaded before the snapshot (none in older files:
        // the table then fills as the game loads textures again).
        let textures = if r.is_empty() {
            Vec::new()
        } else {
            r.section(TAG_TEXTURES)?;
            crate::vram_tex::load(&mut r)?
        };
        let m = self.m.as_deref_mut().ok_or(LoadError::Bad(SnapError::Invalid("machine busy")))?;
        if keep_cards {
            m.plat.load_state_keep_cards(&mut plat_r)?;
        } else {
            m.plat.load_state(&mut plat_r)?;
        }
        // The loaded hardware starts with DMA tracking off; the native
        // renderer needs it back on, or every native system silently falls
        // back to the GS path after a load.
        if let Some(c) = m.native.as_mut() {
            c.forget_elide();
            m.plat.hw.set_tracking(true);
        }
        let tp = t0.elapsed();
        m.plat.iop.load_state(&mut Reader::new(&iop))?;
        let ti = t0.elapsed();
        m.ram.main.copy_from_slice(&main);
        m.ram.mark_all();
        m.ram.spr.copy_from_slice(&spr);
        m.ram.set_frame_pages(pages);
        m.timers = timers;
        m.log.clear();
        m.skip_event = false;
        m.movie_forced = None;
        m.orbit_state = None;
        // Transient save-step state belongs to the run being replaced
        // (snapshots are only taken with none of it set).
        m.quiet_messages = false;
        m.in_boot_check = false;
        m.difficulty_unsettled = false;
        m.pc_save.clear_transient();
        crate::vram_tex::reset_to(textures);
        self.frames = frames;
        let tr = t0.elapsed();

        self.respawn(chains);
        if std::env::var_os("SOR_SNAP_PROF").is_some() { eprintln!("SNAPPROF load decode {td:?} plat {:?} iop {:?} ram {:?} threads {:?}", tp-td, ti-tp, tr-ti, t0.elapsed()-tr); }
        Ok(())
    }

    /// Ends every guest host thread and starts one per parked chain, each
    /// rebuilding its chain through the resume variants (snapshot loads
    /// and rewinds).
    pub(crate) fn respawn(&mut self, chains: Vec<(i32, Parked)>) {
        // Fresh scheduler: the old guest host threads are told to end and
        // can no longer touch anything this run uses.
        for (_, (_, tx)) in self.sched.threads.lock().expect("thread table").drain() {
            let _ = tx.send(crate::Msg::Die);
        }
        let (htx, hrx) = channel();
        let sched = Arc::new(Sched {
            threads: Mutex::new(HashMap::new()),
            host: htx,
            status: self.sched.status.clone(),
            lenient: self.sched.lenient,
            parked: Mutex::new(HashMap::new()),
        });
        self.sched = Arc::clone(&sched);
        self.rx = hrx;
        let mut threads = sched.threads.lock().expect("thread table");
        for (tid, p) in chains {
            let gen = p.gen;
            let (tx, rx) = channel();
            let s = Arc::clone(&sched);
            let p = Arc::new(p);
            // Parked from the start (a rewind point taken before the
            // thread's own first turn must see this chain, not a gap).
            if std::env::var("SOR_PENDING_CHAIN").as_deref() != Ok("0") {
                sched.parked.lock().expect("parked").insert(tid, Parked { gen, ..(*p).clone() });
            }
            std::thread::Builder::new()
                .name(format!("guest-{tid}"))
                .stack_size(HOST_STACK)
                .spawn(move || guest_thread(s, tid, gen, rx, Start::Resume(p)))
                .expect("spawn guest thread");
            threads.insert(tid, (gen, tx));
        }
    }
}
