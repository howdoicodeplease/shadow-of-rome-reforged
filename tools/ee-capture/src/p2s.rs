//! Reading PCSX2 save states (`.p2s`).
//!
//! A save state is a zip archive. Its entries are stored, deflated or
//! Zstandard-compressed (PCSX2's "Savestate compression" setting; zstd is
//! the default). Only the entries the capture needs are read: main RAM
//! (`eeMemory.bin`, 32 MB) and the scratchpad (`Scratchpad.bin`, 16 KB).
//! The CPU registers are not taken from the state: the capture hook saves
//! them itself, in a mailbox in RAM, before the state is taken.

use std::io::Read;

/// EE main RAM entry.
pub const EE_MEMORY: &str = "eeMemory.bin";
/// Scratchpad entry.
pub const SCRATCHPAD: &str = "Scratchpad.bin";

/// One entry of the archive's central directory.
#[derive(Debug, Clone)]
pub struct ZipEntry {
    pub name: String,
    pub method: u16,
    pub compressed: u64,
    pub size: u64,
    local_header: u64,
}

/// An opened save state.
pub struct SaveState {
    bytes: Vec<u8>,
    pub entries: Vec<ZipEntry>,
}

fn u16_at(b: &[u8], at: usize) -> Result<u16, String> {
    b.get(at..at + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .ok_or_else(|| format!("zip truncated at byte {at}"))
}

fn u32_at(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| format!("zip truncated at byte {at}"))
}

impl SaveState {
    pub fn open(path: &std::path::Path) -> Result<SaveState, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        SaveState::from_bytes(bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<SaveState, String> {
        // End of central directory: the last "PK\x05\x06" within the
        // final 64 KB + 22 bytes.
        let lo = bytes.len().saturating_sub(65_557);
        let eocd = (lo..bytes.len().saturating_sub(21))
            .rev()
            .find(|&i| bytes[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
            .ok_or("not a zip archive (no end of central directory)")?;
        let count = u16_at(&bytes, eocd + 10)? as usize;
        let mut at = u32_at(&bytes, eocd + 16)? as usize;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            if u32_at(&bytes, at)? != 0x0201_4b50 {
                return Err(format!("bad central directory entry at {at}"));
            }
            let method = u16_at(&bytes, at + 10)?;
            let compressed = u64::from(u32_at(&bytes, at + 20)?);
            let size = u64::from(u32_at(&bytes, at + 24)?);
            let n = u16_at(&bytes, at + 28)? as usize;
            let x = u16_at(&bytes, at + 30)? as usize;
            let c = u16_at(&bytes, at + 32)? as usize;
            let local_header = u64::from(u32_at(&bytes, at + 42)?);
            let name = bytes
                .get(at + 46..at + 46 + n)
                .ok_or("zip name truncated")?;
            entries.push(ZipEntry {
                name: String::from_utf8_lossy(name).into_owned(),
                method,
                compressed,
                size,
                local_header,
            });
            at += 46 + n + x + c;
        }
        Ok(SaveState { bytes, entries })
    }

    /// The uncompressed bytes of an entry.
    pub fn entry(&self, name: &str) -> Result<Vec<u8>, String> {
        let e = self
            .entries
            .iter()
            .find(|e| e.name == name)
            .ok_or_else(|| format!("no {name} in the save state"))?;
        let h = e.local_header as usize;
        if u32_at(&self.bytes, h)? != 0x0403_4b50 {
            return Err(format!("{name}: bad local header"));
        }
        let start =
            h + 30 + u16_at(&self.bytes, h + 26)? as usize + u16_at(&self.bytes, h + 28)? as usize;
        let raw = self
            .bytes
            .get(start..start + e.compressed as usize)
            .ok_or_else(|| format!("{name}: data truncated"))?;
        let out = match e.method {
            0 => raw.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec(raw)
                .map_err(|err| format!("{name}: deflate: {err:?}"))?,
            93 => {
                let mut dec = ruzstd::decoding::StreamingDecoder::new(std::io::Cursor::new(raw))
                    .map_err(|err| format!("{name}: zstd: {err:?}"))?;
                let mut out = Vec::with_capacity(e.size as usize);
                dec.read_to_end(&mut out)
                    .map_err(|err| format!("{name}: zstd: {err}"))?;
                out
            }
            m => return Err(format!("{name}: unsupported zip method {m}")),
        };
        if out.len() as u64 != e.size {
            return Err(format!("{name}: {} bytes, expected {}", out.len(), e.size));
        }
        Ok(out)
    }

    /// Main RAM (32 MB) and the scratchpad (16 KB, or empty if absent).
    pub fn ee_ram(&self) -> Result<(Vec<u8>, Vec<u8>), String> {
        let ram = self.entry(EE_MEMORY)?;
        if ram.len() != 32 << 20 {
            return Err(format!("{EE_MEMORY} is {} bytes, not 32 MB", ram.len()));
        }
        let spr = self.entry(SCRATCHPAD).unwrap_or_default();
        Ok((ram, spr))
    }
}

/// A minimal stored-or-deflated zip writer, for tests.
pub fn write_zip(files: &[(&str, &[u8], u16)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data, method) in files {
        let body = match method {
            8 => miniz_oxide::deflate::compress_to_vec(data, 6),
            _ => data.to_vec(),
        };
        let off = out.len() as u32;
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&[20, 0, 0, 0]);
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&[0; 8]); // time, date, crc
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&body);
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&[0; 8]);
        central.extend_from_slice(&(body.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&[0; 12]);
        central.extend_from_slice(&off.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let cd = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_stored_and_deflated_entries() {
        let ram: Vec<u8> = (0..1 << 16).map(|i| (i * 7 % 251) as u8).collect();
        let z = write_zip(&[("a.bin", b"hello", 0), (EE_MEMORY, &ram, 8)]);
        let s = SaveState::from_bytes(z).unwrap();
        assert_eq!(s.entry("a.bin").unwrap(), b"hello");
        assert_eq!(s.entry(EE_MEMORY).unwrap(), ram);
        assert!(s.entry("missing").is_err());
        assert!(s.ee_ram().is_err(), "64 KB is not a whole EE RAM");
    }

    #[test]
    fn rejects_non_zip() {
        assert!(SaveState::from_bytes(vec![0; 100]).is_err());
    }
}
