//! Trials ([`crate::live`]) beside the game: the pictures between the
//! game's steps cost the host loop almost nothing.
//!
//! [`LiveSide`] keeps two more machines, each on a thread of its own and
//! each holding what the game held after its last step: one for the wide
//! trial (once per 60th), one for the near ones (every picture). A trial
//! only reads that state, works out where things are heading and undoes its
//! writes, so on a machine of its own it gives the same answer bit for bit
//! and never holds up the game. It also keeps answering while the game's
//! real step runs ([`Boot::frame_waiting`]).
//!
//! Keeping them up to date is cheap: after each step the host loop copies
//! only the 4 KB pages of main memory written since the last time
//! ([`crate::mem::Ram::take_side_dirty`]), once, and both threads put that
//! copy into their machines.
//!
//! Use, on the host loop:
//! ```text
//! side.sync(&mut boot);                 // after EVERY step while the option is on
//! side.start(Scope::Wide, 2, set_input);  // once per 60th
//! side.start(Scope::Near, 1, set_input);  // for each picture (2: while the game's step runs)
//! let (ends, stats) = side.take(Scope::Near)?; // waits for the last one started
//! ```

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sor_platform::pad::Pads;

use crate::hooks::Hooks;
use crate::live::{Carry, Poses, Scope, Stats};
use crate::{Boot, CamMouse, CameraTick, LockOut, Machine, OrbitIn, OrbitState};

const PAGE: usize = 4096;
/// A guest thread's frame-region page.
type FramePage = (u32, Box<[u8; PAGE]>);

/// Sets a trial's input: the machine's pads and camera settings (`orbit`,
/// `cam_mouse`, `crowd_latched`), as for [`Boot::live_with`]. Called before
/// each step of the trial with its number: a mouse move or an orbit turn
/// belongs to step 0 only, or it counts twice.
pub type SetInput = Box<dyn FnMut(&mut Machine, u32) + Send>;

/// The state outside guest memory that the game's step reads or changes and
/// a trial starts from.
#[derive(Clone)]
struct Host {
    pads: Pads,
    timers: [u32; 4],
    csr: u64,
    orbit_state: Option<OrbitState>,
    cam_ticks: [Option<CameraTick>; 2],
    cam_tick_no: u64,
    look_from: Option<([f32; 3], [f32; 3])>,
    look_aside: Option<f32>,
    lock_watch: bool,
    lock_out: Option<LockOut>,
    first_person: bool,
    camera_shared: bool,
    orbit: Option<OrbitIn>,
    cam_mouse: Option<CamMouse>,
    crowd_latched: u32,
    live_task: Option<(u32, u64)>,
    live_stack: (i32, u32),
    skip_event: bool,
    trial_asks: [u16; 4],
    /// Whether the effects are wanted ([`crate::live::Poses::fx`]).
    fx: bool,
}

impl Host {
    fn of(m: &Machine) -> Host {
        Host {
            pads: m.plat.pads.clone(),
            timers: m.timers,
            csr: m.plat.hw.csr(),
            orbit_state: m.orbit_state,
            cam_ticks: m.cam_ticks,
            cam_tick_no: m.cam_tick_no,
            look_from: m.look_from,
            look_aside: m.look_aside,
            lock_watch: m.lock_watch,
            lock_out: m.lock_out,
            first_person: m.first_person,
            camera_shared: m.camera_shared,
            orbit: m.orbit,
            cam_mouse: m.cam_mouse,
            crowd_latched: m.crowd_latched,
            live_task: m.live_task,
            live_stack: m.live_stack,
            skip_event: m.skip_event,
            trial_asks: m.trial_asks,
            fx: m.live_fx.is_some(),
        }
    }

    fn put(&self, m: &mut Machine) {
        m.plat.pads = self.pads.clone();
        m.timers = self.timers;
        m.plat.hw.set_csr(self.csr);
        m.orbit_state = self.orbit_state;
        m.cam_ticks = self.cam_ticks;
        m.cam_tick_no = self.cam_tick_no;
        m.look_from = self.look_from;
        m.look_aside = self.look_aside;
        m.lock_watch = self.lock_watch;
        m.lock_out = self.lock_out;
        m.first_person = self.first_person;
        m.camera_shared = self.camera_shared;
        m.orbit = self.orbit;
        m.cam_mouse = self.cam_mouse;
        m.crowd_latched = self.crowd_latched;
        m.live_task = self.live_task;
        m.live_stack = self.live_stack;
        m.ram.given_frames(self.live_stack.0 as u32);
        m.skip_event = self.skip_event;
        m.trial_asks = self.trial_asks;
        if self.fx != m.live_fx.is_some() {
            m.live_fx = self.fx.then(Default::default);
        }
    }
}

