//! The model and level pipelines, made before anything needs them.
//!
//! One pipeline is one combination of shader, blend, depth and colour write
//! state. Made when the first draw needed it, a combination that comes into
//! view for the first time held the render thread while the driver compiled
//! it: 20 to 412 ms on the PC with the driver's cache empty, as it is after
//! an update. A thread now makes the combinations the game can ask for, the
//! common ones first, from the renderer's start on (the title screens). A
//! draw that comes first makes its own, or waits for the one being made.
//!
//! `SOR_PIPE_AHEAD=0`: only when drawn, as before.

use crate::{Kind, PipeKey};
use sor_native::items::{Blend, DepthTest};
use std::collections::VecDeque;
use sor_fast::HashMap;
use std::sync::{Arc, Condvar, Mutex};

pub(crate) fn on() -> bool {
    !sor_fast::env::var("SOR_PIPE_AHEAD").is_ok_and(|v| v.trim() == "0")
}

/// Every combination worth making ahead, the common ones first. `motion`:
/// with the motion vector target (TAA and the upscalers) or without.
pub(crate) fn keys(motion: bool) -> Vec<PipeKey> {
    let depths = [(DepthTest::GreaterEqual, true), (DepthTest::GreaterEqual, false), (DepthTest::Always, true), (DepthTest::Always, false)];
    let blends = [Blend::Opaque, Blend::Alpha, Blend::Add, Blend::AddFix(0), Blend::AlphaFix(0), Blend::Subtract, Blend::AddDst];
    let mut v = Vec::new();
    for rgb_only in [false, true] {
        for depth in depths {
            for blend in blends {
                for material in [true, false] {
                    for kind in [Kind::Stage, Kind::Model] {
                        v.push(PipeKey { kind, blend, depth: Some(depth), rgb_only, material, motion });
                    }
                }
            }
        }
    }
    v
}

/// `SOR_RENDER_STATS=1` names a pipeline a draw had to make itself.
pub(crate) fn note_late(key: &PipeKey) {
    if sor_fast::env::var_os("SOR_RENDER_STATS").is_some() {
        eprintln!("pipeline made for a draw: {key:?}");
    }
}

struct State<P> {
    todo: VecDeque<PipeKey>,
    making: Option<PipeKey>,
    done: HashMap<PipeKey, P>,
    stop: bool,
}

type Shared<P> = Arc<(Mutex<State<P>>, Condvar)>;

pub(crate) struct Ahead<P> {
    shared: Shared<P>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl<P: Send + 'static> Ahead<P> {
    /// Starts making `keys` in order. `make` gives `None` for one that
    /// failed: the draw that needs it tries itself and reports the error.
    pub(crate) fn start(keys: Vec<PipeKey>, mut make: impl FnMut(PipeKey) -> Option<P> + Send + 'static) -> Self {
        let shared: Shared<P> = Arc::new((Mutex::new(State { todo: keys.into(), making: None, done: HashMap::new(), stop: false }), Condvar::new()));
        let s = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("sor-pipe-ahead".into())
            .spawn(move || {
                /// Lets waiting draws go on when `make` panics.
                struct End<P>(Shared<P>);
                impl<P> Drop for End<P> {
                    fn drop(&mut self) {
                        let mut g = self.0 .0.lock().unwrap_or_else(|p| p.into_inner());
                        g.making = None;
                        g.todo.clear();
                        self.0 .1.notify_all();
                    }
                }
                let end = End(s);
                let (m, cv) = &*end.0;
                loop {
                    let key = {
                        let mut g = m.lock().unwrap_or_else(|p| p.into_inner());
                        if g.stop {
                            return;
                        }
                        let Some(k) = g.todo.pop_front() else { return };
                        g.making = Some(k);
                        k
                    };
                    let p = make(key);
                    let mut g = m.lock().unwrap_or_else(|p| p.into_inner());
                    g.making = None;
                    if let Some(p) = p {
                        g.done.insert(key, p);
                    }
                    cv.notify_all();
                }
            })
            .ok();
        Ahead { shared, thread }
    }

    /// The pipeline for `key`, waited for when it is being made right now.
    /// `None`: the caller makes it (it is no longer made here).
    pub(crate) fn take(&self, key: &PipeKey) -> Option<P> {
        let (m, cv) = &*self.shared;
        let mut g = m.lock().unwrap_or_else(|p| p.into_inner());
        while g.making.as_ref() == Some(key) && self.thread.is_some() {
            g = cv.wait(g).unwrap_or_else(|p| p.into_inner());
        }
        g.todo.retain(|k| k != key);
        g.done.remove(key)
    }
}

impl<P> Drop for Ahead<P> {
    /// Waits for the one being made: the device goes after its pipelines.
    fn drop(&mut self) {
        self.shared.0.lock().unwrap_or_else(|p| p.into_inner()).stop = true;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn keys_differ_and_the_common_ones_come_first() {
        let k = keys(true);
        let set: std::collections::HashSet<_> = k.iter().copied().collect();
        assert_eq!(set.len(), k.len());
        assert!(k.iter().all(|k| crate::pipe_blend(k.blend) == k.blend && k.motion));
        assert!(k[..4].iter().all(|k| k.blend == Blend::Opaque && k.depth == Some((DepthTest::GreaterEqual, true)) && !k.rgb_only));
    }

    #[test]
    fn a_draw_takes_waits_or_makes_its_own() {
        let k = keys(false);
        let (started_tx, started) = channel();
        let (go, wait) = channel::<()>();
        let a = Ahead::start(k[..3].to_vec(), move |key| {
            started_tx.send(key).unwrap();
            wait.recv().unwrap();
            Some(key)
        });
        // Not begun: the draw's own, and never made here.
        assert_eq!(started.recv().unwrap(), k[0]);
        assert_eq!(a.take(&k[1]), None);
        // Being made: waited for.
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            go.send(()).unwrap();
            go
        });
        assert_eq!(a.take(&k[0]), Some(k[0]));
        let go = t.join().unwrap();
        assert_eq!(started.recv().unwrap(), k[2], "k[1] was taken off the list");
        go.send(()).unwrap();
        assert_eq!(a.take(&k[2]), Some(k[2]));
        // Not in the list at all.
        assert_eq!(a.take(&keys(true)[0]), None);
    }

    #[test]
    fn a_failed_one_does_not_hang_the_draw() {
        let k = keys(false);
        let a: Ahead<u8> = Ahead::start(k[..2].to_vec(), |_| panic!("driver"));
        assert_eq!(a.take(&k[0]), None);
        assert_eq!(a.take(&k[1]), None);
        drop(a);
    }
}
