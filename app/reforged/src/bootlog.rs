//! Boot timing: what the game did between the exe starting and the title
//! (or the first game picture), with how long each step took, written to
//! `boot-log.txt` beside the game. Also notes every stretch longer than
//! [`STALL`] in which the window's thread was busy and could not answer
//! Windows (the "not responding" freezes), and what it was doing.
//!
//! Cheap (a few lines a run) and always on: it changes nothing the player
//! sees. The file is rewritten each start.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// A busy stretch on the window's thread worth writing down.
pub const STALL: Duration = Duration::from_millis(250);
/// After this long the log is written even if the title never came.
const GIVE_UP: Duration = Duration::from_secs(600);

struct Log {
    lines: Vec<String>,
    last: Duration,
    written: bool,
}

static START: OnceLock<Instant> = OnceLock::new();
static LOG: Mutex<Log> = Mutex::new(Log { lines: Vec::new(), last: Duration::ZERO, written: false });

/// The moment the exe started (first call wins: call it at the top of main).
pub fn start() -> Instant {
    *START.get_or_init(Instant::now)
}

/// Time since the exe started.
pub fn since_start() -> Duration {
    start().elapsed()
}

fn push(line: String) {
    let mut l = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if !l.written {
        l.lines.push(line);
    }
}

/// A boot step just finished: logged with the time since start and since
/// the step before.
pub fn mark(what: &str) {
    let now = since_start();
    let mut l = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if l.written {
        return;
    }
    let step = now.saturating_sub(l.last);
    l.last = now;
    l.lines.push(format!("{:>8.0} ms  {:>+7.0} ms  {what}", ms(now), ms(step)));
}

/// The window's thread was busy for `took` doing `what`.
pub fn stall(what: &str, took: Duration) {
    if took < STALL {
        return;
    }
    let now = since_start();
    push(format!("{:>8.0} ms  BUSY {:>6.0} ms  {what}", ms(now), ms(took)));
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// Whether the log is still being kept.
pub fn open() -> bool {
    !LOG.lock().unwrap_or_else(|e| e.into_inner()).written
}

/// Writes `boot-log.txt` in `dir` (once a run); `why` ends the log.
pub fn finish(dir: &std::path::Path, why: &str) {
    mark(why);
    let (n, took) = sor_mod::texpack::decode_stats();
    // All decodes, the background loader threads' included (not only
    // render-thread time; SOR_RENDER_STATS has that per 120 frames).
    push(format!("texture packs: {n} PNG(s) decoded so far, {:.0} ms in all (all threads)", ms(took)));
    let text = {
        let mut l = LOG.lock().unwrap_or_else(|e| e.into_inner());
        if l.written {
            return;
        }
        l.written = true;
        let mut t = String::from(
            "Shadow of Rome: Reforged boot log (rewritten each start)\n\
             time since start, time since the step before, step; BUSY = the window could not answer for that long\n\n",
        );
        for line in &l.lines {
            t.push_str(line);
            t.push('\n');
        }
        t
    };
    if let Err(e) = std::fs::write(dir.join("boot-log.txt"), &text) {
        eprintln!("reforged: boot-log.txt: {e}");
    }
    print!("{text}");
}

/// Writes the log if it has run too long (the title never came).
pub fn give_up(dir: &std::path::Path) {
    if open() && since_start() > GIVE_UP {
        finish(dir, "still not in the game after 10 minutes");
    }
}

/// Times one stretch of window-thread work: logs it as a stall when long.
pub struct Busy {
    what: &'static str,
    at: Instant,
}

impl Busy {
    pub fn new(what: &'static str) -> Busy {
        Busy { what, at: Instant::now() }
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        stall(self.what, self.at.elapsed());
    }
}

/// Where the boot is, as the window sees it: decides when the F7 overlay
/// may show (not before the game has loaded) and when the log is written.
#[derive(Debug, Default)]
pub struct BootView {
    /// The game's first screen (the title, or a game picture) is up.
    pub loaded: bool,
    title_seen: bool,
    left_at: Option<u64>,
    first_picture: bool,
    frame_at: Option<Instant>,
}

/// Game ticks with a picture before a run with no title (the original
/// title screen, a test) counts as loaded.
const LOADED_TICKS: u64 = 600;
/// Game ticks after the title is left before the first load counts as done.
const IN_GAME_TICKS: u64 = 300;

impl BootView {
    /// At the top of each redraw: a long stretch since the last one is
    /// a freeze (the window answered nothing in between).
    pub fn frame_start(&mut self) {
        if !open() {
            return;
        }
        let now = Instant::now();
        if let Some(t) = self.frame_at.replace(now) {
            stall("one frame, start to start", now - t);
        }
    }

    /// Per redraw: `title` the PC title is up, `card` the "Starting new
    /// game" card, `picture` a game picture exists, `ticks` game ticks so
    /// far. Logs the steps it sees; returns true once loaded.
    pub fn update(&mut self, title: bool, card: bool, picture: bool, ticks: u64) -> bool {
        if self.loaded && !open() {
            return true;
        }
        let dir = || crate::display::game_folder();
        if picture && !self.first_picture {
            self.first_picture = true;
            mark("first game picture");
        }
        if !self.loaded && (title || card || (picture && ticks >= LOADED_TICKS)) {
            self.loaded = true;
            mark(if title { "title on screen (overlay may show from now)" } else { "game on screen (overlay may show from now)" });
        }
        if title {
            self.title_seen = true;
        }
        if self.title_seen && !title && !card && self.left_at.is_none() {
            self.left_at = Some(ticks);
            mark("title left, first area loading");
        }
        if let Some(t) = self.left_at {
            if ticks >= t + IN_GAME_TICKS {
                finish(&dir(), "in the game (5 s of game time after the title)");
            }
        }
        if !self.title_seen && self.loaded && ticks >= LOADED_TICKS * 3 {
            finish(&dir(), "playing with no PC title");
        }
        if since_start() > GIVE_UP {
            give_up(&dir());
        }
        self.loaded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_and_stalls_are_written_once() {
        start();
        mark("one");
        stall("short", Duration::from_millis(10));
        stall("long", Duration::from_millis(400));
        let dir = std::env::temp_dir().join(format!("bootlog-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        finish(&dir, "done");
        mark("after");
        let t = std::fs::read_to_string(dir.join("boot-log.txt")).unwrap();
        assert!(t.contains("one"));
        assert!(t.contains("BUSY"));
        assert!(t.contains("long"));
        assert!(!t.contains("short"));
        assert!(t.contains("done"));
        assert!(!t.contains("after"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn overlay_waits_for_the_title() {
        let mut v = BootView::default();
        assert!(!v.update(false, false, false, 0));
        assert!(!v.update(false, false, true, 100));
        assert!(v.update(true, false, true, 200));
        assert!(v.update(false, false, true, 300));
        let mut v = BootView::default();
        assert!(v.update(false, false, true, LOADED_TICKS));
    }
}
