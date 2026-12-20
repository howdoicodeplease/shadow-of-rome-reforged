//! The game's stream player, `CMS_IOP.IRX` ("CMS_driver"), reimplemented.
//!
//! Music, voice and movie sound reach the IOP as streams: the EE reads the
//! file, decodes or repacks it, copies it into a ring in IOP memory with SIF
//! DMA, and drives the module over SIF RPC server `0x20030314`. On the
//! console the module mixes the streams into a PCM buffer that SPU2 core 1
//! plays by AutoDMA (mode 0), or feeds them to SPU2 voices as ADPCM
//! (mode 1, used by movies). Here the same streams are mixed on the host,
//! once per sim tick, into 48 kHz stereo.
//!
//! RPC functions (`fno >> 16`):
//! * 1: set up: eight ring bases (`+0x00`) and sizes (`+0x20`), the SPU2
//!   core (`+0x44`).
//! * 3: a 16-byte stream command: `[stream, cmd, hw, _, w1, w2, w3]`.
//! * 4: status: 96 bytes, three words per stream `[state, size, addr]`
//!   (state 1 playing, 2 ended; `size`/`addr` name the ring half the EE
//!   may refill, 0 once it has).
//! * 5: PCM input volume (`u16` at `+0x4a`, 0x3fff = full).
//!
//! What each command does follows the module's own code (offsets in the
//! comments are of its per-stream record); the hardware is replaced by
//! plain mixing.

use sor_platform::{GuestMem, PagedMem};

use crate::adpcm::Adpcm;

/// The module's RPC server id.
pub const SERVER: u32 = 0x2003_0314;
/// Streams the module keeps.
pub const STREAMS: usize = 8;
/// Bytes in one half of the module's AutoDMA PCM buffer (0x2000 in all).
const HALF: u32 = 0x1000;
/// Stereo frames in one AutoDMA half: 0x1000 bytes of 16-bit samples, in
/// blocks of 256 left then 256 right.
pub const PERIOD_FRAMES: usize = (HALF / 4) as usize;
/// Mode 1: bytes of one channel per transfer, left then right.
const ADPCM_CHUNK: u32 = 0x400;
/// Full volume of the SPU2 master volume registers.
const MASTER_FULL: i32 = 0x3fff;

#[derive(Debug, Default, Clone)]
struct Stream {
    /// `+0x00`, `+0x04`: the ring in IOP memory.
    base: u32,
    size: u32,
    /// `+0x08`: read offset (mode 0: in the current half; mode 1: in the
    /// ring).
    off: u32,
    /// `+0x0c`: bytes the EE has delivered and not yet consumed (mode 1).
    avail: u32,
    /// `+0x10`: the half whose refill was asked for; `+0x11`: the half
    /// playing; `+0x12`: a refill is outstanding.
    refill_half: u8,
    cur_half: u8,
    refill_pending: bool,
    /// `+0x13`: 0 idle, 1 start, 3 playing, 4 playing the last data, 6 ended.
    state: u8,
    /// `+0x17`: paused.
    paused: bool,
    /// `+0x18`: stop when a fade reaches silence.
    stop_after_fade: bool,
    /// `+0x1a`: sample rate the EE gave (informational).
    rate: u16,
    /// `+0x1c`: volume (mode 0: 0xffff00 = full; mode 1: 0x3fff = full).
    vol: i32,
    /// `+0x24`..`+0x30`: fade target, steps left, delay, step.
    fade_target: i32,
    fade_count: i32,
    fade_delay: i32,
    fade_step: i32,
    /// `+0x40`: bytes left to play, negative = until stopped.
    total: i32,
    /// Mode 1: ADPCM history of the two channels and decoded frames.
    dec: [Adpcm; 2],
    pending: std::collections::VecDeque<[i16; 2]>,
    /// Host only (never in snapshots): stereo frames mixed since the
    /// stream began, `None` when it began before a snapshot load. The
    /// real-time music player lines up with it.
    played: Option<u64>,
}

