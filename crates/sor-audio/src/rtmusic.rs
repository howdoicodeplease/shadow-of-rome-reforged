//! Real-time music: the game's looping music streams decoded straight from
//! the disc on the audio device's clock, not once per game tick.
//!
//! On the PS2 (and in this port until now) music reaches the speakers the
//! console's way: the EE reads the track into a ring, decodes it
//! (`Cms_StrDecode`, IMA ADPCM, one byte per stereo frame) into 0x8000-byte
//! buffers and hands those to the IOP stream player, which this port mixes
//! once per tick. So when ticks come late the music has to be stretched,
//! and while the game stalls (a load) it stops.
//!
//! With this on, a looping music stream is played here instead: the same
//! file, the same decoder (bit-exact with the game's, checked against its
//! decoded buffers), the same loop points, volume, fades and pause, but
//! timed by the sound device. The game still streams and decodes exactly
//! as before (nothing it can observe changes, so snapshots, replays and
//! online play stay bit-exact); its own copy of that stream is only left
//! out of the tick mix ([`claimed`]). Voices and other one-shot streams
//! stay with the game, so lip-sync is untouched.
//!
//! The track file is found from the game's own disc reads (the first read
//! into the stream's ring after it starts names a sector of the file; the
//! file starts at the `CShd` header before it). Until then, or with no
//! disc to read (headless tools), the game's own stream plays as before.
//! Finding the file and decoding up to the place to join happen on their
//! own thread ([`Job`]), never in the game's tick: after a snapshot load
//! both can take many ticks' worth of time. `SOR_RTMUSIC_SYNC=1` does them
//! in the tick (repeatable `.wav` checks).
//!
//! The rest of the file (a few MB) is then read once, from the play position
//! on, by one reader thread ([`reader`]). Neither the tick nor the sound
//! device waits for the disk: on a hard disk one read can take longer than a
//! picture. It helps the game's own copy of the stream too. That one reads
//! 96 sectors every four seconds, in the tick, and now finds them in the
//! operating system's file cache.
//!
//! File layout (`CShd`, 0x80 bytes, then `CSbd` data): `+0x10` loop begin,
//! `+0x14` loop end, `+0x18` the two ADPCM levels at the loop begin,
//! `+0x1c` samples, `+0x20` sample rate.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, Weak};

use sor_platform::cdvd::{Disc, SECTOR};
use sor_platform::GuestMem;

use crate::mix;

const STREAMS: usize = 8;
/// The game's BGM stream records (`CMS_BGM_STREAM`, 0x15c bytes each).
const HANDLES: u32 = 0x0052_49a0;
const HANDLE_SIZE: u32 = 0x15c;
const HANDLE_COUNT: u32 = 6;
const HEADER: u32 = 0x80;
/// Sectors a track starts with (about 2.7 s of stereo music).
const AHEAD: usize = 64;
/// Sectors asked of the reader at a time.
const BATCH: usize = 256;
/// A game position this far from the expected one is a seek (or a
/// snapshot load): the player jumps to it.
const SEEK_FRAMES: i64 = 48_000 * 3;
/// A track made ready off the tick may be this far behind when it is taken
/// over; the rest is decoded in the tick (well under a millisecond).
const CATCH_UP: u32 = 48_000;
/// Frames the game decodes ahead of what is heard, at the end of a burst
/// (measured against its own mix).
const BEHIND: u32 = 0x5200;

const IDX: [i32; 16] = [-1, -1, -1, -1, 2, 4, 6, 8, -1, -1, -1, -1, 2, 4, 6, 8];
const STEP: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107,
    118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
    1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894,
    6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];

/// One ADPCM step, as `Adpcm_decode_sub` does it.
#[inline]
fn step(level: &mut i32, pos: &mut i32, n: u8) {
    let diff = ((i32::from(n & 7) * 2) + 1) * STEP[*pos as usize];
    if n & 8 == 0 {
        *level = (*level + (diff >> 3)).min(0x7fff);
    } else {
        *level = (*level - (diff >> 3)).max(-32768);
    }
    *pos = (*pos + IDX[usize::from(n)]).clamp(0, 88);
}

static ENABLED: AtomicBool = AtomicBool::new(true);

/// Real-time music on (default) or the game's own tick-timed stream.
/// `SOR_RT_MUSIC=0|1` overrides.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    match std::env::var("SOR_RT_MUSIC").as_deref() {
        Ok("0") => false,
        Ok("1") => true,
        _ => ENABLED.load(Ordering::Relaxed),
    }
}

/// What the game says about one playing stream, each tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Desc {
    pub fid: i32,
    pub bank: u8,
    /// The game's decode position (`CmsBgmLoopCurr`), in frames.
    pub pos: u32,
    pub stereo: bool,
    pub mono_mix: bool,
    pub looping: bool,
    pub nsamp: u32,
    pub ring: (u32, u32),
}

#[derive(Debug, Clone, Copy)]
struct Header {
    begin: u32,
    end: u32,
    lvl: [i32; 2],
    nsamp: u32,
    rate: u32,
}

