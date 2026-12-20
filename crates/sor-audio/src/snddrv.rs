//! Capcom's sound driver (`SNDDRVHD.IRX`, "Capcom RD2 Sound Driver"),
//! reimplemented for sound effects.
//!
//! The EE side picks voices and sends voice-level requests; the driver
//! looks each sound up in a Sony HD bank (header in IOP memory) whose BD
//! (ADPCM samples) it has copied into SPU2 sound RAM, sets pitch, volume,
//! pan and envelope, and keys the voices on. Here the same lookups feed
//! [`Spu`] voices on the host.
//!
//! Servers (`fno >> 16` is the command; the table of names is in the
//! module):
//! * `0x77777777` queues commands with an 800-byte argument and runs them
//!   all on command `0xff`: 0x23 SE master volume, 0x30 play SE, 0x32 stop
//!   SE, 0x34 pause SE, 0x35 resume SE.
//! * `0x77777778` answers at once: 0x31 which voices are sounding,
//!   0x80 whether the last sound RAM transfer finished.
//! * `0x77777780` answers at once: 0x09 register bank slot `fno & 0x7fff`,
//!   0x0a clear it, 0x11 copy IOP memory into sound RAM.

use sor_platform::{GuestMem, PagedMem};

use crate::spatial::{self, Spatialiser};
use crate::spu::{Spu, VOICES};

pub const QUEUE_SERVER: u32 = 0x7777_7777;
pub const STATUS_SERVER: u32 = 0x7777_7778;
pub const DATA_SERVER: u32 = 0x7777_7780;

/// Bank slots ("JLS" entries of 0xb0 bytes in the module).
const BANKS: usize = 0x30;

#[derive(Debug, Clone, Copy, Default)]
struct Bank {
    /// `+0x80`: the HD in IOP memory; `+0x88`: the BD in sound RAM.
    hd: u32,
    bd: u32,
}

/// What a sound's lookup gives (the module's 0x14-byte tone record plus
/// the program and split it came from).
#[derive(Debug, Clone, Copy, Default)]
struct Tone {
    base_note: u8,
    fine: i8,
    pan: u8,
    vol: u8,
    adsr1: u16,
    adsr2: u16,
    mix: u8,
    addr: u32,
    rate: u16,
}

#[derive(Debug, Clone, Copy, Default)]
struct Patch {
    prog_vol: u8,
    prog_pan: u8,
    prog_transpose: i8,
    prog_fine: i8,
    split_vol: u8,
    split_pan: u8,
    split_transpose: i8,
    split_fine: i8,
}

#[derive(Debug, Clone)]
pub struct SndDrv {
    pub spu: Spu,
    banks: [Bank; BANKS],
    /// Commands waiting for `0xff`.
    queue: Vec<(u32, Vec<u8>)>,
    /// SE master volume (0..0xff).
    se_volume: i32,
    unknown: u64,
    /// Host only, not in snapshots: voices playing the arena crowd (for
    /// the controller speaker, `crate::mix::Speaker`).
    crowd: [bool; VOICES],
    /// Host only: the arena crowd is running (set each tick).
    pub(crate) crowd_on: bool,
    /// Host only: where each SPU voice was placed by the sim this
    /// extraction (`dir` in listener space, and the extraction generation
    /// that produced it).
    sources: [Option<([f32; 3], u64)>; VOICES],
    /// Host only: binaural/3D rendering for voices with a source.
    spatial: Spatialiser,
    /// Host only, not in snapshots: the effect volume (EVOL L/R) the game
    /// last set on core 1 with `set_effect` (status command 0x14); `None`
    /// until it does, when the area table stands in (see [`crate::reverb`]).
    pub(crate) effect_depth: Option<[u16; 2]>,
    /// Host only: core 1's reverb.
    reverb: crate::reverb::Reverb,
}

impl Default for SndDrv {
    fn default() -> Self {
        SndDrv {
            spu: Spu::default(),
            banks: [Bank::default(); BANKS],
            queue: Vec::new(),
            se_volume: 0xff,
            unknown: 0,
            crowd: [false; VOICES],
            crowd_on: false,
            sources: [None; VOICES],
            spatial: Spatialiser::new(),
            effect_depth: None,
            reverb: crate::reverb::Reverb::default(),
        }
    }
}