impl Stream {
    /// `0x3a38`: back to idle.
    fn reset(&mut self) {
        self.state = 0;
        self.fade_target = 0;
        self.fade_count = 0;
        self.fade_delay = 0;
    }

    /// `0x39a0`: a stream starting.
    fn begin(&mut self) {
        self.state = 3;
        self.total = -1;
        self.paused = false;
        self.cur_half = 0;
        self.off = 0;
        self.avail = 0;
        self.dec = Default::default();
        self.pending.clear();
        self.played = Some(0);
    }
}

/// The CMS module.
#[derive(Debug, Default, Clone)]
pub struct Cms {
    streams: [Stream; STREAMS],
    /// `0x42c1`: 1 = ADPCM voice streaming (movies), 0 = PCM mixing.
    voice_mode: bool,
    /// `0x42c2`.
    voice_mode_b: bool,
    /// Volume of the AutoDMA PCM input (`fno 5`; the module writes it to
    /// SPU2 BVOLL/BVOLR), 0x3fff = full. Voices (mode 1) do not pass
    /// through it.
    master: i32,
    /// Status block (`0x4260`): per stream state, refill size, refill address.
    status: [[u32; 3]; STREAMS],
    /// Mode 0: frames mixed but not yet handed out.
    mixed: std::collections::VecDeque<[i16; 2]>,
    /// Host only, not in snapshots: the same frames split into music
    /// (stream 0) and the other streams (left, right, left, right), so the
    /// player's volumes can weigh them. Empty after a snapshot load, when
    /// `mixed` is used as it is.
    split: std::collections::VecDeque<[i32; 4]>,
    /// The mixer ran since the status was last read.
    fresh: bool,
    /// Commands the module did not know (logged once each).
    unknown: u32,
}

fn le32(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .unwrap_or(0)
}

