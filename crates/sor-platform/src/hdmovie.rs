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
}

/// One decoded HD frame: RGBA8 rows, alpha 0x80 (the PS2's opaque, as the
/// original movie pixels).
#[derive(Debug, Clone)]
pub struct HdFrame {
    pub index: u32,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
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

impl HdMovie {
    fn start(entry: HdEntry) -> Option<HdMovie> {
        let data = std::fs::read(&entry.path).ok()?;
        let (tx, rx) = sync_channel(AHEAD);
        std::thread::Builder::new()
            .name("hd-movie".into())
            .spawn(move || {
                let mut v = VideoStream::new();
                v.push(&data);
                drop(data);
                let mut n = 0u32;
                while let Some(pic) = v.next_picture(true) {
                    let f = HdFrame {
                        index: n,
                        width: pic.width,
                        height: pic.height,
                        rgba: Arc::new(to_rgba(&pic)),
                    };
                    n += 1;
                    if tx.send(f).is_err() {
                        return; // the movie was dropped
                    }
                }
            })
            .ok()?;
        Some(HdMovie { entry, rx, held: None, done: false })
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
