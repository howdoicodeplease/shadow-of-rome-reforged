//! A persistent worker pool for per-frame CPU work (ray-tracing skinning on
//! the render thread, crowd posing on the game thread): the threads are made
//! once, not spawned and joined again every frame (`std::thread::scope`
//! cost up to 8 thread starts a frame in each place, Dec 22).
//!
//! Jobs own their data (`'static`): callers move or share (`Arc`) what a
//! job reads. Results come back in the order of the items. A job that
//! panics loses its part ([`Pool::try_map`] then returns `None`); the
//! worker itself lives on.
//!
//! `SOR_RT_POOL=0`: [`on`] is false and callers keep their old
//! `thread::scope` path.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};

type Job = Box<dyn FnOnce() + Send + 'static>;

/// Whether callers use the pool (`SOR_RT_POOL`, on by default).
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_POOL").map_or(true, |v| v.trim() != "0"))
}

/// The pool: a job queue and its workers.
pub struct Pool {
    tx: Mutex<Sender<Job>>,
    threads: usize,
}

/// The process-wide pool: one worker per core, 2 to 8.
pub fn global() -> &'static Pool {
    static POOL: OnceLock<Pool> = OnceLock::new();
    POOL.get_or_init(|| Pool::new(std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(2, 8)))
}

type LaterSlot<R> = Arc<Mutex<Option<Box<dyn FnOnce() -> R + Send>>>>;

/// Work handed to the pool with [`Pool::later`].
pub struct Later<R> {
    /// The work, until someone takes it.
    slot: LaterSlot<R>,
    rx: Receiver<R>,
}

impl<R> Later<R> {
    /// The result. Work no worker has begun yet is done here, so this never
    /// waits for a busy pool to get to it. `None`: the work panicked.
    pub fn get(self) -> Option<R> {
        let work = self.slot.lock().unwrap_or_else(|e| e.into_inner()).take();
        match work {
            Some(work) => std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).ok(),
            None => self.rx.recv().ok(),
        }
    }
}

impl Pool {
    /// A pool of `threads` workers (at least one).
    pub fn new(threads: usize) -> Pool {
        let threads = threads.max(1);
        let (tx, rx) = channel::<Job>();
        let rx = Arc::new(Mutex::new(rx));
        for i in 0..threads {
            let rx: Arc<Mutex<Receiver<Job>>> = Arc::clone(&rx);
            let _ = std::thread::Builder::new().name(format!("sor-pool-{i}")).spawn(move || loop {
                // One worker at a time takes the next job; the lock is let
                // go before the job runs.
                let job = match rx.lock().unwrap_or_else(|e| e.into_inner()).recv() {
                    Ok(j) => j,
                    Err(_) => return,
                };
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
            });
        }
        Pool { tx: Mutex::new(tx), threads }
    }