fn r8(m: &mut PagedMem, a: u32) -> u8 {
    m.read_u8(a)
}
fn r16(m: &mut PagedMem, a: u32) -> u16 {
    m.read_u16(a)
}
fn r32(m: &mut PagedMem, a: u32) -> u32 {
    m.read_u32(a)
}
fn le32(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).unwrap_or(0)
}

fn reply(recv: &mut [u8], words: &[u32]) {
    for (d, s) in recv.iter_mut().zip(words.iter().flat_map(|w| w.to_le_bytes())) {
        *d = s;
    }
}

/// `sceSdNote2Pitch`: the pitch register value that plays a sample
/// recorded at `center` (+`center_fine`/128) as `note` (+`fine`/128).
pub fn note_to_pitch(center: i32, center_fine: i32, note: i32, fine: i32) -> u16 {
    let semis = f64::from(note - center) + f64::from(fine - center_fine) / 128.0;
    let p = 4096.0 * (semis / 12.0).exp2();
    p.round().clamp(0.0, 65535.0) as u16
}

impl SndDrv {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn rpc(&mut self, rpc_id: u32, fno: u32, send: &[u8], recv: &mut [u8], ram: &mut PagedMem) {
        let cmd = fno >> 16;
        if std::env::var_os("SOR_SND_CMDLOG").is_some() && !(rpc_id == QUEUE_SERVER && (cmd == 0x30 || cmd == 0xff)) && !(rpc_id == STATUS_SERVER && (cmd == 0x31 || cmd == 0x80)) {
            let w: Vec<String> = (0..8).map(|i| format!("{:08x}", le32(send, i * 4))).collect();
            eprintln!("[sndcmd] srv {rpc_id:x} fno {fno:08x} {}", w.join(" "));
        }
        match rpc_id {
            QUEUE_SERVER => {
                if cmd == 0xff {
                    for (f, data) in std::mem::take(&mut self.queue) {
                        self.run(f >> 16, &data, ram);
                    }
                } else {
                    let mut data = send.to_vec();
                    data.resize(800, 0);
                    self.queue.push((fno, data));
                }
                reply(recv, &[0]);
            }
            STATUS_SERVER => match cmd {
                // CmdCpSetEffect: core (+8), mode (+0xc, Studio C = 4),
                // effect volume L/R (+0x10/+0x14, already << 8). The
                // module sets the mode and EVOL with libsd; here only the
                // volume matters (the mode is always Studio C).
                0x14 => {
                    if le32(send, 8) == 1 {
                        let d = |at| le32(send, at).min(0x7fff) as u16;
                        self.effect_depth = Some([d(0x10), d(0x14)]);
                    }
                    reply(recv, &[0]);
                }
                0x31 => {
                    let mut mask = [0u32; 2];
                    for (v, voice) in self.spu.voices.iter().enumerate() {
                        if voice.active() {
                            mask[v / 24] |= 1 << (v % 24);
                        }
                    }
                    reply(recv, &mask);
                }
                // Sound RAM transfers finish at once here.
                0x80 => reply(recv, &[1]),
                _ => reply(recv, &[0]),
            },
            DATA_SERVER => {
                match cmd {
                    0x09 => {
                        let i = (fno & 0x7fff) as usize;
                        if i < BANKS && send.len() >= 0x8c {
                            self.banks[i] = Bank {
                                hd: le32(send, 0x80),
                                bd: le32(send, 0x88),
                            };
                        }
                    }
                    0x0a => {
                        let i = (fno & 0x7fff) as usize;
                        if i < BANKS {
                            self.banks[i] = Bank::default();
                        }
                    }
                    0x11 => {
                        let (src, dst, size) = (le32(send, 8), le32(send, 12), le32(send, 16));
                        if src != 0 && dst != 0 && size != 0 {
                            let mut buf = vec![0u8; size.min(1 << 21) as usize];
                            ram.read_bytes(src, &mut buf);
                            self.spu.write(dst, &buf);
                        }
                    }
                    _ => {}
                }
                reply(recv, &[0]);
            }
            _ => {}
        }
    }

