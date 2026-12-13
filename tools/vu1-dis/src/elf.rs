//! Minimal ELF32 little-endian reader: maps virtual addresses to file bytes.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElfError(pub String);

impl fmt::Display for ElfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ELF: {}", self.0)
    }
}

impl std::error::Error for ElfError {}

#[derive(Debug, Clone)]
struct Segment {
    vaddr: u32,
    bytes: Vec<u8>,
}

/// The loadable image of an ELF file (file-backed bytes of every PT_LOAD).
#[derive(Debug, Clone)]
pub struct Image {
    segments: Vec<Segment>,
}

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

impl Image {
    pub fn parse(d: &[u8]) -> Result<Image, ElfError> {
        if d.get(0..4) != Some(b"\x7fELF") {
            return Err(ElfError("not an ELF file".into()));
        }
        if d.get(4) != Some(&1) || d.get(5) != Some(&1) {
            return Err(ElfError("expected 32-bit little-endian".into()));
        }
        let phoff = u32_at(d, 0x1c)? as usize;
        let phentsize = u16_at(d, 0x2a)? as usize;
        let phnum = u16_at(d, 0x2c)? as usize;
        let mut segments = Vec::new();
        for i in 0..phnum {
            let p = phoff + i * phentsize;
            if u32_at(d, p)? != 1 {
                continue;
            }
            let offset = u32_at(d, p + 4)? as usize;
            let vaddr = u32_at(d, p + 8)?;
            let filesz = u32_at(d, p + 16)? as usize;
            let bytes = d
                .get(offset..offset + filesz)
                .ok_or_else(|| ElfError(format!("segment {vaddr:#x} runs past end of file")))?
                .to_vec();
            segments.push(Segment { vaddr, bytes });
        }
        Ok(Image { segments })
    }

    /// Builds an image from one raw segment (used by tests).
    pub fn from_raw(vaddr: u32, bytes: Vec<u8>) -> Image {
        Image {
            segments: vec![Segment { vaddr, bytes }],
        }
    }

    pub fn bytes(&self, va: u32, len: usize) -> Option<&[u8]> {
        self.segments.iter().find_map(|s| {
            let off = va.checked_sub(s.vaddr)? as usize;
            s.bytes.get(off..off.checked_add(len)?)
        })
    }

    pub fn u32(&self, va: u32) -> Option<u32> {
        self.bytes(va, 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn u64(&self, va: u32) -> Option<u64> {
        Some(u64::from(self.u32(va)?) | (u64::from(self.u32(va + 4)?) << 32))
    }
}
