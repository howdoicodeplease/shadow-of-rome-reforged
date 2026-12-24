//! Fast rewind: the last few frames kept in memory so the game can be put
//! back a few frames in a millisecond or two (rollback netcode, instant
//! replays), where a full snapshot load takes ~50 ms.
//!
//! Main RAM is the bulk of the state (32 MB) but only a couple of hundred
//! 4 KB pages change in a frame. [`crate::mem::Ram`] marks the pages every
//! write touches; a rewind point keeps the *old* contents of the pages
//! written since the point before (an undo log), plus a shadow copy of RAM
//! as of the newest point. Going back walks the undo logs newest first.
//! Everything else (scratchpad, frame regions, platform, IOP, the guest
//! threads' parked chains, the hooks' own state) is small and copied whole.
//!
//! A rewind point can be taken when a snapshot could (every guest thread
//! parked at a resumable wait, no movie decoding, cards idle); loading one
//! rebuilds the guest threads as a snapshot load does.

use std::any::Any;
use std::collections::VecDeque;

use sor_platform::snapshot::{Reader, Writer};

use crate::mem::RAM_SIZE;
use crate::snap::Parked;
use crate::{Boot, CameraTick, LockOut, OrbitState};

const PAGE: usize = 4096;

/// A page's hash (fast, for desync checks, not cryptographic).
fn page_hash(n: u32, d: &[u8]) -> u64 {
    let mut h: u64 = 0x9e37_79b9_7f4a_7c15 ^ (n as u64).wrapping_mul(0xff51_afd7_ed55_8ccd);
    for c in d.chunks_exact(8) {
        let v = u64::from_le_bytes(c.try_into().expect("8 bytes"));
        h = (h ^ v).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(29);
    }
    h ^ (h >> 31)
}

/// Main RAM's checksum (XOR of every page's hash), from scratch.
pub fn ram_checksum(main: &[u8]) -> u64 {
    main.chunks_exact(PAGE).enumerate().fold(0, |s, (i, d)| s ^ page_hash(i as u32, d))
}

/// Host-side machine state the game's future depends on.
#[derive(Clone)]
struct HostState {
    timers: [u32; 4],
    orbit_state: Option<OrbitState>,
    cam_ticks: [Option<CameraTick>; 2],
    cam_tick_no: u64,
    crowd_latched: u32,
    orbit_aside: bool,
    lock_out: Option<LockOut>,
    first_person: bool,
}

/// One rewind point: the game as it was after frame `frame`.
struct Point {
    frame: u64,
    /// Pages written between the point before and this one, with their
    /// contents as of the point before.
    undo: Vec<(u32, Box<[u8; PAGE]>)>,
    spr: Vec<u8>,
    frame_pages: Vec<(u32, Box<[u8; PAGE]>)>,
    plat: Vec<u8>,
    iop: Vec<u8>,
    chains: Vec<(i32, Parked)>,
    host: HostState,
    hooks: Vec<Option<Box<dyn Any + Send>>>,
    sum: u64,
    /// Debug: all of main RAM, to check a load put every byte back.
    full: Option<Vec<u8>>,
}

/// Costs of the last save and load, for tuning (microseconds, pages).
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub save_us: u64,
    pub save_pages: usize,
    pub load_us: u64,
    pub load_pages: usize,
}

/// The ring of rewind points.
pub struct Rewind {
    cap: usize,
    /// Main RAM as of the newest point.
    shadow: Vec<u8>,
    points: VecDeque<Point>,
    dirty: Vec<u32>,
    /// Platform and IOP state sizes last time (buffers are reserved so
    /// saving never regrows them).
    sizes: (usize, usize),
    /// [`ram_checksum`] of the shadow, kept up to date page by page.
    sum: u64,
    pub stats: Stats,
    /// Debug (`SOR_REWIND_VERIFY`): keep all of RAM per point and report
    /// pages a load did not put back (writes that skipped the marks).
    pub verify: bool,
    /// No point taken yet: the shadow is all zeros, so the first point
    /// must copy every page, whatever an earlier ring left marked.
    fresh: bool,
}