fn parse_header(s: &[u8; SECTOR]) -> Option<Header> {
    if &s[0..4] != b"CShd" || &s[0x7c..0x80] != b"CSbd" {
        return None;
    }
    let u = |o: usize| u32::from_le_bytes([s[o], s[o + 1], s[o + 2], s[o + 3]]);
    let i = |o: usize| i32::from(i16::from_le_bytes([s[o], s[o + 1]]));
    let rate = u(0x20);
    (8000..=96_000).contains(&rate).then(|| Header { begin: u(0x10), end: u(0x14), lvl: [i(0x18), i(0x1a)], nsamp: u(0x1c), rate })
}

struct Track {
    key: (i32, u8),
    base: u32,
    h: Header,
    stereo: bool,
    mono_mix: bool,
    looping: bool,
    /// Next frame to decode, its ADPCM state, and the resampler.
    pos: u32,
    st: [(i32, i32); 2],
    frac: f64,
    prev: [f32; 2],
    cur: [f32; 2],
    done: bool,
    /// Volume now and wanted (per frame ramp), pause.
    gain: f32,
    target: f32,
    paused: bool,
    /// The game's position last tick and the frames played since.
    game_pos: u32,
    played: u64,
    /// Silent frames before the track is heard: the tick sound already
    /// queued still holds the game's own copy of the music.
    delay: u32,
    sectors: HashMap<u32, Box<[u8; SECTOR]>>,
    /// The reader has a batch of this track to read.
    asked: bool,
    /// Every sector is here.
    whole: bool,
}

impl Track {
    fn data_lsn(&self, frame: u32) -> (u32, usize, bool) {
        let byte = if self.stereo { u64::from(frame) } else { u64::from(frame) / 2 } + u64::from(HEADER);
        (self.base + (byte / SECTOR as u64) as u32, (byte % SECTOR as u64) as usize, frame % 2 == 0)
    }

    /// The file frame `n` frames after the start, loops included.
    fn file_pos(&self, n: u64) -> u32 {
        let (b, e) = (u64::from(self.h.begin), u64::from(self.h.end));
        if self.looping && e > b && n >= e {
            (b + (n - b) % (e - b)) as u32
        } else {
            n.min(u64::from(self.h.nsamp)) as u32
        }
    }

    /// Up to `max` sectors still missing, in the order they are played: from
    /// the play position to the end, then from where it loops back to (or
    /// from the start, for a track that does not loop).
    fn missing(&self, max: usize) -> Vec<u32> {
        let end = if self.looping { self.h.end } else { self.h.nsamp };
        if end == 0 {
            return Vec::new();
        }
        let last = self.data_lsn(end - 1).0;
        let here = self.data_lsn(self.pos.min(end - 1)).0;
        let back = if self.looping { self.data_lsn(self.h.begin.min(end - 1)).0 } else { self.base };
        (here..=last).chain(back..here).filter(|l| !self.sectors.contains_key(l)).take(max).collect()
    }

    /// True when the game's position is not where playing on (or looping)
    /// since the last tick leads.
    fn jumped(&self, game: u32) -> bool {
        let moved = i64::from(game) - i64::from(self.game_pos);
        let wrapped = self.looping && game < self.game_pos && self.game_pos + 0x4000 >= self.h.end;
        !wrapped && (moved < -0x4000 || moved > SEEK_FRAMES)
    }

    fn start_with(&mut self, frame: u32, read: impl Fn(u32) -> Option<Box<[u8; SECTOR]>>) {
        // The game's state at a frame is only known at the start and the
        // loop begin; from anywhere else decode up from the nearer one.
        let from = if self.h.begin <= frame { self.h.begin } else { 0 };
        self.pos = from;
        self.st = [(0, 0), (0, 0)];
        self.done = false;
        while self.pos < frame && !self.done {
            let (lsn, ..) = self.data_lsn(self.pos);
            if let std::collections::hash_map::Entry::Vacant(e) = self.sectors.entry(lsn) {
                let Some(s) = read(lsn) else { return };
                e.insert(s);
            }
            if self.next_raw().is_none() {
                break;
            }
        }
    }

    #[cfg(test)]
    fn start_at(&mut self, frame: u32) {
        self.start_with(frame, read_sector);
    }

    fn skip_to(&mut self, frame: u32) {
        while self.pos < frame && !self.done {
            if self.next_raw().is_none() {
                break;
            }
        }
    }

    /// The next frame at the file's rate, or `None` when a sector is
    /// missing.
    fn next_raw(&mut self) -> Option<[i32; 2]> {
        let end = if self.looping { self.h.end } else { self.h.nsamp };
        if self.pos >= end {
            if self.looping && self.h.begin < self.h.end {
                self.pos = self.h.begin;
            } else {
                self.done = true;
                return Some([0, 0]);
            }
        }
        if self.pos == self.h.begin {
            self.st = [(self.h.lvl[0], 0), (self.h.lvl[1], 0)];
        }
        let (lsn, off, hi) = self.data_lsn(self.pos);
        // Never read here: the sound device and the tick wait on this.
        let b = self.sectors.get(&lsn)?[off];
        let [(ref mut ll, ref mut lp), (ref mut rl, ref mut rp)] = self.st;
        let out = if self.stereo {
            step(ll, lp, b >> 4);
            step(rl, rp, b & 15);
            if self.mono_mix {
                let m = (*ll + *rl) >> 1;
                [m, m]
            } else {
                [*ll, *rl]
            }
        } else {
            step(ll, lp, if hi { b >> 4 } else { b & 15 });
            [*ll, *ll]
        };
        self.pos += 1;
        Some(out)
    }

