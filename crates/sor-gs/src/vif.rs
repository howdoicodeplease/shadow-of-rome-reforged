//! VIF1 packet walking: pulls out the GIF data VIF1 forwards on PATH2
//! (`DIRECT`/`DIRECTHL`) and reports the VU1 work it would start.
//!
//! VU1 microprograms are not run here. Their maths is documented in
//! `docs/vu1` and will be reimplemented natively (CPU or GPU) as a separate
//! stage that turns [`VifEvent::Unpack`] data plus [`VifEvent::Mscal`]
//! kicks into GIF packets.

/// What one VIF1 packet asked for, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VifEvent {
    /// GIF data for PATH2.
    Direct(Vec<u8>),
    /// Data unpacked into VU1 memory (`vn`/`vl` format, destination
    /// address in quadwords, `usn`, the raw packed bytes).
    Unpack {
        addr: u32,
        vn: u8,
        vl: u8,
        usn: bool,
        flg: bool,
        num: u32,
        data: Vec<u8>,
    },
    /// A VU1 program start (`MSCAL`/`MSCALF` address, or `MSCNT` = None).
    Mscal(Option<u32>),
    /// A microprogram upload (`MPG`): load address in 64-bit words.
    Mpg {
        addr: u32,
        code: Vec<u8>,
    },
    /// Register writes that affect unpacking.
    Base(u32),
    Offset(u32),
    Itop(u32),
    StCycl {
        cl: u8,
        wl: u8,
    },
    StRow([u32; 4]),
    StCol([u32; 4]),
    StMask(u32),
    StMod(u8),
    Flush,
}

/// Walks a VIF1 packet (DMA payload with `TTE` off: the data the VIF saw).
pub fn parse(data: &[u8]) -> Vec<VifEvent> {
    let mut out = Vec::new();
    let w = |i: usize| -> u32 {
        data.get(i..i + 4)
            .map(|s| u32::from_le_bytes(s.try_into().unwrap_or([0; 4])))
            .unwrap_or(0)
    };
    let mut i = 0usize;
    let mut cl = 1u32;
    let mut wl = 1u32;
    while i + 4 <= data.len() {
        let code = w(i);
        i += 4;
        let cmd = (code >> 24) & 0x7f;
        let num = (code >> 16) & 0xff;
        let imm = code & 0xffff;
        match cmd {
            0x00 => {}
            0x01 => {
                cl = imm & 0xff;
                wl = (imm >> 8) & 0xff;
                out.push(VifEvent::StCycl {
                    cl: cl as u8,
                    wl: wl as u8,
                });
            }
            0x02 => out.push(VifEvent::Offset(imm & 0x3ff)),
            0x03 => out.push(VifEvent::Base(imm & 0x3ff)),
            0x04 => out.push(VifEvent::Itop(imm & 0x3ff)),
            0x05 => out.push(VifEvent::StMod((imm & 3) as u8)),
            0x06 | 0x07 => {}
            0x10 | 0x11 | 0x13 => out.push(VifEvent::Flush),
            0x14 | 0x15 => out.push(VifEvent::Mscal(Some(imm * 8))),
            0x17 => out.push(VifEvent::Mscal(None)),
            0x20 => {
                out.push(VifEvent::StMask(w(i)));
                i += 4;
            }
            0x30 | 0x31 => {
                let v = [w(i), w(i + 4), w(i + 8), w(i + 12)];
                i += 16;
                out.push(if cmd == 0x30 {
                    VifEvent::StRow(v)
                } else {
                    VifEvent::StCol(v)
                });
            }
            0x4a => {
                let n = if num == 0 { 256 } else { num } as usize * 8;
                let code_bytes = data.get(i..(i + n).min(data.len())).unwrap_or(&[]).to_vec();
                i += n;
                out.push(VifEvent::Mpg {
                    addr: imm,
                    code: code_bytes,
                });
            }
            0x50 | 0x51 => {
                // DIRECT/DIRECTHL: imm quadwords (0 = 65536), 128-bit aligned.
                i = (i + 15) & !15;
                let n = if imm == 0 { 65536 } else { imm } as usize * 16;
                let d = data.get(i..(i + n).min(data.len())).unwrap_or(&[]).to_vec();
                i += n;
                out.push(VifEvent::Direct(d));
            }
            c if c & 0x60 == 0x60 => {
                let vn = ((c >> 2) & 3) as u8;
                let vl = (c & 3) as u8;
                let n = if num == 0 { 256 } else { num };
                // Elements actually read from the stream (skipping writes in
                // fill mode).
                let elems = if cl >= wl {
                    n
                } else {
                    n - (n / wl) * (wl - cl) - (n % wl).saturating_sub(cl)
                };
                let bits_per = (32u32 >> vl) * (vn as u32 + 1);
                let bytes = ((elems * bits_per).div_ceil(32) * 4) as usize;
                let d = data
                    .get(i..(i + bytes).min(data.len()))
                    .unwrap_or(&[])
                    .to_vec();
                i += bytes;
                out.push(VifEvent::Unpack {
                    addr: imm & 0x3ff,
                    vn,
                    vl,
                    usn: imm & 0x4000 != 0,
                    flg: imm & 0x8000 != 0,
                    num: n,
                    data: d,
                });
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_is_extracted() {
        let mut d = Vec::new();
        d.extend_from_slice(&0u32.to_le_bytes()); // NOP
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&((0x50u32 << 24) | 1).to_le_bytes());
        d.extend_from_slice(&[7u8; 16]);
        let ev = parse(&d);
        assert_eq!(ev, vec![VifEvent::Direct(vec![7u8; 16])]);
    }
}