fn le16(b: &[u8], at: usize) -> u16 {
    b.get(at..at + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .unwrap_or(0)
}

fn reply(recv: &mut [u8], words: &[u32]) {
    for (d, s) in recv.iter_mut().zip(words.iter().flat_map(|w| w.to_le_bytes())) {
        *d = s;
    }
}

impl Cms {
    pub fn new() -> Self {
        Self::default()
    }

    /// A stream's state for the real-time music player (host only):
    /// (state, paused, volume with 0xffff00 = full).
    pub fn stream_info(&self, idx: usize) -> (u8, bool, i32) {
        let s = &self.streams[idx % STREAMS];
        (s.state, s.paused, s.vol)
    }

    /// Stereo frames of stream `idx` mixed since it began (host only;
    /// `None` after a snapshot load until it begins again).
    pub fn played(&self, idx: usize) -> Option<u64> {
        self.streams[idx % STREAMS].played
    }

    /// Frames mixed but not yet handed to the tick (the mix runs ahead).
    pub fn queued(&self) -> usize {
        self.mixed.len()
    }

    /// The PCM input volume (`fno 5`), 0x3fff = full.
    pub fn master_volume(&self) -> i32 {
        self.master.clamp(0, MASTER_FULL)
    }

    /// True while any stream is playing (for logs and tests).
    pub fn active(&self) -> bool {
        self.streams.iter().any(|s| s.state != 0 && s.state != 6)
    }

    /// One RPC call to the module.
    pub fn rpc(&mut self, fno: u32, send: &[u8], recv: &mut [u8], _ram: &mut PagedMem) {
        match fno >> 16 {
            1 => {
                for (i, s) in self.streams.iter_mut().enumerate() {
                    s.base = le32(send, i * 4);
                    s.size = le32(send, 0x20 + i * 4);
                    s.reset();
                }
                self.mixed.clear();
                self.split.clear();
                self.master = 0;
                reply(recv, &[0]);
            }
            3 => {
                let r = self.command(send);
                reply(recv, &[r]);
            }
            4 => {
                // The module copies its status out after each run of its
                // mixer; a second read before the next run sees the refill
                // sizes cleared, so one request is not served twice.
                let fresh = std::mem::take(&mut self.fresh);
                let words: Vec<u32> = self
                    .status
                    .iter()
                    .flat_map(|st| [st[0], if fresh { st[1] } else { 0 }, st[2]])
                    .collect();
                reply(recv, &words);
            }
            5 => {
                self.master = i32::from(le16(send, 0x4a));
                reply(recv, &[0]);
            }
            _ => reply(recv, &[0]),
        }
    }

    /// `0x808`: a stream command. Returns the reply word.
    fn command(&mut self, p: &[u8]) -> u32 {
        let idx = usize::from(p.first().copied().unwrap_or(0)) % STREAMS;
        let cmd = p.get(1).copied().unwrap_or(0);
        let hw = le16(p, 2);
        let (w1, w2, w3) = (le32(p, 4), le32(p, 8), le32(p, 12));
        let voice_mode = self.voice_mode;
        let s = &mut self.streams[idx];
        match cmd {
            // Start an in-memory or preloaded stream.
            5 => {
                s.state = 1;
                s.vol = 0x00ff_ff00;
                s.rate = hw;
                s.avail = w1;
            }
            // Stop: now (negative) or after `w1` more bytes.
            6 => {
                if (w1 as i32) < 0 {
                    s.reset();
                } else {
                    s.total = w1 as i32;
                }
            }
            7 => s.paused = hw != 0,
            // Refilled: the outstanding half is ready again.
            0x0b => {
                s.refill_pending = false;
                s.avail = s.avail.wrapping_add(w1);
                self.status[idx][1] = 0;
            }
            0x0a => s.vol = (w1 << 8) as i32,
            // Fade to `w1` over `w2` (in 1/30 s), after `w3` periods.
            0x0c => {
                s.fade_target = (w1 << 8) as i32;
                s.fade_count = (w2 as i32).wrapping_mul(93) / 30;
                s.fade_delay = w3 as i32;
                s.stop_after_fade = hw & 0xff != 0;
                s.fade_step = if s.fade_count != 0 {
                    (s.fade_target - s.vol) / s.fade_count
                } else {
                    0
                };
            }
            // Set the mode and stop everything.
            0x0d => {
                for st in &mut self.streams {
                    st.reset();
                }
                self.mixed.clear();
                self.split.clear();
                self.voice_mode = p.get(4).copied().unwrap_or(0) == 1;
                self.voice_mode_b = p.get(2).copied().unwrap_or(0) == 1;
                if !(self.voice_mode && self.voice_mode_b) {
                    self.master = 0;
                }
            }
            // Mode 1: start with `w1` bytes delivered, `w2` bytes in all.
            0x0e => {
                if voice_mode && s.state == 0 {
                    s.begin();
                    s.state = 1;
                    s.avail = w1;
                    s.total = w2 as i32;
                    s.vol = MASTER_FULL;
                    self.status[idx] = [1, 0, 0];
                }
            }
            // Mode 1: `w1` more bytes delivered.
            0x0f => {
                if voice_mode {
                    s.avail = s.avail.wrapping_add(w1);
                }
            }
            // Mode 1: stop.
            0x10 => {
                if voice_mode && matches!(s.state, 1 | 3) {
                    s.total = 0;
                } else {
                    return 1;
                }
            }
            // Mode 1: volume.
            0x11 => s.vol = i32::from(hw >> 2),
            _ => {
                if self.unknown & (1 << (cmd & 31)) == 0 {
                    self.unknown |= 1 << (cmd & 31);
                    eprintln!("[audio] CMS: unknown stream command {cmd:#x}");
                }
            }
        }
        0
    }

    /// Mixes `frames` stereo frames of output, adding them to `out`.
    pub fn render(&mut self, ram: &mut PagedMem, out: &mut [[i32; 2]]) {
        self.render_parts(ram, out, None);
    }

    /// [`Cms::render`], also adding the streams other than music (voice,
    /// ambience; at their player volume) to `other` when given. Host only:
    /// for the reverb's input.
    pub fn render_parts(&mut self, ram: &mut PagedMem, out: &mut [[i32; 2]], other: Option<&mut [[i32; 2]]>) {
        let mut other = other;
        if self.voice_mode {
            self.render_voices(ram, out);
        } else {
            while self.mixed.len() < out.len() {
                self.period(ram);
            }
            use crate::mix::{gain, scale, Bus};
            let (gm, gv) = (gain(Bus::Music), gain(Bus::Voice));
            for (k, o) in out.iter_mut().enumerate() {
                let f = self.mixed.pop_front().unwrap_or([0, 0]);
                let sp = self.split.pop_front();
                if let (Some(p), Some(w)) = (sp, other.as_deref_mut().and_then(|w| w.get_mut(k))) {
                    w[0] += scale(p[2], gv);
                    w[1] += scale(p[3], gv);
                }
                match sp {
                    Some(p) if gm != gv => {
                        o[0] += scale(p[0], gm) + scale(p[2], gv);
                        o[1] += scale(p[1], gm) + scale(p[3], gv);
                    }
                    _ => {
                        o[0] += scale(i32::from(f[0]), gm);
                        o[1] += scale(i32::from(f[1]), gm);
                    }
                }
            }
        }
    }

    /// Mode 0: one AutoDMA half (`0x2ea4`, run by the buffer interrupt).
    fn period(&mut self, ram: &mut PagedMem) {
        self.fresh = true;
        let mut buf = [0i16; (HALF / 2) as usize];
        // Host only: music (stream 0) and the rest, for the volumes.
        let mut music = [0i32; (HALF / 2) as usize];
        let mut other = [0i32; (HALF / 2) as usize];
        let mut first = true;
        let mut tmp = vec![0u8; HALF as usize];
        for idx in (0..STREAMS).rev() {
            let s = &mut self.streams[idx];
            match s.state {
                0 => self.status[idx] = [0, 0, 0],
                1 => {
                    s.begin();
                    s.refill_half = 1;
                    s.refill_pending = true;
                    self.status[idx] = [1, s.size / 2, s.base + s.size / 2];
                }
                3 | 4 => {
                    if s.paused {
                        continue;
                    }
                    let half = s.size / 2;
                    if s.state == 3 {
                        if s.refill_pending && s.refill_half == s.cur_half {
                            continue; // the half to play has not come back yet
                        }
                        if s.off >= half {
                            if s.refill_pending {
                                s.refill_half = s.cur_half;
                                continue;
                            }
                            if s.total >= 0 {
                                s.state = 4;
                            } else {
                                s.refill_pending = true;
                                s.refill_half = s.cur_half;
                                self.status[idx][1] = half;
                                self.status[idx][2] = s.base + half * u32::from(s.cur_half);
                            }
                            s.off = 0;
                            s.cur_half ^= 1;
                        }
                    }
                    if s.refill_pending && s.refill_half == s.cur_half {
                        continue;
                    }
                    let src = s.base + s.off + half * u32::from(s.cur_half);
                    let mut n = HALF as i32;
                    s.off += HALF;
                    // Fades, once per period.
                    if s.fade_count != 0 {
                        if s.fade_delay != 0 {
                            s.fade_delay -= 1;
                        } else {
                            s.vol += s.fade_step;
                            s.fade_count -= 1;
                            if s.fade_count == 0 {
                                s.vol = s.fade_target;
                                if s.stop_after_fade && s.fade_target == 0 {
                                    s.state = 6;
                                }
                            }
                        }
                    }
                    if s.state == 4 && s.total >= 0 {
                        s.total -= n;
                        if s.total <= 0 {
                            s.state = 6;
                            n += s.total;
                            if n <= 0 {
                                continue;
                            }
                            s.total = -1;
                        }
                    }
                    let count = (n / 2) as usize;
                    if let Some(p) = s.played.as_mut() {
                        *p += n as u64 / 4;
                    }
                    ram.read_bytes(src, &mut tmp[..n as usize]);
                    // Streams the real-time music player plays itself are
                    // still consumed (the game sees no change) but left
                    // out of this mix.
                    let v = if crate::rtmusic::claimed(idx) { 0 } else { s.vol >> 8 };
                    // Looping music tracks follow the Music volume, on
                    // whichever stream the game plays them.
                    let is_music = crate::rtmusic::is_music(idx);
                    for (k, d) in buf.iter_mut().enumerate().take(count) {
                        let x = i32::from(i16::from_le_bytes([tmp[2 * k], tmp[2 * k + 1]]));
                        // (x * v) / 65536, rounding toward zero as the module does.
                        let y = (x * v) / 65536;
                        if idx == 0 || is_music {
                            music[k] += y;
                        } else {
                            other[k] += y;
                        }
                        *d = if first {
                            y as i16
                        } else {
                            (i32::from(*d) + y).clamp(-0x7fff, 0x7fff) as i16
                        };
                    }
                    if first {
                        for d in buf.iter_mut().skip(count) {
                            *d = 0;
                        }
                    }
                    first = false;
                }
                6 => {
                    self.status[idx][0] = 2;
                }
                _ => {}
            }
        }
        // Blocks of 256 left then 256 right samples.
        let m = self.master.clamp(0, MASTER_FULL);
        for (b, blk) in buf.chunks_exact(512).enumerate() {
            for k in 0..256 {
                let l = i32::from(blk[k]) * m / MASTER_FULL;
                let r = i32::from(blk[256 + k]) * m / MASTER_FULL;
                self.mixed.push_back([l as i16, r as i16]);
                let (il, ir) = (b * 512 + k, b * 512 + 256 + k);
                self.split.push_back([
                    music[il] * m / MASTER_FULL,
                    music[ir] * m / MASTER_FULL,
                    other[il] * m / MASTER_FULL,
                    other[ir] * m / MASTER_FULL,
                ]);
            }
        }
        // Never more split frames than mixed ones (after a load, `split`
        // starts empty and the two line up again once `mixed` drains).
        while self.split.len() > self.mixed.len() {
            self.split.pop_front();
        }
    }

    /// Mode 1: streams of stereo SPU ADPCM, 0x400 bytes left then 0x400
    /// right, played at 48 kHz by two voices.
    fn render_voices(&mut self, ram: &mut PagedMem, out: &mut [[i32; 2]]) {
        self.fresh = true;
        for (idx, s) in self.streams.iter_mut().enumerate() {
            if s.state == 1 {
                s.state = 3;
            }
            if s.state != 3 {
                continue;
            }
            let ring = s.size.wrapping_mul(4).max(2 * ADPCM_CHUNK);
            while s.pending.len() < out.len() && !s.paused {
                if s.total <= 0 {
                    break;
                }
                if s.avail < 2 * ADPCM_CHUNK {
                    break; // underrun: wait for the EE
                }
                let mut l = vec![0u8; ADPCM_CHUNK as usize];
                let mut r = vec![0u8; ADPCM_CHUNK as usize];
                ram.read_bytes(s.base + s.off % ring, &mut l);
                ram.read_bytes(s.base + (s.off + ADPCM_CHUNK) % ring, &mut r);
                s.off = (s.off + 2 * ADPCM_CHUNK) % ring;
                s.avail -= 2 * ADPCM_CHUNK;
                s.total -= (2 * ADPCM_CHUNK) as i32;
                let (mut dl, mut dr) = (Vec::new(), Vec::new());
                s.dec[0].decode(&l, &mut dl);
                s.dec[1].decode(&r, &mut dr);
                s.pending.extend(dl.into_iter().zip(dr).map(|(a, b)| [a, b]));
            }
            let vol = s.vol.clamp(0, MASTER_FULL);
            let g = crate::mix::gain(crate::mix::Bus::Movie);
            for o in out.iter_mut() {
                let Some(f) = s.pending.pop_front() else { break };
                o[0] += crate::mix::scale(i32::from(f[0]) * vol / MASTER_FULL, g);
                o[1] += crate::mix::scale(i32::from(f[1]) * vol / MASTER_FULL, g);
            }
            if s.total <= 0 && s.pending.is_empty() {
                s.state = 0;
                self.status[idx][0] = 2;
            }
        }
    }
}

// ---- snapshot saves ----

fn save_frames(w: &mut sor_platform::Writer, q: &std::collections::VecDeque<[i16; 2]>) {
    w.len(q.len());
    for f in q {
        w.u16(f[0] as u16);
        w.u16(f[1] as u16);
    }
}

fn load_frames(r: &mut sor_platform::Reader<'_>) -> Result<std::collections::VecDeque<[i16; 2]>, sor_platform::SnapError> {
    let n = r.len(1 << 22)?;
    let mut q = std::collections::VecDeque::with_capacity(n);
    for _ in 0..n {
        q.push_back([r.u16()? as i16, r.u16()? as i16]);
    }
    Ok(q)
}

impl Stream {
    fn save(&self, w: &mut sor_platform::Writer) {
        for v in [self.base, self.size, self.off, self.avail] {
            w.u32(v);
        }
        w.u8(self.refill_half);
        w.u8(self.cur_half);
        w.bool(self.refill_pending);
        w.u8(self.state);
        w.bool(self.paused);
        w.bool(self.stop_after_fade);
        w.u16(self.rate);
        for v in [self.vol, self.fade_target, self.fade_count, self.fade_delay, self.fade_step, self.total] {
            w.i32(v);
        }
        self.dec[0].save(w);
        self.dec[1].save(w);
        save_frames(w, &self.pending);
    }
    fn load(r: &mut sor_platform::Reader<'_>) -> Result<Self, sor_platform::SnapError> {
        Ok(Stream {
            base: r.u32()?,
            size: r.u32()?,
            off: r.u32()?,
            avail: r.u32()?,
            refill_half: r.u8()?,
            cur_half: r.u8()?,
            refill_pending: r.bool()?,
            state: r.u8()?,
            paused: r.bool()?,
            stop_after_fade: r.bool()?,
            rate: r.u16()?,
            vol: r.i32()?,
            fade_target: r.i32()?,
            fade_count: r.i32()?,
            fade_delay: r.i32()?,
            fade_step: r.i32()?,
            total: r.i32()?,
            dec: [Adpcm::load(r)?, Adpcm::load(r)?],
            pending: load_frames(r)?,
            played: None,
        })
    }
}

impl Cms {
    pub(crate) fn save(&self, w: &mut sor_platform::Writer) {
        for s in &self.streams {
            s.save(w);
        }
        w.bool(self.voice_mode);
        w.bool(self.voice_mode_b);
        w.i32(self.master);
        for s in &self.status {
            for &v in s {
                w.u32(v);
            }
        }
        save_frames(w, &self.mixed);
        w.bool(self.fresh);
        w.u32(self.unknown);
    }
    pub(crate) fn load(r: &mut sor_platform::Reader<'_>) -> Result<Self, sor_platform::SnapError> {
        let mut c = Cms::default();
        for s in &mut c.streams {
            *s = Stream::load(r)?;
        }
        c.voice_mode = r.bool()?;
        c.voice_mode_b = r.bool()?;
        c.master = r.i32()?;
        for s in &mut c.status {
            for v in s.iter_mut() {
                *v = r.u32()?;
            }
        }
        c.mixed = load_frames(r)?;
        c.fresh = r.bool()?;
        c.unknown = r.u32()?;
        Ok(c)
    }
}
