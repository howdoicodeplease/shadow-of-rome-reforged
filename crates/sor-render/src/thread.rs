//! The renderer on its own thread.
//!
//! Recording a frame's draws (`Renderer::execute` and `present`) costs CPU
//! time in wgpu and the driver. Done on the game's thread it adds to the
//! simulation's time; here it overlaps it. Work is sent as closures that
//! run in order on the render thread, so every `Renderer` call (settings
//! too) keeps its order relative to the frames.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::Renderer;

type Job = Box<dyn FnOnce(&mut Renderer) + Send>;

/// Owns a [`Renderer`] on a thread. Dropping it stops the thread.
pub struct RenderThread {
    jobs: Option<Arc<SyncSender<Job>>>,
    done: Receiver<Duration>,
    thread: Option<JoinHandle<Renderer>>,
    queued: usize,
    /// Jobs sent and not finished yet (running or waiting).
    pending: Arc<AtomicUsize>,
    /// Device and queue, for the caller's own GPU work (presenting to the
    /// window): wgpu lets both be used from any thread.
    pub device: gpu::Device,
    pub queue: gpu::Queue,
}

/// Jobs that may wait behind the running one. How many game frames may be
/// in flight is the caller's choice ([`FrameGate`]): small jobs (a tick's
/// native data, settings, frames "Keep game speed" drops) must not block
/// the game behind a slow frame.
const DEPTH: usize = 16;

/// Counts the game frames handed to the render thread and not finished,
/// so the game can wait for room (the old way) or drop a frame's drawing
/// instead (`Renderer::execute_light`).
#[derive(Clone, Default)]
pub struct FrameGate(Arc<(std::sync::Mutex<usize>, std::sync::Condvar)>);

impl FrameGate {
    /// Frames in flight.
    pub fn count(&self) -> usize {
        *self.0 .0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Waits until fewer than `n` frames are in flight, then counts one more.
    pub fn enter_below(&self, n: usize) {
        let (m, cv) = &*self.0;
        let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
        while *g >= n.max(1) {
            g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
        *g += 1;
    }

    /// A frame counted by `enter_below` finished.
    pub fn leave(&self) {
        let (m, cv) = &*self.0;
        let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
        *g = g.saturating_sub(1);
        cv.notify_all();
    }
}

impl RenderThread {
    pub fn new(renderer: Renderer) -> Self {
        let (device, queue) = (renderer.device.clone(), renderer.queue.clone());
        let (jobs, rx) = sync_channel::<Job>(DEPTH);
        let (done_tx, done) = sync_channel::<Duration>(64);
        let pending = Arc::new(AtomicUsize::new(0));
        let left = Arc::clone(&pending);
        let thread = std::thread::Builder::new()
            .name("sor-render".into())
            .spawn(move || {
                let mut r = renderer;
                while let Ok(job) = rx.recv() {
                    let t0 = Instant::now();
                    job(&mut r);
                    left.fetch_sub(1, Ordering::AcqRel);
                    let _ = done_tx.try_send(t0.elapsed());
                }
                r
            })
            .expect("spawn render thread");
        RenderThread {
            jobs: Some(Arc::new(jobs)),
            done,
            thread: Some(thread),
            queued: 0,
            pending,
            device,
            queue,
        }
    }

    /// Runs `f` on the render thread after everything sent before it.
    /// Blocks only while a job is already waiting behind the running one.
    pub fn run(&mut self, f: impl FnOnce(&mut Renderer) + Send + 'static) {
        if let Some(tx) = &self.jobs {
            self.pending.fetch_add(1, Ordering::AcqRel);
            if tx.send(Box::new(f)).is_ok() {
                self.queued += 1;
            } else {
                self.pending.fetch_sub(1, Ordering::AcqRel);
            }
        }
    }

    /// Runs `f` on the render thread and waits for its result (for rare
    /// calls such as reading settings or screenshots).
    pub fn call<T: Send + 'static>(&mut self, f: impl FnOnce(&mut Renderer) -> T + Send + 'static) -> Option<T> {
        let (tx, rx) = sync_channel(1);
        self.run(move |r| {
            let _ = tx.send(f(r));
        });
        rx.recv().ok()
    }

    /// A handle another thread (VR) sends jobs with, in order with the
    /// owner's. It does not keep the thread alive: once the owner drops
    /// the `RenderThread`, its calls return `None`.
    pub fn remote(&self) -> Option<Remote> {
        Some(Remote { jobs: Arc::downgrade(self.jobs.as_ref()?), pending: Arc::clone(&self.pending) })
    }

    /// Jobs sent that have not finished (0: the render thread is idle).
    pub fn pending(&self) -> usize {
        self.pending.load(Ordering::Acquire)
    }

    /// The counter behind `pending`, for a job to see whether more work
    /// waits behind it (it counts itself while it runs).
    pub fn pending_counter(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.pending)
    }

    /// Render-thread busy time of the jobs finished since the last call.
    pub fn busy(&mut self) -> Duration {
        let mut t = Duration::ZERO;
        while let Ok(d) = self.done.try_recv() {
            t += d;
            self.queued = self.queued.saturating_sub(1);
        }
        t
    }

    /// Stops the thread and gives the renderer back.
    pub fn join(mut self) -> Option<Renderer> {
        self.jobs = None;
        self.thread.take()?.join().ok()
    }
}

impl Drop for RenderThread {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// See [`RenderThread::remote`].
#[derive(Clone)]
pub struct Remote {
    jobs: std::sync::Weak<SyncSender<Job>>,
    pending: Arc<AtomicUsize>,
}

impl Remote {
    /// Runs `f` on the render thread and waits for its result; `None` when
    /// the render thread is gone.
    pub fn call<T: Send + 'static>(&self, f: impl FnOnce(&mut Renderer) -> T + Send + 'static) -> Option<T> {
        let (tx, rx) = sync_channel(1);
        {
            let jobs = self.jobs.upgrade()?;
            self.pending.fetch_add(1, Ordering::AcqRel);
            if jobs.send(Box::new(move |r: &mut Renderer| {
                let _ = tx.send(f(r));
            })).is_err() {
                self.pending.fetch_sub(1, Ordering::AcqRel);
                return None;
            }
        }
        rx.recv().ok()
    }
}
