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
//!
//! File layout (`CShd`, 0x80 bytes, then `CSbd` data): `+0x10` loop begin,
//! `+0x14` loop end, `+0x18` the two ADPCM levels at the loop begin,
//! `+0x1c` samples, `+0x20` sample rate.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use sor_platform::cdvd::{Disc, SECTOR};
use sor_platform::GuestMem;

use crate::mix;

const STREAMS: usize = 8;
/// The game's BGM stream records (`CMS_BGM_STREAM`, 0x15c bytes each).
const HANDLES: u32 = 0x0052_49a0;
const HANDLE_SIZE: u32 = 0x15c;
const HANDLE_COUNT: u32 = 6;
const HEADER: u32 = 0x80;
/// Sectors read ahead of the play position (about 2.7 s of stereo music).
const AHEAD: u32 = 64;
/// A game position this far from the expected one is a seek (or a
/// snapshot load): the player jumps to it.
const SEEK_FRAMES: i64 = 48_000 * 3;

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

    fn start_at(&mut self, frame: u32) {
        // The game's state at a frame is only known at the start and the
        // loop begin; from anywhere else decode up from the nearer one.
        let from = if self.h.begin <= frame { self.h.begin } else { 0 };
        self.pos = from;
        self.st = [(0, 0), (0, 0)];
        self.done = false;
        self.skip_to(frame);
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
        let b = self.sectors.get(&lsn).map(|s| s[off]).or_else(|| {
            let s = read_sector(lsn)?;
            let b = s[off];
            self.sectors.insert(lsn, s);
            Some(b)
        })?;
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

#[derive(Default)]
struct Shared {
    tracks: [Option<Track>; STREAMS],
    /// Where each track file starts, by (file id, image bank).
    bases: HashMap<(i32, u8), (u32, Header)>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static SOURCE: Mutex<Option<Box<dyn Disc + Send>>> = Mutex::new(None);
static CLAIMED: [AtomicBool; STREAMS] = [const { AtomicBool::new(false) }; STREAMS];

/// The disc the player reads (its own handle on the game's data, opened by
/// the host). Without one nothing is ever claimed.
pub fn set_source(disc: Box<dyn Disc + Send>) {
    if let Ok(mut s) = SOURCE.lock() {
        *s = Some(disc);
    }
}

fn read_sector(lsn: u32) -> Option<Box<[u8; SECTOR]>> {
    let mut g = SOURCE.lock().ok()?;
    let d = g.as_mut()?;
    let mut b = Box::new([0u8; SECTOR]);
    d.read_sector(lsn, &mut b).then_some(b)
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
fn find_base(d: &Desc) -> Option<(u32, Header)> {
    let bytes = if d.stereo { d.nsamp } else { d.nsamp / 2 } + HEADER;
    let span = bytes / SECTOR as u32 + 2;
    for (lsn, _, buf) in sor_platform::cdvd::recent_reads().into_iter().rev() {
        if buf < d.ring.0 || buf >= d.ring.1 {
            continue;
        }
        for k in 0..=span.min(lsn) {
            let s = read_sector(lsn - k)?;
            if let Some(h) = parse_header(&s) {
                if h.nsamp == d.nsamp {
                    return Some((lsn - k, h));
                }
            }
        }
    }
    None
}

/// Once per tick (sim thread): follows what the game plays. `iop(idx)`
/// gives the IOP stream's (state, paused, volume 0xffff00 = full) and
/// `master` the PCM input volume (0x3fff = full).
///
/// `lineup(idx)`: frames of the stream the game has mixed since it began
/// and frames of tick sound queued before the device (`None` when not
/// known, after a snapshot load).
pub fn sync(
    descs: &[(usize, Desc)],
    iop: impl Fn(usize) -> (u8, bool, i32),
    master: i32,
    lineup: impl Fn(usize) -> Option<(u64, u32)>,
) {
    let on = enabled() && SOURCE.lock().map(|s| s.is_some()).unwrap_or(false);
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
    let mut prefetch = Vec::new();
    for idx in 0..STREAMS {
        let Some(d) = want[idx] else {
            sh.tracks[idx] = None;
            CLAIMED[idx].store(false, Ordering::Relaxed);
            continue;
        };
        let key = (d.fid, d.bank);
        if sh.tracks[idx].as_ref().is_none_or(|t| t.key != key) {
            sh.tracks[idx] = None;
            let base = match sh.bases.get(&key) {
                Some(&b) => Some(b),
                None => {
                    let b = find_base(&d);
                    if let Some(b) = b {
                        sh.bases.insert(key, b);
                    }
                    b
                }
            };
            if let Some((base, h)) = base {
                let mut t = Track {
                    key,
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
                };
                match lineup(idx) {
                    // Take over where the game's copy stops: the frame after
                    // the last one it mixed, heard once the sound already
                    // queued has played.
                    Some((played, queued)) => {
                        let p = t.file_pos(played);
                        t.start_at(p);
                        t.delay = queued;
                    }
                    // Began before a snapshot load: about where the game's
                    // copy is heard (its decoding runs ~0x5200 frames ahead).
                    None => t.start_at(d.pos.saturating_sub(0x5200)),
                }
                sh.tracks[idx] = Some(t);
            }
        }
        let Some(t) = sh.tracks[idx].as_mut() else {
            CLAIMED[idx].store(false, Ordering::Relaxed);
            continue;
        };
        // A jump in the game's position that its playing cannot explain
        // (a seek, a snapshot load, a rewind) moves the player too.
        let moved = i64::from(d.pos) - i64::from(t.game_pos);
        let wrapped = t.looping && d.pos < t.game_pos && t.game_pos + 0x4000 >= t.h.end;
        if !wrapped && (moved < -0x4000 || moved > SEEK_FRAMES) {
            t.start_at(d.pos.saturating_sub(0x4000));
        }
        t.game_pos = d.pos;
        let (_, paused, vol) = iop(idx);
        t.paused = paused;
        let bus = if idx == 0 || is_music(idx) { mix::Bus::Music } else { mix::Bus::Voice };
        t.target = (vol >> 8) as f32 / 65536.0 * master as f32 / 0x3fff as f32 * mix::gain(bus);
        CLAIMED[idx].store(true, Ordering::Relaxed);
        // Sectors to have ready: from the play position on.
        let (first, _, _) = t.data_lsn(t.pos);
        let need: Vec<u32> = (first..first + AHEAD).filter(|l| !t.sectors.contains_key(l)).collect();
        t.sectors.retain(|&l, _| l + 4 >= first && l < first + AHEAD * 2);
        if !need.is_empty() {
            prefetch.push((idx, key, need));
        }
    }
    drop(g);
    // Disc reads outside the lock, so the audio thread never waits on them.
    for (idx, key, need) in prefetch {
        let got: Vec<(u32, Box<[u8; SECTOR]>)> = need.into_iter().filter_map(|l| Some((l, read_sector(l)?))).collect();
        if let Ok(mut g) = SHARED.lock() {
            if let Some(t) = g.as_mut().and_then(|s| s.tracks[idx].as_mut()).filter(|t| t.key == key) {
                t.sectors.extend(got);
            }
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
        }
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