    /// One queued command.
    fn run(&mut self, cmd: u32, p: &[u8], ram: &mut PagedMem) {
        match cmd {
            0x23 => {
                let v = le32(p, 8);
                if v < 0x100 {
                    self.se_volume = v as i32;
                }
            }
            0x30 => self.play(p, ram),
            0x32 | 0x34 => {
                // Stop (and pause, whose resume restarts the sound).
                self.key_off_mask(0, le32(p, 8));
                self.key_off_mask(1, le32(p, 12));
            }
            0x35 => {
                self.key_on_mask(0, le32(p, 8));
                self.key_on_mask(1, le32(p, 12));
            }
            0x00..=0x2f | 0x33 => {}
            _ => {
                if self.unknown & (1 << (cmd & 63)) == 0 {
                    self.unknown |= 1 << (cmd & 63);
                    eprintln!("[audio] sound driver: queued command {cmd:#x} not handled");
                }
            }
        }
    }

    fn key_off_mask(&mut self, core: usize, mask: u32) {
        for v in 0..24 {
            if mask & (1 << v) != 0 {
                self.spu.key_off(core * 24 + v);
            }
        }
    }

    fn key_on_mask(&mut self, core: usize, mask: u32) {
        for v in 0..24 {
            if mask & (1 << v) != 0 {
                self.spu.key_on(core * 24 + v);
            }
        }
    }

    /// Looks up program `prog`, split `split`, tone `tone` of a bank
    /// (`0x4c90`).
    fn lookup(&self, ram: &mut PagedMem, bank: Bank, prog: u32, split: i32, tone: u32) -> Option<(Patch, Tone)> {
        let hd = bank.hd;
        if hd == 0 || r32(ram, hd) != u32::from_le_bytes(*b"IECS") {
            return None;
        }
        let prog_off = r32(ram, hd + 0x24);
        let sset_off = r32(ram, hd + 0x28);
        let smpl_off = r32(ram, hd + 0x2c);
        let vagi_off = r32(ram, hd + 0x30);
        let pc = hd + prog_off;
        let pa = pc + r32(ram, pc + 0x10 + prog * 4);
        let hdr = r32(ram, pa);
        let split_size = u32::from(r8(ram, pa + 5));
        let sp = pa.wrapping_add(hdr).wrapping_add((split as u32).wrapping_mul(split_size));
        let patch = Patch {
            prog_vol: r8(ram, pa + 6),
            prog_pan: r8(ram, pa + 7),
            prog_transpose: r8(ram, pa + 8) as i8,
            prog_fine: r8(ram, pa + 9) as i8,
            split_vol: r8(ram, sp + 0x10),
            split_pan: r8(ram, sp + 0x11),
            split_transpose: r8(ram, sp + 0x12) as i8,
            split_fine: r8(ram, sp + 0x13) as i8,
        };
        let sset_idx = u32::from(r16(ram, sp));
        let sc = hd + sset_off;
        let ss = sc + r32(ram, sc + 0x10 + sset_idx * 4);
        let count = u32::from(r8(ram, ss + 3));
        if tone >= count.min(16) {
            return None;
        }
        let smpl_idx = u32::from(r16(ram, ss + 4 + tone * 2));
        let mc = hd + smpl_off;
        let sm = mc + r32(ram, mc + 0x10 + smpl_idx * 4);
        let vagi_idx = u32::from(r16(ram, sm));
        let vc = hd + vagi_off;
        let vagi_max = r32(ram, vc + 0xc);
        let va = vc + (vagi_max + 1) * 4 + 0x10 + vagi_idx * 8;
        let t = Tone {
            base_note: r8(ram, sm + 0xb),
            fine: r8(ram, sm + 0xc) as i8,
            pan: r8(ram, sm + 0xd),
            vol: r8(ram, sm + 0x10),
            adsr1: r16(ram, sm + 0x12),
            adsr2: r16(ram, sm + 0x14),
            mix: r8(ram, sm + 0x29),
            addr: r32(ram, va).wrapping_add(bank.bd),
            rate: r16(ram, va + 4),
        };
        Some((patch, t))
    }

