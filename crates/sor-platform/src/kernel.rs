//! The EE kernel: threads, semaphores, alarms and interrupt masks.
//!
//! This is a model of the kernel's *state and scheduling decisions*, not of
//! a CPU. The platform answers each kernel call the game makes (with the
//! value the real kernel returns) and then says which guest thread must run
//! next ([`Kernel::running`]). The runtime owns the host execution contexts
//! and switches when that answer changes.
//!
//! Scheduling follows the EE kernel: strict priority (a lower number is a
//! higher priority), first-come first-served within a priority, no time
//! slicing. A thread that becomes ready with a higher priority than the
//! running one preempts it at once, except from interrupt context
//! (`iSignalSema`, alarm and VSync handlers), where the switch happens when
//! the handler returns.
//!
//! Time only moves at VBlank: one sim tick is one field, 262 or 263 HSync
//! lines alternately (NTSC, 525 lines a frame), and alarms count in HSync.
//! Nothing here reads a host clock.

use std::collections::{BTreeMap, VecDeque};

use crate::mem::GuestMem;
use crate::snapshot::{Reader, SnapError, Snapshot, Writer};

/// Errors the kernel reports through negative results.
pub const KE_ERROR: i32 = -1;

/// The thread the kernel starts the ELF on.
pub const MAIN_THREAD: i32 = 1;
/// Priority of the main thread at boot. The game's `classSYSTEM::init`
/// sets its own priority with `ChangeThreadPriority` before it starts any
/// thread, so this only matters until then.
pub const MAIN_PRIORITY: i32 = 1;
/// Highest thread id the kernel hands out (the EE has 256 slots).
pub const MAX_THREADS: i32 = 256;
/// Most semaphores the EE kernel allows.
pub const MAX_SEMAS: i32 = 256;

/// HSync lines in each of the two NTSC fields.
pub const HSYNC_PER_FIELD: [u64; 2] = [263, 262];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadStatus {
    Dormant,
    Ready,
    Running,
    Waiting,
    Suspended,
    WaitSuspended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitOn {
    /// `SleepThread`, until `WakeupThread`.
    Sleep,
    /// `WaitSema` on this semaphore id.
    Sema(i32),
    /// Until the next VBlank (`sceGsSyncV`, a VSync wait in the libraries).
    VBlank,
    /// `sceSifRpcLoop`: the thread serves RPC requests from the IOP; the
    /// platform runs requests itself, so the thread never wakes.
    RpcLoop,
}

/// `ThreadParam` as `CreateThread` reads it (`attr`/`option` kept as given).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ThreadParam {
    pub entry: u32,
    pub stack: u32,
    pub stack_size: u32,
    pub gp: u32,
    pub init_priority: i32,
    pub attr: u32,
    pub option: u32,
}

