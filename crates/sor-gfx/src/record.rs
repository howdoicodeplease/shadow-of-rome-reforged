//! Records what the front end is fed (VIF1 and GIF transfers, GS register
//! writes, VSyncs) from the start, so a run can be replayed away from the
//! game with `tools/gfx-replay`: the VU1 stage, the GS and the renderer see
//! exactly the same input. Holds no game code: the program table is stored
//! as hashes and port names only.
//!
//! Turned on with `SOR_GFX_RECORD=<path>`; `SOR_GFX_RECORD_FRAMES` stops it
//! after that many VSyncs (default: never). Format, little-endian:
//! `b"SORGFX1\0"`, `u32` table size, entries (`u64` hash, `u8` index in
//! `Kind::ALL`), then records: `1` VIF1 / `2` GIF transfer (`u32` length,
//! bytes), `3` register write (`u32` address, `u64` value), `4` VSync
//! (`u8` field).
//!
//! A bug report's recording ([`Ring`]) starts mid-run instead, so it is
//! `b"SORGFX2\0"`: the same table, then the front end's state at the first
//! event (`u32` length, [`crate::state_pack`] bytes), then the events.

use std::fs::File;
use std::io::{BufWriter, Read, Write};

use sor_vu1::{Kind, ProgramTable};

pub struct Recorder {
    out: BufWriter<File>,
    frames_left: Option<u64>,
}

/// One recorded event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Vif1(Vec<u8>),
    Gif(Vec<u8>),
    Write(u32, u64),
    VSync(u8),
}

impl Recorder {
    /// Starts recording if `SOR_GFX_RECORD` is set.
    pub fn from_env(table: &ProgramTable) -> Option<Recorder> {
        let path = std::env::var_os("SOR_GFX_RECORD")?;
        let frames_left = std::env::var("SOR_GFX_RECORD_FRAMES")
            .ok()
            .and_then(|v| v.parse().ok());
        let r = (|| -> std::io::Result<Recorder> {
            let mut out = BufWriter::with_capacity(1 << 20, File::create(&path)?);
            out.write_all(b"SORGFX1\0")?;
            let entries = table.entries();
            out.write_all(&(entries.len() as u32).to_le_bytes())?;
            for (h, k) in entries {
                let i = Kind::ALL.iter().position(|&x| x == k).unwrap_or(255) as u8;
                out.write_all(&h.to_le_bytes())?;
                out.write_all(&[i])?;
            }
            Ok(Recorder { out, frames_left })
        })();
        match r {
            Ok(r) => {
                eprintln!("gfx: recording to {}", std::path::Path::new(&path).display());
                Some(r)
            }
            Err(e) => {
                eprintln!("gfx: cannot record: {e}");
                None
            }
        }
    }

    fn put(&mut self, tag: u8, data: &[u8]) {
        let _ = self.out.write_all(&[tag]);
        let _ = self.out.write_all(&(data.len() as u32).to_le_bytes());
        let _ = self.out.write_all(data);
    }

    pub fn vif1(&mut self, data: &[u8]) {
        self.put(1, data);
    }

    pub fn gif(&mut self, data: &[u8]) {
        self.put(2, data);
    }

    pub fn write(&mut self, addr: u32, v: u64) {
        let _ = self.out.write_all(&[3]);
        let _ = self.out.write_all(&addr.to_le_bytes());
        let _ = self.out.write_all(&v.to_le_bytes());
    }

    /// Records a VSync; false once the recording is complete.
    pub fn vsync(&mut self, field: u8) -> bool {
        let _ = self.out.write_all(&[4, field]);
        if let Some(n) = self.frames_left.as_mut() {
            *n = n.saturating_sub(1);
            if *n == 0 {
                let _ = self.out.flush();
                eprintln!("gfx: recording finished");
                return false;
            }
        }
        true
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let _ = self.out.flush();
    }
}

/// Reads a recording as a stream: the program table up front, then the
/// events one at a time (a long run is gigabytes).
pub struct Reader<R: Read> {
    r: R,
    pub table: ProgramTable,
    /// `SORGFX2` (a bug report's ring buffer): the VU1 and GS state to load
    /// before the first event ([`crate::Frontend::load_state`]).
    pub start_state: Option<Vec<u8>>,
}

fn bad(w: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, w.to_string())
}

fn exact<R: Read, const N: usize>(r: &mut R) -> std::io::Result<[u8; N]> {
    let mut b = [0u8; N];
    r.read_exact(&mut b)?;
    Ok(b)
}

