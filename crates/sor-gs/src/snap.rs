//! GS state for snapshot saves: registers, local memory, the CLUT buffer
//! and what the frame-buffer tracking knows, at a VSync.
//!
//! The registers are written in PCSX2's freeze order (shared with
//! [`crate::record`]) and read back through [`Gs::write_reg`], so loading
//! decodes them the same way the game's own writes do. A transfer or GIF
//! packet left open at the VSync is not kept (the game never leaves one
//! open across a frame).

use crate::gs::Gs;
use crate::mem::{PAGES, SIZE};
use crate::regs::{self, PrivRegs};

const MAGIC: &[u8; 4] = b"GSS1";
/// 45 general registers and the transfer position (see `general_regs`).
const REGS_BYTES: usize = 45 * 8 + 8;

fn put(b: &mut Vec<u8>, v: u64) {
    b.extend_from_slice(&v.to_le_bytes());
}

struct Rd<'a>(&'a [u8], usize);

impl Rd<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let s = self.0.get(self.1..self.1 + n).ok_or("GS state truncated")?;
        self.1 += n;
        Ok(s)
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().map_err(|_| "GS state")?))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().map_err(|_| "GS state")?))
    }
}

impl Gs {
    /// The GS as it is now, for [`Gs::load_state`].
    pub fn save_state(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(SIZE + 4096);
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&crate::record::general_regs(self));
        b.extend_from_slice(&self.mem_bytes_now());
        let p = &self.priv_regs;
        for v in [p.pmode, p.smode1, p.smode2, p.dispfb[0], p.dispfb[1], p.display[0], p.display[1], p.bgcolor, p.csr] {
            put(&mut b, v);
        }
        put(&mut b, u64::from(self.vregs.packed_q.to_bits()));
        put(&mut b, u64::from(self.vregs.q.to_bits()));
        for &c in self.clut.iter() {
            b.extend_from_slice(&c.to_le_bytes());
        }
        b.extend_from_slice(&self.cbp0.to_le_bytes());
        b.extend_from_slice(&self.cbp1.to_le_bytes());
        for &f in &self.frame_pages {
            b.push(f as u8);
        }
        put(&mut b, self.frame_marked.0);
        put(&mut b, self.frame_marked.1);
        b.push(self.stable_fields as u8);
        b
    }

    /// A GS in the state [`Gs::save_state`] wrote.
    pub fn load_state(data: &[u8]) -> Result<Gs, String> {
        let mut r = Rd(data, 0);
        if r.take(4)? != MAGIC {
            return Err("not a GS state".into());
        }
        let regs_bytes = r.take(REGS_BYTES)?.to_vec();
        let mut gs = Gs::new();
        // Memory first, so CLUT loads triggered by TEX0 writes read it.
        gs.settle_all_textures();
        gs.mem.bytes.copy_from_slice(r.take(SIZE)?);
        gs.mem.touch_all();
        gs.store.memory_loaded(&gs.mem);
        let q = |i: usize| u64::from_le_bytes(regs_bytes[i * 8..i * 8 + 8].try_into().unwrap_or([0; 8]));
        gs.env.prim = regs::Prim(q(0) & 0x7ff);
        let general = [
            (1, regs::PRMODECONT),
            (2, regs::TEXCLUT),
            (3, regs::SCANMSK),
            (4, regs::TEXA),
            (5, regs::FOGCOL),
            (6, regs::DIMX),
            (7, regs::DTHE),
            (8, regs::COLCLAMP),
            (9, regs::PABE),
            (10, regs::BITBLTBUF),
            (12, regs::TRXPOS),
            (13, regs::TRXREG),
        ];
        for (i, reg) in general {
            gs.write_reg(reg, q(i));
        }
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
        for c in 0..2 {
            for (j, &reg) in names.iter().enumerate() {
                let v = q(15 + c * 12 + j);
                // No CLUT load on restore: the buffer is restored below.
                let v = if reg == regs::TEX0_1 { v & !(7u64 << 61) } else { v };
                gs.write_reg(reg + c as u8, v);
            }
        }
        gs.write_reg(regs::RGBAQ, q(39));
        gs.write_reg(regs::ST, q(40));
        gs.write_reg(regs::UV, q(41));
        gs.write_reg(regs::FOG, q(42));
        gs.env.trxdir = 3;
        let p = PrivRegs {
            pmode: r.u64()?,
            smode1: r.u64()?,
            smode2: r.u64()?,
            dispfb: [r.u64()?, r.u64()?],
            display: [r.u64()?, r.u64()?],
            bgcolor: r.u64()?,
            csr: r.u64()?,
        };
        gs.priv_regs = p;
        gs.vregs.packed_q = f32::from_bits(r.u64()? as u32);
        gs.vregs.q = f32::from_bits(r.u64()? as u32);
        for c in gs.clut.iter_mut() {
            *c = u16::from_le_bytes(r.take(2)?.try_into().map_err(|_| "GS state")?);
        }
        gs.clut_gen += 1;
        gs.cbp0 = r.u32()?;
        gs.cbp1 = r.u32()?;
        let pages = r.take(PAGES)?.to_vec();
        for (d, s) in gs.frame_pages.iter_mut().zip(pages) {
            *d = s != 0;
        }
        gs.frame_marked = (r.u64()?, r.u64()?);
        gs.stable_fields = r.take(1)?[0] != 0;
        gs.take_commands();
        Ok(gs)
    }
}
