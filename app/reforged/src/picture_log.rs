//! `SOR_PICTURE_LOG=1`: one CSV line per shown picture (`picture-log.csv`
//! in the working folder), with when each stage of its way to the screen
//! happened, to find where a late picture lost its time.
//!
//! Columns (times in ms since the log started):
//! - `kind`: `game` or `between`; `tick`: the game frame (the in-between
//!   scheduler's `gen`; an in-between belongs to the newest game frame);
//!   `alpha`: an in-between's place between the last two game frames.
//! - Game frames: `handover` (the main loop hands the frame to the render
//!   thread), `job_start`, `executed`, `kept` (kept for in-betweens),
//!   `job_end` (picture read out and sent back).
//! - In-betweens: `job_start`, `job_end` of the replay (the others empty).
//! - `taken`: the main loop takes the picture (shown from the next redraw).
//! - `skips_same`, `skips_busy`: redraws the present pacing skipped while
//!   the picture waited (nothing new / the swap chain still busy).
//! - `acquire`, `submit`, `present`, `present_end`: the redraw that showed
//!   it: swap chain image acquired, window pass submitted, present called,
//!   present returned. (GPU completion is not known here: on Direct3D 12
//!   with pacing, `skips_busy` counts the redraws that waited for it.)
//!
//! - `input_event`, `tick_start` (game frames): when the newest key,
//!   mouse or pad change before the frame's tick came in (a pad change:
//!   the poll that saw it; empty: none in the 200 ms before) and when that
//!   tick started. `present_end - input_event` is the input latency up to
//!   the present (the display's own adds to it).
//!
//! A picture replaced by a newer one before any redraw showed it is
//! written with empty present columns. Nothing here touches the game.

use std::collections::VecDeque;
use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// Whether the log is on (`SOR_PICTURE_LOG=1`).
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_PICTURE_LOG").is_ok_and(|v| v.trim() == "1"))
}

fn t0() -> Instant {
    static T0: OnceLock<Instant> = OnceLock::new();
    *T0.get_or_init(Instant::now)
}

/// Where the log's clock starts, for other logs on the same clock.
pub fn epoch() -> Instant {
    t0()
}

/// Milliseconds on the log's clock.
pub fn ms(t: Instant) -> f64 {
    t.saturating_duration_since(t0()).as_secs_f64() * 1000.0
}

/// One picture on its way.
#[derive(Clone, Default)]
struct Entry {
    game: bool,
    tick: u64,
    alpha: f32,
    /// handover, job_start, executed, kept, job_end, taken.
    at: [Option<f64>; 6],
    skips: [u32; 2],
    /// acquire, submit, present, present_end.
    shown: [Option<f64>; 4],
    /// input_event, tick_start.
    input: [Option<f64>; 2],
    /// finished (the GPU was done with it), due (even pacing shows it then).
    done: [Option<f64>; 2],
}

#[derive(Default)]
struct Log {
    /// Render-thread jobs done, not yet taken (game frames by hand-over,
    /// in-betweens by (tick, alpha)).
    jobs: VecDeque<Entry>,
    /// The picture taken and waiting for a redraw to show it.
    waiting: Option<Entry>,
    /// Presented, by submission: written once the GPU is done with them.
    out_there: VecDeque<(u64, Entry)>,
    /// (hand-over, input_event, tick_start) of game frames handed over.
    inputs: VecDeque<(f64, [Option<f64>; 2])>,
    out: Option<std::io::BufWriter<std::fs::File>>,
    lines: u32,
}

fn log() -> &'static Mutex<Log> {
    static L: OnceLock<Mutex<Log>> = OnceLock::new();
    L.get_or_init(|| {
        let _ = t0();
        let out = std::fs::File::create("picture-log.csv").ok().map(std::io::BufWriter::new);
        let mut l = Log { out, ..Default::default() };
        if let Some(o) = l.out.as_mut() {
            let _ = writeln!(o, "kind,tick,alpha,handover,job_start,executed,kept,job_end,taken,skips_same,skips_busy,acquire,submit,present,present_end,input_event,tick_start,finished,due");
        }
        Mutex::new(l)
    })
}

fn with<R>(f: impl FnOnce(&mut Log) -> R) -> R {
    f(&mut log().lock().unwrap_or_else(|e| e.into_inner()))
}

impl Log {
    fn write(&mut self, e: &Entry) {
        let f = |v: Option<f64>| v.map_or(String::new(), |x| format!("{x:.3}"));
        let line = format!(
            "{},{},{:.3},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            if e.game { "game" } else { "between" },
            e.tick,
            e.alpha,
            f(e.at[0]),
            f(e.at[1]),
            f(e.at[2]),
            f(e.at[3]),
            f(e.at[4]),
            f(e.at[5]),
            e.skips[0],
            e.skips[1],
            f(e.shown[0]),
            f(e.shown[1]),
            f(e.shown[2]),
            f(e.shown[3]),
            f(e.input[0]),
            f(e.input[1]),
            f(e.done[0]),
            f(e.done[1]),
        );
        if let Some(o) = self.out.as_mut() {
            let _ = writeln!(o, "{line}");
            self.lines += 1;
            if self.lines % 256 == 0 {
                let _ = o.flush();
            }
        }
    }

    fn take_job(&mut self, game: bool, key: (f64, u64, u32)) -> Entry {
        let pos = self.jobs.iter().position(|e| {
            if game {
                e.game && e.at[0] == Some(key.0)
            } else {
                !e.game && e.tick == key.1 && (e.alpha - f32::from_bits(key.2)).abs() < 1e-4
            }
        });
        // Older jobs never taken (dropped pictures) go.
        match pos {
            Some(i) => {
                let e = self.jobs.remove(i).expect("found");
                self.jobs.drain(..i.min(self.jobs.len())).for_each(drop);
                e
            }
            None => Entry { game, tick: key.1, alpha: f32::from_bits(key.2), ..Default::default() },
        }
    }