    /// The next frame at 48 kHz, scaled to -1..1 with the stream's volume.
    fn next(&mut self) -> [f32; 2] {
        if self.paused || self.done {
            return [0.0; 2];
        }
        if self.delay > 0 {
            self.delay -= 1;
            return [0.0; 2];
        }
        let step = f64::from(self.h.rate) / 48_000.0;
        while self.frac >= 0.0 {
            let Some(f) = self.next_raw() else { return [0.0; 2] };
            self.prev = self.cur;
            self.cur = [f[0] as f32 / 32768.0, f[1] as f32 / 32768.0];
            self.frac -= 1.0;
        }
        let t = (self.frac + 1.0) as f32;
        self.frac += step;
        self.played += 1;
        self.gain += (self.target - self.gain) * 0.002;
        let g = self.gain;
        [(self.prev[0] + (self.cur[0] - self.prev[0]) * t) * g, (self.prev[1] + (self.cur[1] - self.prev[1]) * t) * g]
    }
}

type Key = (i32, u8);

/// Getting one stream's track ready away from the game's tick.
struct Job {
    key: Key,
    nsamp: u32,
    /// After a jump in the game's position: how much its copy has played
    /// does not say where it is.
    jumped: bool,
    /// The reads searched for the file's start (none when it was known).
    lsns: Vec<u32>,
    rx: Receiver<Option<Track>>,
    /// Dropped with the job: tells its thread to stop.
    _alive: Arc<()>,
}

#[derive(Default)]
struct Shared {
    tracks: [Option<Track>; STREAMS],
    jobs: [Option<Job>; STREAMS],
    steps: [Steps; STREAMS],
    /// Where each track file starts, by (file id, image bank).
    bases: HashMap<Key, (u32, Header)>,
    /// Reads already searched in vain, by track and length: looked at again
    /// only when the game reads something new.
    missed: HashMap<(Key, u32), Vec<u32>>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static SOURCE: Mutex<Option<Box<dyn Disc + Send>>> = Mutex::new(None);
static CLAIMED: [AtomicBool; STREAMS] = [const { AtomicBool::new(false) }; STREAMS];

/// A second handle for [`Job`]s. A search reads thousands of sectors with
/// hardly a gap between them; on one lock the game's tick could wait for all
/// of it.
static SEARCH: Mutex<Option<Box<dyn Disc + Send>>> = Mutex::new(None);
/// A source is set (asked every tick: takes no lock).
static HAS_SOURCE: AtomicBool = AtomicBool::new(false);

/// The disc the player reads: two handles of its own on the game's data,
/// opened by the host. Without them nothing is ever claimed.
pub fn set_source(play: Box<dyn Disc + Send>, search: Box<dyn Disc + Send>) {
    if let (Ok(mut p), Ok(mut s)) = (SOURCE.lock(), SEARCH.lock()) {
        *p = Some(play);
        *s = Some(search);
        HAS_SOURCE.store(true, Ordering::Release);
    }
}

fn read_from(from: &Mutex<Option<Box<dyn Disc + Send>>>, lsn: u32) -> Option<Box<[u8; SECTOR]>> {
    let mut g = from.lock().ok()?;
    let d = g.as_mut()?;
    let mut b = Box::new([0u8; SECTOR]);
    d.read_sector(lsn, &mut b).then_some(b)
}

fn read_sector(lsn: u32) -> Option<Box<[u8; SECTOR]>> {
    read_from(&SOURCE, lsn)
}

/// True when the player plays IOP stream `idx` itself: the tick mix
/// leaves it out.
pub fn claimed(idx: usize) -> bool {
    CLAIMED[idx % STREAMS].load(Ordering::Relaxed)
}

/// The game's playing looping streams, read from EE memory: (IOP stream,
/// what it plays).
pub fn read_descs(ram: &mut dyn GuestMem) -> Vec<(usize, Desc)> {
    let mut v = Vec::new();
    for i in 0..HANDLE_COUNT {
        let h = HANDLES + i * HANDLE_SIZE;
        let mode = ram.read_u8(h + 9);
        let attr = ram.read_u16(h + 0xd8);
        let fid = ram.read_u32(h + 0x24) as i32;
        if !matches!(mode, 1 | 3) || attr & 0x6000 != 0x6000 || fid < 0 || ram.read_u32(h + 0xc8) == 0 {
            continue;
        }
        let idx = usize::from(ram.read_u8(h + 8));
        if idx >= STREAMS {
            continue;
        }
        v.push((
            idx,
            Desc {
                fid,
                bank: ram.read_u8(h + 0x10),
                pos: ram.read_u32(h + 0x138),
                stereo: attr & 0x1000 != 0,
                mono_mix: ram.read_u16(h + 0xda) & 0x8000 != 0,
                looping: attr & 0x2000 != 0,
                nsamp: ram.read_u32(h + 0xc8),
                ring: (ram.read_u32(h + 0x18), ram.read_u32(h + 0x1c)),
            },
        ));
    }
    v
}

static DESCS: Mutex<Vec<(usize, Desc)>> = Mutex::new(Vec::new());
static MUSIC: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// True when IOP stream `idx` plays a looping music track (the game's
/// title, briefing and area music use stream 5, not only stream 0): it
/// follows the Music volume, not Voice.
pub fn is_music(idx: usize) -> bool {
    MUSIC.load(Ordering::Relaxed) & (1 << (idx % STREAMS)) != 0
}

/// The sim's view of the game's music streams for the next mix (set from
/// EE memory before each VBlank; the IOP side cannot read EE memory).
pub fn set_descs(d: Vec<(usize, Desc)>) {
    MUSIC.store(d.iter().fold(0u32, |m, &(i, _)| m | 1 << i), Ordering::Relaxed);
    if let Ok(mut g) = DESCS.lock() {
        *g = d;
    }
}

/// What [`set_descs`] last gave.
pub fn take_descs() -> Vec<(usize, Desc)> {
    DESCS.lock().map(|g| g.clone()).unwrap_or_default()
}

/// Finds a track file's first sector: from a recent read into its ring,
/// back to the `CShd` header with the same length.
/// The game's recent reads into the stream's ring, newest first.
fn ring_reads(d: &Desc) -> Vec<u32> {
    let mut v = Vec::new();
    for (lsn, _, buf) in sor_platform::cdvd::recent_reads().into_iter().rev() {
        if buf >= d.ring.0 && buf < d.ring.1 && !v.contains(&lsn) {
            v.push(lsn);
        }
    }
    v
}

/// The track file's first sector: the header before one of `lsns`.
fn find_base(d: &Desc, lsns: &[u32], read: impl Fn(u32) -> Option<Box<[u8; SECTOR]>>) -> Option<(u32, Header)> {
    let bytes = if d.stereo { d.nsamp } else { d.nsamp / 2 } + HEADER;
    let span = bytes / SECTOR as u32 + 2;
    let mut seen = std::collections::HashSet::new();
    for &lsn in lsns {
        for k in 0..=span.min(lsn) {
            // Reads of one file follow each other: search each part once.
            if !seen.insert(lsn - k) {
                break;
            }
            let Some(s) = read(lsn - k) else { break };
            if let Some(h) = parse_header(&s) {
                if h.nsamp == d.nsamp {
                    return Some((lsn - k, h));
                }
                // The read was of this other track.
                break;
            }
        }
    }
    None
}

/// Follows a stream's decode position to tell where its sound is: the game
/// decodes ahead in bursts (0x2000 frames over a few ticks, then none for
/// about seven) while the sound plays on evenly, so the end of a burst is
/// the moment to count from.
#[derive(Default, Clone, Copy)]
struct Steps {
    key: Option<Key>,
    /// The position last tick.
    pos: u32,
    /// The position at the end of a burst and the 48 kHz frames since.
    top: u32,
    age: u32,
    moved: bool,
}

/// Frames without a new burst's end after which one has surely ended (the
/// position moves every tick within a burst) ...
const SETTLED: u32 = 2400;
/// ... and after which the count starts over (paused, or stalled).
const STALE: u32 = 24_000;

impl Steps {
    /// One tick of `frames` later. A jump starts over.
    fn tick(&mut self, d: &Desc, rate: u32, frames: u32) {
        let key = Some((d.fid, d.bank));
        self.age += frames;
        let fresh = Steps { key, pos: d.pos, top: d.pos, age: 0, moved: false };
        if self.key != key || d.pos < self.pos || i64::from(d.pos - self.pos) > SEEK_FRAMES || self.age > STALE {
            *self = fresh;
        } else if d.pos != self.pos {
            self.moved = true;
            self.pos = d.pos;
            if d.pos > self.top + file_frames(self.age, rate) {
                *self = Steps { moved: true, ..fresh };
            }
        }
    }

