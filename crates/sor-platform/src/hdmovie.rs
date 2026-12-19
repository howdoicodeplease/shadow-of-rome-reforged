//! Enhanced (upscaled) movies made by the optional enhance step.
//!
//! The game's movies (IMAGE1, 30 files, and IMAGE2, 40 files) are 512x320
//! MPEG-2 at 29.97 pictures a second, and every picture is two 512x160
//! fields stacked: the top half, then the bottom half (59.94 fields a
//! second). The enhance step upscales each field into its own progressive
//! HD frame, so an HD movie has exactly twice as many frames as the original
//! has pictures:
//!
//! ```text
//! game/movies-hd/index.txt          one line per movie (see HdPack::open)
//! game/movies-hd/IMAGE1/0000.m2v    MPEG-2 elementary stream, frame = 2 * picture + half
//! ```
//!
//! [`HdMovie`] decodes ahead on its own thread and never blocks the caller:
//! [`HdMovie::frame`] returns the requested frame when it is ready, else
//! the newest one before it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;

use crate::mpeg::{ycbcr_to_rgb, VideoStream};

pub use filmcraft_mpeg2v::Picture;

/// One movie in the pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdEntry {
    /// Frames (fields of the original): exactly 2 x the original's pictures.
    pub frames: u32,
    pub width: u32,
    pub height: u32,
    /// The original's pictures, as counted by the enhance step.
    pub pictures: u32,
    pub path: PathBuf,
}

/// The installed HD movies.
#[derive(Debug, Clone, Default)]
pub struct HdPack {
    entries: HashMap<(u8, u16), HdEntry>,
}

pub const INDEX: &str = "index.txt";

/// `IMAGE1/0007 pictures=975 frames=1950 size=1536x960`
pub fn index_line(bank: u8, index: u16, pictures: u32, width: u32, height: u32) -> String {
    format!("IMAGE{bank}/{index:04} pictures={pictures} frames={} size={width}x{height}", pictures * 2)
}

impl HdPack {
    /// Reads `dir/index.txt`. Movies whose file is missing are left out.
    pub fn open(dir: &Path) -> Option<HdPack> {
        let text = std::fs::read_to_string(dir.join(INDEX)).ok()?;
        let mut entries = HashMap::new();
        for l in text.lines().filter(|l| !l.starts_with('#')) {
            let mut w = l.split_whitespace();
            let Some(id) = w.next() else { continue };
            let Some((b, i)) = id.strip_prefix("IMAGE").and_then(|r| r.split_once('/')) else { continue };
            let (Ok(bank), Ok(index)) = (b.parse::<u8>(), i.parse::<u16>()) else { continue };
            let (mut pictures, mut frames, mut size) = (0u32, 0u32, (0u32, 0u32));
            for kv in w {
                match kv.split_once('=') {
                    Some(("pictures", v)) => pictures = v.parse().unwrap_or(0),
                    Some(("frames", v)) => frames = v.parse().unwrap_or(0),
                    Some(("size", v)) => {
                        if let Some((a, b)) = v.split_once('x') {
                            size = (a.parse().unwrap_or(0), b.parse().unwrap_or(0));
                        }
                    }
                    _ => {}
                }
            }
            let path = dir.join(format!("IMAGE{bank}")).join(format!("{index:04}.m2v"));
            if frames == 0 || frames != pictures * 2 || size.0 == 0 || !path.is_file() {
                continue;
            }
            entries.insert((bank, index), HdEntry { frames, width: size.0, height: size.1, pictures, path });
        }
        Some(HdPack { entries })
    }