    fn replace_waiting(&mut self, e: Entry) {
        if let Some(old) = self.waiting.replace(e) {
            self.write(&old);
        }
    }
}

/// Render thread: a game frame's job (all `Instant`s of its stages).
pub fn game_job(handover: Instant, start: Instant, executed: Instant, kept: Instant, end: Instant) {
    if !on() {
        return;
    }
    let e = Entry { game: true, at: [Some(ms(handover)), Some(ms(start)), Some(ms(executed)), Some(ms(kept)), Some(ms(end)), None], ..Default::default() };
    with(|l| {
        l.jobs.push_back(e);
        while l.jobs.len() > 64 {
            l.jobs.pop_front();
        }
    });
}

/// Render thread: an in-between's replay job.
pub fn between_job(tick: u64, alpha: f32, start: Instant, end: Instant) {
    if !on() {
        return;
    }
    let mut e = Entry { game: false, tick, alpha, ..Default::default() };
    e.at[1] = Some(ms(start));
    e.at[4] = Some(ms(end));
    with(|l| {
        l.jobs.push_back(e);
        while l.jobs.len() > 64 {
            l.jobs.pop_front();
        }
    });
}

/// Main loop: the input behind a game frame handed over at `handover`:
/// the newest input event before its tick and the tick's start.
pub fn game_input(handover: Instant, event: Option<Instant>, tick_start: Option<Instant>) {
    if !on() {
        return;
    }
    with(|l| {
        l.inputs.push_back((ms(handover), [event.map(ms), tick_start.map(ms)]));
        while l.inputs.len() > 64 {
            l.inputs.pop_front();
        }
    });
}

/// Main loop: a game frame's picture (handed over at `handover`) is taken
/// as game frame `tick`.
pub fn game_taken(handover: Instant, tick: u64, now: Instant) {
    if !on() {
        return;
    }
    with(|l| {
        let mut e = l.take_job(true, (ms(handover), tick, 0));
        e.tick = tick;
        e.at[0] = Some(ms(handover));
        e.at[5] = Some(ms(now));
        let h = ms(handover);
        if let Some(i) = l.inputs.iter().position(|x| x.0 == h) {
            e.input = l.inputs[i].1;
            l.inputs.drain(..=i);
        }
        l.replace_waiting(e);
    });
}

/// Main loop: an in-between picture is taken to be shown.
pub fn between_taken(tick: u64, alpha: f32, now: Instant) {
    if !on() {
        return;
    }
    with(|l| {
        let mut e = l.take_job(false, (0.0, tick, alpha.to_bits()));
        e.at[5] = Some(ms(now));
        l.replace_waiting(e);
    });
}

/// A redraw skipped its present (`busy`: the swap chain was not ready;
/// else nothing new).
pub fn skipped(busy: bool) {
    if !on() {
        return;
    }
    with(|l| {
        if let Some(e) = l.waiting.as_mut() {
            e.skips[usize::from(busy)] += 1;
        }
    });
}

/// A redraw presented: the waiting picture (if any) was shown by it, in
/// GPU submission `at`.
pub fn presented(at: u64, acquire: Instant, submit: Instant, present: Instant, end: Instant) {
    if !on() {
        return;
    }
    with(|l| {
        if let Some(mut e) = l.waiting.take() {
            e.shown = [Some(ms(acquire)), Some(ms(submit)), Some(ms(present)), Some(ms(end))];
            l.out_there.push_back((at, e));
            while l.out_there.len() > 8 {
                let (_, e) = l.out_there.pop_front().expect("not empty");
                l.write(&e);
            }
        }
    });
}

/// The GPU was done with submission `at` at `done`.
pub fn finished(at: u64, done: Instant, due: Option<Instant>) {
    if !on() {
        return;
    }
    with(|l| {
        while l.out_there.front().is_some_and(|e| e.0 <= at) {
            let (a, mut e) = l.out_there.pop_front().expect("not empty");
            if a == at {
                e.done = [Some(ms(done)), due.map(ms)];
            }
            l.write(&e);
        }
    });
}

/// Writes out what is buffered (end of a perf test).
pub fn flush() {
    if !on() {
        return;
    }
    with(|l| {
        if let Some(o) = l.out.as_mut() {
            let _ = o.flush();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jobs_meet_their_pictures() {
        let mut l = Log::default();
        let e = Entry { game: true, at: [Some(1.0), Some(2.0), Some(3.0), Some(4.0), Some(5.0), None], ..Default::default() };
        l.jobs.push_back(Entry { game: true, at: [Some(0.5), None, None, None, None, None], ..Default::default() });
        l.jobs.push_back(e);
        let mut b = Entry { game: false, tick: 7, alpha: 0.5, ..Default::default() };
        b.at[1] = Some(6.0);
        l.jobs.push_back(b);
        let g = l.take_job(true, (1.0, 7, 0));
        assert_eq!(g.at[2], Some(3.0));
        // The older, never-taken job went with it.
        assert_eq!(l.jobs.len(), 1);
        let b = l.take_job(false, (0.0, 7, 0.5f32.to_bits()));
        assert_eq!(b.at[1], Some(6.0));
        assert!(l.jobs.is_empty());
        // Unknown: an empty entry.
        let u = l.take_job(false, (0.0, 9, 0.25f32.to_bits()));
        assert_eq!((u.tick, u.at[1]), (9, None));
    }
}
