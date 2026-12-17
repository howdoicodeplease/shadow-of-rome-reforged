//! Reader for PCSX2 GS dumps (`.gs`, `.gs.xz`, `.gs.zst`).
//!
//! A dump is a frozen GS state (registers, 4 MB local memory, GIF path
//! state) followed by every GIF transfer, privileged-register update and
//! VSync PCSX2 saw while recording. Replaying it through [`crate::Gs`]
//! reproduces the frames exactly as the game sent them, which lets the
//! renderer be built and checked against real data before the port boots.
//!
//! Format (PCSX2 `GSDump.cpp`, state versions 6 to 9):
//! * `u32 crc`, or `0xFFFFFFFF` then `u32 header_size` and a header with
//!   the state version, state size, serial and an optional screenshot;
//! * the frozen state, then 8 KB of privileged registers;
//! * packets: `0` transfer (`u8 path`, `u32 size`, data), `1` VSync
//!   (`u8 field`), `2` FIFO read (`u32 size`), `3` registers (8 KB).

use crate::gif::{Flg, GifPath, GifTag};
use crate::gs::Gs;
use crate::mem::SIZE as VRAM_SIZE;
use crate::regs::{self, PrivRegs};

#[derive(Debug)]
pub enum DumpError {
    Io(std::io::Error),
    Decompress(String),
    Truncated(&'static str),
    BadState(String),
}

impl std::fmt::Display for DumpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DumpError::Io(e) => write!(f, "i/o: {e}"),
            DumpError::Decompress(e) => write!(f, "decompress: {e}"),
            DumpError::Truncated(w) => write!(f, "dump truncated in {w}"),
            DumpError::BadState(w) => write!(f, "bad GS state: {w}"),
        }
    }
}
impl std::error::Error for DumpError {}

/// One recorded event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packet {
    /// GIF data on a path (1..=3). Old dumps' path-1 index 0 is mapped to 1.
    Transfer {
        path: u8,
        data: Vec<u8>,
    },
    VSync {
        field: u8,
    },
    ReadFifo {
        size: u32,
    },
    Registers(Box<PrivRegs>),
}

/// A parsed dump.
#[derive(Debug, Clone)]
pub struct GsDump {
    pub serial: String,
    pub crc: u32,
    pub state_version: u32,
    pub state: Vec<u8>,
    pub regs: PrivRegs,
    pub packets: Vec<Packet>,
}

fn decompress(raw: Vec<u8>) -> Result<Vec<u8>, DumpError> {
    if raw.starts_with(&[0xfd, b'7', b'z', b'X', b'Z', 0]) {
        let mut out = Vec::new();
        lzma_rs::xz_decompress(&mut std::io::Cursor::new(raw), &mut out)
            .map_err(|e| DumpError::Decompress(format!("{e:?}")))?;
        return Ok(out);
    }
    if raw.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        use std::io::Read;
        let mut dec = ruzstd::decoding::StreamingDecoder::new(std::io::Cursor::new(raw))
            .map_err(|e| DumpError::Decompress(format!("{e:?}")))?;
        let mut out = Vec::new();
        dec.read_to_end(&mut out).map_err(DumpError::Io)?;
        return Ok(out);
    }
    Ok(raw)
}

struct Cur<'a> {
    b: &'a [u8],
    p: usize,
}
impl<'a> Cur<'a> {
    fn take(&mut self, n: usize, what: &'static str) -> Result<&'a [u8], DumpError> {
        if self.p + n > self.b.len() {
            return Err(DumpError::Truncated(what));
        }
        let s = &self.b[self.p..self.p + n];
        self.p += n;
        Ok(s)
    }
    fn u8(&mut self, what: &'static str) -> Result<u8, DumpError> {
        Ok(self.take(1, what)?[0])
    }
    fn u32(&mut self, what: &'static str) -> Result<u32, DumpError> {
        Ok(u32::from_le_bytes(
            self.take(4, what)?.try_into().unwrap_or([0; 4]),
        ))
    }
}

impl GsDump {
    pub fn open(path: &std::path::Path) -> Result<Self, DumpError> {
        let raw = std::fs::read(path).map_err(DumpError::Io)?;
        Self::parse(&decompress(raw)?)
    }

    pub fn parse(b: &[u8]) -> Result<Self, DumpError> {
        let mut c = Cur { b, p: 0 };
        let first = c.u32("header")?;
        let (crc, state_size, serial, mut state_version) = if first == 0xffff_ffff {
            let header_size = c.u32("header")? as usize;
            let h = c.take(header_size, "header")?;
            let f = |i: usize| u32::from_le_bytes(h[i * 4..i * 4 + 4].try_into().unwrap_or([0; 4]));
            let (ver, ssize, soff, slen, crc) = (f(0), f(1), f(2) as usize, f(3) as usize, f(4));
            let serial = h
                .get(soff..soff + slen)
                .map(|s| String::from_utf8_lossy(s).into_owned())
                .unwrap_or_default();
            (crc, ssize as usize, serial, ver)
        } else {
            let ssize = c.u32("header")? as usize;
            (first, ssize, String::new(), 0)
        };
        let state = c.take(state_size, "state")?.to_vec();
        if state_version == 0 && state.len() >= 4 {
            state_version = u32::from_le_bytes(state[0..4].try_into().unwrap_or([0; 4]));
        }
        let regs = PrivRegs::from_block(c.take(0x2000, "registers")?);
        let mut packets = Vec::new();
        while c.p < b.len() {
            match c.u8("packet")? {
                0 => {
                    let path = c.u8("transfer")?;
                    let size = c.u32("transfer")? as usize;
                    let data = c.take(size, "transfer")?;
                    let (path, data) = if path == 0 {
                        // Old path-1 packets were the tail of a 16 KB buffer.
                        (1, data.to_vec())
                    } else {
                        (path, data.to_vec())
                    };
                    packets.push(Packet::Transfer { path, data });
                }
                1 => packets.push(Packet::VSync {
                    field: c.u8("vsync")?,
                }),
                2 => packets.push(Packet::ReadFifo {
                    size: c.u32("readfifo")?,
                }),
                3 => packets.push(Packet::Registers(Box::new(PrivRegs::from_block(
                    c.take(0x2000, "registers")?,
                )))),
                _ => break,
            }
        }
        Ok(GsDump {
            serial,
            crc,
            state_version,
            state,
            regs,
            packets,
        })
    }

