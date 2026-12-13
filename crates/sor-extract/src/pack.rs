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

/// The game's LZSS, compressed (greedy, hash chains). [`lzss`] reads it back.
pub fn lzss_compress(src: &[u8]) -> Vec<u8> {
    const MAX_DIST: usize = 4096 - 18;
    let mut out = Vec::with_capacity(src.len() / 2 + 16);
    let mut head = vec![usize::MAX; 1 << 14];
    let mut prev = vec![usize::MAX; 4096];
    let key = |i: usize| -> usize {
        ((usize::from(src[i]) << 6) ^ (usize::from(src[i + 1]) << 3) ^ usize::from(src[i + 2])) & 0x3fff
    };
    let insert = |i: usize, head: &mut Vec<usize>, prev: &mut Vec<usize>| {
        if i + 2 < src.len() {
            let k = key(i);
            prev[i & 0xfff] = head[k];
            head[k] = i;
        }
    };
    let mut i = 0;
    while i < src.len() {
        let flag_at = out.len();
        out.push(0u8);
        for bit in 0..8 {
            if i >= src.len() {
                break;
            }
            let (mut best_len, mut best_at) = (0usize, 0usize);
            if i + 2 < src.len() {
                let mut c = head[key(i)];
                let mut tries = 0;
                while c != usize::MAX && i - c <= MAX_DIST && tries < 64 {
                    let mut l = 0;
                    while l < 18 && i + l < src.len() && src[c + l] == src[i + l] {
                        l += 1;
                    }
                    if l > best_len {
                        (best_len, best_at) = (l, c);
                        if l == 18 {
                            break;
                        }
                    }
                    let n = prev[c & 0xfff];
                    if n == usize::MAX || n >= c {
                        break;
                    }
                    c = n;
                    tries += 1;
                }
            }
            if best_len >= 3 {
                let pos = (0xfee + best_at) & 0xfff;
                out.push((pos & 0xff) as u8);
                out.push((((pos >> 4) & 0xf0) | (best_len - 3)) as u8);
                for k in 0..best_len {
                    insert(i + k, &mut head, &mut prev);
                }
                i += best_len;
            } else {
                out[flag_at] |= 1 << bit;
                out.push(src[i]);
                insert(i, &mut head, &mut prev);
                i += 1;
            }
        }
    }
    out
}

/// `data` as a `CPK0` block (what [`unpack`] reads).
pub fn cpk0(data: &[u8]) -> Vec<u8> {
    let c = lzss_compress(data);
    let mut out = Vec::with_capacity(c.len() + 16);
    out.extend_from_slice(b"CPK0");
    out.extend_from_slice(&((c.len() + 16) as u32).to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&c);
    while out.len() % 16 != 0 {
        out.push(0);
    }
    out
}

/// True if entry `index` of a `LINK` pack is stored compressed.
pub fn is_packed(b: &[u8], index: usize) -> bool {
    let e = 8 + index * 16;
    let Some(r) = b.get(e..e + 16) else { return false };
    let ofs = u32::from_le_bytes(r[4..8].try_into().unwrap()) as usize;
    b.get(ofs..ofs + 4) == Some(&b"CPK0"[..])
}

/// A `LINK` pack with entry `index`'s data replaced by `raw` (stored as it
/// is: pass it through [`cpk0`] to compress).
///
/// The game reads a pack as a stream (`classRESOURCE::resource_set`
/// 0x13b370): the header, then every entry's `size` bytes back to back
/// from the first 16-byte boundary, in table order; the stored offsets are
/// not used. So the new data is spliced in at the entry's place, padded to
/// 16 bytes, and the later entries move. `None` if the pack is not laid out
/// that way.
pub fn link_replace(b: &[u8], index: usize, raw: &[u8]) -> Option<Vec<u8>> {
    if b.len() < 8 || &b[..4] != b"LINK" || index >= b[4] as usize {
        return None;
    }
    let n = b[4] as usize;
    let entry = |i: usize| -> Option<(usize, usize)> {
        let r = b.get(8 + i * 16..24 + i * 16)?;
        Some((u32::from_le_bytes(r[4..8].try_into().ok()?) as usize, u32::from_le_bytes(r[8..12].try_into().ok()?) as usize))
    };
    // Where the stream puts each entry; it must match the table.
    let mut at = (8 + n * 16).div_ceil(16) * 16;
    for i in 0..index {
        let (ofs, size) = entry(i)?;
        if ofs != at {
            return None;
        }
        at += size;
    }
    let (ofs, size) = entry(index)?;
    if ofs != at || ofs + size > b.len() {
        return None;
    }
    let mut data = raw.to_vec();
    while data.len() % 16 != 0 {
        data.push(0);
    }
    let mut out = Vec::with_capacity(b.len() + data.len());
    out.extend_from_slice(&b[..ofs]);
    out.extend_from_slice(&data);
    out.extend_from_slice(&b[ofs + size..]);
    let delta = data.len() as i64 - size as i64;
    out[8 + index * 16 + 8..8 + index * 16 + 12].copy_from_slice(&(data.len() as u32).to_le_bytes());
    for i in index + 1..n {
        let e = 8 + i * 16 + 4;
        let o = u32::from_le_bytes(out[e..e + 4].try_into().ok()?) as i64 + delta;
        out[e..e + 4].copy_from_slice(&u32::try_from(o).ok()?.to_le_bytes());
    }
    // Whole sectors, as on the disc.
    let len = out.len().div_ceil(2048) * 2048;
    out.resize(len, 0);
    Some(out)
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

    #[test]
    fn lzss_compress_roundtrip() {
        let mut data = Vec::new();
        for i in 0..20000u32 {
            data.push((i % 7) as u8);
            if i % 13 == 0 {
                data.extend_from_slice(&i.to_le_bytes());
            }
        }
        data.extend(std::iter::repeat(0u8).take(300));
        let c = cpk0(&data);
        assert!(c.len() < data.len());
        assert_eq!(unpack(&c), data);
    }

    #[test]
    fn link_replace_moves_only_its_entry() {
        let mut b = b"LINK\x03\x01\0\0".to_vec();
        b.extend_from_slice(&[0x80, 4, 1, 0, 0x40, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0]);
        b.extend_from_slice(&[0x84, 4, 1, 0, 0x50, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0]);
        b.extend_from_slice(&[0x85, 4, 1, 0, 0x60, 0, 0, 0, 16, 0, 0, 0, 0, 0, 0, 0]);
        b.resize(0x40, 0);
        b.extend_from_slice(b"abc_____________def_____________ghi_____________");
        let out = link_replace(&b, 1, b"longer data, 23 bytes..").unwrap();
        let p = link(&out).unwrap();
        assert_eq!(&p[0].data[..3], b"abc");
        assert_eq!(&p[1].data[..23], b"longer data, 23 bytes..");
        assert_eq!(p[1].data.len(), 32);
        assert_eq!(&p[2].data[..3], b"ghi");
        assert_eq!(out.len() % 2048, 0);
    }
}