    pub fn entry(&self, bank: u8, index: u16) -> Option<&HdEntry> {
        self.entries.get(&(bank, index))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Starts decoding a movie from its first frame.
    pub fn movie(&self, bank: u8, index: u16) -> Option<HdMovie> {
        HdMovie::start(self.entry(bank, index)?.clone())
    }

    /// Starts decoding a movie at (the closed GOP holding) frame `first`.
    pub fn movie_at(&self, bank: u8, index: u16, first: u32) -> Option<HdMovie> {
        HdMovie::start_at(self.entry(bank, index)?.clone(), first)
    }
}

/// One decoded HD frame as the decoder made it: YCbCr planes (BT.601
/// studio range), converted on the GPU by the renderer.
#[derive(Debug, Clone)]
pub struct HdFrame {
    pub index: u32,
    pub width: u32,
    pub height: u32,
    pub pic: Arc<filmcraft_mpeg2v::Picture>,
}

impl HdFrame {
    /// RGBA8 rows, alpha 0x80 (tools and tests).
    pub fn rgba(&self) -> Vec<u8> {
        to_rgba(&self.pic)
    }
}

/// A movie being decoded ahead of playback.
pub struct HdMovie {
    pub entry: HdEntry,
    rx: Receiver<HdFrame>,
    /// The newest frame taken from the decoder.
    held: Option<HdFrame>,
    done: bool,
}

/// Frames decoded ahead of the one asked for.
const AHEAD: usize = 6;

/// Closed GOPs decoded at once, each on its own thread (an HD frame takes
/// a single decoder longer than a field lasts on slower CPUs).
fn workers() -> usize {
    std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4))
}

/// The stream cut at its sequence headers: (start, end, pictures before).
/// The enhance step writes closed GOPs, each after its own sequence
/// header, so every piece decodes on its own.
pub fn segments(es: &[u8]) -> Vec<(usize, usize, u32)> {
    let starts: Vec<usize> = es.windows(4).enumerate().filter(|(_, w)| *w == [0, 0, 1, 0xb3]).map(|(i, _)| i).collect();
    if starts.is_empty() {
        return vec![(0, es.len(), 0)];
    }
    let mut out = Vec::with_capacity(starts.len());
    let mut before = 0u32;
    for (k, &a) in starts.iter().enumerate() {
        let a = if k == 0 { 0 } else { a };
        let b = starts.get(k + 1).copied().unwrap_or(es.len());
        out.push((a, b, before));
        before += es[a..b].windows(4).filter(|w| *w == [0, 0, 1, 0]).count() as u32;
    }
    out
}

impl HdMovie {
    fn start(entry: HdEntry) -> Option<HdMovie> {
        Self::start_at(entry, 0)
    }

    /// Starts decoding at the closed GOP holding frame `first` (frames
    /// before it are not sent).
    pub fn start_at(entry: HdEntry, first: u32) -> Option<HdMovie> {
        if !entry.path.is_file() {
            return None;
        }
        let (tx, rx) = sync_channel(AHEAD);
        let path = entry.path.clone();
        std::thread::Builder::new()
            .name("hd-movie".into())
            .spawn(move || {
                // Read here, not on the caller's thread (a movie is a few
                // hundred MB): the caller shows the original until frames come.
                let Ok(data) = std::fs::read(&path) else { return };
                let segs = segments(&data);
                let from = segs.iter().rposition(|s| s.2 <= first).unwrap_or(0);
                let segs = &segs[from..];
                use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
                use std::sync::{Condvar, Mutex};
                let next = AtomicUsize::new(0);
                // Segments sent so far (workers stay a few ahead of it).
                let sent = Mutex::new(0usize);
                let cv = Condvar::new();
                let stop = AtomicBool::new(false);
                let done: Vec<Mutex<Option<Vec<filmcraft_mpeg2v::Picture>>>> = segs.iter().map(|_| Mutex::new(None)).collect();
                let n_workers = workers();
                std::thread::scope(|sc| {
                    for _ in 0..n_workers {
                        sc.spawn(|| loop {
                            let i = next.fetch_add(1, Ordering::SeqCst);
                            if i >= segs.len() {
                                return;
                            }
                            {
                                let mut s = sent.lock().unwrap_or_else(|e| e.into_inner());
                                while i > *s + n_workers + 1 && !stop.load(Ordering::SeqCst) {
                                    s = cv.wait(s).unwrap_or_else(|e| e.into_inner());
                                }
                            }
                            if stop.load(Ordering::SeqCst) {
                                return;
                            }
                            let (a, b, _) = segs[i];
                            let mut v = VideoStream::new();
                            v.push(&data[a..b]);
                            let mut pics = Vec::new();
                            while let Some(p) = v.next_picture(true) {
                                pics.push(p);
                            }
                            *done[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(pics);
                            cv.notify_all();
                        });
                    }
                    // In order, to the player.
                    'send: for (i, seg) in segs.iter().enumerate() {
                        let pics = loop {
                            if let Some(p) = done[i].lock().unwrap_or_else(|e| e.into_inner()).take() {
                                break p;
                            }
                            let s = sent.lock().unwrap_or_else(|e| e.into_inner());
                            let _ = cv.wait_timeout(s, std::time::Duration::from_millis(5));
                        };
                        for (k, pic) in pics.into_iter().enumerate() {
                            let index = seg.2 + k as u32;
                            if index < first {
                                continue;
                            }
                            let f = HdFrame { index, width: pic.width, height: pic.height, pic: Arc::new(pic) };
                            if tx.send(f).is_err() {
                                break 'send; // the movie was dropped
                            }
                        }
                        *sent.lock().unwrap_or_else(|e| e.into_inner()) = i + 1;
                        cv.notify_all();
                    }
                    stop.store(true, Ordering::SeqCst);
                    cv.notify_all();
                });
            })
            .ok()?;
        Some(HdMovie { entry, rx, held: None, done: false })
    }