/// What changed since the last one.
struct Packet {
    /// Main-RAM pages, by number, and their bytes one after the other.
    pages: Vec<u32>,
    data: Vec<u8>,
    spr: Vec<u8>,
    /// The frames of the guest thread the game's step runs on, where trials
    /// run too: some of the game's pointers into them live on from step to
    /// step.
    own: Vec<FramePage>,
    /// All guest threads' frames. No trial has ever read another thread's
    /// (152 story places), so they are left out until one does ([`Answer`]).
    frames: Vec<FramePage>,
    host: Host,
}

enum Order {
    Sync(Arc<Packet>),
    /// The hooks that run in trials (sent when the game's change).
    Hooks(Hooks),
    Run(Scope, u32, u64, Vec<Carry>, SetInput),
    /// Tests: a hash of main RAM and the scratchpad.
    Hash(Sender<u64>),
}

struct Answer {
    no: u64,
    at: Instant,
    got: Option<(Vec<Poses>, Stats)>,
    carry: Vec<Carry>,
    /// It read a guest thread's frame, which was not copied: the answer is
    /// dropped, and the frames are copied from the next step on.
    wants_frames: bool,
}

struct Worker {
    to: Sender<Order>,
    from: Receiver<Answer>,
    thread: Option<JoinHandle<()>>,
    /// Trials started; the last is the one [`LiveSide::take`] returns.
    started: u64,
    taken: u64,
    /// The newest answer, not taken yet.
    done: Option<Answer>,
    /// When the newest answer was ready.
    at: Option<Instant>,
}

impl Worker {
    fn new(name: &str, proto: &Boot, done: impl Fn() + Send + 'static) -> std::io::Result<Worker> {
        let (to, orders) = channel::<Order>();
        let (back, from) = channel();
        let sched = proto.stand_in().sched;
        let thread = std::thread::Builder::new().name(name.into()).stack_size(64 << 20).spawn(move || {
            sor_sim::rt::set_frame_region(crate::frame_top(0), crate::FRAME_BANDS);
            let mut held = Some(Box::new(Machine::new()));
            let mut with_frames = false;
            while let Ok(o) = orders.recv() {
                match o {
                    Order::Sync(p) => {
                        with_frames = !p.frames.is_empty();
                        if let Some(m) = held.as_mut() {
                            put(m, &p);
                        }
                    }
                    Order::Hooks(h) => {
                        if let Some(m) = held.as_mut() {
                            m.hooks = Some(Box::new(h));
                        }
                    }
                    Order::Run(scope, steps, no, carry, mut input) => {
                        let Some(m) = held.take() else { continue };
                        let (mut m, carry, got) = crate::live::trial(m, &sched, scope, steps, &carry, &mut *input);
                        let wants_frames = m.ram.take_frame_miss() && !with_frames;
                        m.log.clear();
                        held = Some(m);
                        if back.send(Answer { no, at: Instant::now(), carry, got: got.filter(|_| !wants_frames), wants_frames }).is_err() {
                            return;
                        }
                        done();
                    }
                    Order::Hash(tx) => {
                        let _ = tx.send(held.as_ref().map_or(0, |m| ram_hash(m)));
                    }
                }
            }
        })?;
        Ok(Worker { to, from, thread: Some(thread), started: 0, taken: 0, done: None, at: None })
    }
}

impl Worker {
    /// Takes in what the thread has answered; with `wait` until the last
    /// trial started is among it.
    fn poll(&mut self, wait: bool) {
        while self.taken < self.started {
            let Some(a) = (if wait { self.from.recv().ok() } else { self.from.try_recv().ok() }) else { return };
            self.put(a);
        }
    }

