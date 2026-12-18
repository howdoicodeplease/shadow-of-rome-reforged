//! Writes what the GS is fed as a PCSX2-format GS dump (`.gs`, state
//! version 9), so a stretch of the running port can be replayed with
//! `gs-replay` and the renderer, away from the game.
//!
//! Turned on by environment variables, read at each VSync:
//! * `SOR_GS_RECORD`: output path (written only when set);
//! * `SOR_GS_RECORD_FROM`: first VSync to record from (default 0);
//! * `SOR_GS_RECORD_FRAMES`: frames to record (default 300).
//!
//! The dump starts from a snapshot of local memory and the registers. Not
//! kept: the CLUT buffer (reloaded by the game's next `TEX0` with a load
//! flag) and a transfer or GIF packet left open at the VSync.

use std::fs::File;
use std::io::{BufWriter, Write};

use crate::gs::Gs;
use crate::mem::SIZE as VRAM_SIZE;
use crate::regs::PrivRegs;

pub struct Recorder {
    out: BufWriter<File>,
    frames_left: u32,
}

/// The privileged registers as PCSX2's 8 KB block.
fn priv_block(r: &PrivRegs) -> Vec<u8> {
    let mut b = vec![0u8; 0x2000];
    let mut put = |off: usize, v: u64| b[off..off + 8].copy_from_slice(&v.to_le_bytes());
    put(0x00, r.pmode);
    put(0x10, r.smode1);
    put(0x20, r.smode2);
    put(0x70, r.dispfb[0]);
    put(0x90, r.dispfb[1]);
    put(0x80, r.display[0]);
    put(0xa0, r.display[1]);
    put(0xe0, r.bgcolor);
    put(0x1000, r.csr);
    b
}

/// The general registers in the order of PCSX2's state (see
/// `GsDump::initial_gs`), then the transfer position.
pub(crate) fn general_regs(gs: &Gs) -> Vec<u8> {
    let e = &gs.env;
    let v = &gs.vregs;
    let mut r: Vec<u64> = vec![
        e.prim.0,
        e.prmodecont as u64,
        e.texclut.0,
        e.scanmsk,
        e.texa.0,
        u64::from(e.fogcol),
        e.dimx,
        e.dthe as u64,
        e.colclamp as u64,
        e.pabe as u64,
        e.bitbltbuf.0,
        // TRXDIR: no transfer is restarted on load.
        3,
        e.trxpos.0,
        e.trxreg.0,
        0,
    ];
    for c in &e.ctx {
        r.extend([
            c.xyoffset.0,
            c.tex0.0,
            c.tex1.0,
            c.clamp.0,
            c.miptbp1,
            c.miptbp2,
            c.scissor.0,
            c.alpha.0,
            c.test.0,
            c.fba as u64,
            c.frame.0,
            c.zbuf.0,
        ]);
    }
    let rgba = u64::from(u32::from_le_bytes(v.rgba));
    r.extend([
        rgba | u64::from(v.q.to_bits()) << 32,
        u64::from(v.s.to_bits()) | u64::from(v.t.to_bits()) << 32,
        u64::from(v.u) | u64::from(v.v) << 16,
        u64::from(v.fog) << 56,
        0,
        0,
    ]);
    let mut b: Vec<u8> = r.iter().flat_map(|x| x.to_le_bytes()).collect();
    b.extend_from_slice(&[0u8; 8]);
    b
}

impl Recorder {
    /// Starts a dump at `path` from the GS as it is now.
    pub fn start(path: &std::path::Path, gs: &Gs, frames: u32) -> std::io::Result<Recorder> {
        let mut out = BufWriter::with_capacity(1 << 20, File::create(path)?);
        let serial = b"SLES-52950";
        // Version, 45 general registers, transfer x/y, memory, 4 GIF path
        // states (tag + register index), Q.
        let state_len = 4 + 45 * 8 + 8 + VRAM_SIZE + 4 * 20 + 4;
        let mut header = Vec::new();
        for v in [9u32, state_len as u32, 20, serial.len() as u32, 0] {
            header.extend_from_slice(&v.to_le_bytes());
        }
        header.extend_from_slice(serial);
        out.write_all(&0xffff_ffffu32.to_le_bytes())?;
        out.write_all(&(header.len() as u32).to_le_bytes())?;
        out.write_all(&header)?;
        out.write_all(&9u32.to_le_bytes())?;
        out.write_all(&general_regs(gs))?;
        out.write_all(&gs.mem_bytes_now())?;
        out.write_all(&[0u8; 4 * 20])?;
        out.write_all(&1.0f32.to_le_bytes())?;
        out.write_all(&priv_block(&gs.priv_regs))?;
        Ok(Recorder {
            out,
            frames_left: frames,
        })
    }

    pub fn transfer(&mut self, path: usize, data: &[u8]) {
        let mut ok = self.out.write_all(&[0, (path % 4).max(1) as u8]).is_ok();
        ok &= self
            .out
            .write_all(&(data.len() as u32).to_le_bytes())
            .is_ok();
        ok &= self.out.write_all(data).is_ok();
        if !ok {
            self.frames_left = 0;
        }
    }

    /// Records the registers and a VSync; false once the dump is complete.
    pub fn vsync(&mut self, regs: &PrivRegs, field: u8) -> bool {
        let _ = self.out.write_all(&[3]);
        let _ = self.out.write_all(&priv_block(regs));
        let _ = self.out.write_all(&[1, field]);
        self.frames_left = self.frames_left.saturating_sub(1);
        if self.frames_left == 0 {
            let _ = self.out.flush();
            return false;
        }
        true
    }
}
