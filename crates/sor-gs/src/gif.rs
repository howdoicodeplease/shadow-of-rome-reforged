//! GIF tag walking (GS User's Manual, ch. 3).
//!
//! A [`GifPath`] keeps the state of one path (PATH1/2/3) between chunks,
//! since a packet may be split across DMA transfers.

use crate::gs::Gs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Flg {
    #[default]
    Packed,
    Reglist,
    Image,
}

/// One GIF tag, decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GifTag {
    pub nloop: u32,
    pub eop: bool,
    pub pre: bool,
    pub prim: u64,
    pub flg: Flg,
    /// Number of register descriptors (1..=16).
    pub nreg: u32,
    pub regs: u64,
}

impl GifTag {
    pub fn parse(q: &[u8]) -> Self {
        let lo = u64::from_le_bytes(q[0..8].try_into().unwrap_or([0; 8]));
        let hi = u64::from_le_bytes(q[8..16].try_into().unwrap_or([0; 8]));
        let nreg = ((lo >> 60) & 0xf) as u32;
        GifTag {
            nloop: (lo & 0x7fff) as u32,
            eop: (lo >> 15) & 1 != 0,
            pre: (lo >> 46) & 1 != 0,
            prim: (lo >> 47) & 0x7ff,
            flg: match (lo >> 58) & 3 {
                0 => Flg::Packed,
                1 => Flg::Reglist,
                _ => Flg::Image,
            },
            nreg: if nreg == 0 { 16 } else { nreg },
            regs: hi,
        }
    }

    pub fn reg(&self, i: u32) -> u8 {
        ((self.regs >> (i * 4)) & 0xf) as u8
    }
}

/// State of one GIF path between chunks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GifPath {
    pub tag: GifTag,
    /// Loops still to run for the current tag (0 = expecting a tag).
    pub nloop: u32,
    /// Register descriptor index inside the current loop.
    pub reg: u32,
    /// REGLIST: a 64-bit half carried to the next quadword.
    half: Option<u64>,
}

impl GifPath {
    /// A path resumed in the middle of a tag (from a PCSX2 dump's frozen
    /// state).
    pub fn resume(tag: GifTag, nloop: u32, reg: u32) -> Self {
        GifPath {
            tag,
            nloop,
            reg,
            half: None,
        }
    }

    /// Processes a chunk of path data (whole quadwords).
    pub fn feed(&mut self, gs: &mut Gs, data: &[u8]) {
        let mut i = 0;
        while i + 16 <= data.len() {
            let q = &data[i..i + 16];
            i += 16;
            if self.nloop == 0 {
                self.tag = GifTag::parse(q);
                self.nloop = self.tag.nloop;
                self.reg = 0;
                self.half = None;
                if self.tag.pre && self.tag.flg == Flg::Packed {
                    gs.write_reg(crate::regs::PRIM, self.tag.prim);
                }
                gs.gif_tag_start(&self.tag);
                continue;
            }
            match self.tag.flg {
                Flg::Packed => {
                    gs.write_packed(self.tag.reg(self.reg), q);
                    self.advance_reg();
                }
                Flg::Reglist => {
                    for h in 0..2 {
                        if self.nloop == 0 {
                            break;
                        }
                        let v =
                            u64::from_le_bytes(q[h * 8..h * 8 + 8].try_into().unwrap_or([0; 8]));
                        let r = self.tag.reg(self.reg);
                        if r < 0xe {
                            gs.write_reg(r, v);
                        }
                        self.advance_reg();
                    }
                }
                Flg::Image => {
                    // The rest of this tag's image data in this chunk goes
                    // in one call (nothing else happens in between).
                    let n = (self.nloop as usize).min((data.len() - (i - 16)) / 16);
                    gs.image_data(&data[i - 16..i - 16 + n * 16]);
                    self.nloop -= n as u32;
                    i += (n - 1) * 16;
                }
            }
        }
        let _ = self.half;
    }

    fn advance_reg(&mut self) {
        self.reg += 1;
        if self.reg >= self.tag.nreg {
            self.reg = 0;
            self.nloop -= 1;
        }
    }
}
