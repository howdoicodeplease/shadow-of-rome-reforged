//! Recording the frame's big command lists beside each other.
//!
//! The render thread recorded a picture's 3D scene, then its ray tracing,
//! then the rest, one after another. Each goes into a command buffer of its
//! own, and the order the graphics card runs them in is the order they are
//! queued in ([`Queued`]), not the order they were recorded in. So the
//! scene's recording runs on a helper thread while the render thread
//! records the ray tracing (`native_scene::rhi_flush_beside`).
//!
//! The recorder (`native_scene::Rhi`) is *lent* to the helper: [`Lent`]
//! holds it, and whoever needs it before it is back waits for it there.
//! Nothing is shared, so nothing can be touched from two threads.
//!
//! `SOR_RECORD_BESIDE=0`: everything on the render thread, as before.

use std::cell::{Cell, OnceCell};
use std::sync::mpsc::{sync_channel, Receiver, Sender, SyncSender};
use std::sync::OnceLock;

type Job = Box<dyn FnOnce() + Send>;

/// Whether recording may go to the helper thread.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        // One core left is the game's: nothing to spread.
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        sor_fast::env::var("SOR_RECORD_BESIDE").map_or(cores > 2, |v| v.trim() != "0")
    })
}

/// The helper: one thread with nothing else to do, so a recording never
/// waits behind other work (the worker pools have long jobs).
struct Helper(Sender<Job>);

impl Helper {
    fn new() -> Option<Helper> {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("sor-record".into())
            .spawn(move || {
                while let Ok(job) = rx.recv() {
                    // A panic is told by the job's answer never coming
                    // (`Lent` and `Queued` stop the render thread then).
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                }
            })
            .ok()?;
        Some(Helper(tx))
    }
}

/// Runs `f` on the helper thread; `f` comes back when there is none.
fn send<F: FnOnce() + Send + 'static>(f: F) -> Result<(), Job> {
    static HELPER: OnceLock<Option<Helper>> = OnceLock::new();
    match HELPER.get_or_init(Helper::new) {
        Some(h) => h.0.send(Box::new(f)).map_err(|e| e.0),
        None => Err(Box::new(f)),
    }
}

/// Something the render thread owns and sometimes lends to the helper.
/// Reads like an `Option`; using it while it is away waits for it.
pub(crate) struct Lent<T> {
    here: OnceCell<Box<T>>,
    away: Cell<Option<Receiver<Box<T>>>>,
}

impl<T> Default for Lent<T> {
    fn default() -> Self {
        Lent { here: OnceCell::new(), away: Cell::new(None) }
    }
}

impl<T> Lent<T> {
    pub(crate) fn set(&mut self, v: Option<T>) {
        self.home();
        self.here = v.map_or_else(OnceCell::new, |v| OnceCell::from(Box::new(v)));
    }

    /// Waits for it to be back.
    fn home(&self) {
        if let Some(rx) = self.away.take() {
            let v = rx.recv().expect("recording on the helper thread failed");
            assert!(self.here.set(v).is_ok(), "lent twice");
        }
    }

    pub(crate) fn as_ref(&self) -> Option<&T> {
        self.home();
        self.here.get().map(|b| &**b)
    }

    pub(crate) fn as_mut(&mut self) -> Option<&mut T> {
        self.home();
        self.here.get_mut().map(|b| &mut **b)
    }

    /// Whether there is one, here or away (never waits).
    pub(crate) fn is_some(&self) -> bool {
        let away = self.away.take();
        let some = away.is_some() || self.here.get().is_some();
        self.away.set(away);
        some
    }

    /// Whether the helper has it.
    pub(crate) fn is_away(&self) -> bool {
        let away = self.away.take();
        let is = away.is_some();
        self.away.set(away);
        is
    }

    pub(crate) fn is_none(&self) -> bool {
        !self.is_some()
    }

    /// Whether it is here now, taking it back if the helper is done
    /// (never waits).
    pub(crate) fn is_back(&self) -> bool {
        if let Some(rx) = self.away.take() {
            match rx.try_recv() {
                Ok(v) => assert!(self.here.set(v).is_ok(), "lent twice"),
                Err(_) => {
                    self.away.set(Some(rx));
                    return false;
                }
            }
        }
        true
    }
}

impl<T: Send + 'static> Lent<T> {
    /// Lends it to the helper for `f`. Nothing happens when there is
    /// nothing to lend.
    pub(crate) fn lend(&mut self, f: impl FnOnce(&mut T) + Send + 'static) {
        // Still away: this job follows the one that has it (the helper runs
        // them in order), and the render thread waits for neither.
        let before = self.away.take();
        let here = self.here.take();
        if before.is_none() && here.is_none() {
            return;
        }
        let (back, away) = sync_channel(1);
        let job = move || {
            let mut v = here.or_else(|| before.and_then(|rx| rx.recv().ok())).expect("the recording before this one failed");
            f(&mut v);
            let _ = back.send(v);
        };
        if let Err(job) = send(job) {
            job();
        }
        self.away.set(Some(away));
    }
}