    /// Where the decoding would be if it ran as evenly as the sound.
    fn even(&self, rate: u32) -> Option<u32> {
        (self.moved && self.age >= SETTLED).then(|| self.top + file_frames(self.age, rate))
    }
}

/// 48 kHz frames as frames of a file at `rate`.
fn file_frames(frames: u32, rate: u32) -> u32 {
    (u64::from(frames) * u64::from(rate) / 48_000) as u32
}

/// Where the player joins the track, and the silent frames before it is
/// heard; `None` while that cannot be told yet.
fn join_at(t: &Track, steps: &Steps, lineup: Option<(u64, u32)>) -> Option<(u32, u32)> {
    match lineup {
        // Take over where the game's copy stops: the frame after the last
        // one it mixed, heard once the sound already queued has played.
        Some((played, queued)) => Some((t.file_pos(played), queued)),
        // Began before a snapshot load, or jumped: the game's copy is heard
        // this far behind its decoding.
        None => steps.even(t.h.rate).map(|p| (p.saturating_sub(BEHIND), 0)),
    }
}

/// Finds the track (unless `base` is known), decodes it up to where it is
/// joined and reads the sectors after that.
fn prepare(d: &Desc, base: Option<(u32, Header)>, lsns: &[u32], steps: Steps, lineup: Option<(u64, u32)>, wanted: &Weak<()>) -> Option<Track> {
    // Nothing more is read once the stream has been dropped.
    let read = |l: u32| if wanted.strong_count() > 0 { read_from(&SEARCH, l) } else { None };
    let (base, h) = base.or_else(|| find_base(d, lsns, read))?;
    let mut t = Track {
        key: (d.fid, d.bank),
        base,
        h,
        stereo: d.stereo,
        mono_mix: d.mono_mix,
        looping: d.looping,
        pos: 0,
        st: [(0, 0); 2],
        frac: 0.0,
        prev: [0.0; 2],
        cur: [0.0; 2],
        done: false,
        gain: 0.0,
        target: 0.0,
        paused: false,
        game_pos: d.pos,
        played: 0,
        delay: 0,
        sectors: HashMap::new(),
        asked: false,
        whole: false,
    };
    // Not told yet where to join: somewhere before it, to catch up from.
    let at = join_at(&t, &steps, lineup).map_or(d.pos.saturating_sub(2 * BEHIND), |(at, _)| at);
    t.start_with(at, read);
    for l in t.missing(AHEAD) {
        if let Some(s) = read(l) {
            t.sectors.insert(l, s);
        }
    }
    Some(t)
}

/// `SOR_RTMUSIC_SYNC=1`: all reads happen in the tick.
fn in_tick() -> bool {
    static SYNC: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SYNC.get_or_init(|| std::env::var_os("SOR_RTMUSIC_SYNC").is_some())
}

/// Sectors to read for the track `key` of stream `idx`.
struct Batch {
    idx: usize,
    key: Key,
    lsns: Vec<u32>,
}

/// Reads a batch and hands over each sector as it comes. Holds the players'
/// lock only for that, never while reading.
fn read_batch(b: &Batch, read: impl Fn(u32) -> Option<Box<[u8; SECTOR]>>) {
    let with = |f: &mut dyn FnMut(&mut Track)| {
        let Ok(mut g) = SHARED.lock() else { return false };
        let t = g.as_mut().and_then(|s| s.tracks[b.idx].as_mut()).filter(|t| t.key == b.key);
        t.map(f).is_some()
    };
    for &l in &b.lsns {
        let mut got = read(l);
        // The stream has been dropped: nobody wants the rest.
        if !with(&mut |t| t.sectors.extend(got.take().map(|s| (l, s)))) {
            return;
        }
    }
    with(&mut |t| t.asked = false);
}

/// The thread that reads the tracks' sectors (`None`: it could not start).
fn reader() -> Option<&'static Sender<Batch>> {
    static READER: std::sync::OnceLock<Option<Sender<Batch>>> = std::sync::OnceLock::new();
    READER
        .get_or_init(|| {
            let (tx, rx) = channel::<Batch>();
            let run = move || rx.iter().for_each(|b| read_batch(&b, read_sector));
            std::thread::Builder::new().name("rtmusic read".into()).spawn(run).ok().map(|_| tx)
        })
        .as_ref()
}

