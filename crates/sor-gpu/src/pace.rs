//! When pictures really reach the screen, and showing them at a set moment.
//!
//! [`Queue::when_done`](crate::Queue::when_done) tells the moment the GPU
//! finished a submission: a present returns long before that (or waits for
//! the picture before), so the time of the call says little about when a
//! picture is on screen.
//!
//! [`SurfaceTexture::present_at`](crate::SurfaceTexture::present_at) shows a
//! picture at a moment, not before, without the caller waiting for it:
//! Direct3D 12 presents at once behind a queue wait that a thread here
//! lets go on time (what is submitted later stays behind the present, so
//! the next frame's work can't get in front of it); on Vulkan, which may
//! not present behind a wait nobody has signalled yet, the thread presents.

use crate::Be;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The last stretch before a moment is spun: a sleep ends up to this late.
const SPIN: Duration = Duration::from_micros(500);
/// A present never waits longer than this, whatever was asked.
const MOST: Duration = Duration::from_millis(50);

/// Jobs given and not done yet.
#[derive(Clone, Default)]
pub(crate) struct Open(Arc<(Mutex<u32>, Condvar)>);

impl Open {
    pub fn add(&self) -> OpenJob {
        *self.0 .0.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        OpenJob(self.clone())
    }

    pub fn count(&self) -> u32 {
        *self.0 .0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Waits until every job is done.
    pub fn settle(&self) {
        let mut n = self.0 .0.lock().unwrap_or_else(|e| e.into_inner());
        while *n > 0 {
            n = self.0 .1.wait(n).unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// One job of an [`Open`]; dropping it is being done.
pub(crate) struct OpenJob(Open);

impl Drop for OpenJob {
    fn drop(&mut self) {
        *self.0 .0 .0.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
        self.0 .0 .1.notify_all();
    }
}

struct Watch {
    be: Be,
    at: u64,
    then: Box<dyn FnOnce(Instant) + Send>,
}

fn watching() -> &'static Open {
    static O: OnceLock<Open> = OnceLock::new();
    O.get_or_init(Open::default)
}

pub(crate) fn when_done(be: Be, at: u64, then: Box<dyn FnOnce(Instant) + Send>) {
    static TX: OnceLock<Sender<(Watch, OpenJob)>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel::<(Watch, OpenJob)>();
        let _ = std::thread::Builder::new().name("sor-gpu-done".into()).spawn(move || {
            for (w, open) in rx {
                let Watch { be, at, then } = w;
                // (A lost device ends the wait too.)
                be.wait(at, 1_000_000_000);
                then(Instant::now());
                // The device must not go on this thread: let go before
                // `settle_done` returns.
                drop(be);
                drop(open);
            }
        });
        tx
    });
    let _ = tx.send((Watch { be, at, then }, watching().add()));
}

/// Waits until no moment is looked for any more (`when_done`): before the
/// device goes.
pub fn settle_done() {
    watching().settle();
}

/// Runs `go` at `at` (at once when that is past) on the pacing thread, one
/// after another in the order given.
pub(crate) fn at(at: Instant, go: Box<dyn FnOnce() + Send>) {
    static TX: OnceLock<Sender<(Instant, Box<dyn FnOnce() + Send>)>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel::<(Instant, Box<dyn FnOnce() + Send>)>();
        let _ = std::thread::Builder::new().name("sor-gpu-pace".into()).spawn(move || {
            for (at, go) in rx {
                let at = at.min(Instant::now() + MOST);
                loop {
                    let left = at.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    if left > SPIN {
                        std::thread::sleep(left - SPIN);
                    } else {
                        std::thread::yield_now();
                    }
                }
                go();
            }
        });
        tx
    });
    if let Err(e) = tx.send((at, go)) {
        // No thread: now, or the queue would wait for good.
        (e.0 .1)();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_run_in_order_at_their_moment() {
        let open = Open::default();
        let t0 = Instant::now();
        let got = Arc::new(Mutex::new(Vec::new()));
        for (i, ms) in [6u64, 12, 9].into_iter().enumerate() {
            let (job, got) = (open.add(), got.clone());
            at(
                t0 + Duration::from_millis(ms),
                Box::new(move || {
                    got.lock().unwrap().push((i, t0.elapsed()));
                    drop(job);
                }),
            );
        }
        open.settle();
        assert_eq!(open.count(), 0);
        let got = got.lock().unwrap();
        assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), [0, 1, 2]);
        assert!(got[0].1 >= Duration::from_millis(6) && got[1].1 >= Duration::from_millis(12), "{got:?}");
    }
}
