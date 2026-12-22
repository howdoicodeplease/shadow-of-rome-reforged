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

/// The register writes and image transfers in a whole GIF stream (A+D
/// writes other than vertices, and IMAGE data), as a new stream without
/// primitives: what an item that carries its own draw state still leaves
/// behind (GS memory, and registers later packets take as they find them,
/// such as `TEXA` from the screen effects for the HUD's 16-bit palettes).
/// `None` when the stream does not end on a tag boundary (the caller
/// feeds it whole). An empty result: nothing left.
pub fn transfers_only(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut ad: Vec<[u8; 16]> = Vec::new();
    let flush = |ad: &mut Vec<[u8; 16]>, out: &mut Vec<u8>| {
        if ad.is_empty() {
            return;
        }
        // PACKED, one A+D descriptor, NLOOP = writes.
        let lo: u64 = ad.len() as u64 | (1u64 << 60);
        let hi: u64 = 0xe;
        out.extend_from_slice(&lo.to_le_bytes());
        out.extend_from_slice(&hi.to_le_bytes());
        for q in ad.drain(..) {
            out.extend_from_slice(&q);
        }
    };
    let mut at = 0usize;
    while at + 16 <= data.len() {
        let tag = GifTag::parse(&data[at..at + 16]);
        at += 16;
        match tag.flg {
            Flg::Packed => {
                let n = (tag.nloop * tag.nreg.max(1)) as usize;
                if at + n * 16 > data.len() {
                    return None;
                }
                for k in 0..n {
                    let q = &data[at + k * 16..at + k * 16 + 16];
                    if tag.reg(k as u32 % tag.nreg.max(1)) == 0xe && !matches!(q[8], 0x04 | 0x05 | 0x0c | 0x0d) {
                        ad.push(q.try_into().unwrap_or([0; 16]));
                    }
                }
                at += n * 16;
            }
            Flg::Reglist => {
                let words = (tag.nloop * tag.nreg.max(1)) as usize;
                let n = words.div_ceil(2);
                if at + n * 16 > data.len() {
                    return None;
                }
                at += n * 16;
            }
            Flg::Image => {
                let n = tag.nloop as usize;
                if at + n * 16 > data.len() {
                    return None;
                }
                flush(&mut ad, &mut out);
                // The tag again without PRE/EOP, then the data.
                let lo: u64 = (n as u64) | (2u64 << 58);
                out.extend_from_slice(&lo.to_le_bytes());
                out.extend_from_slice(&0u64.to_le_bytes());
                out.extend_from_slice(&data[at..at + n * 16]);
                at += n * 16;
            }
        }
    }
    if at != data.len() {
        return None;
    }
    flush(&mut ad, &mut out);
    Some(out)
}

/// Where a path's stream is between chunks, without a GS: how much of the
/// current packet is still to come. A texture upload's header and pixels
/// arrive as separate chunks, and [`transfers_only`] must never see the
/// pixels: some of them parse as tags, and what it then makes of them
/// leaves the GS reading the packets after them as pixels, and pixels as
/// register writes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamPos {
    /// Quadwords left of the packet the stream is inside of.
    left: u64,
}

impl StreamPos {
    /// Moves over a chunk; true when it starts inside a packet that an
    /// earlier chunk opened.
    pub fn advance(&mut self, data: &[u8]) -> bool {
        let inside = self.left > 0;
        let n = (data.len() / 16) as u64;
        let mut at = 0u64;
        while at < n {
            if self.left == 0 {
                let i = at as usize * 16;
                let tag = GifTag::parse(&data[i..i + 16]);
                let words = u64::from(tag.nloop) * u64::from(tag.nreg);
                self.left = match tag.flg {
                    Flg::Packed => words,
                    Flg::Reglist => words.div_ceil(2),
                    Flg::Image => u64::from(tag.nloop),
                };
                at += 1;
            }
            let k = self.left.min(n - at);
            self.left -= k;
            at += k;
        }
        inside
    }
}

#[cfg(test)]
mod transfers_tests {
    /// Zero pixels parse as empty tags: filtered on their own they vanish.
    #[test]
    fn pixels_in_a_chunk_of_their_own_are_known_as_such() {
        let head = [q(1 | 1 << 60, 0xe), q(0, 0x53), q(4 | 2 << 58, 0)].concat();
        let pixels = [q(0, 0), q(0, 0), q(0, 0), q(0, 0)].concat();
        assert_eq!(transfers_only(&head), None);
        assert_eq!(transfers_only(&pixels), Some(Vec::new()));
        let mut p = super::StreamPos::default();
        assert!(!p.advance(&head));
        assert!(p.advance(&pixels[..16]));
        assert!(p.advance(&pixels[16..]));
        assert!(!p.advance(&head));
    }

    use super::transfers_only;

    fn q(lo: u64, hi: u64) -> Vec<u8> {
        let mut v = lo.to_le_bytes().to_vec();
        v.extend_from_slice(&hi.to_le_bytes());
        v
    }

    #[test]
    fn keeps_only_transfers() {
        let mut d = Vec::new();
        // A+D: XYZ2, BITBLTBUF, TRXDIR, then IMAGE 2 qwords.
        d.extend(q(3 | 1 << 60, 0xe));
        d.extend(q(6, 0x05));
        d.extend(q(0x1234, 0x50));
        d.extend(q(0, 0x53));
        d.extend(q(2 | 2 << 58, 0));
        d.extend(q(1, 2));
        d.extend(q(3, 4));
        let o = transfers_only(&d).unwrap();
        let mut want = Vec::new();
        want.extend(q(2 | 1 << 60, 0xe));
        want.extend(q(0x1234, 0x50));
        want.extend(q(0, 0x53));
        want.extend(q(2 | 2 << 58, 0));
        want.extend(q(1, 2));
        want.extend(q(3, 4));
        assert_eq!(o, want);
        assert_eq!(transfers_only(&d[..d.len() - 16]), None);
        assert_eq!(transfers_only(&q(1 | 1 << 60, 0xe).into_iter().chain(q(6, 0x0d)).collect::<Vec<_>>()), Some(Vec::new()));
        // Packed vertex data (RGBAQ, XYZ2) is dropped.
        assert_eq!(transfers_only(&q(1 | 2 << 60, 0x51).into_iter().chain(q(1, 1)).chain(q(2, 2)).collect::<Vec<_>>()), Some(Vec::new()));
    }
}