/// Starts [`prepare`] on its own thread (`SOR_RTMUSIC_SYNC=1`: runs it now).
fn start_job(d: Desc, base: Option<(u32, Header)>, lsns: Vec<u32>, steps: Steps, lineup: Option<(u64, u32)>) -> Option<Job> {
    let (tx, rx) = channel();
    let alive = Arc::new(());
    let wanted = Arc::downgrade(&alive);
    let job = Job { key: (d.fid, d.bank), nsamp: d.nsamp, jumped: false, lsns: lsns.clone(), rx, _alive: alive };
    let run = move || {
        // A stream dropped meanwhile has no receiver left.
        let _ = tx.send(prepare(&d, base, &lsns, steps, lineup, &wanted));
    };
    if in_tick() {
        run();
    } else {
        std::thread::Builder::new().name("rtmusic".into()).spawn(run).ok()?;
    }
    Some(job)
}

impl Shared {
    /// The stream's track once it is ready; starts getting it ready when
    /// nothing is under way. Never waits.
    fn ready(&mut self, idx: usize, d: &Desc, jumped: bool, lineup: Option<(u64, u32)>) -> Option<Track> {
        let key = (d.fid, d.bank);
        if self.jobs[idx].as_ref().is_some_and(|j| j.key != key || j.nsamp != d.nsamp) {
            self.jobs[idx] = None;
        }
        let steps = self.steps[idx];
        let jumped = jumped || self.jobs[idx].as_ref().is_some_and(|j| j.jumped);
        let lineup = lineup.filter(|_| !jumped);
        if self.jobs[idx].is_none() {
            let base = self.bases.get(&key).copied();
            let mut lsns = Vec::new();
            if base.is_none() {
                lsns = ring_reads(d);
                if let Some(m) = self.missed.get_mut(&(key, d.nsamp)) {
                    m.retain(|l| lsns.contains(l));
                    lsns.retain(|l| !m.contains(l));
                }
                if lsns.is_empty() {
                    return None;
                }
            }
            self.jobs[idx] = start_job(*d, base, lsns, steps, lineup);
        }
        let mut job = self.jobs[idx].take()?;
        job.jumped = jumped;
        match job.rx.try_recv() {
            Err(TryRecvError::Empty) => {
                self.jobs[idx] = Some(job);
                None
            }
            Ok(Some(mut t)) => {
                self.bases.insert(key, (t.base, t.h));
                self.missed.remove(&(key, d.nsamp));
                let Some((at, delay)) = join_at(&t, &steps, lineup) else {
                    // Told once a burst of decoding has ended; the game's own copy
                    // plays until then.
                    let (tx, rx) = channel();
                    let _ = tx.send(Some(t));
                    self.jobs[idx] = Some(Job { rx, ..job });
                    return None;
                };
                if at < t.pos || at - t.pos > CATCH_UP {
                    // The game jumped or looped meanwhile: go again.
                    self.jobs[idx] = start_job(*d, Some((t.base, t.h)), Vec::new(), steps, lineup).map(|j| Job { jumped, ..j });
                    return None;
                }
                t.skip_to(at);
                t.delay = delay;
                t.game_pos = d.pos;
                Some(t)
            }
            Ok(None) | Err(TryRecvError::Disconnected) => {
                self.missed.entry((key, d.nsamp)).or_default().extend(job.lsns);
                None
            }
        }
    }
}

