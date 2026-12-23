//! Reads the installed game data ahead of the game.
//!
//! The game reads its disc on its own thread and waits for the bytes. On a
//! hard disk a file that is not in memory yet can take most of a second
//! (seek, or the disk waking up), and the picture stands still for as long.
//! So a background thread reads every file but the movies once, in disc
//! order, which leaves them in the operating system's file cache. Nothing is
//! kept here and the game is never told: it reads the same bytes at the same
//! moment, only sooner.
//!
//! The thread keeps out of the way: it pauses after each read of the
//! game's, and the file the game has just started on goes first.

use std::fs::File;
use std::io::Read as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Bytes per read: small enough to give way to the game quickly.
const CHUNK: usize = 1 << 20;
/// Quiet time after a read of the game's before the thread goes on.
const QUIET_MS: u64 = 30;
/// The start of the program is busy with the disk already.
const START_AFTER: Duration = Duration::from_secs(2);
const NONE: usize = usize::MAX;

/// What the reader and the game's disc tell each other.
#[derive(Debug)]
pub(crate) struct Ahead {
    start: Instant,
    /// Milliseconds after `start` of the game's last read, plus one.
    last_read: AtomicU64,
    /// The file the game reads now, `NONE` when already dealt with.
    wanted: AtomicUsize,
}

impl Ahead {
    fn new() -> Ahead {
        Ahead { start: Instant::now(), last_read: AtomicU64::new(0), wanted: AtomicUsize::new(NONE) }
    }

    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    /// The game reads file `i`.
    pub(crate) fn game_reads(&self, i: usize) {
        self.last_read.store(self.now() + 1, Ordering::Relaxed);
        self.wanted.store(i, Ordering::Relaxed);
    }

    /// How long to stay away from the disk for the game's sake.
    fn wait_ms(&self) -> u64 {
        match self.last_read.load(Ordering::Relaxed) {
            0 => 0,
            t => (t - 1 + QUIET_MS).saturating_sub(self.now()),
        }
    }
}

/// The next file to read: the one the game is on, else the first one left.
fn next(left: &mut [bool], wanted: usize) -> Option<usize> {
    let i = if left.get(wanted) == Some(&true) { wanted } else { left.iter().position(|&l| l)? };
    left[i] = false;
    Some(i)
}

/// Files worth reading ahead: all but the movies, which are large and
/// played from start to end.
fn worth_it(path: &str) -> bool {
    !path.to_ascii_lowercase().ends_with(".pss")
}

/// Reads the files, giving way to the game. Returns the bytes read.
fn run(ahead: &Ahead, dir: &std::path::Path, files: &[String]) -> u64 {
    let mut left: Vec<bool> = files.iter().map(|p| worth_it(p)).collect();
    let mut buf = vec![0u8; CHUNK];
    let mut total = 0;
    while let Some(i) = next(&mut left, ahead.wanted.load(Ordering::Relaxed)) {
        let Ok(mut f) = File::open(dir.join(&files[i])) else { continue };
        loop {
            // Once a chunk, not until all is quiet: while music plays the
            // game reads every few pictures, and this would never end.
            let ms = ahead.wait_ms();
            if ms > 0 {
                std::thread::sleep(Duration::from_millis(ms));
            }
            match f.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => total += n as u64,
            }
        }
    }
    total
}

/// Starts the reader, once per program. None when switched off
/// (`SOR_READ_AHEAD=0`) or when no thread can be made.
pub(crate) fn start(dir: PathBuf, files: Vec<String>) -> Option<&'static Ahead> {
    static AHEAD: OnceLock<Option<Ahead>> = OnceLock::new();
    static STARTED: std::sync::Once = std::sync::Once::new();
    let ahead = AHEAD
        .get_or_init(|| (std::env::var("SOR_READ_AHEAD").as_deref() != Ok("0")).then(Ahead::new))
        .as_ref()?;
    STARTED.call_once(|| {
        let r = std::thread::Builder::new().name("read ahead".into()).spawn(move || {
            std::thread::sleep(START_AFTER);
            let t = Instant::now();
            let n = run(ahead, &dir, &files);
            println!("game data: {} MB read ahead in {:.1} s", n >> 20, t.elapsed().as_secs_f32());
        });
        if let Err(e) = r {
            eprintln!("game data: no read-ahead thread: {e}");
        }
    });
    Some(ahead)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_the_game_is_on_goes_first() {
        let mut left = vec![true, true, true, false];
        assert_eq!(next(&mut left, 2), Some(2));
        assert_eq!(next(&mut left, 2), Some(0));
        // Left out (a movie), or no file at all: carry on in order.
        assert_eq!(next(&mut left, 3), Some(1));
        assert_eq!(next(&mut left, NONE), None);
    }

    #[test]
    fn gives_way_to_the_game() {
        let a = Ahead::new();
        assert_eq!(a.wait_ms(), 0);
        a.game_reads(5);
        assert!(a.wait_ms() > 0);
        assert_eq!(a.wanted.load(Ordering::Relaxed), 5);
    }

    /// Music makes the game read all the time; the files still get read.
    #[test]
    fn gets_done_while_the_game_keeps_reading() {
        let dir = std::env::temp_dir().join(format!("sor-ahead-busy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.bin"), vec![1u8; 8 * CHUNK]).unwrap();
        let ahead = Ahead::new();
        let stop = std::sync::atomic::AtomicBool::new(false);
        let (n, took) = std::thread::scope(|s| {
            s.spawn(|| {
                while !stop.load(Ordering::Relaxed) {
                    ahead.game_reads(NONE);
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
            let t = Instant::now();
            let n = run(&ahead, &dir, &["a.bin".to_string()]);
            stop.store(true, Ordering::Relaxed);
            (n, t.elapsed())
        });
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(n, 8 * CHUNK as u64);
        assert!(took < Duration::from_secs(5), "{took:?}");
    }

    #[test]
    fn reads_all_but_the_movies() {
        let dir = std::env::temp_dir().join(format!("sor-ahead-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.bin"), vec![1u8; CHUNK + 7]).unwrap();
        std::fs::write(dir.join("b.PSS"), vec![2u8; 100]).unwrap();
        std::fs::write(dir.join("c.bin"), vec![3u8; 5]).unwrap();
        let files = ["a.bin", "b.PSS", "missing.bin", "c.bin"].map(String::from);
        assert_eq!(run(&Ahead::new(), &dir, &files), (CHUNK + 7 + 5) as u64);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