    /// The newest frame taken from the decoder.
    pub fn held(&self) -> Option<u32> {
        self.held.as_ref().map(|h| h.index)
    }

    /// Frame `n` (2 x picture + half) if decoded, else the newest decoded
    /// frame before it (`None` before the first). Never waits.
    pub fn frame(&mut self, n: u32) -> Option<&HdFrame> {
        while !self.done && self.held.as_ref().map_or(true, |h| h.index < n) {
            match self.rx.try_recv() {
                Ok(f) => self.held = Some(f),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => self.done = true,
            }
        }
        self.held.as_ref().filter(|h| h.index <= n)
    }

    /// Like [`HdMovie::frame`], but waits for frame `n` to be decoded (tools
    /// and tests).
    pub fn frame_blocking(&mut self, n: u32) -> Option<&HdFrame> {
        while !self.done && self.held.as_ref().map_or(true, |h| h.index < n) {
            match self.rx.recv() {
                Ok(f) => self.held = Some(f),
                Err(_) => self.done = true,
            }
        }
        self.held.as_ref().filter(|h| h.index == n)
    }
}

/// A decoded picture as RGBA8 rows (BT.601 studio range, as the IPU).
pub fn to_rgba(pic: &filmcraft_mpeg2v::Picture) -> Vec<u8> {
    let (w, h) = (pic.width as usize, pic.height as usize);
    let (cw, ch) = (pic.chroma_width() as usize, pic.chroma_height() as usize);
    let (sx, sy) = (if cw < w { 2 } else { 1 }, if ch < h { 2 } else { 1 });
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        let cy = (y / sy).min(ch - 1);
        for x in 0..w {
            let cx = (x / sx).min(cw - 1);
            let (r, g, b) = ycbcr_to_rgb(pic.y[y * w + x], pic.cb[cy * cw + cx], pic.cr[cy * cw + cx]);
            let o = (y * w + x) * 4;
            out[o..o + 4].copy_from_slice(&[r, g, b, 0x80]);
        }
    }
    out
}

/// The two fields of an original movie picture as RGB8 rows, top half first.
pub fn fields_rgb(pic: &filmcraft_mpeg2v::Picture) -> [Vec<u8>; 2] {
    let rgba = to_rgba(pic);
    let (w, h) = (pic.width as usize, pic.height as usize);
    let half = h / 2;
    let field = |y0: usize| {
        let mut f = Vec::with_capacity(w * half * 3);
        for y in y0..y0 + half {
            for p in rgba[y * w * 4..(y + 1) * w * 4].chunks_exact(4) {
                f.extend_from_slice(&p[..3]);
            }
        }
        f
    };
    [field(0), field(half)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_lines_round_trip() {
        let dir = std::env::temp_dir().join(format!("hdpack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("IMAGE1")).unwrap();
        std::fs::write(dir.join("IMAGE1/0007.m2v"), b"x").unwrap();
        let text = format!(
            "# test\n{}\n{}\nIMAGE1/0008 pictures=3 frames=5 size=1x1\n",
            index_line(1, 7, 975, 1536, 960),
            index_line(2, 1, 10, 1536, 960) // file missing
        );
        std::fs::write(dir.join(INDEX), text).unwrap();
        let p = HdPack::open(&dir).unwrap();
        assert_eq!(p.len(), 1);
        let e = p.entry(1, 7).unwrap();
        assert_eq!((e.frames, e.width, e.height, e.pictures), (1950, 1536, 960, 975));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