    /// Play SE (`0x7db4`): up to 48 voice requests, then key-on masks.
    fn play(&mut self, p: &[u8], ram: &mut PagedMem) {
        let s8 = |at: usize| p.get(at).copied().unwrap_or(0) as i8;
        let u8_ = |at: usize| p.get(at).copied().unwrap_or(0);
        let kon = [le32(p, 0x18) & 0xff_ffff, le32(p, 0x1c) & 0xff_ffff];
        self.key_off_mask(0, kon[0]);
        self.key_off_mask(1, kon[1]);
        // A voice that starts sounding now only goes 3D if the extraction
        // that built this command placed it. Otherwise the position left
        // on the voice belongs to a previous sound.
        let gen = spatial::generation();
        for voice in 0..VOICES {
            if kon[voice / 24] & (1 << (voice % 24)) != 0 {
                self.spatial.reset_voice(voice);
                if !self.sources[voice].is_some_and(|(_, g)| gen.saturating_sub(g) <= 16) {
                    self.sources[voice] = None;
                }
            }
        }
        let m = self.se_volume;
        let crowd = self.crowd_on;
        for slot in 0..0x30 {
            let b = 0x20 + slot * 16;
            let voice = u8_(b + 7);
            if voice == 0xff {
                continue;
            }
            let voice = usize::from(voice);
            if voice >= VOICES {
                continue;
            }
            self.crowd[voice] = usize::from(u8_(b + 8)) == crate::mix::CROWD_BANK && crowd;
            let bank = self.banks.get(usize::from(u8_(b + 8))).copied().unwrap_or_default();
            let Some((pt, t)) = self.lookup(ram, bank, u32::from(u8_(b + 9) & 0xf), i32::from(s8(b + 0xa)), u32::from(u8_(b + 0xb) & 0xf)) else {
                continue;
            };
            let f1 = u8_(b + 0xd);
            let f2 = u8_(b + 0xe);
            // Note and fine tune.
            let transposes = i32::from(pt.split_transpose) + i32::from(pt.prog_transpose);
            let (note, mut fine): (i32, i32) = if f1 & 1 != 0 && f1 & 0x10 != 0 {
                (i32::from(u8_(b + 5) & 0x7f), 0)
            } else if f1 & 1 != 0 && f1 & 0x20 != 0 {
                ((i32::from(t.base_note) + transposes + i32::from(u8_(b + 5))) & 0xffff, 0)
            } else {
                (
                    (i32::from(t.base_note) + transposes + i32::from(s8(b + 5))) & 0xffff,
                    i32::from(s8(b + 4)),
                )
            };
            let note = note.min(0x7f);
            fine += i32::from(pt.prog_fine) + i32::from(pt.split_fine) + i32::from(t.fine);
            if le32(p, 8) & 0x2000_0000 != 0 && le32(p, 8) & 0x0080_0000 != 0 {
                let d = (le32(p, 0x10) >> 8) as u8 as i8;
                fine += i32::from(((i32::from(d) * 0x319c) / 10000) as i8);
            }
            let base = note_to_pitch(i32::from(t.base_note), 0, note, fine);
            let pitch = ((u32::from(base) * u32::from(t.rate)) / 48000) as u16 & 0x3fff;
            // Volume.
            let level = (i32::from(pt.prog_vol) * i32::from(pt.split_vol) * i32::from(t.vol)) >> 7;
            let slot_vol = s8(b + 0xc);
            let (l, r) = if f2 & 1 != 0 {
                let w = le32(p, b) as i32;
                ((((w >> 16) * level) >> 11), ((i32::from(w as i16) * level) >> 11))
            } else {
                let vol = if f1 & 1 != 0 && f1 & 2 != 0 {
                    let x = i32::from(slot_vol & 0x7f);
                    ((x * x * x) >> 7).min(0x3fff)
                } else if f1 & 1 != 0 && f1 & 4 != 0 {
                    (((level + i32::from(slot_vol) * 0x20) * m) / 0xff).clamp(0, 0x3fff)
                } else if f1 & 1 != 0 && f1 & 8 != 0 {
                    let x = level * 0x100;
                    let x = x + (x >> 7) * i32::from(slot_vol);
                    (((x >> 8) * m) / 0xff).clamp(0, 0x3fff)
                } else {
                    ((level * m) / 0xff).clamp(0, 0x3fff)
                };
                let centered = (i32::from(pt.prog_pan) - 0x40) + (i32::from(pt.split_pan) - 0x40) + (i32::from(t.pan) - 0x40) + 0x40;
                let mut pan = if f1 & 0x40 == 0 {
                    let mut pan = centered.clamp(0, 0x7f);
                    if f1 & 0x80 != 0 {
                        pan = (pan + i32::from(s8(b + 6))).clamp(0, 0x7f);
                    }
                    pan
                } else if u8_(b + 6) & 0x80 == 0 {
                    centered.clamp(0, 0x7f)
                } else {
                    i32::from(u8_(b + 6) & 0x7f)
                };
                if (0..=0x3f).contains(&pan) {
                    (vol, (vol * 2 * pan) >> 7)
                } else if (0x41..=0x7f).contains(&pan) {
                    if pan == 0x7f {
                        pan = 0x80;
                    }
                    (((0x100 - 2 * pan) * vol) >> 7, vol)
                } else {
                    (vol, vol)
                }
            };
            let l = (l * m) / 0xff;
            let r = (r * m) / 0xff;
            if std::env::var_os("SOR_AUDIO_LOG").is_some() {
                eprintln!(
                    "[audio] SE voice {voice} bank {} prog {} split {} tone {}: addr {:#x} rate {} pitch {pitch:#x} vol {l}/{r} adsr {:04x}/{:04x} mix {:x} kon {}",
                    u8_(b + 8), u8_(b + 9) & 0xf, s8(b + 0xa), u8_(b + 0xb) & 0xf, t.addr, t.rate, t.adsr1, t.adsr2, t.mix,
                    kon[voice / 24] & (1 << (voice % 24)) != 0
                );
            }
            let v = &mut self.spu.voices[voice];
            v.ssa = t.addr & 0x7f_fff0;
            v.pitch = pitch;
            v.adsr1 = t.adsr1;
            v.adsr2 = t.adsr2;
            v.vol = [(l & 0x7fff) as i16, (r & 0x7fff) as i16];
            v.dry = [t.mix & 1 != 0, t.mix & 2 != 0];
            v.wet = [t.mix & 4 != 0, t.mix & 8 != 0];
        }
        self.key_on_mask(0, kon[0]);
        self.key_on_mask(1, kon[1]);
    }