    fn put(&mut self, a: Answer) {
        self.taken = a.no;
        self.at = Some(a.at);
        self.done = Some(a);
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Closing the channel ends the thread after what it is doing.
        self.to = channel().0;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn put(m: &mut Machine, p: &Packet) {
    for (&n, d) in p.pages.iter().zip(p.data.chunks_exact(PAGE)) {
        let o = n as usize * PAGE;
        m.ram.main[o..o + PAGE].copy_from_slice(d);
    }
    m.ram.spr.copy_from_slice(&p.spr);
    m.ram.put_frame_pages(&p.own);
    m.ram.put_frame_pages(&p.frames);
    p.host.put(m);
}

/// Of main RAM and the scratchpad.
fn ram_hash(m: &Machine) -> u64 {
    m.ram.main.chunks_exact(8).chain(m.ram.spr.chunks_exact(8)).fold(0xcbf2_9ce4_8422_2325, |h, c| {
        (h ^ u64::from_le_bytes(c.try_into().unwrap_or([0; 8]))).wrapping_mul(0x100_0000_01b3).rotate_left(5)
    })
}

/// What [`LiveSide::sync`] cost, for the overlay and tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct SyncCost {
    pub pages: usize,
    pub us: u64,
}

/// Two machines beside the game that trials run on.
pub struct LiveSide {
    wide: Worker,
    near: Worker,
    /// Packets to use again once both threads are done with them.
    spare: Vec<Arc<Packet>>,
    ready: bool,
    with_frames: bool,
    /// The game's step last synced, and the step the wide trial in hand
    /// started from.
    step: u64,
    wide_step: u64,
    /// What wide trials hand to near ones: the step before the first
    /// entry's.
    carry: (u64, Vec<Carry>),
    /// How many hooks the game had when they were last sent.
    hooks: Option<usize>,
    pub last_sync: SyncCost,
}

impl LiveSide {
    /// Starts the two threads. The first [`LiveSide::sync`] copies all of
    /// the game's memory (32 MB, once). `wide_done` is called on the wide
    /// trials' thread when an answer is there.
    pub fn new(boot: &mut Boot, wide_done: impl Fn() + Send + 'static) -> std::io::Result<LiveSide> {
        if let Some(m) = boot.m.as_mut() {
            m.ram.side_all();
        }
        Ok(LiveSide {
            wide: Worker::new("sor-live-wide", boot, wide_done)?,
            near: Worker::new("sor-live-near", boot, || ())?,
            spare: Vec::new(),
            ready: false,
            with_frames: false,
            step: 0,
            wide_step: 0,
            carry: (0, Vec::new()),
            hooks: None,
            last_sync: SyncCost::default(),
        })
    }

    /// Whether trials can run beside this game as it is: not in co-op or
    /// with VR hands, whose hooks keep state of their own (use
    /// [`Boot::live_with`] then).
    pub fn fits(boot: &Boot) -> bool {
        boot.m.as_ref().is_some_and(|m| m.hooks.as_ref().is_none_or(|h| h.fit_beside()))
    }

    /// Whether the last trial started for `scope` is done, after waiting
    /// `most` for it.
    pub fn done_within(&mut self, scope: Scope, most: Duration) -> bool {
        let w = self.of(scope);
        let end = Instant::now() + most;
        w.poll(false);
        while w.taken < w.started {
            let Ok(a) = w.from.recv_timeout(end.saturating_duration_since(Instant::now())) else { return false };
            w.put(a);
        }
        true
    }

    /// Whether a trial started for `scope` still runs.
    pub fn busy(&mut self, scope: Scope) -> bool {
        let w = self.of(scope);
        w.poll(false);
        w.taken < w.started
    }

    /// When the newest answer for `scope` was ready.
    pub fn ready_at(&mut self, scope: Scope) -> Option<Instant> {
        self.of(scope).at
    }

    fn of(&mut self, scope: Scope) -> &mut Worker {
        if scope == Scope::Near {
            &mut self.near
        } else {
            &mut self.wide
        }
    }