impl<R: Read> Reader<R> {
    pub fn new(mut r: R) -> std::io::Result<Self> {
        let magic = exact::<R, 8>(&mut r)?;
        let v2 = &magic == b"SORGFX2\0";
        if &magic != b"SORGFX1\0" && !v2 {
            return Err(bad("not a SORGFX recording"));
        }
        let n = u32::from_le_bytes(exact(&mut r)?);
        let mut table = ProgramTable::new();
        for _ in 0..n {
            let h = u64::from_le_bytes(exact(&mut r)?);
            let [i] = exact::<R, 1>(&mut r)?;
            if let Some(&k) = Kind::ALL.get(i as usize) {
                table.insert_hash(h, k);
            }
        }
        let start_state = if v2 {
            let n = u32::from_le_bytes(exact(&mut r)?) as usize;
            let mut st = vec![0u8; n];
            r.read_exact(&mut st)?;
            Some(st)
        } else {
            None
        };
        Ok(Reader { r, table, start_state })
    }

    /// The next event; `None` at the end (or where a cut-off run stopped).
    pub fn next_event(&mut self) -> Option<Event> {
        let [tag] = exact::<R, 1>(&mut self.r).ok()?;
        match tag {
            1 | 2 => {
                let len = u32::from_le_bytes(exact(&mut self.r).ok()?) as usize;
                let mut d = vec![0u8; len];
                self.r.read_exact(&mut d).ok()?;
                Some(if tag == 1 { Event::Vif1(d) } else { Event::Gif(d) })
            }
            3 => {
                let a = u32::from_le_bytes(exact(&mut self.r).ok()?);
                let v = u64::from_le_bytes(exact(&mut self.r).ok()?);
                Some(Event::Write(a, v))
            }
            4 => Some(Event::VSync(exact::<R, 1>(&mut self.r).ok()?[0])),
            _ => None,
        }
    }
}

/// The table section of a recording (after the magic).
fn table_bytes(table: &ProgramTable) -> Vec<u8> {
    let entries = table.entries();
    let mut b = Vec::with_capacity(4 + entries.len() * 9);
    b.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (h, k) in entries {
        let i = Kind::ALL.iter().position(|&x| x == k).unwrap_or(255) as u8;
        b.extend_from_slice(&h.to_le_bytes());
        b.push(i);
    }
    b
}

/// Bytes kept in blocks of a fixed size: a segment is hundreds of MB, and
/// in one buffer every growth copied all of it at once (18-24 ms stalls on
/// the PC, Dec 22). Blocks are never grown, and are used again.
#[derive(Default)]
struct Blocks {
    full: Vec<Vec<u8>>,
    len: usize,
}

const BLOCK: usize = 16 << 20;

impl Blocks {
    fn extend(&mut self, mut data: &[u8], spare: &mut Vec<Vec<u8>>) {
        self.len += data.len();
        while !data.is_empty() {
            if self.full.last().is_none_or(|b| b.len() == BLOCK) {
                self.full.push(spare.pop().unwrap_or_else(|| Vec::with_capacity(BLOCK)));
            }
            let Some(b) = self.full.last_mut() else { return };
            let (now, rest) = data.split_at(data.len().min(BLOCK - b.len()));
            b.extend_from_slice(now);
            data = rest;
        }
    }
}

/// One stretch of a [`Ring`]: the front-end state where it starts (asked
/// of the GS stage, which answers once it has drawn every earlier frame)
/// and the events since.
struct Segment {
    state: Option<Vec<u8>>,
    pending: Option<std::sync::mpsc::Receiver<Vec<u8>>>,
    events: Blocks,
    frames: u32,
}

impl Segment {
    /// Picks up the state if the GS stage has answered; `wait` blocks for
    /// it (up to a second).
    fn poll(&mut self, wait: bool) {
        if let Some(rx) = &self.pending {
            let got = if wait {
                rx.recv_timeout(std::time::Duration::from_secs(1)).ok()
            } else {
                rx.try_recv().ok()
            };
            if got.is_some() {
                self.state = got;
                self.pending = None;
            }
        }
    }
}