    /// Mixes the effects into `out`; crowd voices go to `pad` instead
    /// when the controller speaker takes them (`crate::mix::speaker_route`).
    /// `depth` is core 1's effect volume; `streams` the music/voice stream
    /// mix, which feeds the reverb too in PS2 mode (core 1's PCM input).
    pub fn render(&mut self, out: &mut [[i32; 2]], pad: &mut [[i32; 2]], depth: [u16; 2], streams: &[[i32; 2]]) {
        let g = crate::mix::gain(crate::mix::Bus::Sfx);
        let route = crate::mix::speaker_route();
        let three = spatial::enabled();
        let rmode = crate::reverb::mode();
        let reverb = rmode != crate::reverb::Mode::Off && depth != [0, 0];
        // (`streams` is empty unless the reverb runs.)
        if g == 1.0 && route.is_none() && !three && !reverb {
            self.reverb.clear();
            self.spu.render(out);
            return;
        }
        let mut se = vec![[0i32; 2]; out.len()];
        let mut side = vec![[0i32; 2]; out.len()];
        let mut wet = if reverb { vec![[0i32; 2]; out.len()] } else { Vec::new() };
        // On the PS2 only core 1's voices could reach the reverb (MMIX
        // 0xc00 on core 0), and the game plays its effects on core 0, so
        // they stayed dry; the modern mix puts the effects in the room too.
        let all_cores = rmode == crate::reverb::Mode::Modern;
        self.spatial.begin(out.len(), &self.sources);
        let w = if reverb { Some(&mut wet[..]) } else { None };
        if route.is_some() {
            self.spu.render_split(&mut se, &mut side, &self.crowd, Some(&mut self.spatial), w, all_cores);
        } else {
            self.spu.render_split(&mut se, &mut [], &[false; VOICES], Some(&mut self.spatial), w, all_cores);
        }
        let (both, pg) = route.unwrap_or((true, 1.0));
        for (i, (o, s)) in out.iter_mut().zip(&se).enumerate() {
            let c = side[i];
            let (l, r) = if both { (s[0] + c[0], s[1] + c[1]) } else { (s[0], s[1]) };
            o[0] += crate::mix::scale(l, g);
            o[1] += crate::mix::scale(r, g);
            if let Some(p) = pad.get_mut(i) {
                p[0] += crate::mix::scale(c[0], pg);
                p[1] += crate::mix::scale(c[1], pg);
            }
        }
        if three {
            for (i, (l, r)) in self.spatial.bus().iter().enumerate().take(out.len()) {
                out[i][0] += crate::mix::scale_f32(*l, g);
                out[i][1] += crate::mix::scale_f32(*r, g);
            }
        }
        if reverb {
            // The effects' sends at the effects volume; in PS2 mode the
            // streams' input as well (it has its own volume already).
            let wf: Vec<[f32; 2]> = wet
                .iter()
                .enumerate()
                .map(|(i, w)| {
                    let st = streams.get(i).copied().unwrap_or([0, 0]);
                    [
                        (w[0] as f32 * g + st[0] as f32) / 32768.0,
                        (w[1] as f32 * g + st[1] as f32) / 32768.0,
                    ]
                })
                .collect();
            let mut rv = vec![[0.0f32; 2]; out.len()];
            self.reverb.render(&wf, &mut rv, depth);
            for (o, r) in out.iter_mut().zip(&rv) {
                o[0] += (r[0] * 32768.0) as i32;
                o[1] += (r[1] * 32768.0) as i32;
            }
        } else {
            self.reverb.clear();
        }
    }

