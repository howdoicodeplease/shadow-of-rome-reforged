//! The guest threads as fibers: one host thread runs them all, one at a
//! time, each on a stack of its own.
//!
//! The PS2 kernel only ever runs one thread, and the machine passes from
//! one to the next about ten times a frame. With a host thread for each,
//! every pass woke a sleeping host thread, often on another core. Here a
//! pass between guest threads is a jump to another stack; only the passes
//! between the host loop and the guest threads (two a frame) still go
//! through the OS. Who runs, and when, is the kernel model's choice as
//! before ([`crate::hand_to`]).

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Weak};

use corosensei::stack::DefaultStack;
use corosensei::{Coroutine, Yielder};

use crate::{guest_thread, recv_soon, HostMsg, Machine, Msg, Sched, Start, HOST_STACK};

/// What the thread that runs the fibers is told.
pub(crate) enum Order {
    /// Make a fiber for guest thread `tid` (start `gen`); an older one of
    /// the same guest thread ends.
    Start { sched: Arc<Sched>, tid: i32, gen: u32, start: Start },
    /// The machine is guest thread `tid`'s: run it until it gives it away.
    Run(Box<Machine>, i32),
    /// End every fiber, and the thread (a snapshot or a rewind point is
    /// loaded: new ones take over).
    End,
}

/// A guest thread's way to wait for its next turn.
pub(crate) type Turn = Yielder<Msg, ()>;

struct Fiber {
    co: Coroutine<Msg, (), ()>,
    /// The translated code's own per-thread state while the fiber waits.
    frames: sor_sim::rt::FrameState,
    /// For a report when it is run after it ended.
    sched: Weak<Sched>,
}

impl Fiber {
    fn new(sched: Arc<Sched>, tid: i32, gen: u32, start: Start) -> Fiber {
        let stack = DefaultStack::new(HOST_STACK).expect("guest thread stack");
        let weak = Arc::downgrade(&sched);
        let co = Coroutine::with_stack(stack, move |turn: &Turn, first| guest_thread(sched, tid, gen, turn, first, start));
        Fiber { co, frames: Default::default(), sched: weak }
    }

    /// Runs the guest thread until it waits for its next turn (or ends).
    fn run(&mut self, msg: Msg) {
        let host = sor_sim::rt::swap_frame_state(self.frames);
        self.co.resume(msg);
        self.frames = sor_sim::rt::swap_frame_state(host);
    }

    /// Ends a guest thread that will not run again: its calls unwind.
    fn end(mut self) {
        if self.co.started() && !self.co.done() {
            self.run(Msg::Die);
        }
    }
}

/// Starts the host thread for one run's guest threads.
pub(crate) fn start() -> Sender<Order> {
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("guest threads".into())
        .spawn(move || run(&rx))
        .expect("spawn the guest threads' host thread");
    tx
}

fn run(orders: &Receiver<Order>) {
    let mut fibers: HashMap<i32, Fiber> = HashMap::new();
    while let Ok(order) = recv_soon(orders) {
        match order {
            Order::Start { sched, tid, gen, start } => {
                if let Some(old) = fibers.insert(tid, Fiber::new(sched, tid, gen, start)) {
                    old.end();
                }
            }
            Order::Run(m, tid) => {
                let f = fibers.get_mut(&tid).expect("started before its first turn");
                if f.co.done() {
                    if let Some(s) = f.sched.upgrade() {
                        let _ = s.host.send(HostMsg::Crash(Some(m), format!("guest thread {tid} runs after its end")));
                    }
                } else {
                    f.run(Msg::Run(m));
                }
            }
            Order::End => break,
        }
    }
    for (_, f) in fibers.drain() {
        f.end();
    }
}