    /// Between steps: hands both machines what the game changed. Call it
    /// after every step, in play or not, so that each copy stays small.
    /// True when trials mean something ([`Boot::live_ready`]) and can run
    /// here ([`LiveSide::fits`]).
    pub fn sync(&mut self, boot: &mut Boot) -> bool {
        let t = Instant::now();
        self.ready = boot.live_ready();
        let frame = boot.frames;
        let Some(m) = boot.m.as_deref_mut() else { return false };
        let n = m.hooks.as_ref().map_or(0, |h| h.len());
        if self.hooks != Some(n) {
            for w in [&self.wide, &self.near] {
                let _ = w.to.send(Order::Hooks(m.hooks.as_ref().map_or_else(Hooks::new, |h| h.beside())));
            }
            self.hooks = Some(n);
        }
        self.ready &= m.hooks.as_ref().is_none_or(|h| h.fit_beside());
        self.step = frame;
        let host = Host::of(m);
        // The oldest packet, if both threads have let go of it.
        let old = self.spare.iter().position(|p| Arc::strong_count(p) == 1).map(|i| self.spare.swap_remove(i));
        let mut p = old.and_then(|a| Arc::try_unwrap(a).ok()).unwrap_or_else(|| Packet { pages: Vec::new(), data: Vec::new(), spr: Vec::new(), own: Vec::new(), frames: Vec::new(), host: host.clone() });
        p.host = host;
        m.ram.take_side_dirty(&mut p.pages);
        p.data.clear();
        p.data.reserve(p.pages.len() * PAGE);
        for &n in &p.pages {
            let o = n as usize * PAGE;
            p.data.extend_from_slice(&m.ram.main[o..o + PAGE]);
        }
        p.spr.clear();
        p.spr.extend_from_slice(&m.ram.spr);
        p.own.clear();
        if self.ready {
            p.own.extend(m.ram.thread_frames(m.live_stack.0 as u32).map(|(n, d)| (n, Box::new(*d))));
        }
        p.frames.clear();
        if self.with_frames {
            p.frames = m.ram.copy_frame_pages();
        }
        // A packet the size of a whole load is not kept for later.
        let keep = p.data.capacity() <= 16 << 20;
        self.last_sync.pages = p.pages.len();
        let p = Arc::new(p);
        for w in [&self.wide, &self.near] {
            let _ = w.to.send(Order::Sync(Arc::clone(&p)));
        }
        if keep && self.spare.len() < 4 {
            self.spare.push(p);
        }
        self.last_sync.us = t.elapsed().as_micros() as u64;
        self.ready
    }

    /// Starts a trial from the last [`LiveSide::sync`]ed step, with the
    /// input `input` sets. False outside play. `Near` has a thread of its
    /// own; `Wide` and `Full` share the other.
    ///
    /// With `steps` 2 it goes on for a second step, and the answer holds
    /// both ends: a picture due while the game's own next step still runs
    /// goes from the first end towards the second, so it need not wait.
    pub fn start(&mut self, scope: Scope, steps: u32, input: SetInput) -> bool {
        if !self.ready {
            return false;
        }
        // The wide trial's word on this step: its own, or while that still
        // runs, the last one's look ahead.
        self.wide.poll(false);
        self.note_wide();
        let mut carry = Vec::new();
        if scope == Scope::Near && self.step >= self.carry.0 {
            carry.extend(self.carry.1.iter().skip((self.step - self.carry.0) as usize).cloned());
        }
        if scope != Scope::Near {
            self.wide_step = self.step;
        }
        let w = self.of(scope);
        w.started += 1;
        w.done = None;
        w.to.send(Order::Run(scope, steps, w.started, carry, input)).is_ok()
    }

    /// Keeps what the wide trial in hand hands on.
    fn note_wide(&mut self) {
        if let Some(a) = self.wide.done.as_mut() {
            if !a.carry.is_empty() {
                self.carry = (self.wide_step, std::mem::take(&mut a.carry));
            }
        }
    }

    /// The answer of the last trial started for `scope`, waiting for it.
    /// `None` when there is none, or it failed.
    pub fn take(&mut self, scope: Scope) -> Option<(Vec<Poses>, Stats)> {
        self.answer(scope, true)
    }

    /// [`LiveSide::take`] without waiting: `None` also while it runs.
    pub fn try_take(&mut self, scope: Scope) -> Option<(Vec<Poses>, Stats)> {
        self.answer(scope, false)
    }

    fn answer(&mut self, scope: Scope, wait: bool) -> Option<(Vec<Poses>, Stats)> {
        let w = self.of(scope);
        w.poll(wait);
        if scope != Scope::Near {
            self.note_wide();
        }
        let w = self.of(scope);
        if w.taken < w.started {
            return None;
        }
        let a = w.done.take()?;
        self.with_frames |= a.wants_frames;
        a.got
    }

