//! VIF1 code parser for the microcode packets referenced by DMA `ref` tags.

use crate::elf::Image;

/// One parsed VIF code with its payload summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vif {
    Nop,
    StCycl {
        cl: u32,
        wl: u32,
    },
    Offset(u32),
    Base(u32),
    Itop(u32),
    StMod(u32),
    Mark(u32),
    Flush {
        kind: &'static str,
    },
    MsCal {
        addr: u32,
        kind: &'static str,
    },
    StMask(u32),
    StRow([u32; 4]),
    StCol([u32; 4]),
    /// Microprogram upload: `(lower, upper)` pairs loaded from `addr` (in
    /// 64-bit slots).
    Mpg {
        addr: u32,
        code: Vec<(u32, u32)>,
    },
    /// An MPG whose declared size runs past the end of the DMA packet. The
    /// VIF would take its code from whatever DMA data follows; parsing stops.
    MpgTruncated {
        addr: u32,
        declared: u32,
        available_bytes: u32,
    },
    Direct {
        qwc: u32,
    },
    Unpack(Unpack),
    Unknown(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpack {
    /// Format name, e.g. `V4-32`.
    pub format: &'static str,
    pub num: u32,
    /// Destination in VU memory (quadwords).
    pub addr: u32,
    pub usn: bool,
    /// FLG: address is relative to TOPS (double buffering).
    pub flg: bool,
    pub masked: bool,
    /// Payload as 32-bit words.
    pub data: Vec<u32>,
}

/// A parsed VIF code with the address it was read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    pub va: u32,
    pub raw: u32,
    pub vif: Vif,
}

fn unpack_format(cmd: u32) -> (&'static str, u32) {
    // (name, bits per element)
    let vn = (cmd >> 2) & 3;
    let vl = cmd & 3;
    let name = match (vn, vl) {
        (0, 0) => "S-32",
        (0, 1) => "S-16",
        (0, 2) => "S-8",
        (1, 0) => "V2-32",
        (1, 1) => "V2-16",
        (1, 2) => "V2-8",
        (2, 0) => "V3-32",
        (2, 1) => "V3-16",
        (2, 2) => "V3-8",
        (3, 0) => "V4-32",
        (3, 1) => "V4-16",
        (3, 2) => "V4-8",
        (3, 3) => "V4-5",
        _ => "invalid",
    };
    let bits = if vl == 3 { 16 } else { (32 >> vl) * (vn + 1) };
    (name, bits)
}

/// Parses VIF codes in `[va, va + qwc*16)`. `tag_vif` are the two VIF codes
/// carried in the upper half of the DMA tag itself (transferred first when
/// TTE is set).
pub fn parse(img: &Image, va: u32, qwc: u32) -> Result<Vec<Code>, String> {
    let end = va + qwc * 16;
    let mut p = va;
    let mut cl = 1u32;
    let mut wl = 1u32;
    let mut out = Vec::new();
    let word = |a: u32| {
        img.u32(a)
            .ok_or_else(|| format!("read past image at {a:#x}"))
    };
    while p < end {
        let raw = word(p)?;
        let at = p;
        p += 4;
        let cmd = (raw >> 24) & 0x7f;
        let num = (raw >> 16) & 0xff;
        let imm = raw & 0xffff;
        let vif = match cmd {
            0x00 => Vif::Nop,
            0x01 => {
                cl = imm & 0xff;
                wl = (imm >> 8) & 0xff;
                Vif::StCycl { cl, wl }
            }
            0x02 => Vif::Offset(imm & 0x3ff),
            0x03 => Vif::Base(imm & 0x3ff),
            0x04 => Vif::Itop(imm & 0x3ff),
            0x05 => Vif::StMod(imm & 3),
            0x07 => Vif::Mark(imm),
            0x10 => Vif::Flush { kind: "FLUSHE" },
            0x11 => Vif::Flush { kind: "FLUSH" },
            0x13 => Vif::Flush { kind: "FLUSHA" },
            0x14 => Vif::MsCal {
                addr: imm,
                kind: "MSCAL",
            },
            0x15 => Vif::MsCal {
                addr: imm,
                kind: "MSCALF",
            },
            0x17 => Vif::MsCal {
                addr: 0,
                kind: "MSCNT",
            },
            0x20 => {
                let m = word(p)?;
                p += 4;
                Vif::StMask(m)
            }
            0x30 | 0x31 => {
                let mut v = [0u32; 4];
                for x in &mut v {
                    *x = word(p)?;
                    p += 4;
                }
                if cmd == 0x30 {
                    Vif::StRow(v)
                } else {
                    Vif::StCol(v)
                }
            }
            0x4a => {
                let n = if num == 0 { 256 } else { num };
                if p % 8 != 0 {
                    return Err(format!("MPG data at {p:#x} is not 64-bit aligned"));
                }
                if p + n * 8 > end {
                    out.push(Code {
                        va: at,
                        raw,
                        vif: Vif::MpgTruncated {
                            addr: imm,
                            declared: n,
                            available_bytes: end - p,
                        },
                    });
                    break;
                }
                let mut code = Vec::with_capacity(n as usize);
                for _ in 0..n {
                    code.push((word(p)?, word(p + 4)?));
                    p += 8;
                }
                Vif::Mpg { addr: imm, code }
            }
            0x50 | 0x51 => {
                let q = if imm == 0 { 0x10000 } else { imm };
                p += q * 16;
                Vif::Direct { qwc: q }
            }
            0x60..=0x7f => {
                let n = if num == 0 { 256 } else { num };
                let (format, bits) = unpack_format(cmd);
                let elems = if wl <= cl {
                    n
                } else {
                    cl * (n / wl) + (n % wl).min(cl)
                };
                let words = (elems * bits).div_ceil(32);
                let mut data = Vec::with_capacity(words as usize);
                for _ in 0..words {
                    data.push(word(p)?);
                    p += 4;
                }
                Vif::Unpack(Unpack {
                    format,
                    num: n,
                    addr: imm & 0x3ff,
                    usn: imm & 0x4000 != 0,
                    flg: imm & 0x8000 != 0,
                    masked: cmd & 0x10 != 0,
                    data,
                })
            }
            _ => Vif::Unknown(raw),
        };
        out.push(Code { va: at, raw, vif });
    }
    Ok(out)
}

