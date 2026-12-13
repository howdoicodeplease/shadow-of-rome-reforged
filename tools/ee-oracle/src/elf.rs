//! Minimal ELF32 little-endian loader for the retail executable.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub vaddr: u32,
    pub file_bytes: Vec<u8>,
    pub mem_size: u32,
}

#[derive(Debug, Clone)]
pub struct Elf {
    pub entry: u32,
    pub segments: Vec<Segment>,
    /// `$gp` value from `.reginfo`, needed for gp-relative data access.
    pub gp: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElfError(pub String);

impl fmt::Display for ElfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ELF: {}", self.0)
    }
}

impl std::error::Error for ElfError {}

fn u16_at(d: &[u8], o: usize) -> Result<u16, ElfError> {
    d.get(o..o + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or_else(|| ElfError(format!("truncated at {o:#x}")))
}

fn u32_at(d: &[u8], o: usize) -> Result<u32, ElfError> {
    d.get(o..o + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| ElfError(format!("truncated at {o:#x}")))
}

impl Elf {
    pub fn parse(d: &[u8]) -> Result<Elf, ElfError> {
        if d.get(0..4) != Some(b"\x7fELF") {
            return Err(ElfError("not an ELF file".into()));
        }
        if d[4] != 1 || d[5] != 1 {
            return Err(ElfError("expected 32-bit little-endian".into()));
        }
        let entry = u32_at(d, 0x18)?;
        let phoff = u32_at(d, 0x1c)? as usize;
        let shoff = u32_at(d, 0x20)? as usize;
        let phentsize = u16_at(d, 0x2a)? as usize;
        let phnum = u16_at(d, 0x2c)? as usize;
        let shentsize = u16_at(d, 0x2e)? as usize;
        let shnum = u16_at(d, 0x30)? as usize;

        let mut segments = Vec::new();
        for i in 0..phnum {
            let p = phoff + i * phentsize;
            if u32_at(d, p)? != 1 {
                continue; // PT_LOAD only
            }
            let offset = u32_at(d, p + 4)? as usize;
            let vaddr = u32_at(d, p + 8)?;
            let filesz = u32_at(d, p + 16)? as usize;
            let mem_size = u32_at(d, p + 20)?;
            if mem_size == 0 {
                continue;
            }
            let file_bytes = d
                .get(offset..offset + filesz)
                .ok_or_else(|| ElfError(format!("segment at {vaddr:#x} runs past end of file")))?
                .to_vec();
            segments.push(Segment {
                vaddr,
                file_bytes,
                mem_size,
            });
        }

        // .reginfo (SHT_MIPS_REGINFO = 0x70000006): gp value at offset 20.
        let mut gp = None;
        for i in 0..shnum {
            let s = shoff + i * shentsize;
            if u32_at(d, s + 4)? == 0x7000_0006 {
                let off = u32_at(d, s + 16)? as usize;
                gp = Some(u32_at(d, off + 20)?);
            }
        }
        Ok(Elf {
            entry,
            segments,
            gp,
        })
    }
}