    /// Workers in the pool.
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// `f` over `items`, split into one part per worker (at most `parts`),
    /// results in item order. `None` when a part was lost (its job
    /// panicked). Never call from inside a pool job (it would wait for
    /// workers that wait for it).
    pub fn try_map<T, R, F>(&self, items: Vec<T>, parts: usize, f: F) -> Option<Vec<R>>
    where
        T: Send + 'static,
        R: Send + 'static,
        F: Fn(T) -> R + Send + Sync + 'static,
    {
        let n = items.len();
        if n == 0 {
            return Some(Vec::new());
        }
        let parts = parts.clamp(1, self.threads);
        let chunk = n.div_ceil(parts);
        let f = Arc::new(f);
        let (rtx, rrx) = channel::<(usize, Vec<R>)>();
        let mut it = items.into_iter();
        let mut k = 0usize;
        {
            let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                let part: Vec<T> = it.by_ref().take(chunk).collect();
                if part.is_empty() {
                    break;
                }
                let (f, rtx, idx) = (Arc::clone(&f), rtx.clone(), k);
                k += 1;
                let job: Job = Box::new(move || {
                    let out: Vec<R> = part.into_iter().map(|x| f(x)).collect();
                    let _ = rtx.send((idx, out));
                });
                if tx.send(job).is_err() {
                    return None;
                }
            }
        }
        drop(rtx);
        let mut got: Vec<Option<Vec<R>>> = (0..k).map(|_| None).collect();
        for (i, v) in rrx {
            got[i] = Some(v);
        }
        let mut out = Vec::with_capacity(n);
        for p in got {
            out.extend(p?);
        }
        Some(out)
    }

    /// Starts `f(item)` on a worker while the caller goes on; the result is
    /// asked for later ([`Later::get`]).
    pub fn later<T, R, F>(&self, item: T, f: F) -> Later<R>
    where
        T: Send + 'static,
        R: Send + 'static,
        F: FnOnce(T) -> R + Send + 'static,
    {
        let slot: LaterSlot<R> = Arc::new(Mutex::new(Some(Box::new(move || f(item)))));
        let (rtx, rx) = channel();
        let theirs = Arc::clone(&slot);
        let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner());
        let _ = tx.send(Box::new(move || {
            let work = theirs.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(work) = work {
                // A panic drops `rtx`: the caller then gets `None`.
                let _ = rtx.send(work());
            }
        }));
        Later { slot, rx }
    }

    /// `f` over `items` with the calling thread doing its share: workers and
    /// caller each take the next item not yet taken. When every worker is
    /// busy with someone else's jobs the caller simply does all of it, so
    /// this never waits longer than one item for a busy pool. Results in
    /// item order; an item whose `f` panicked is `None`.
    pub fn share_map<T, R, F>(&self, items: Vec<T>, f: F) -> Vec<Option<R>>
    where
        T: Send + 'static,
        R: Send + 'static,
        F: Fn(T) -> R + Send + Sync + 'static,
    {
        let n = items.len();
        let work = Arc::new((items.into_iter().map(|x| Mutex::new(Some(x))).collect::<Vec<_>>(), AtomicUsize::new(0), f));
        let (rtx, rrx) = channel::<(usize, Option<R>)>();
        let run = move |work: &(Vec<Mutex<Option<T>>>, AtomicUsize, F), rtx: &Sender<(usize, Option<R>)>| loop {
            let i = work.1.fetch_add(1, Ordering::Relaxed);
            let Some(slot) = work.0.get(i) else { return };
            let item = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
            let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| item.map(&work.2))).unwrap_or(None);
            let _ = rtx.send((i, out));
        };
        if n > 1 {
            let tx = self.tx.lock().unwrap_or_else(|e| e.into_inner());
            for _ in 0..self.threads.min(n - 1) {
                let (work, rtx) = (Arc::clone(&work), rtx.clone());
                let _ = tx.send(Box::new(move || run(&work, &rtx)));
            }
        }
        run(&work, &rtx);
        // Every item sends exactly one result, so count them: helpers that
        // never got a turn still hold a sender.
        let mut out: Vec<Option<R>> = (0..n).map(|_| None).collect();
        for (i, r) in rrx.iter().take(n) {
            out[i] = r;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_keeps_order_and_survives_a_panic() {
        let p = Pool::new(3);
        let v: Vec<u32> = (0..1000).collect();
        let out = p.try_map(v.clone(), 8, |x| x * 2).expect("all parts");
        assert_eq!(out, v.iter().map(|x| x * 2).collect::<Vec<_>>());
        assert_eq!(p.try_map(Vec::<u32>::new(), 4, |x| x), Some(Vec::new()));
        // A part that panics is lost; the pool still works after.
        let lost = p.try_map((0..30u32).collect(), 3, |x| {
            assert!(x != 17, "test panic");
            x
        });
        assert!(lost.is_none());
        assert_eq!(p.try_map(vec![1u8, 2, 3], 3, |x| x + 1), Some(vec![2, 3, 4]));
    }

    #[test]
    fn later_gives_the_result_or_does_the_work_itself() {
        let p = Pool::new(2);
        let got: Vec<_> = (0..200u32).map(|x| p.later(x, |x| x * 3)).collect();
        assert_eq!(got.into_iter().map(Later::get).collect::<Vec<_>>(), (0..200).map(|x| Some(x * 3)).collect::<Vec<_>>());
        assert_eq!(p.later((), |()| -> u32 { panic!("test panic") }).get(), None);
        // Every worker stuck: the work is done by whoever asks for it.
        let (go, wait) = channel::<()>();
        let wait = Arc::new(Mutex::new(wait));
        let stuck: Vec<_> = (0..2)
            .map(|_| {
                let wait = Arc::clone(&wait);
                p.later((), move |()| {
                    let _ = wait.lock().unwrap_or_else(|e| e.into_inner()).recv();
                })
            })
            .collect();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(p.later(7, |x| x + 1).get(), Some(8));
        drop(go);
        for s in stuck {
            assert_eq!(s.get(), Some(()));
        }
    }

    #[test]
    fn share_map_keeps_order_and_never_waits_for_a_busy_pool() {
        let p = Pool::new(2);
        let out = p.share_map((0..500u32).collect(), |x| x + 1);
        assert_eq!(out, (1..501).map(Some).collect::<Vec<_>>());
        assert_eq!(p.share_map(Vec::<u32>::new(), |x| x), Vec::new());
        assert_eq!(p.share_map(vec![1, 2, 3], |x| if x == 2 { panic!("test panic") } else { x }), vec![Some(1), None, Some(3)]);
        // Both workers held up: the caller still finishes.
        let (hold, wait) = channel::<()>();
        let wait = Arc::new(Mutex::new(wait));
        {
            let tx = p.tx.lock().unwrap();
            for _ in 0..2 {
                let wait = Arc::clone(&wait);
                tx.send(Box::new(move || {
                    let _ = wait.lock().unwrap().recv();
                }))
                .unwrap();
            }
        }
        assert_eq!(p.share_map(vec![5, 6], |x| x), vec![Some(5), Some(6)]);
        drop(hold);
    }
}