/// Once per tick (sim thread): follows what the game plays. `iop(idx)`
/// gives the IOP stream's (state, paused, volume 0xffff00 = full) and
/// `master` the PCM input volume (0x3fff = full).
///
/// `lineup(idx)`: frames of the stream the game has mixed since it began
/// and frames of tick sound queued before the device (`None` when not
/// known, after a snapshot load). `frames`: this tick's sound (48 kHz).
pub fn sync(
    descs: &[(usize, Desc)],
    iop: impl Fn(usize) -> (u8, bool, i32),
    master: i32,
    lineup: impl Fn(usize) -> Option<(u64, u32)>,
    frames: u32,
) {
    let on = enabled() && HAS_SOURCE.load(Ordering::Acquire);
    let Ok(mut g) = SHARED.lock() else { return };
    let sh = g.get_or_insert_with(Shared::default);
    let mut want: [Option<Desc>; STREAMS] = [None; STREAMS];
    if on {
        for &(idx, d) in descs {
            let (state, _, _) = iop(idx);
            if matches!(state, 1 | 3 | 4) {
                want[idx] = Some(d);
            }
        }
    }
    static LOG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *LOG.get_or_init(|| std::env::var_os("SOR_RTMUSIC_LOG").is_some()) {
        let iops: Vec<(u8, bool, i32)> = (0..STREAMS).map(&iop).collect();
        eprintln!("rtmusic on {on} descs {descs:x?} iop {iops:x?} reads {:?}", sor_platform::cdvd::recent_reads().last());
    }
    let mut batches = Vec::new();
    for idx in 0..STREAMS {
        let Some(d) = want[idx] else {
            sh.tracks[idx] = None;
            sh.jobs[idx] = None;
            sh.steps[idx] = Steps::default();
            CLAIMED[idx].store(false, Ordering::Relaxed);
            continue;
        };
        let key = (d.fid, d.bank);
        let rate = sh.bases.get(&key).map_or(48_000, |(_, h)| h.rate);
        sh.steps[idx].tick(&d, rate, frames);
        // A jump in the game's position that its playing cannot explain
        // (a seek, a snapshot load, a rewind) moves the player too.
        let jumped = sh.tracks[idx].as_ref().is_some_and(|t| t.key == key && t.jumped(d.pos));
        if jumped || sh.tracks[idx].as_ref().is_none_or(|t| t.key != key) {
            // Until the track is ready the game's own copy is heard.
            sh.tracks[idx] = sh.ready(idx, &d, jumped, lineup(idx));
        }
        let Some(t) = sh.tracks[idx].as_mut() else {
            CLAIMED[idx].store(false, Ordering::Relaxed);
            continue;
        };
        t.game_pos = d.pos;
        let (_, paused, vol) = iop(idx);
        t.paused = paused;
        let bus = if idx == 0 || is_music(idx) { mix::Bus::Music } else { mix::Bus::Voice };
        t.target = (vol >> 8) as f32 / 65536.0 * master as f32 / 0x3fff as f32 * mix::gain(bus);
        CLAIMED[idx].store(true, Ordering::Relaxed);
        // The sectors not here yet, a batch at a time.
        if !t.asked && !t.whole {
            let lsns = t.missing(BATCH);
            t.whole = lsns.is_empty();
            t.asked = !t.whole;
            if t.asked {
                batches.push(Batch { idx, key, lsns });
            }
        }
    }
    drop(g);
    for b in batches {
        let unsent = match reader().filter(|_| !in_tick()) {
            Some(tx) => tx.send(b).err().map(|e| e.0),
            None => Some(b),
        };
        if let Some(b) = unsent {
            read_batch(&b, read_sector);
        }
    }
}