impl Rewind {
    /// Keeps up to `cap` points (frames).
    pub fn new(cap: usize) -> Self {
        Rewind { cap: cap.max(1), shadow: vec![0; RAM_SIZE], points: VecDeque::new(), dirty: Vec::new(), sizes: (0, 0), sum: ram_checksum(&vec![0; RAM_SIZE]), verify: std::env::var_os("SOR_REWIND_VERIFY").is_some(), stats: Stats::default(), fresh: true }
    }

    /// Frames that can be gone back to, oldest first.
    pub fn frames(&self) -> impl Iterator<Item = u64> + '_ {
        self.points.iter().map(|p| p.frame)
    }

    /// Main RAM's checksum at the newest point (see [`ram_checksum`]).
    pub fn checksum(&self) -> u64 {
        self.sum
    }

    pub fn newest(&self) -> Option<u64> {
        self.points.back().map(|p| p.frame)
    }

    /// Forgets every point.
    pub fn clear(&mut self, boot: &mut Boot) {
        self.points.clear();
        // The next point copies all of RAM again (the shadow is stale).
        if let Some(m) = boot.machine() {
            m.ram.mark_all();
        }
    }

    /// Takes a point for the frame just finished (`boot.frames`). Call
    /// between frames. `Err` says why not at this frame; the ring is left
    /// as it was.
    pub fn save(&mut self, boot: &mut Boot) -> Result<(), String> {
        let t = std::time::Instant::now();
        let chains = boot.parked_chains()?;
        let frame = boot.frames;
        let m = boot.m.as_deref_mut().ok_or("machine not at the host")?;
        // A new ring (a second online session after a resync, say) after
        // an earlier one took the marks: without this, pages not written
        // since kept a zero shadow and a later load put zeros back.
        if std::mem::take(&mut self.fresh) {
            m.ram.mark_all();
        }
        m.ram.take_dirty(&mut self.dirty);
        let mut undo = Vec::with_capacity(self.dirty.len());
        for &p in &self.dirty {
            let o = p as usize * PAGE;
            let mut old: Box<[u8; PAGE]> = Box::new([0; PAGE]);
            old.copy_from_slice(&self.shadow[o..o + PAGE]);
            if old[..] != m.ram.main[o..o + PAGE] {
                self.sum ^= page_hash(p, &old[..]) ^ page_hash(p, &m.ram.main[o..o + PAGE]);
                undo.push((p, old));
                self.shadow[o..o + PAGE].copy_from_slice(&m.ram.main[o..o + PAGE]);
            }
        }
        let frame_pages = m.ram.frame_pages().into_iter().map(|(a, p)| (a, Box::new(*p))).collect();
        let t_ram = t.elapsed();
        let mut w = Writer::new();
        w.buf.reserve(self.sizes.0);
        m.plat.save_state(&mut w);
        let plat = w.buf;
        let t_plat = t.elapsed();
        let mut w = Writer::new();
        w.buf.reserve(self.sizes.1);
        m.plat.iop.save_state(&mut w);
        let iop = w.buf;
        self.sizes = (plat.len() + 4096, iop.len() + 4096);
        let t_iop = t.elapsed();
        let host = HostState {
            timers: m.timers,
            orbit_state: m.orbit_state,
            cam_ticks: m.cam_ticks,
            cam_tick_no: m.cam_tick_no,
            crowd_latched: m.crowd_latched,
            orbit_aside: m.orbit_aside,
            lock_out: m.lock_out,
            first_person: m.first_person,
        };
        let hooks = m.hooks.as_ref().map(|h| h.rewind_save()).unwrap_or_default();
        // A point for a frame already in the ring replaces it and every
        // later one (saved again without a load between). Their undo logs
        // still lead back to the point before them: merged into this one,
        // the oldest content of a page winning.
        let mut merged: Vec<(u32, Box<[u8; PAGE]>)> = Vec::new();
        while self.points.back().is_some_and(|p| p.frame >= frame) {
            let q = self.points.pop_back().expect("point");
            let mut later = std::mem::replace(&mut merged, q.undo);
            let seen: std::collections::HashSet<u32> = merged.iter().map(|(p, _)| *p).collect();
            later.retain(|(p, _)| !seen.contains(p));
            merged.extend(later);
        }
        if !merged.is_empty() {
            let seen: std::collections::HashSet<u32> = merged.iter().map(|(p, _)| *p).collect();
            undo.retain(|(p, _)| !seen.contains(p));
            merged.extend(undo);
            undo = merged;
        }
        self.stats.save_pages = undo.len();
        self.points.push_back(Point { frame, undo, spr: m.ram.spr.clone(), frame_pages, plat, iop, chains, host, hooks, sum: self.sum, full: self.verify.then(|| m.ram.main.clone()) });
        while self.points.len() > self.cap {
            self.points.pop_front();
        }
        // The oldest point's undo log leads to a point no longer kept.
        if let Some(p) = self.points.front_mut() {
            p.undo = Vec::new();
        }
        self.stats.save_us = t.elapsed().as_micros() as u64;
        if std::env::var_os("SOR_REWIND_PROF").is_some() {
            eprintln!("REWINDPROF save chains+ram {t_ram:?} plat {:?} iop {:?} rest {:?} pages {}", t_plat - t_ram, t_iop - t_plat, t.elapsed() - t_iop, self.stats.save_pages);
        }
        Ok(())
    }

    /// Puts the game back to how it was after `frame` (a frame in
    /// [`Rewind::frames`]); later points are dropped. On error nothing
    /// has changed.
    pub fn load(&mut self, boot: &mut Boot, frame: u64) -> Result<(), String> {
        let t = std::time::Instant::now();
        let Some(at) = self.points.iter().position(|p| p.frame == frame) else {
            return Err(format!("frame {frame} is not kept"));
        };
        let m = boot.m.as_deref_mut().ok_or("machine not at the host")?;
        // Decode the platform first: a bad buffer leaves the game alone.
        let p = &self.points[at];
        m.plat.load_state(&mut Reader::new(&p.plat)).map_err(|e| format!("platform: {e}"))?;
        if let Some(c) = m.native.as_mut() {
            c.forget_elide();
            m.plat.hw.set_tracking(true);
        }
        let t_plat = t.elapsed();
        m.plat.iop.load_state(&mut Reader::new(&p.iop)).map_err(|e| format!("iop: {e}"))?;
        let t_iop = t.elapsed();
        // Back to the newest point: pages written since it.
        m.ram.take_dirty(&mut self.dirty);
        let mut pages = 0;
        for &pg in &self.dirty {
            let o = pg as usize * PAGE;
            m.ram.main[o..o + PAGE].copy_from_slice(&self.shadow[o..o + PAGE]);
            pages += 1;
        }
        // Then undo point by point down to `at`.
        while self.points.len() > at + 1 {
            let q = self.points.pop_back().expect("point");
            for (pg, old) in &q.undo {
                let o = *pg as usize * PAGE;
                m.ram.main[o..o + PAGE].copy_from_slice(&old[..]);
                self.shadow[o..o + PAGE].copy_from_slice(&old[..]);
                pages += 1;
            }
        }
        let p = &self.points[at];
        if std::env::var_os("SOR_REWIND_CHAINS").is_some() {
            let c: Vec<String> = p.chains.iter().map(|(t, c)| format!("t{t}: {}", c.chain())).collect();
            eprintln!("REWIND load {frame}: {}", c.join(" | "));
        }
        self.sum = p.sum;
        m.ram.spr.copy_from_slice(&p.spr);
        m.ram.set_frame_pages(p.frame_pages.iter().map(|(a, q)| (*a, Box::new(**q))).collect());
        let h = p.host.clone();
        m.timers = h.timers;
        m.orbit_state = h.orbit_state;
        m.cam_ticks = h.cam_ticks;
        m.cam_tick_no = h.cam_tick_no;
        m.crowd_latched = h.crowd_latched;
        m.orbit_aside = h.orbit_aside;
        m.lock_out = h.lock_out;
        m.first_person = h.first_person;
        if let Some(hk) = m.hooks.as_mut() {
            hk.rewind_load(&p.hooks);
        }
        if let Some(full) = &self.points[at].full {
            let bad: Vec<usize> = (0..RAM_SIZE / PAGE).filter(|&i| full[i * PAGE..(i + 1) * PAGE] != m.ram.main[i * PAGE..(i + 1) * PAGE]).collect();
            if !bad.is_empty() {
                eprintln!("REWIND-VERIFY load to {}: {} pages not put back: {:x?}", frame, bad.len(), bad.iter().take(16).map(|p| p * PAGE).collect::<Vec<_>>());
            }
        }
        m.log.clear();
        boot.frames = p.frame;
        let chains = p.chains.clone();
        let t_rest = t.elapsed();
        boot.respawn(chains);
        self.stats.load_pages = pages;
        self.stats.load_us = t.elapsed().as_micros() as u64;
        if std::env::var_os("SOR_REWIND_PROF").is_some() {
            eprintln!("REWINDPROF load plat {t_plat:?} iop {:?} ram+rest {:?} threads {:?} pages {pages}", t_iop - t_plat, t_rest - t_iop, t.elapsed() - t_rest);
        }
        Ok(())
    }
}

