//! The game's containers: `LINK` packs (most `IMAGE0` files), `CPK0`
//! compressed parts (an LZSS, `_CPK_fast_decompress_data` 0x29fcc0) and the
//! file-name table in the game's executable.

/// One part of a `LINK` pack. `kind`, `group`, `id`, `sub` are the four
/// bytes the game keys resources by (`kind` 0x80 = model texture, 0x84 =
/// model, 0x17 = level texture, 0x18 = level model, ...).
#[derive(Debug, Clone)]
pub struct Part {
    pub kind: u8,
    pub group: u8,
    pub id: u8,
    pub sub: u8,
    pub custom: u32,
    pub data: Vec<u8>,
}

/// The parts of a `LINK` pack, decompressed. `None` if `b` is not one.
pub fn link(b: &[u8]) -> Option<Vec<Part>> {
    if b.len() < 8 || &b[..4] != b"LINK" {
        return None;
    }
    let n = b[4] as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let r = b.get(8 + i * 16..24 + i * 16)?;
        let ofs = u32::from_le_bytes(r[4..8].try_into().ok()?) as usize;
        let size = u32::from_le_bytes(r[8..12].try_into().ok()?) as usize;
        let custom = u32::from_le_bytes(r[12..16].try_into().ok()?);
        // A few packs carry junk entries past their real data (old_init):
        // skip what does not fit instead of giving up on the pack.
        let Some(raw) = ofs.checked_add(size).and_then(|e| b.get(ofs..e)) else {
            continue;
        };
        out.push(Part {
            kind: r[0],
            group: r[1],
            id: r[2],
            sub: r[3],
            custom,
            data: unpack(raw),
        });
    }
    Some(out)
}

/// A `CPK0` block decompressed; anything else returned as it is.
pub fn unpack(b: &[u8]) -> Vec<u8> {
    if b.len() >= 16 && &b[..4] == b"CPK0" {
        let total = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
        let orig = u32::from_le_bytes(b[8..12].try_into().unwrap()) as usize;
        return lzss(&b[16..total.clamp(16, b.len())], orig);
    }
    b.to_vec()
}

/// The game's LZSS: 4 KB window of zeros starting at 0xfee, flag bytes
/// LSB first (1 = literal), matches 12-bit position + 4-bit length + 3.
pub fn lzss(src: &[u8], out_size: usize) -> Vec<u8> {
    let mut win = [0u8; 4096];
    let mut r = 0xfeeusize;
    let mut flags = 0u32;
    let mut i = 0;
    let mut out = Vec::with_capacity(out_size);
    while out.len() < out_size && i < src.len() {
        flags >>= 1;
        if flags & 0x100 == 0 {
            flags = u32::from(src[i]) | 0xff00;
            i += 1;
            if i >= src.len() {
                break;
            }
        }
        if flags & 1 != 0 {
            let c = src[i];
            i += 1;
            out.push(c);
            win[r] = c;
            r = (r + 1) & 0xfff;
        } else {
            if i + 1 >= src.len() {
                break;
            }
            let pos = usize::from(src[i]) | (usize::from(src[i + 1] & 0xf0) << 4);
            let len = usize::from(src[i + 1] & 15) + 3;
            i += 2;
            for k in 0..len {
                let c = win[(pos + k) & 0xfff];
                out.push(c);
                win[r] = c;
                r = (r + 1) & 0xfff;
            }
        }
    }
    out.truncate(out_size);
    out
}

/// The original path of every `IMAGE0` file (`\Area\stage01\area016.ldt`),
/// from the table at 0x4283e0 in the game's executable (`SLES_529.50`).
pub fn file_names(elf: &[u8]) -> Vec<String> {
    const TABLE: u32 = 0x4283e0;
    const COUNT: u32 = 622;
    let rd32 = |o: usize| elf.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let mut segs = Vec::new();
    if elf.len() > 0x34 && &elf[..4] == b"\x7fELF" {
        let phoff = rd32(0x1c).unwrap_or(0) as usize;
        let n = u16::from_le_bytes([elf[0x2c], elf[0x2d]]) as usize;
        for i in 0..n {
            let e = phoff + i * 32;
            if let (Some(off), Some(va), Some(fs)) = (rd32(e + 4), rd32(e + 8), rd32(e + 16)) {
                segs.push((va, off, fs));
            }
        }
    }
    let at = |va: u32| -> Option<usize> {
        segs.iter()
            .find(|&&(s, _, f)| va >= s && va < s + f)
            .map(|&(s, o, _)| (o + va - s) as usize)
    };
    let mut out = Vec::new();
    for i in 0..COUNT {
        let name = at(TABLE + i * 4)
            .and_then(rd32)
            .and_then(at)
            .and_then(|o| {
                let end = elf[o..].iter().position(|&c| c == 0)? + o;
                let s = std::str::from_utf8(&elf[o..end]).ok()?;
                (s.starts_with('\\') && s.len() < 64).then(|| s.to_string())
            })
            .unwrap_or_default();
        out.push(name);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lzss_literals_and_matches() {
        // flags 0b10 -> literal 'a', then a 3-byte match from window 0xfee.
        let src = [0b0000_0001 | 0b0000_0000, b'a', 0xee, 0xf0];
        let out = lzss(&src, 4);
        assert_eq!(out, b"aaaa"[..4].to_vec());
    }

    #[test]
    fn link_roundtrip() {
        let mut b = b"LINK\x01\x01\0\0".to_vec();
        b.extend_from_slice(&[0x80, 4, 0x32, 0, 0x20, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0]);
        b.extend_from_slice(&[0; 8]);
        b.extend_from_slice(b"xyz");
        let p = link(&b).unwrap();
        assert_eq!((p[0].kind, p[0].group, p[0].id), (0x80, 4, 0x32));
        assert_eq!(p[0].data, b"xyz");
    }
}