    /// Tests: whether both machines hold what the game holds.
    pub fn same_as(&mut self, boot: &mut Boot) -> bool {
        let Some(m) = boot.m.as_deref() else { return false };
        let h = ram_hash(m);
        [&self.wide, &self.near].into_iter().all(|w| {
            let (tx, rx) = channel();
            w.to.send(Order::Hash(tx)).is_ok() && rx.recv() == Ok(h)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mem::{Ram, FRAMES_BASE, FRAME_REGION};

    #[test]
    fn rewind_and_side_each_see_every_page() {
        let mut r = Ram::new();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        r.take_dirty(&mut a);
        r.take_side_dirty(&mut b);
        assert_eq!((a.len(), b.len()), (crate::mem::RAM_PAGES, crate::mem::RAM_PAGES));
        r.write_n::<4>(0x5000, [1; 4]);
        r.take_side_dirty(&mut b);
        assert_eq!(b, [5]);
        r.write_n::<4>(0x9000, [1; 4]);
        r.take_dirty(&mut a);
        assert_eq!(a, [5, 9]);
        r.take_side_dirty(&mut b);
        assert_eq!(b, [9]);
        r.take_side_dirty(&mut b);
        r.take_dirty(&mut a);
        assert!(a.is_empty() && b.is_empty());
        r.side_all();
        r.take_side_dirty(&mut b);
        r.take_dirty(&mut a);
        assert_eq!((a.len(), b.len()), (0, crate::mem::RAM_PAGES));
    }

    #[test]
    fn a_missing_guest_frame_is_noticed() {
        let mut r = Ram::new();
        // The host loop's own region: unwritten locals, nothing missing.
        assert_eq!(r.frame_read::<4>(FRAMES_BASE + 64), Some([0; 4]));
        assert!(!r.take_frame_miss());
        let guest = FRAMES_BASE + FRAME_REGION + 64;
        assert_eq!(r.frame_read::<4>(guest), Some([0; 4]));
        assert!(r.take_frame_miss() && !r.take_frame_miss());
        let mut game = Ram::new();
        game.frame_write::<4>(guest, [1, 2, 3, 4]);
        game.frame_write::<4>(FRAMES_BASE + 64, [9; 4]);
        let pages = game.copy_frame_pages();
        assert_eq!(pages.len(), 1);
        r.put_frame_pages(&pages);
        assert_eq!(r.frame_read::<4>(guest), Some([1, 2, 3, 4]));
        assert!(!r.take_frame_miss());
    }

    #[test]
    fn the_steps_own_thread_is_given() {
        let at = |tid: u32| FRAMES_BASE + tid * FRAME_REGION + 0x1040;
        let mut game = Ram::new();
        game.frame_write::<4>(at(6), [1, 2, 3, 4]);
        game.frame_write::<4>(at(7), [9; 4]);
        let own: Vec<FramePage> = game.thread_frames(6).map(|(n, d)| (n, Box::new(*d))).collect();
        assert_eq!(own.len(), 1);
        let mut side = Ram::new();
        side.given_frames(6);
        side.put_frame_pages(&own);
        assert_eq!(side.frame_read::<4>(at(6)), Some([1, 2, 3, 4]));
        // Not there in the game either; another thread's was never sent.
        assert_eq!(side.frame_read::<4>(at(6) + 0x1000), Some([0; 4]));
        assert!(!side.take_frame_miss());
        side.frame_read::<4>(at(7));
        assert!(side.take_frame_miss());
        // A trial's writes there are undone.
        side.undo_begin();
        side.frame_write::<4>(at(6), [5; 4]);
        side.frame_write::<4>(at(6) + 0x1000, [5; 4]);
        side.undo_all();
        assert_eq!(side.thread_frames(6).map(|p| p.0).collect::<Vec<_>>(), [own[0].0]);
        assert_eq!(side.frame_read::<4>(at(6)), Some([1, 2, 3, 4]));
    }

    #[test]
    fn a_packet_makes_the_copy_equal() {
        let (mut game, mut side) = (Machine::new(), Machine::new());
        game.ram.write_n::<8>(0x1234, [7; 8]);
        game.ram.write_n::<8>(crate::mem::SPR_BASE, [8; 8]);
        game.timers[1] = 5;
        let mut p = Packet { pages: vec![1], data: game.ram.main[PAGE..2 * PAGE].to_vec(), spr: game.ram.spr.clone(), own: vec![], frames: vec![], host: Host::of(&game) };
        put(&mut side, &p);
        assert_eq!(ram_hash(&side), ram_hash(&game));
        assert_eq!(side.timers, game.timers);
        p.data[0] ^= 1;
        put(&mut side, &p);
        assert_ne!(ram_hash(&side), ram_hash(&game));
    }
}
