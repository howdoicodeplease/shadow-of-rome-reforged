//! The crowd meter's and the lock-on wreath's animation repaints on a
//! worker thread (`SOR_OVERLAY_THREAD=0`: on the render thread, as before).
//!
//! While the meter glows or the wreath's life drains they were painted on
//! the render thread about 60 times a second, ~0.9 ms a redraw in the
//! arena at 4K. The same painters run here, so the pictures are the same;
//! a repaint shows one redraw later. A new size, style or place is still
//! painted at once on the render thread (no stale picture in a new spot).

use std::sync::mpsc;

/// A finished picture: its size and premultiplied RGBA8 pixels, ready to
/// upload. The worker makes them too: for the crowd meter at 4K (1.5 MB)
/// that took the render thread ~2 ms of about every seventh picture.
#[derive(Clone, PartialEq)]
pub struct Painted {
    pub w: u32,
    pub h: u32,
    pub bytes: Vec<u8>,
}

/// Which overlay a job or result is for.
pub const CROWD: usize = 0;
pub const WREATH: usize = 1;

pub enum Job {
    Crowd { cw: u32, ch: u32, look: crate::crowd_hud::Look },
    Wreath { size: u32, life: Option<crate::cursor::MarkerLife> },
}

impl Job {
    fn kind(&self) -> usize {
        match self {
            Job::Crowd { .. } => CROWD,
            Job::Wreath { .. } => WREATH,
        }
    }
}

pub struct Painter {
    tx: mpsc::Sender<Job>,
    rx: mpsc::Receiver<(usize, Painted)>,
    /// A job of that kind is being painted (at most one each: the next
    /// repaint waits for it, so the worker never falls behind).
    busy: [bool; 2],
    /// The job of that kind in flight is out of date (painted anew on the
    /// render thread since): its picture is dropped.
    stale: [bool; 2],
}

/// Overlays are painted on worker threads (this one and the performance
/// overlay's).
pub fn on() -> bool {
    !std::env::var("SOR_OVERLAY_THREAD").is_ok_and(|v| v.trim() == "0")
}

impl Painter {
    /// None with `SOR_OVERLAY_THREAD=0` or when no thread starts.
    pub fn new() -> Option<Painter> {
        if !on() {
            return None;
        }
        let (tx, jobs) = mpsc::channel::<Job>();
        let (done, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("overlay paint".into())
            .spawn(move || {
                let fonts = crate::ui::Fonts::new();
                for job in jobs {
                    let k = job.kind();
                    let c = match job {
                        Job::Crowd { cw, ch, look } => crate::crowd_hud::paint(&fonts, cw, ch, &look),
                        Job::Wreath { size, life } => crate::cursor::wreath(size, life),
                    };
                    if done.send((k, Painted { w: c.w, h: c.h, bytes: c.bytes() })).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Painter { tx, rx, busy: [false; 2], stale: [false; 2] })
    }

    /// Hands a repaint to the worker; false while one of its kind is
    /// still being painted (try again next redraw) or the worker is gone.
    pub fn send(&mut self, job: Job) -> bool {
        let k = job.kind();
        if self.busy[k] {
            return false;
        }
        if self.tx.send(job).is_err() {
            return false;
        }
        self.busy[k] = true;
        true
    }

    /// The render thread painted `kind` itself: a job in flight for it
    /// would bring back an older picture.
    pub fn forget(&mut self, kind: usize) {
        if self.busy[kind] {
            self.stale[kind] = true;
        }
    }

    /// The pictures finished since the last call (the newest of each
    /// kind), and whether the worker is still there.
    pub fn take(&mut self) -> ([Option<Painted>; 2], bool) {
        let mut out: [Option<Painted>; 2] = [None, None];
        loop {
            match self.rx.try_recv() {
                Ok((k, c)) => {
                    self.busy[k] = false;
                    if std::mem::take(&mut self.stale[k]) {
                        continue;
                    }
                    out[k] = Some(c);
                }
                Err(mpsc::TryRecvError::Empty) => return (out, true),
                Err(mpsc::TryRecvError::Disconnected) => return (out, false),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_paints_the_same_wreath() {
        let Some(mut p) = Painter::new() else { return };
        let life = Some(crate::cursor::MarkerLife { style: 1, now: 0.6, ghost: 0.8 });
        assert!(p.send(Job::Wreath { size: 64, life }));
        assert!(!p.send(Job::Wreath { size: 64, life }), "one job of a kind at a time");
        let start = std::time::Instant::now();
        let c = loop {
            let (got, alive) = p.take();
            assert!(alive);
            if let Some(c) = got[WREATH].clone() {
                break c;
            }
            assert!(start.elapsed().as_secs() < 10, "worker answers");
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        let want = crate::cursor::wreath(64, life);
        assert_eq!((c.w, c.h), (want.w, want.h));
        assert!(c.bytes == want.bytes(), "the same pixels");
        assert!(p.send(Job::Wreath { size: 64, life }), "free again after its result");
        // Painted anew meanwhile: the late picture is dropped.
        p.forget(WREATH);
        let start = std::time::Instant::now();
        while p.busy[WREATH] {
            let (got, _) = p.take();
            assert!(got[WREATH].is_none(), "a stale picture is dropped");
            assert!(start.elapsed().as_secs() < 10);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}