/// Audio thread: adds the real-time music to `out` (48 kHz, -1..1).
pub fn render(out: &mut [[f32; 2]]) {
    let Ok(mut g) = SHARED.lock() else { return };
    let Some(sh) = g.as_mut() else { return };
    // Master volume and the background mute apply at once, even while the
    // game is not ticking.
    let master = mix::master();
    for t in sh.tracks.iter_mut().flatten() {
        for f in out.iter_mut() {
            let s = t.next();
            f[0] += s[0] * master;
            f[1] += s[1] * master;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny CSHd file: header, then `frames` bytes of ADPCM.
    fn file(frames: u32, begin: u32, end: u32) -> Vec<u8> {
        let mut f = vec![0u8; SECTOR];
        f[0..4].copy_from_slice(b"CShd");
        f[0x10..0x14].copy_from_slice(&begin.to_le_bytes());
        f[0x14..0x18].copy_from_slice(&end.to_le_bytes());
        f[0x1c..0x20].copy_from_slice(&frames.to_le_bytes());
        f[0x20..0x24].copy_from_slice(&48_000u32.to_le_bytes());
        f[0x7c..0x80].copy_from_slice(b"CSbd");
        f.truncate(0x80);
        f.extend((0..frames).map(|i| (i * 37 % 251) as u8));
        f.resize(f.len().div_ceil(SECTOR) * SECTOR, 0);
        f
    }

    fn track(data: &[u8], looping: bool) -> Track {
        let mut s = [0u8; SECTOR];
        s.copy_from_slice(&data[..SECTOR]);
        let h = parse_header(&s).unwrap();
        let sectors = data.chunks(SECTOR).enumerate().map(|(i, c)| (i as u32, Box::new(<[u8; SECTOR]>::try_from(c).unwrap()))).collect();
        Track {
            key: (1, 0),
            base: 0,
            h,
            stereo: true,
            mono_mix: false,
            looping,
            pos: 0,
            st: [(0, 0); 2],
            frac: 0.0,
            prev: [0.0; 2],
            cur: [0.0; 2],
            done: false,
            gain: 1.0,
            target: 1.0,
            paused: false,
            game_pos: 0,
            played: 0,
            delay: 0,
            sectors,
            asked: false,
            whole: false,
        }
    }

    #[test]
    fn missing_sectors_come_in_playing_order() {
        // 6000 frames after a 0x80 header: sectors 0 to 2; the loop is
        // frames 1000 to 5000, sectors 0 to 2.
        let data = file(6000, 1000, 5000);
        let mut t = track(&data, true);
        t.pos = 2500;
        assert_eq!(t.missing(9), Vec::<u32>::new());
        t.sectors.clear();
        assert_eq!(t.missing(9), [1, 2, 0]);
        assert_eq!(t.missing(2), [1, 2]);
        // At the loop end the loop begin is next, not the rest of the file.
        t.pos = 5000;
        assert_eq!(t.missing(9), [2, 0, 1]);
        // Nothing is read from here: no sector, no frame, and no move.
        assert_eq!((t.next_raw(), t.pos), (None, 1000));
    }

    #[test]
    fn a_batch_reaches_its_track_only() {
        let data = file(6000, 1000, 5000);
        let whole = track(&data, true);
        let mut t = track(&data, true);
        t.sectors.clear();
        t.asked = true;
        SHARED.lock().unwrap().get_or_insert_with(Shared::default).tracks[7] = Some(t);
        let reads = std::cell::Cell::new(0);
        let read = |l: u32| {
            // The lock is free while the disk is read.
            assert!(SHARED.try_lock().is_ok());
            reads.set(reads.get() + 1);
            whole.sectors.get(&l).cloned()
        };
        // Another track plays there now: stops at once.
        read_batch(&Batch { idx: 7, key: (9, 9), lsns: vec![0, 1, 2] }, read);
        assert_eq!(reads.get(), 1);
        read_batch(&Batch { idx: 7, key: (1, 0), lsns: vec![0, 1, 2] }, read);
        let t = SHARED.lock().unwrap().as_mut().unwrap().tracks[7].take().unwrap();
        assert!(!t.asked && t.missing(9).is_empty() && t.sectors == whole.sectors);
    }

    #[test]
    fn loops_back_with_the_loop_state() {
        let data = file(6000, 1000, 5000);
        let mut t = track(&data, true);
        let first: Vec<[i32; 2]> = (0..5000).map(|_| t.next_raw().unwrap()).collect();
        // After the loop end the loop begin plays again, from the same state.
        let again: Vec<[i32; 2]> = (0..4000).map(|_| t.next_raw().unwrap()).collect();
        assert_eq!(&first[1000..5000], &again[..]);
    }

    #[test]
    fn starting_midway_matches_playing_through() {
        let data = file(6000, 1000, 5000);
        let mut a = track(&data, true);
        let all: Vec<[i32; 2]> = (0..4500).map(|_| a.next_raw().unwrap()).collect();
        let mut b = track(&data, true);
        b.start_at(3000);
        let rest: Vec<[i32; 2]> = (0..1500).map(|_| b.next_raw().unwrap()).collect();
        assert_eq!(&all[3000..4500], &rest[..]);
    }

    #[test]
    fn a_one_shot_track_ends() {
        let data = file(3000, 0, 0);
        let mut t = track(&data, false);
        for _ in 0..3000 {
            t.next_raw().unwrap();
        }
        assert_eq!(t.next_raw(), Some([0, 0]));
        assert!(t.done);
    }

    fn desc(ring: (u32, u32)) -> Desc {
        Desc { fid: 7, bank: 0, pos: 3000, stereo: true, mono_mix: false, looping: true, nsamp: 6000, ring }
    }

    #[test]
    fn finds_the_header_before_a_read() {
        let mut disc = vec![0u8; SECTOR * 5];
        disc.extend(file(6000, 1000, 5000));
        let read = |l: u32| {
            let o = l as usize * SECTOR;
            disc.get(o..o + SECTOR).map(|s| Box::new(<[u8; SECTOR]>::try_from(s).unwrap()))
        };
        let d = desc((0, 1));
        assert_eq!(find_base(&d, &[7], read).map(|(l, _)| l), Some(5));
        // Off the disc or before the file: nothing, and the next is tried.
        assert_eq!(find_base(&d, &[900, 3, 6], read).map(|(l, _)| l), Some(5));
        assert!(find_base(&d, &[3], read).is_none());
        // Another track's file: not searched past its start, and no sector
        // is read twice.
        let other = Desc { nsamp: 5999, ..d };
        let reads = std::cell::Cell::new(0);
        let counted = |l: u32| {
            reads.set(reads.get() + 1);
            read(l)
        };
        assert!(find_base(&other, &[8, 7, 6], counted).is_none());
        assert_eq!(reads.get(), 4);
    }

    #[test]
    fn a_vain_search_is_not_repeated() {
        // No disc source in unit tests: every search comes back empty.
        let d = desc((0x77_0000, 0x78_0000));
        let mut sh = Shared::default();
        // Nothing read into the ring: nothing to search.
        assert!(sh.ready(2, &d, false, None).is_none());
        assert!(sh.jobs[2].is_none());
        sh.jobs[2] = start_job(d, None, vec![40], Steps::default(), None);
        while sh.jobs[2].is_some() {
            assert!(sh.ready(2, &d, false, None).is_none());
            std::thread::yield_now();
        }
        assert_eq!(sh.missed.get(&((7, 0), 6000)), Some(&vec![40]));
    }

    #[test]
    fn a_ready_track_catches_up_or_goes_again() {
        let data = file(6000, 1000, 5000);
        let ready = |pos: u32| {
            let mut t = track(&data, true);
            t.start_at(pos);
            let (tx, rx) = channel();
            tx.send(Some(t)).unwrap();
            let mut sh = Shared::default();
            sh.jobs[0] = Some(Job { key: (7, 0), nsamp: 6000, jumped: false, lsns: Vec::new(), rx, _alive: Arc::new(()) });
            let got = sh.ready(0, &desc((0, 1)), false, Some((3000, 800)));
            (got, sh.jobs[0].is_some())
        };
        let (t, again) = ready(2500);
        let mut t = t.unwrap();
        assert_eq!((t.pos, t.delay, again), (3000, 800, false));
        let mut all = track(&data, true);
        all.skip_to(3000);
        assert_eq!(t.next_raw(), all.next_raw());
        let (t, again) = ready(4000);
        assert!(t.is_none() && again);
    }

    #[test]
    fn joins_a_running_stream_between_its_bursts() {
        let data = file(6000, 1000, 5000);
        let t = track(&data, true);
        let mut d = desc((0, 1));
        let mut s = Steps::default();
        let mut tick = |pos: u32| {
            d.pos = pos;
            s.tick(&d, 48_000, 800);
            join_at(&t, &s, None)
        };
        // Loaded between two bursts, no telling for how long.
        assert_eq!(tick(0x8000), None);
        assert_eq!(tick(0x8000), None);
        // A burst, then none: counted from its end.
        for pos in [0x8800, 0x9000, 0x9800, 0xa000, 0xa000, 0xa000] {
            assert_eq!(tick(pos), None);
        }
        let at = 0xa000 - BEHIND;
        assert_eq!(tick(0xa000), Some((at + 2400, 0)));
        assert_eq!(tick(0xa000), Some((at + 3200, 0)));
        for _ in 0..3 {
            tick(0xa000);
        }
        // The next burst starts late, but the sound went on evenly.
        assert_eq!(tick(0xa800), Some((at + 8 * 800, 0)));
        // A jump back starts over.
        assert_eq!(tick(0x1000), None);
    }

    /// Cloud check against the game: `SOR_RTMUSIC_RAM` (a main-RAM dump
    /// while the title music plays) and `SOR_RTMUSIC_DISC` (image) +
    /// `SOR_RTMUSIC_RANGES` (partial image ranges) or a full image.
    #[test]
    #[ignore]
    fn matches_the_games_decoded_buffer() {
        let (Some(ram), Some(img)) = (std::env::var_os("SOR_RTMUSIC_RAM"), std::env::var_os("SOR_RTMUSIC_DISC")) else { return };
        let ram = std::fs::read(ram).unwrap();
        let rd32 = |a: u32| u32::from_le_bytes(ram[a as usize..a as usize + 4].try_into().unwrap());
        let lsn: u32 = std::env::var("SOR_RTMUSIC_LSN").unwrap().parse().unwrap();
        let mut f = std::fs::File::open(img).unwrap();
        let mut sec = |l: u32| {
            use std::io::{Read, Seek, SeekFrom};
            let mut b = [0u8; SECTOR];
            f.seek(SeekFrom::Start(u64::from(l) * SECTOR as u64)).unwrap();
            f.read_exact(&mut b).unwrap();
            b
        };
        let h = 0x52506c;
        let pos = rd32(h + 0x138);
        let bno = ram[(h + 0x109) as usize] as u32;
        let dec = rd32(h + 0xdc) + bno * 0x8000;
        let mut data = Vec::new();
        for k in 0..(pos / SECTOR as u32 + 2) {
            data.extend_from_slice(&sec(lsn + k));
        }
        let mut t = track(&data, true);
        t.start_at(pos - 0x2000);
        for k in 0..0x2000u32 {
            let s = t.next_raw().unwrap();
            let (blk, j) = (k / 256, k % 256);
            let at = |o: u32| i32::from(i16::from_le_bytes([ram[(dec + o) as usize], ram[(dec + o + 1) as usize]]));
            assert_eq!(s, [at(blk * 1024 + j * 2), at(blk * 1024 + 512 + j * 2)], "frame {k}");
        }
    }
}