    /// Number of frames (VSyncs) in the dump.
    pub fn frames(&self) -> usize {
        self.packets
            .iter()
            .filter(|p| matches!(p, Packet::VSync { .. }))
            .count()
    }

    /// Builds a [`Gs`] in the dump's starting state.
    pub fn initial_gs(&self) -> Result<Gs, DumpError> {
        let s = &self.state;
        let ver = self.state_version;
        if ver < 7 {
            return Err(DumpError::BadState(format!(
                "state version {ver} is older than this reader supports (7+)"
            )));
        }
        let path_bytes = 4 * (16 + 4);
        let tail = 4 + path_bytes + VRAM_SIZE;
        if s.len() < tail + 4 {
            return Err(DumpError::BadState(format!("state is {} bytes", s.len())));
        }
        let vram_off = s.len() - tail;
        let mut gs = Gs::new();
        let q = |off: usize| u64::from_le_bytes(s[off..off + 8].try_into().unwrap_or([0; 8]));
        let mut off = 4;
        let mut next = || {
            let v = q(off);
            off += 8;
            v
        };
        let prim = next();
        let prmodecont = next();
        let texclut = next();
        let scanmsk = next();
        let texa = next();
        let fogcol = next();
        let dimx = next();
        let dthe = next();
        let colclamp = next();
        let pabe = next();
        let bitbltbuf = next();
        let trxdir = next();
        let trxpos = next();
        let trxreg = next();
        let _obsolete = next();
        let mut ctx = [[0u64; 12]; 2];
        for c in &mut ctx {
            for r in c.iter_mut() {
                *r = next();
            }
        }
        let rgbaq = next();
        let st = next();
        let uv = next();
        let fog = next();
        let _xyz = next();
        let _obsolete2 = next();
        let tr_x = u32::from_le_bytes(s[off..off + 4].try_into().unwrap_or([0; 4]));
        let tr_y = u32::from_le_bytes(s[off + 4..off + 8].try_into().unwrap_or([0; 4]));

        // Memory first, so CLUT loads triggered by TEX0 writes read it.
        gs.settle_all_textures();
        gs.mem
            .bytes
            .copy_from_slice(&s[vram_off..vram_off + VRAM_SIZE]);
        gs.mem.touch_all();
        gs.store.memory_loaded(&gs.mem);

        gs.env.prim = regs::Prim(prim & 0x7ff);
        gs.write_reg(regs::PRMODECONT, prmodecont);
        gs.write_reg(regs::TEXCLUT, texclut);
        gs.write_reg(regs::SCANMSK, scanmsk);
        gs.write_reg(regs::TEXA, texa);
        gs.write_reg(regs::FOGCOL, fogcol);
        gs.write_reg(regs::DIMX, dimx);
        gs.write_reg(regs::DTHE, dthe);
        gs.write_reg(regs::COLCLAMP, colclamp);
        gs.write_reg(regs::PABE, pabe);
        gs.write_reg(regs::BITBLTBUF, bitbltbuf);
        gs.write_reg(regs::TRXPOS, trxpos);
        gs.write_reg(regs::TRXREG, trxreg);
        let names = [
            regs::XYOFFSET_1,
            regs::TEX0_1,
            regs::TEX1_1,
            regs::CLAMP_1,
            regs::MIPTBP1_1,
            regs::MIPTBP2_1,
            regs::SCISSOR_1,
            regs::ALPHA_1,
            regs::TEST_1,
            regs::FBA_1,
            regs::FRAME_1,
            regs::ZBUF_1,
        ];
        for (i, c) in ctx.iter().enumerate() {
            for (j, &r) in names.iter().enumerate() {
                let v = if r == regs::TEX0_1 {
                    c[j] & !(7u64 << 61)
                } else {
                    c[j]
                };
                gs.write_reg(r + i as u8, v);
            }
        }
        gs.write_reg(regs::RGBAQ, rgbaq);
        gs.write_reg(regs::ST, st);
        gs.write_reg(regs::UV, uv);
        gs.write_reg(regs::FOG, fog);
        gs.env.trxdir = trxdir & 3;
        gs.resume_transfer(tr_x, tr_y);

        // GIF path state.
        let mut p = vram_off + VRAM_SIZE;
        for path in gs.paths.iter_mut() {
            let tag = GifTag::parse(&s[p..p + 16]);
            let reg = u32::from_le_bytes(s[p + 16..p + 20].try_into().unwrap_or([0; 4]));
            p += 20;
            if tag.nloop > 0 {
                let mut t = tag;
                if t.flg == Flg::Image {
                    t.nreg = 1;
                }
                *path = GifPath::resume(t, tag.nloop, reg);
            }
        }
        let qv = f32::from_le_bytes(s[p..p + 4].try_into().unwrap_or([0; 4]));
        gs.vregs.q = qv;
        gs.priv_regs = self.regs;
        gs.take_commands();
        Ok(gs)
    }
}