enum Entry {
    Now(gpu::CommandBuffer),
    /// Still being recorded (`None`: nothing to draw).
    Later(Receiver<Option<gpu::CommandBuffer>>),
}

/// A recording with its place in the queue kept, not started yet.
type Held<T> = Box<dyn FnOnce(&mut T) -> Option<gpu::CommandBuffer> + Send>;

/// The command buffers of the next submission, in the order the graphics
/// card runs them.
pub(crate) struct Queued<T> {
    list: Vec<Entry>,
    /// The newest [`Entry::Later`] whose recording has not started.
    held: Option<(Held<T>, SyncSender<Option<gpu::CommandBuffer>>)>,
}

impl<T> Default for Queued<T> {
    fn default() -> Self {
        Queued { list: Vec::new(), held: None }
    }
}

impl<T: Send + 'static> Queued<T> {
    pub(crate) fn push(&mut self, cb: gpu::CommandBuffer) {
        self.list.push(Entry::Now(cb));
    }

    /// Keeps the place of a recording that [`Queued::start`] hands to the
    /// helper: until then the render thread still has the recorder.
    pub(crate) fn hold(&mut self, f: impl FnOnce(&mut T) -> Option<gpu::CommandBuffer> + Send + 'static) {
        assert!(self.held.is_none(), "two recordings held");
        let (tx, rx) = sync_channel(1);
        self.list.push(Entry::Later(rx));
        self.held = Some((Box::new(f), tx));
    }

    /// Starts the held recording, if there is one.
    pub(crate) fn start(&mut self, recorder: &mut Lent<T>) {
        if let Some((f, tx)) = self.held.take() {
            recorder.lend(move |r| {
                let _ = tx.send(f(r));
            });
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.held = None;
        self.list.clear();
    }

    /// All of them, waiting for those still being recorded.
    /// (A held one must have been started: `NativeScene::start_recording`.)
    pub(crate) fn take(&mut self) -> Vec<gpu::CommandBuffer> {
        assert!(self.held.is_none(), "a recording was never started");
        std::mem::take(&mut self.list)
            .into_iter()
            .filter_map(|e| match e {
                Entry::Now(cb) => Some(cb),
                Entry::Later(rx) => rx.recv().expect("recording on the helper thread failed"),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lent_waits_for_its_return_and_keeps_order() {
        let mut l = Lent::default();
        assert!(l.is_none() && l.as_ref().is_none());
        l.lend(|v: &mut Vec<u32>| v.push(0));
        assert!(l.is_none() && !l.is_away());
        l.set(Some(vec![1u32]));
        for n in 2..200u32 {
            l.lend(move |v| {
                if n % 50 == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                v.push(n);
            });
            assert!(l.is_some() && l.is_away());
            // Otherwise the next one follows without a wait.
            if n % 3 == 0 {
                assert_eq!(l.as_ref().map(|v| v.len()), Some(n as usize));
                assert!(!l.is_away());
            }
        }
        assert_eq!(l.as_mut().cloned(), Some((1..200).collect::<Vec<u32>>()));
        assert!(l.is_back());
        let (go, wait) = sync_channel::<()>(1);
        l.lend(move |_| wait.recv().unwrap());
        assert!(!l.is_back() && l.is_away());
        go.send(()).unwrap();
        while !l.is_back() {
            std::thread::yield_now();
        }
        assert!(!l.is_away() && l.as_ref().is_some());
        l.set(None);
        assert!(l.is_none());
    }

    #[test]
    fn a_held_recording_runs_only_when_started() {
        let mut l = Lent::default();
        l.set(Some(Vec::<u32>::new()));
        let mut q = Queued::default();
        q.hold(|v: &mut Vec<u32>| {
            v.push(2);
            None
        });
        assert!(!q.is_empty() && !l.is_away());
        l.as_mut().expect("here").push(1);
        q.start(&mut l);
        q.start(&mut l);
        assert!(q.take().is_empty() && q.is_empty());
        assert_eq!(l.as_ref(), Some(&vec![1, 2]));
        // Dropped with the queue.
        q.hold(|v: &mut Vec<u32>| {
            v.push(3);
            None
        });
        q.clear();
        q.start(&mut l);
        assert_eq!(l.as_ref(), Some(&vec![1, 2]));
    }

    #[test]
    #[should_panic(expected = "helper thread failed")]
    fn a_panic_on_the_helper_reaches_the_owner() {
        let mut l = Lent::default();
        l.set(Some(1u32));
        l.lend(|_| panic!("test panic"));
        l.as_ref();
    }
}