/// The last few seconds of front-end input, kept in memory for a bug
/// report (see `app/reforged/src/bugreport.rs`). Every `seg_frames` frames
/// a new segment starts from a saved VU1 + GS state; the oldest segments
/// are dropped, so between `2 * seg_frames` and `3 * seg_frames` frames
/// are kept (fewer if `max_bytes` is reached). [`Ring::dump`] writes them
/// out as a `SORGFX2` recording that `gfx-replay` plays like any other.
/// Only reads what the front end is fed: the game never sees it.
pub struct Ring {
    seg_frames: u32,
    max_bytes: usize,
    table: Vec<u8>,
    segs: std::collections::VecDeque<Segment>,
    /// Emptied blocks, for the next segments.
    spare: Vec<Vec<u8>>,
}

impl Ring {
    pub fn new(table: &ProgramTable, seg_frames: u32, max_bytes: usize) -> Ring {
        Ring {
            seg_frames: seg_frames.max(1),
            max_bytes,
            table: table_bytes(table),
            segs: Default::default(),
            spare: Vec::new(),
        }
    }

    /// Whether the next frame should start a segment (call before it).
    pub fn wants_state(&self) -> bool {
        match self.segs.back() {
            Some(s) => s.frames >= self.seg_frames,
            None => true,
        }
    }

    /// Starts a segment at the next frame; `state` delivers the front-end
    /// state as of before that frame.
    pub fn begin(&mut self, state: std::sync::mpsc::Receiver<Vec<u8>>) {
        for s in self.segs.iter_mut() {
            s.poll(false);
        }
        let total: usize = self.segs.iter().map(|s| s.events.len).sum();
        let mut total = total;
        while self.segs.len() > 2 || (self.segs.len() > 1 && total > self.max_bytes) {
            if let Some(old) = self.segs.pop_front() {
                total -= old.events.len;
                self.spare.extend(old.events.full.into_iter().map(|mut b| {
                    b.clear();
                    b
                }));
            }
        }
        self.segs.push_back(Segment { state: None, pending: Some(state), events: Blocks::default(), frames: 0 });
    }

    fn add(&mut self, parts: &[&[u8]]) {
        if let Some(s) = self.segs.back_mut() {
            for p in parts {
                s.events.extend(p, &mut self.spare);
            }
        }
    }

    fn put(&mut self, tag: u8, data: &[u8]) {
        self.add(&[&[tag], &(data.len() as u32).to_le_bytes(), data]);
    }

    pub fn vif1(&mut self, data: &[u8]) {
        self.put(1, data);
    }

    pub fn gif(&mut self, data: &[u8]) {
        self.put(2, data);
    }

    pub fn write(&mut self, addr: u32, v: u64) {
        self.add(&[&[3], &addr.to_le_bytes(), &v.to_le_bytes()]);
    }

    pub fn vsync(&mut self, field: u8) {
        self.add(&[&[4, field]]);
        if let Some(s) = self.segs.back_mut() {
            s.frames += 1;
        }
        // Blocks no segment is likely to need go back, one a frame.
        let most = self.segs.iter().map(|s| s.events.full.len()).max().unwrap_or(0);
        if self.spare.len() > most + 1 {
            self.spare.pop();
        }
    }

    /// Frames held now, and their size in bytes.
    pub fn held(&self) -> (u32, usize) {
        (self.segs.iter().map(|s| s.frames).sum(), self.segs.iter().map(|s| s.events.len).sum())
    }

    /// The held frames as a `SORGFX2` recording, from the oldest segment
    /// whose starting state arrived; and how many frames it holds. `None`
    /// if there is nothing yet.
    pub fn dump(&mut self) -> Option<(Vec<u8>, u32)> {
        for s in self.segs.iter_mut() {
            s.poll(true);
        }
        let first = self.segs.iter().position(|s| s.state.is_some())?;
        let state = self.segs[first].state.as_ref()?;
        let size: usize = self.segs.iter().skip(first).map(|s| s.events.len).sum();
        let mut out = Vec::with_capacity(8 + self.table.len() + 4 + state.len() + size);
        out.extend_from_slice(b"SORGFX2\0");
        out.extend_from_slice(&self.table);
        out.extend_from_slice(&(state.len() as u32).to_le_bytes());
        out.extend_from_slice(state);
        let mut frames = 0;
        for s in self.segs.iter().skip(first) {
            for b in &s.events.full {
                out.extend_from_slice(b);
            }
            frames += s.frames;
        }
        Some((out, frames))
    }
}