impl ThreadParam {
    /// Reads the guest `ThreadParam` at `addr`: status +0, entry +4, stack
    /// +8, stackSize +0xc, gpReg +0x10, initPriority +0x14,
    /// currentPriority +0x18, attr +0x1c, option +0x20.
    pub fn read(m: &mut dyn GuestMem, addr: u32) -> Self {
        ThreadParam {
            entry: m.read_u32(addr.wrapping_add(4)),
            stack: m.read_u32(addr.wrapping_add(8)),
            stack_size: m.read_u32(addr.wrapping_add(0xc)),
            gp: m.read_u32(addr.wrapping_add(0x10)),
            init_priority: m.read_u32(addr.wrapping_add(0x14)) as i32,
            attr: m.read_u32(addr.wrapping_add(0x1c)),
            option: m.read_u32(addr.wrapping_add(0x20)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub param: ThreadParam,
    pub status: ThreadStatus,
    pub priority: i32,
    pub wait: Option<WaitOn>,
    pub wakeup_count: i32,
    /// Argument given to `StartThread`.
    pub arg: u32,
    /// Bumped each time the thread is (re)started, so the runtime can tell a
    /// restart from a resume.
    pub generation: u32,
    /// Order in which the thread became ready (FIFO within a priority).
    ready_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sema {
    pub count: i32,
    pub max: i32,
    pub init: i32,
    pub attr: u32,
    pub option: u32,
    /// Threads waiting, in arrival order.
    pub waiters: VecDeque<i32>,
}

/// An alarm set with `SetAlarm`: calls `handler(id, time, arg)` in
/// interrupt context once `fire_at` HSync lines have passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alarm {
    pub id: i32,
    pub time: u16,
    pub fire_at: u64,
    pub handler: u32,
    pub arg: u32,
}

/// A guest function the runtime must call in interrupt context, with
/// these integer arguments, before the next thread runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandlerCall {
    pub addr: u32,
    pub args: Vec<u32>,
    pub gp: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kernel {
    pub threads: BTreeMap<i32, Thread>,
    pub semas: BTreeMap<i32, Sema>,
    pub alarms: Vec<Alarm>,
    current: i32,
    next_tid: i32,
    next_sid: i32,
    next_alarm: i32,
    ready_counter: u64,
    /// HSync lines since boot.
    pub hsync: u64,
    /// VBlanks since boot.
    pub vblanks: u64,
    /// INTC mask (bit per cause; 0 = GS, 2 = VBlank start...).
    pub intc_mask: u32,
    /// Depth of interrupt handlers being run: no rescheduling while > 0.
    in_interrupt: u32,
    /// Handler calls queued for the runtime.
    pending_handlers: VecDeque<HandlerCall>,
    /// The game's `$gp`, for handler calls.
    pub gp: u32,
}

impl Default for Kernel {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Kernel {
    /// A kernel with only the main thread, running.
    pub fn new(gp: u32) -> Self {
        let mut threads = BTreeMap::new();
        threads.insert(
            MAIN_THREAD,
            Thread {
                param: ThreadParam {
                    gp,
                    init_priority: MAIN_PRIORITY,
                    ..ThreadParam::default()
                },
                status: ThreadStatus::Running,
                priority: MAIN_PRIORITY,
                wait: None,
                wakeup_count: 0,
                arg: 0,
                generation: 0,
                ready_seq: 0,
            },
        );
        Kernel {
            threads,
            semas: BTreeMap::new(),
            alarms: Vec::new(),
            current: MAIN_THREAD,
            next_tid: MAIN_THREAD + 1,
            next_sid: 0,
            next_alarm: 0,
            ready_counter: 1,
            hsync: 0,
            vblanks: 0,
            intc_mask: 0,
            in_interrupt: 0,
            pending_handlers: VecDeque::new(),
            gp,
        }
    }

    /// The thread that runs now.
    pub fn running(&self) -> i32 {
        self.current
    }

    pub fn thread(&self, id: i32) -> Option<&Thread> {
        self.threads.get(&id)
    }

    /// True when no thread can run until time moves (every thread waits).
    pub fn idle(&self) -> bool {
        !self
            .threads
            .values()
            .any(|t| matches!(t.status, ThreadStatus::Ready | ThreadStatus::Running))
    }

    /// Next handler call the runtime must make, if any.
    pub fn take_handler(&mut self) -> Option<HandlerCall> {
        self.pending_handlers.pop_front()
    }

    /// Runtime: entering / leaving a guest interrupt handler.
    pub fn enter_interrupt(&mut self) {
        self.in_interrupt += 1;
    }
    pub fn leave_interrupt(&mut self) {
        self.in_interrupt = self.in_interrupt.saturating_sub(1);
        self.reschedule();
    }

    fn make_ready(&mut self, id: i32) {
        let seq = self.ready_counter;
        self.ready_counter += 1;
        if let Some(t) = self.threads.get_mut(&id) {
            t.status = match t.status {
                ThreadStatus::WaitSuspended => ThreadStatus::Suspended,
                _ => ThreadStatus::Ready,
            };
            t.wait = None;
            t.ready_seq = seq;
        }
    }

    fn block_current(&mut self, on: WaitOn) {
        if let Some(t) = self.threads.get_mut(&self.current) {
            t.status = ThreadStatus::Waiting;
            t.wait = Some(on);
        }
        self.reschedule();
    }

    /// Picks the thread to run: the running thread keeps the CPU unless a
    /// ready thread has a strictly higher priority or it stopped running.
    fn reschedule(&mut self) {
        if self.in_interrupt > 0 {
            return;
        }
        let best = self
            .threads
            .iter()
            .filter(|(_, t)| t.status == ThreadStatus::Ready)
            .min_by_key(|(_, t)| (t.priority, t.ready_seq))
            .map(|(&id, t)| (id, t.priority));
        let cur_runs = self
            .threads
            .get(&self.current)
            .is_some_and(|t| t.status == ThreadStatus::Running);
        match best {
            Some((id, pri)) => {
                let cur_pri = self
                    .threads
                    .get(&self.current)
                    .map_or(i32::MAX, |t| t.priority);
                if !cur_runs || pri < cur_pri {
                    if cur_runs {
                        // Preempted: back to the head of its priority's
                        // queue, as the EE kernel does.
                        let cur = self.current;
                        if let Some(t) = self.threads.get_mut(&cur) {
                            t.status = ThreadStatus::Ready;
                            t.ready_seq = 0;
                        }
                    }
                    if let Some(t) = self.threads.get_mut(&id) {
                        t.status = ThreadStatus::Running;
                    }
                    self.current = id;
                }
            }
            None => {
                // Nothing else ready: the current thread keeps running, or
                // the CPU idles (`current` still names the last thread).
            }
        }
    }

    // ---- threads -------------------------------------------------------

    /// `CreateThread(param)`: returns the new id, or -1.
    pub fn create_thread(&mut self, p: ThreadParam) -> i32 {
        if self.threads.len() as i32 >= MAX_THREADS || p.entry == 0 {
            return KE_ERROR;
        }
        // Like the EE kernel, an id is a slot in the thread table: the
        // lowest free one, so ids come back after `DeleteThread`. (Handing
        // out ever-growing ids ran the game out of per-thread frame regions
        // after about 55 thread creations, ~11 minutes of play.)
        let Some(id) = (MAIN_THREAD + 1..MAX_THREADS).find(|i| !self.threads.contains_key(i)) else {
            return KE_ERROR;
        };
        // `next_tid` now counts creations; it seeds the start generation so
        // a reused id never repeats an earlier thread's generation (the
        // runtime tells a new thread from an old one by it).
        let seed = (self.next_tid as u32) << 16;
        self.next_tid = self.next_tid.wrapping_add(1);
        self.threads.insert(
            id,
            Thread {
                param: p,
                status: ThreadStatus::Dormant,
                priority: p.init_priority,
                wait: None,
                wakeup_count: 0,
                arg: 0,
                generation: seed,
                ready_seq: 0,
            },
        );
        id
    }

    /// `StartThread(id, arg)`: a dormant thread becomes ready at its
    /// initial priority.
    pub fn start_thread(&mut self, id: i32, arg: u32) -> i32 {
        match self.threads.get_mut(&id) {
            Some(t) if t.status == ThreadStatus::Dormant => {
                t.arg = arg;
                t.priority = t.param.init_priority;
                t.wakeup_count = 0;
                t.generation = t.generation.wrapping_add(1);
            }
            _ => return KE_ERROR,
        }
        self.make_ready(id);
        self.reschedule();
        id
    }

    /// `TerminateThread(id)`: another thread back to dormant.
    pub fn terminate_thread(&mut self, id: i32) -> i32 {
        if id == self.current {
            return KE_ERROR;
        }
        let Some(t) = self.threads.get_mut(&id) else {
            return KE_ERROR;
        };
        if t.status == ThreadStatus::Dormant {
            return KE_ERROR;
        }
        if let Some(WaitOn::Sema(s)) = t.wait {
            if let Some(sema) = self.semas.get_mut(&s) {
                sema.waiters.retain(|&w| w != id);
            }
        }
        let t = self.threads.get_mut(&id).expect("checked above");
        t.status = ThreadStatus::Dormant;
        t.wait = None;
        id
    }

    /// `DeleteThread(id)`: only a dormant thread.
    pub fn delete_thread(&mut self, id: i32) -> i32 {
        match self.threads.get(&id) {
            Some(t) if t.status == ThreadStatus::Dormant && id != MAIN_THREAD => {
                self.threads.remove(&id);
                id
            }
            _ => KE_ERROR,
        }
    }

    /// `ExitThread`: the running thread becomes dormant.
    pub fn exit_thread(&mut self) {
        let cur = self.current;
        if let Some(t) = self.threads.get_mut(&cur) {
            t.status = ThreadStatus::Dormant;
            t.wait = None;
        }
        self.reschedule();
    }

    /// `GetThreadId()`.
    pub fn get_thread_id(&self) -> i32 {
        self.current
    }

    /// `ChangeThreadPriority(id, pri)` (id 0 = self): returns the old
    /// priority.
    pub fn change_priority(&mut self, id: i32, pri: i32) -> i32 {
        let id = if id == 0 { self.current } else { id };
        let seq = self.ready_counter;
        let Some(t) = self.threads.get_mut(&id) else {
            return KE_ERROR;
        };
        if !(0..128).contains(&pri) {
            return KE_ERROR;
        }
        let old = t.priority;
        t.priority = pri;
        if t.status == ThreadStatus::Ready {
            t.ready_seq = seq;
            self.ready_counter += 1;
        }
        self.reschedule();
        old
    }

    /// `SleepThread()`: consumes a pending wakeup, or waits for one.
    pub fn sleep_thread(&mut self) -> i32 {
        let cur = self.current;
        let t = self.threads.get_mut(&cur).expect("running thread exists");
        if t.wakeup_count > 0 {
            t.wakeup_count -= 1;
        } else {
            self.block_current(WaitOn::Sleep);
        }
        cur
    }

    /// `WakeupThread(id)` / `iWakeupThread(id)`.
    pub fn wakeup_thread(&mut self, id: i32) -> i32 {
        if id == self.current && self.in_interrupt == 0 {
            return KE_ERROR;
        }
        let Some(t) = self.threads.get_mut(&id) else {
            return KE_ERROR;
        };
        match (t.status, t.wait) {
            (ThreadStatus::Dormant, _) => return KE_ERROR,
            (ThreadStatus::Waiting | ThreadStatus::WaitSuspended, Some(WaitOn::Sleep)) => {
                self.make_ready(id);
                self.reschedule();
            }
            _ => t.wakeup_count += 1,
        }
        id
    }

    /// `SuspendThread(id)`.
    pub fn suspend_thread(&mut self, id: i32) -> i32 {
        if id == self.current {
            return KE_ERROR;
        }
        let Some(t) = self.threads.get_mut(&id) else {
            return KE_ERROR;
        };
        t.status = match t.status {
            ThreadStatus::Ready => ThreadStatus::Suspended,
            ThreadStatus::Waiting => ThreadStatus::WaitSuspended,
            _ => return KE_ERROR,
        };
        id
    }

    /// `ResumeThread(id)`.
    pub fn resume_thread(&mut self, id: i32) -> i32 {
        let seq = self.ready_counter;
        let Some(t) = self.threads.get_mut(&id) else {
            return KE_ERROR;
        };
        match t.status {
            ThreadStatus::Suspended => {
                t.status = ThreadStatus::Ready;
                t.ready_seq = seq;
                self.ready_counter += 1;
            }
            ThreadStatus::WaitSuspended => t.status = ThreadStatus::Waiting,
            _ => return KE_ERROR,
        }
        self.reschedule();
        id
    }

    /// The running thread waits for the next VBlank.
    pub fn wait_vblank(&mut self) {
        self.block_current(WaitOn::VBlank);
    }

    /// The running thread enters `sceSifRpcLoop` and never returns.
    pub fn rpc_loop(&mut self) {
        self.block_current(WaitOn::RpcLoop);
    }

    // ---- semaphores ----------------------------------------------------

    /// `CreateSema(param)`: `SemaParam` is count +0, max_count +4,
    /// init_count +8, wait_threads +0xc, attr +0x10, option +0x14.
    pub fn create_sema(&mut self, m: &mut dyn GuestMem, param: u32) -> i32 {
        if self.semas.len() as i32 >= MAX_SEMAS {
            return KE_ERROR;
        }
        let max = m.read_u32(param.wrapping_add(4)) as i32;
        let init = m.read_u32(param.wrapping_add(8)) as i32;
        let attr = m.read_u32(param.wrapping_add(0x10));
        let option = m.read_u32(param.wrapping_add(0x14));
        if init < 0 || max <= 0 {
            return KE_ERROR;
        }
        let id = self.next_sid;
        self.next_sid += 1;
        self.semas.insert(
            id,
            Sema {
                count: init,
                max,
                init,
                attr,
                option,
                waiters: VecDeque::new(),
            },
        );
        id
    }

    /// `DeleteSema(id)`: waiters are released (their wait fails).
    pub fn delete_sema(&mut self, id: i32) -> i32 {
        let Some(s) = self.semas.remove(&id) else {
            return KE_ERROR;
        };
        for w in s.waiters {
            self.make_ready(w);
        }
        self.reschedule();
        id
    }

    /// `SignalSema(id)` / `iSignalSema(id)`.
    pub fn signal_sema(&mut self, id: i32) -> i32 {
        let Some(s) = self.semas.get_mut(&id) else {
            return KE_ERROR;
        };
        if let Some(w) = s.waiters.pop_front() {
            self.make_ready(w);
            self.reschedule();
        } else if s.count < s.max {
            s.count += 1;
        } else {
            return KE_ERROR;
        }
        id
    }

    /// `WaitSema(id)`.
    pub fn wait_sema(&mut self, id: i32) -> i32 {
        let cur = self.current;
        let Some(s) = self.semas.get_mut(&id) else {
            return KE_ERROR;
        };
        if s.count > 0 {
            s.count -= 1;
        } else {
            s.waiters.push_back(cur);
            self.block_current(WaitOn::Sema(id));
        }
        id
    }

    /// `PollSema(id)`: takes the semaphore if it is free, else -1.
    pub fn poll_sema(&mut self, id: i32) -> i32 {
        match self.semas.get_mut(&id) {
            Some(s) if s.count > 0 => {
                s.count -= 1;
                id
            }
            _ => KE_ERROR,
        }
    }

    // ---- alarms and interrupts -----------------------------------------

    /// `SetAlarm(time, handler, arg)`: returns the alarm id.
    pub fn set_alarm(&mut self, time: u16, handler: u32, arg: u32) -> i32 {
        if handler == 0 || self.alarms.len() >= 64 {
            return KE_ERROR;
        }
        let id = self.next_alarm;
        self.next_alarm = (self.next_alarm + 1) & 0xffff;
        self.alarms.push(Alarm {
            id,
            time,
            fire_at: self.hsync + u64::from(time),
            handler,
            arg,
        });
        id
    }

    /// `DisableIntc(cause)`: 1 if it was enabled, else 0.
    pub fn disable_intc(&mut self, cause: u32) -> i32 {
        let bit = 1u32 << (cause & 31);
        let was = self.intc_mask & bit != 0;
        self.intc_mask &= !bit;
        was as i32
    }

    /// `EnableIntc(cause)`: 1 if it was disabled, else 0.
    pub fn enable_intc(&mut self, cause: u32) -> i32 {
        let bit = 1u32 << (cause & 31);
        let was = self.intc_mask & bit == 0;
        self.intc_mask |= bit;
        was as i32
    }

    /// One VBlank: time moves one field, due alarms are queued as handler
    /// calls (in time order), VBlank waiters become ready. The caller queues
    /// VSync callbacks before calling this so they run first.
    pub fn vblank(&mut self) {
        self.hsync += HSYNC_PER_FIELD[(self.vblanks & 1) as usize];
        self.vblanks += 1;
        let now = self.hsync;
        let mut due: Vec<Alarm> = Vec::new();
        self.alarms.retain(|a| {
            if a.fire_at <= now {
                due.push(*a);
                false
            } else {
                true
            }
        });
        due.sort_by_key(|a| (a.fire_at, a.id));
        for a in due {
            self.pending_handlers.push_back(HandlerCall {
                addr: a.handler,
                args: vec![a.id as u32, u32::from(a.time), a.arg],
                gp: self.gp,
            });
        }
        let waiting: Vec<i32> = self
            .threads
            .iter()
            .filter(|(_, t)| t.wait == Some(WaitOn::VBlank))
            .map(|(&id, _)| id)
            .collect();
        for id in waiting {
            self.make_ready(id);
        }
        self.reschedule();
    }

    /// Queues a guest interrupt handler call (VSync callback and the like).
    pub fn queue_handler(&mut self, addr: u32, args: Vec<u32>) {
        self.pending_handlers.push_back(HandlerCall {
            addr,
            args,
            gp: self.gp,
        });
    }
}

// ---- snapshot ----------------------------------------------------------

const TAG: u32 = u32::from_le_bytes(*b"KRN1");

fn save_status(w: &mut Writer, s: ThreadStatus) {
    w.u8(match s {
        ThreadStatus::Dormant => 0,
        ThreadStatus::Ready => 1,
        ThreadStatus::Running => 2,
        ThreadStatus::Waiting => 3,
        ThreadStatus::Suspended => 4,
        ThreadStatus::WaitSuspended => 5,
    });
}

fn load_status(r: &mut Reader<'_>) -> Result<ThreadStatus, SnapError> {
    Ok(match r.u8()? {
        0 => ThreadStatus::Dormant,
        1 => ThreadStatus::Ready,
        2 => ThreadStatus::Running,
        3 => ThreadStatus::Waiting,
        4 => ThreadStatus::Suspended,
        5 => ThreadStatus::WaitSuspended,
        _ => return Err(SnapError::Invalid("thread status")),
    })
}

fn save_wait(w: &mut Writer, v: Option<WaitOn>) {
    match v {
        None => w.u8(0),
        Some(WaitOn::Sleep) => w.u8(1),
        Some(WaitOn::Sema(s)) => {
            w.u8(2);
            w.i32(s);
        }
        Some(WaitOn::VBlank) => w.u8(3),
        Some(WaitOn::RpcLoop) => w.u8(4),
    }
}

fn load_wait(r: &mut Reader<'_>) -> Result<Option<WaitOn>, SnapError> {
    Ok(match r.u8()? {
        0 => None,
        1 => Some(WaitOn::Sleep),
        2 => Some(WaitOn::Sema(r.i32()?)),
        3 => Some(WaitOn::VBlank),
        4 => Some(WaitOn::RpcLoop),
        _ => return Err(SnapError::Invalid("wait")),
    })
}

impl Snapshot for Kernel {
    fn save(&self, w: &mut Writer) {
        w.section(TAG);
        w.len(self.threads.len());
        for (&id, t) in &self.threads {
            w.i32(id);
            let p = &t.param;
            for v in [
                p.entry,
                p.stack,
                p.stack_size,
                p.gp,
                p.init_priority as u32,
                p.attr,
                p.option,
            ] {
                w.u32(v);
            }
            save_status(w, t.status);
            w.i32(t.priority);
            save_wait(w, t.wait);
            w.i32(t.wakeup_count);
            w.u32(t.arg);
            w.u32(t.generation);
            w.u64(t.ready_seq);
        }
        w.len(self.semas.len());
        for (&id, s) in &self.semas {
            w.i32(id);
            w.i32(s.count);
            w.i32(s.max);
            w.i32(s.init);
            w.u32(s.attr);
            w.u32(s.option);
            w.len(s.waiters.len());
            for &t in &s.waiters {
                w.i32(t);
            }
        }
        w.len(self.alarms.len());
        for a in &self.alarms {
            w.i32(a.id);
            w.u16(a.time);
            w.u64(a.fire_at);
            w.u32(a.handler);
            w.u32(a.arg);
        }
        w.i32(self.current);
        w.i32(self.next_tid);
        w.i32(self.next_sid);
        w.i32(self.next_alarm);
        w.u64(self.ready_counter);
        w.u64(self.hsync);
        w.u64(self.vblanks);
        w.u32(self.intc_mask);
        w.u32(self.in_interrupt);
        w.len(self.pending_handlers.len());
        for h in &self.pending_handlers {
            w.u32(h.addr);
            w.u32(h.gp);
            w.len(h.args.len());
            for &a in &h.args {
                w.u32(a);
            }
        }
        w.u32(self.gp);
    }

    fn load(r: &mut Reader<'_>) -> Result<Self, SnapError> {
        r.section(TAG)?;
        let mut threads = BTreeMap::new();
        for _ in 0..r.len(MAX_THREADS as usize)? {
            let id = r.i32()?;
            let param = ThreadParam {
                entry: r.u32()?,
                stack: r.u32()?,
                stack_size: r.u32()?,
                gp: r.u32()?,
                init_priority: r.u32()? as i32,
                attr: r.u32()?,
                option: r.u32()?,
            };
            let t = Thread {
                param,
                status: load_status(r)?,
                priority: r.i32()?,
                wait: load_wait(r)?,
                wakeup_count: r.i32()?,
                arg: r.u32()?,
                generation: r.u32()?,
                ready_seq: r.u64()?,
            };
            threads.insert(id, t);
        }
        let mut semas = BTreeMap::new();
        for _ in 0..r.len(MAX_SEMAS as usize)? {
            let id = r.i32()?;
            let mut s = Sema {
                count: r.i32()?,
                max: r.i32()?,
                init: r.i32()?,
                attr: r.u32()?,
                option: r.u32()?,
                waiters: VecDeque::new(),
            };
            for _ in 0..r.len(MAX_THREADS as usize)? {
                s.waiters.push_back(r.i32()?);
            }
            semas.insert(id, s);
        }
        let mut alarms = Vec::new();
        for _ in 0..r.len(64)? {
            alarms.push(Alarm {
                id: r.i32()?,
                time: r.u16()?,
                fire_at: r.u64()?,
                handler: r.u32()?,
                arg: r.u32()?,
            });
        }
        let current = r.i32()?;
        let next_tid = r.i32()?;
        let next_sid = r.i32()?;
        let next_alarm = r.i32()?;
        let ready_counter = r.u64()?;
        let hsync = r.u64()?;
        let vblanks = r.u64()?;
        let intc_mask = r.u32()?;
        let in_interrupt = r.u32()?;
        let mut pending_handlers = VecDeque::new();
        for _ in 0..r.len(1024)? {
            let addr = r.u32()?;
            let gp = r.u32()?;
            let mut args = Vec::new();
            for _ in 0..r.len(16)? {
                args.push(r.u32()?);
            }
            pending_handlers.push_back(HandlerCall { addr, args, gp });
        }
        let gp = r.u32()?;
        Ok(Kernel {
            threads,
            semas,
            alarms,
            current,
            next_tid,
            next_sid,
            next_alarm,
            ready_counter,
            hsync,
            vblanks,
            intc_mask,
            in_interrupt,
            pending_handlers,
            gp,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mem::PagedMem;

    fn param(entry: u32, pri: i32) -> ThreadParam {
        ThreadParam {
            entry,
            stack: 0x100_0000,
            stack_size: 0x1000,
            gp: 0x4b_8a70,
            init_priority: pri,
            attr: 0,
            option: 0,
        }
    }

    fn sema(k: &mut Kernel, init: i32, max: i32) -> i32 {
        let mut m = PagedMem::new();
        m.write_u32(0x104, max as u32);
        m.write_u32(0x108, init as u32);
        k.create_sema(&mut m, 0x100)
    }

    #[test]
    fn task_handoff_like_class_task() {
        // classTASK::manager on the main thread (priority 1 after
        // ChangeThreadPriority) starts a task thread at 0x20, which only
        // runs when main waits on the task semaphore.
        let mut k = Kernel::new(0x4b_8a70);
        k.change_priority(0, 1);
        let s = sema(&mut k, 0, 1);
        let t = k.create_thread(param(0x1405c0, 0x20));
        assert_eq!(t, 2);
        assert_eq!(k.start_thread(t, 0), t);
        assert_eq!(k.running(), MAIN_THREAD, "lower priority does not preempt");
        k.wait_sema(s);
        assert_eq!(k.running(), t);
        // classTASK::sleep: SignalSema then SleepThread.
        k.signal_sema(s);
        assert_eq!(k.running(), MAIN_THREAD, "main preempts on signal");
        assert_eq!(k.thread(t).unwrap().status, ThreadStatus::Ready);
        // Main's next WaitSema hands the CPU back; the task then sleeps.
        k.wait_sema(s);
        assert_eq!(k.running(), t);
        k.sleep_thread();
        assert_eq!(k.running(), t, "nothing ready: idle, current unchanged");
        assert!(k.idle());
        // Next tick main is woken (here by the semaphore).
    }

    #[test]
    fn wakeup_before_sleep_is_counted() {
        let mut k = Kernel::new(0);
        let t = k.create_thread(param(0x1000, 0x30));
        k.start_thread(t, 0);
        assert_eq!(k.wakeup_thread(t), t);
        assert_eq!(k.thread(t).unwrap().wakeup_count, 1);
        k.change_priority(0, 0x40); // let t run
        assert_eq!(k.running(), t);
        k.sleep_thread();
        assert_eq!(k.running(), t, "pending wakeup consumed, no wait");
        assert_eq!(k.thread(t).unwrap().wakeup_count, 0);
    }

    #[test]
    fn semaphore_counts_and_poll() {
        let mut k = Kernel::new(0);
        let s = sema(&mut k, 1, 1);
        assert_eq!(k.poll_sema(s), s);
        assert_eq!(k.poll_sema(s), KE_ERROR);
        assert_eq!(k.signal_sema(s), s);
        assert_eq!(k.signal_sema(s), KE_ERROR, "count at max");
        assert_eq!(k.wait_sema(99), KE_ERROR);
    }

    #[test]
    fn fifo_within_priority() {
        let mut k = Kernel::new(0);
        let a = k.create_thread(param(0x1000, 0x10));
        let b = k.create_thread(param(0x2000, 0x10));
        k.start_thread(b, 0);
        k.start_thread(a, 0);
        k.sleep_thread(); // main waits
        assert_eq!(k.running(), b, "b became ready first");
        k.sleep_thread();
        assert_eq!(k.running(), a);
    }

    #[test]
    fn alarms_fire_in_hsync_time_and_interrupts_defer_switch() {
        let mut k = Kernel::new(0x4b_8a70);
        let t = k.create_thread(param(0x1000, 0x10));
        k.start_thread(t, 0);
        k.change_priority(0, 0x40);
        assert_eq!(k.running(), t);
        k.sleep_thread(); // t sleeps; main runs
        assert_eq!(k.running(), MAIN_THREAD);
        let id = k.set_alarm(300, 0x149260, 7);
        k.vblank(); // 263 lines: not yet
        assert!(k.take_handler().is_none());
        k.vblank(); // 525: fires
        let h = k.take_handler().unwrap();
        assert_eq!(h.addr, 0x149260);
        assert_eq!(h.args, vec![id as u32, 300, 7]);
        // The handler calls iWakeupThread(t): no switch until it returns.
        k.enter_interrupt();
        k.wakeup_thread(t);
        assert_eq!(k.running(), MAIN_THREAD);
        k.leave_interrupt();
        assert_eq!(k.running(), t);
    }

    #[test]
    fn vblank_wakes_waiters() {
        let mut k = Kernel::new(0);
        k.wait_vblank();
        assert!(k.idle());
        k.vblank();
        assert_eq!(k.running(), MAIN_THREAD);
        assert_eq!(k.thread(MAIN_THREAD).unwrap().status, ThreadStatus::Running);
    }

    #[test]
    fn terminate_and_delete() {
        let mut k = Kernel::new(0);
        let s = sema(&mut k, 0, 1);
        let t = k.create_thread(param(0x1000, 0x10));
        k.start_thread(t, 0);
        assert_eq!(k.running(), MAIN_THREAD, "main (1) outranks 0x10");
        assert_eq!(k.delete_thread(t), KE_ERROR, "not dormant");
        k.wait_sema(s); // main waits: t runs and waits too
        assert_eq!(k.running(), t);
        k.wait_sema(s);
        assert_eq!(k.semas[&s].waiters.len(), 2);
        k.signal_sema(s); // main first in the queue
        assert_eq!(k.running(), MAIN_THREAD);
        assert_eq!(k.terminate_thread(t), t);
        assert!(k.semas[&s].waiters.is_empty());
        assert_eq!(k.delete_thread(t), t);
        assert!(k.thread(t).is_none());
        assert_eq!(k.start_thread(t, 0), KE_ERROR);
    }

    #[test]
    fn snapshot_round_trip_mid_wait() {
        let mut k = Kernel::new(0x4b_8a70);
        let s = sema(&mut k, 0, 4);
        let t = k.create_thread(param(0x1000, 0x30));
        k.start_thread(t, 9);
        k.set_alarm(1000, 0x2000, 3);
        k.wait_sema(s);
        k.queue_handler(0x1e8f50, vec![0]);
        let bytes = k.to_bytes();
        let back = Kernel::from_bytes(&bytes).unwrap();
        assert_eq!(back, k);
        assert_eq!(back.to_bytes(), bytes);
    }
}
