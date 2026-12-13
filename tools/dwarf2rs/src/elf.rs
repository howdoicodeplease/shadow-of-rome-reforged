//! Just enough ELF32 little-endian parsing to find a section by name.

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Returns the contents of the section called `name`.
pub fn section<'a>(elf: &'a [u8], name: &str) -> Result<&'a [u8], String> {
    if elf.get(..4) != Some(b"\x7fELF") {
        return Err("not an ELF file".into());
    }
    if elf.get(4) != Some(&1) || elf.get(5) != Some(&1) {
        return Err("only 32-bit little-endian ELF files are supported".into());
    }
    let truncated = || "truncated ELF header".to_string();
    let shoff = u32_at(elf, 0x20).ok_or_else(truncated)? as usize;
    let shentsize = u16_at(elf, 0x2e).ok_or_else(truncated)? as usize;
    let shnum = u16_at(elf, 0x30).ok_or_else(truncated)? as usize;
    let shstrndx = u16_at(elf, 0x32).ok_or_else(truncated)? as usize;
    if shentsize < 40 {
        return Err("bad section header size".into());
    }
    let header = |index: usize| -> Result<(u32, usize, usize), String> {
        let base = shoff + index * shentsize;
        let field = |at| u32_at(elf, base + at).ok_or("truncated section header table".to_string());
        Ok((field(0)?, field(0x10)? as usize, field(0x14)? as usize))
    };
    if shstrndx >= shnum {
        return Err("bad section name table index".into());
    }
    let (_, str_off, str_size) = header(shstrndx)?;
    let strtab = str_off
        .checked_add(str_size)
        .and_then(|end| elf.get(str_off..end))
        .ok_or("section name table is out of range")?;
    for index in 0..shnum {
        let (name_off, off, size) = header(index)?;
        let Some(rest) = strtab.get(name_off as usize..) else {
            continue;
        };
        let end = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
        if &rest[..end] == name.as_bytes() {
            return off
                .checked_add(size)
                .and_then(|end| elf.get(off..end))
                .ok_or_else(|| format!("section {name} is out of range"));
        }
    }
    Err(format!("section {name} not found"))
}

#[cfg(test)]
mod tests {
    use super::section;

    /// Builds a minimal ELF with a null section, `.shstrtab` and `.debug`.
    fn tiny_elf() -> Vec<u8> {
        let mut elf = vec![0u8; 0x34];
        elf[..6].copy_from_slice(b"\x7fELF\x01\x01");
        let strtab = b"\0.shstrtab\0.debug\0";
        let str_off = elf.len();
        elf.extend_from_slice(strtab);
        let dbg_off = elf.len();
        elf.extend_from_slice(b"DEBUGDATA");
        let shoff = elf.len();
        let mut shdr = |name: u32, off: usize, size: usize| {
            let mut h = [0u8; 40];
            h[0..4].copy_from_slice(&name.to_le_bytes());
            h[0x10..0x14].copy_from_slice(&(off as u32).to_le_bytes());
            h[0x14..0x18].copy_from_slice(&(size as u32).to_le_bytes());
            elf.extend_from_slice(&h);
        };
        shdr(0, 0, 0);
        shdr(1, str_off, strtab.len());
        shdr(11, dbg_off, 9);
        elf[0x20..0x24].copy_from_slice(&(shoff as u32).to_le_bytes());
        elf[0x2e..0x30].copy_from_slice(&40u16.to_le_bytes());
        elf[0x30..0x32].copy_from_slice(&3u16.to_le_bytes());
        elf[0x32..0x34].copy_from_slice(&1u16.to_le_bytes());
        elf
    }

    #[test]
    fn finds_section_by_name() {
        let elf = tiny_elf();
        assert_eq!(section(&elf, ".debug"), Ok(&b"DEBUGDATA"[..]));
        assert!(section(&elf, ".line").unwrap_err().contains("not found"));
    }

    #[test]
    fn rejects_non_elf_and_truncation() {
        assert!(section(b"MZ\0\0", ".debug").is_err());
        let elf = tiny_elf();
        assert!(section(&elf[..elf.len() - 30], ".debug").is_err());
    }
}
