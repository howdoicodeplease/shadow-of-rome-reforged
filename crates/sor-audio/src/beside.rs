//! The tick's sound mix, run beside the game step on a thread of its own.
//!
//! The mix is started at the tick's vblank and nothing the game does looks
//! at its result until the next sound driver call, so that is where it is
//! waited for ([`Beside::get`]); the driver is then exactly as if it had
//! been mixed in place. If the mixing thread has not started by then, the
//! waiting thread does the mix itself, so a busy machine costs no more than
//! mixing in place did.

use std::cell::{RefCell, RefMut};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

type Work<T> = Box<dyn FnOnce() -> T + Send>;
type Slot<T> = Arc<Mutex<Option<Work<T>>>>;

enum State<T> {
    Here(T),
    /// The work, until someone takes it, and where its result arrives when
    /// that was the thread.
    Out(Slot<T>, Receiver<T>),
    /// Only while changing between the other two (or after a panic in the
    /// work, which lost the value).
    Gone,
}

/// A value that may be away being worked on.
pub(crate) struct Beside<T> {
    state: RefCell<State<T>>,
    thread: Option<Sender<(Slot<T>, Sender<T>)>>,
}

impl<T: Send + 'static> Beside<T> {
    pub(crate) fn new(v: T) -> Self {
        Beside { state: RefCell::new(State::Here(v)), thread: None }
    }

    /// The value, once any work on it is done.
    pub(crate) fn get(&self) -> RefMut<'_, T> {
        let mut st = self.state.borrow_mut();
        if let State::Out(..) = *st {
            let State::Out(slot, done) = std::mem::replace(&mut *st, State::Gone) else { unreachable!() };
            let mine = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
            let v = match mine {
                Some(work) => work(),
                None => done.recv().expect("sound mix thread"),
            };
            *st = State::Here(v);
        }
        RefMut::map(st, |s| match s {
            State::Here(v) => v,
            _ => panic!("the sound mix was lost"),
        })
    }

    pub(crate) fn set(&mut self, v: T) {
        drop(self.get());
        *self.state.get_mut() = State::Here(v);
    }

    /// Runs `f` on the value beside the caller.
    pub(crate) fn start(&mut self, f: impl FnOnce(&mut T) + Send + 'static) {
        drop(self.get());
        let State::Here(mut v) = std::mem::replace(self.state.get_mut(), State::Gone) else { unreachable!() };
        let slot: Slot<T> = Arc::new(Mutex::new(Some(Box::new(move || {
            f(&mut v);
            v
        }))));
        let (tx, rx) = channel();
        let thread = self.thread.get_or_insert_with(|| {
            let (jobs, queue) = channel::<(Slot<T>, Sender<T>)>();
            // Without a thread the work stays in its slot for `get`.
            let _ = std::thread::Builder::new().name("sor-mix".into()).spawn(move || {
                for (slot, tx) in queue {
                    let work = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
                    if let Some(work) = work {
                        let _ = tx.send(work());
                    }
                }
            });
            jobs
        });
        let _ = thread.send((slot.clone(), tx));
        *self.state.get_mut() = State::Out(slot, rx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_is_done_once_and_seen_by_the_next_look() {
        let mut b = Beside::new(0u64);
        for i in 0..2000u64 {
            b.start(move |v| *v = v.wrapping_mul(31).wrapping_add(i));
            if i % 3 == 0 {
                std::thread::yield_now();
            }
            if i % 2 == 0 {
                *b.get() += 1;
            }
        }
        let mut want = 0u64;
        for i in 0..2000u64 {
            want = want.wrapping_mul(31).wrapping_add(i) + u64::from(i % 2 == 0);
        }
        assert_eq!(*b.get(), want);
        b.set(5);
        assert_eq!(*b.get(), 5);
    }
}