impl Boot {
    /// Whether a rewind point could be taken now (`Err` says why not).
    pub fn rewind_ready(&self) -> Result<(), String> {
        self.parked_chains().map(|_| ())
    }
}

/// Online play: what a joining player starts from.
const NET_MAGIC: &[u8; 8] = b"SORNET01";

impl Boot {
    /// The game now plus the hooks' state, for a player joining online
    /// (see [`Boot::net_restore`]). `Err` when a snapshot cannot be taken
    /// at this frame.
    pub fn net_snapshot(&mut self) -> Result<Vec<u8>, String> {
        let game = self.snapshot()?;
        let hooks = self.machine().and_then(|m| m.hooks.as_ref().map(|h| h.net_save())).unwrap_or_default();
        let mut w = sor_platform::Writer::new();
        w.buf.extend_from_slice(NET_MAGIC);
        w.bytes(&game);
        w.bytes(&hooks);
        Ok(w.buf)
    }

    /// Loads [`Boot::net_snapshot`]'s bytes. The memory cards are taken
    /// as the host's (for this session's game only: nothing is written to
    /// this PC's saves unless the caller does).
    pub fn net_restore(&mut self, data: &[u8]) -> Result<(), String> {
        if data.len() < 8 || &data[..8] != NET_MAGIC {
            return Err("not an online start".into());
        }
        let mut r = sor_platform::Reader::new(&data[8..]);
        let game = r.bytes().map_err(|e| format!("{e:?}"))?;
        let hooks = r.bytes().map_err(|e| format!("{e:?}"))?;
        self.restore(&game).map_err(|e| format!("{e:?}"))?;
        if let Some(h) = self.machine().and_then(|m| m.hooks.as_mut()) {
            h.net_load(&hooks)?;
        }
        self.net_align();
        Ok(())
    }