/// Reads a whole recording: the program table and the events.
pub fn read(r: impl Read) -> std::io::Result<(ProgramTable, Vec<Event>)> {
    let mut rd = Reader::new(r)?;
    let mut ev = Vec::new();
    while let Some(e) = rd.next_event() {
        ev.push(e);
    }
    Ok((rd.table, ev))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let path = std::env::temp_dir().join(format!("sorgfx-test-{}.rec", std::process::id()));
        let mut t = ProgramTable::new();
        t.insert_hash(0x1234, Kind::Water);
        {
            let mut out = BufWriter::new(File::create(&path).unwrap());
            out.write_all(b"SORGFX1\0").unwrap();
            out.write_all(&1u32.to_le_bytes()).unwrap();
            out.write_all(&0x1234u64.to_le_bytes()).unwrap();
            let i = Kind::ALL.iter().position(|&k| k == Kind::Water).unwrap() as u8;
            out.write_all(&[i]).unwrap();
            let mut r = Recorder {
                out,
                frames_left: Some(2),
            };
            r.vif1(&[1, 2, 3]);
            r.write(0x1200_0000, 7);
            assert!(r.vsync(1));
            r.gif(&[9; 16]);
            assert!(!r.vsync(0));
        }
        let (table, ev) = read(File::open(&path).unwrap()).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(table.entries(), vec![(0x1234, Kind::Water)]);
        assert_eq!(
            ev,
            vec![
                Event::Vif1(vec![1, 2, 3]),
                Event::Write(0x1200_0000, 7),
                Event::VSync(1),
                Event::Gif(vec![9; 16]),
                Event::VSync(0),
            ]
        );
    }

    #[test]
    fn ring_keeps_recent_segments() {
        let mut t = ProgramTable::new();
        t.insert_hash(0x99, Kind::Water);
        let mut ring = Ring::new(&t, 2, usize::MAX);
        assert!(ring.dump().is_none());
        for f in 0..7u8 {
            if ring.wants_state() {
                let (tx, rx) = std::sync::mpsc::sync_channel(1);
                tx.send(vec![f; 3]).unwrap();
                ring.begin(rx);
            }
            ring.write(0x1200_0000, u64::from(f));
            ring.gif(&[f; 16]);
            ring.vsync(f & 1);
        }
        // Segments start at frames 0, 2, 4, 6: the last three are kept.
        let (bytes, frames) = ring.dump().unwrap();
        assert_eq!(frames, 5);
        let mut rd = Reader::new(&bytes[..]).unwrap();
        assert_eq!(rd.table.entries(), vec![(0x99, Kind::Water)]);
        assert_eq!(rd.start_state, Some(vec![2; 3]));
        let mut ev = Vec::new();
        while let Some(e) = rd.next_event() {
            ev.push(e);
        }
        assert_eq!(ev.len(), 15);
        assert_eq!(ev[0], Event::Write(0x1200_0000, 2));
        assert_eq!(ev[1], Event::Gif(vec![2; 16]));
        assert_eq!(ev[14], Event::VSync(0));
    }

    /// Transfers that cross blocks come back whole, and once the ring is
    /// full a new segment takes the oldest one's blocks.
    #[test]
    fn ring_blocks_split_and_are_used_again() {
        let mut ring = Ring::new(&ProgramTable::new(), 2, usize::MAX);
        let big = |f: u8| (0..BLOCK * 2 / 3).map(|i| (i % 251) as u8 ^ f).collect::<Vec<u8>>();
        for f in 0..8u8 {
            if ring.wants_state() {
                let (tx, rx) = std::sync::mpsc::sync_channel(1);
                tx.send(vec![f]).unwrap();
                ring.begin(rx);
            }
            ring.vif1(&big(f));
            ring.vsync(0);
            assert!(ring.segs.iter().flat_map(|s| &s.events.full).chain(&ring.spare).all(|b| b.capacity() == BLOCK));
        }
        // Three segments of two blocks, and what one more left over.
        assert!(ring.segs.iter().map(|s| s.events.full.len()).sum::<usize>() + ring.spare.len() <= 8);
        let (bytes, frames) = ring.dump().unwrap();
        assert_eq!(frames, 6);
        assert_eq!(ring.held().1 + 8 + 4 + 4 + 1, bytes.len());
        let mut rd = Reader::new(&bytes[..]).unwrap();
        for f in 2..8u8 {
            assert!(rd.next_event() == Some(Event::Vif1(big(f))), "frame {f}");
            assert_eq!(rd.next_event(), Some(Event::VSync(0)));
        }
        assert_eq!(rd.next_event(), None);
    }
}