    /// Places a voice for the block being mixed (from `SoundIop`'s drain of
    /// the sim's position records).
    pub(crate) fn set_source(&mut self, r: spatial::Record) {
        let v = usize::from(r.voice);
        if v < VOICES {
            self.sources[v] = Some((r.dir, r.generation));
        }
    }
}

// ---- snapshot saves ----

impl SndDrv {
    pub(crate) fn save(&self, w: &mut sor_platform::Writer) {
        self.spu.save(w);
        for b in &self.banks {
            w.u32(b.hd);
            w.u32(b.bd);
        }
        w.len(self.queue.len());
        for (a, d) in &self.queue {
            w.u32(*a);
            w.bytes(d);
        }
        w.i32(self.se_volume);
        w.u64(self.unknown);
    }
    pub(crate) fn load(r: &mut sor_platform::Reader<'_>) -> Result<Self, sor_platform::SnapError> {
        let spu = Spu::load(r)?;
        let mut banks = [Bank::default(); BANKS];
        for b in &mut banks {
            b.hd = r.u32()?;
            b.bd = r.u32()?;
        }
        let n = r.len(1 << 16)?;
        let mut queue = Vec::with_capacity(n);
        for _ in 0..n {
            let a = r.u32()?;
            queue.push((a, r.bytes()?));
        }
        Ok(SndDrv { spu, banks, queue, se_volume: r.i32()?, unknown: r.u64()?, crowd: [false; VOICES], crowd_on: false, sources: [None; VOICES], spatial: Spatialiser::new(), effect_depth: None, reverb: crate::reverb::Reverb::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_of_notes() {
        assert_eq!(note_to_pitch(60, 0, 60, 0), 0x1000);
        assert_eq!(note_to_pitch(60, 0, 72, 0), 0x2000);
        assert_eq!(note_to_pitch(60, 0, 48, 0), 0x800);
    }
}