    /// Host-side machine fields a snapshot does not carry, set alike on
    /// both sides as a session starts (the host calls this right after
    /// [`Boot::net_snapshot`]; [`Boot::net_restore`] calls it).
    pub fn net_align(&mut self) {
        if let Some(m) = self.machine() {
            m.orbit_state = None;
            m.cam_ticks = [None, None];
            m.cam_tick_no = 0;
            m.lock_out = None;
            m.crowd_latched = 0;
            m.orbit_aside = false;
            m.trial_asks = [0; 4];
            m.skip_event = false;
        }
    }
}

/// Debug: hashes of the state beside main RAM (scratchpad, platform, IOP,
/// hooks for a joining player, host fields), to find which part of a
/// rollback went wrong.
pub fn deep_hashes(boot: &mut Boot) -> [u64; 5] {
    use std::hash::{Hash, Hasher};
    let h = |b: &[u8]| {
        let mut s = std::collections::hash_map::DefaultHasher::new();
        b.hash(&mut s);
        s.finish()
    };
    let Some(m) = boot.machine() else { return [0; 5] };
    let mut w = Writer::new();
    m.plat.save_state(&mut w);
    let plat = h(&w.buf);
    let mut w = Writer::new();
    m.plat.iop.save_state(&mut w);
    let iop = h(&w.buf);
    let hooks = h(&m.hooks.as_ref().map(|x| x.net_save()).unwrap_or_default());
    let host = h(format!("{:?} {:?} {:?} {} {} {:?} {} {}", m.timers, m.orbit_state, m.cam_ticks, m.cam_tick_no, m.crowd_latched, m.lock_out, m.first_person, m.orbit_aside).as_bytes());
    [h(&m.ram.spr), plat, iop, hooks, host]
}