impl Code {
    /// One-line description (payloads are summarised, never dumped).
    pub fn summary(&self) -> String {
        match &self.vif {
            Vif::Nop => "NOP".into(),
            Vif::StCycl { cl, wl } => format!("STCYCL cl={cl} wl={wl}"),
            Vif::Offset(v) => format!("OFFSET {v:#x}"),
            Vif::Base(v) => format!("BASE {v:#x}"),
            Vif::Itop(v) => format!("ITOP {v:#x}"),
            Vif::StMod(v) => format!("STMOD {v}"),
            Vif::Mark(v) => format!("MARK {v:#x}"),
            Vif::Flush { kind } => (*kind).into(),
            Vif::MsCal { addr, kind } => format!("{kind} {addr:#x}"),
            Vif::StMask(m) => format!("STMASK {m:#010x}"),
            Vif::StRow(_) => "STROW".into(),
            Vif::StCol(_) => "STCOL".into(),
            Vif::Mpg { addr, code } => format!("MPG addr={addr:#x} num={}", code.len()),
            Vif::MpgTruncated {
                addr,
                declared,
                available_bytes,
            } => format!(
                "MPG addr={addr:#x} num={declared} TRUNCATED: packet has {available_bytes} bytes left"
            ),
            Vif::Direct { qwc } => format!("DIRECT qwc={qwc}"),
            Vif::Unpack(u) => format!(
                "UNPACK {}{}{}{} num={} -> VU1 {:#x}",
                u.format,
                if u.usn { " usn" } else { "" },
                if u.flg { " +TOPS" } else { "" },
                if u.masked { " masked" } else { "" },
                u.num,
                u.addr
            ),
            Vif::Unknown(r) => format!("?vif {r:#010x}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(words: &[u32]) -> Image {
        let bytes = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        Image::from_raw(0x1000, bytes)
    }

    #[test]
    fn mpg_and_mscal() {
        // NOP; MPG num=1 addr=0; one instruction; MSCAL 0; NOP x3 (pad)
        let i = img(&[
            0,
            0x4a01_0000,
            0x8000_033c,
            0x0000_02ff,
            0x1400_0000,
            0,
            0,
            0,
        ]);
        let codes = parse(&i, 0x1000, 2).unwrap();
        assert_eq!(codes[1].summary(), "MPG addr=0x0 num=1");
        assert_eq!(codes[2].summary(), "MSCAL 0x0");
        assert_eq!(codes.len(), 6);
    }

    #[test]
    fn truncated_mpg() {
        let i = img(&[0, 0x4a00_0000, 0x1400_0000, 0]);
        let codes = parse(&i, 0x1000, 1).unwrap();
        assert_eq!(codes.len(), 2);
        assert!(matches!(
            codes[1].vif,
            Vif::MpgTruncated {
                declared: 256,
                available_bytes: 8,
                ..
            }
        ));
    }

    #[test]
    fn unpack_sizes() {
        // STCYCL cl=1 wl=1 ; UNPACK V4-32 num=2 -> 8 words ; UNPACK V3-16 num=3 -> 5 words (18 bytes -> 20)
        let mut w = vec![0x0100_0101, 0x6c02_03f8];
        w.extend([0u32; 8]);
        w.push(0x6903_0010);
        w.extend([0u32; 5]);
        w.push(0);
        let codes = parse(&img(&w), 0x1000, (w.len() as u32) / 4).unwrap();
        match &codes[1].vif {
            Vif::Unpack(u) => {
                assert_eq!(
                    (u.format, u.num, u.addr, u.data.len()),
                    ("V4-32", 2, 0x3f8, 8)
                )
            }
            v => panic!("{v:?}"),
        }
        match &codes[2].vif {
            Vif::Unpack(u) => assert_eq!((u.format, u.data.len()), ("V3-16", 5)),
            v => panic!("{v:?}"),
        }
    }

    #[test]
    fn unpack_fill_mode() {
        // cl=1 wl=4: 8 writes read only 2 elements
        let mut w = vec![0x0100_0401, 0x6c08_0000];
        w.extend([0u32; 8]);
        w.extend([0u32; 2]);
        let codes = parse(&img(&w), 0x1000, 3).unwrap();
        match &codes[1].vif {
            Vif::Unpack(u) => assert_eq!(u.data.len(), 8),
            v => panic!("{v:?}"),
        }
    }
}
