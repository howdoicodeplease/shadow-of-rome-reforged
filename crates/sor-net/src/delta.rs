//! Smaller hand-overs: the game sent to a joining PC as the difference
//! from memory that PC already holds.
//!
//! Most of a game hand-over (`Boot::net_snapshot`, ~36 MB) is the PS2's
//! 32 MB of main RAM. A PC joining a game in the same area, coming back
//! after a drop, or being put right after a desync already holds most of
//! those 4 KB pages, often at the same place. The receiver sends a short
//! hash of each page of its own RAM ([`page_hashes`], 64 KB); the sender
//! replaces every page of its data that the receiver has (wherever it is
//! in the receiver's RAM) with a reference ([`encode`]); the receiver
//! puts the data back together from its copy of that RAM ([`decode`]).
//! What is left is packed with zstd.
//!
//! The data is cut into pages from `phase` on (where the sender's RAM
//! starts in it, modulo the page size); the bytes before the first whole
//! page and after the last are sent as they are.

use std::collections::HashMap;

pub const PAGE: usize = 4096;
const MAGIC: &[u8; 8] = b"SORDLT01";
/// A page sent as it is.
const LITERAL: u32 = u32::MAX;

/// A page's hash (64 bits of a fast mix: a collision would only make
/// the receiver's copy wrong, which the session's checksums would catch;
/// 8192 pages make one most unlikely).
pub fn page_hash(d: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ d.len() as u64;
    for c in d.chunks(8) {
        let mut b = [0u8; 8];
        b[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(b)).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(31);
        h ^= h >> 29;
    }
    h.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// The hash of each whole page of `ram`.
pub fn page_hashes(ram: &[u8]) -> Vec<u64> {
    ram.chunks_exact(PAGE).map(page_hash).collect()
}

/// `data` as the difference from the receiver's RAM (`have`: its
/// [`page_hashes`]), packed with zstd at `level`. Empty `have`: all of
/// `data`, packed.
pub fn encode(data: &[u8], phase: usize, have: &[u64], level: i32) -> Vec<u8> {
    let mut index: HashMap<u64, u32> = HashMap::with_capacity(have.len());
    for (i, h) in have.iter().enumerate() {
        index.entry(*h).or_insert(i as u32);
    }
    let phase = phase % PAGE;
    let head = phase.min(data.len());
    let pages = (data.len() - head) / PAGE;
    let tail = head + pages * PAGE;
    let mut ops: Vec<u32> = Vec::with_capacity(pages);
    let mut lits: Vec<u8> = Vec::with_capacity(data.len() / 2);
    lits.extend_from_slice(&data[..head]);
    for k in 0..pages {
        let p = &data[head + k * PAGE..head + (k + 1) * PAGE];
        match index.get(&page_hash(p)) {
            Some(&i) => ops.push(i),
            None => {
                ops.push(LITERAL);
                lits.extend_from_slice(p);
            }
        }
    }
    lits.extend_from_slice(&data[tail..]);
    let mut raw = Vec::with_capacity(32 + ops.len() * 4 + lits.len());
    raw.extend_from_slice(&(data.len() as u64).to_le_bytes());
    raw.extend_from_slice(&(head as u64).to_le_bytes());
    raw.extend_from_slice(&(pages as u64).to_le_bytes());
    for o in &ops {
        raw.extend_from_slice(&o.to_le_bytes());
    }
    raw.extend_from_slice(&lits);
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&zstd_pack(&raw, level));
    out
}

fn zstd_pack(raw: &[u8], level: i32) -> Vec<u8> {
    let mut e = zstd::stream::Encoder::new(Vec::new(), level).expect("zstd encoder");
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8) as u32;
    let _ = e.multithread(threads);
    let _ = e.long_distance_matching(true);
    let _ = e.window_log(27);
    std::io::Write::write_all(&mut e, raw).expect("zstd to memory");
    e.finish().expect("zstd to memory")
}

/// Pages of `data` sent as references (counted, for the log).
pub fn stats(enc: &[u8]) -> Option<(usize, usize)> {
    let raw = unpack_raw(enc).ok()?;
    let pages = u64::from_le_bytes(raw.get(16..24)?.try_into().ok()?) as usize;
    let refs = (0..pages).filter(|k| raw.get(24 + k * 4..28 + k * 4).is_some_and(|b| u32::from_le_bytes(b.try_into().expect("4")) != LITERAL)).count();
    Some((refs, pages))
}

fn unpack_raw(enc: &[u8]) -> Result<Vec<u8>, String> {
    if enc.len() < 8 || &enc[..8] != MAGIC {
        return Err("not a hand-over from this version".into());
    }
    let mut d = zstd::stream::Decoder::new(&enc[8..]).map_err(|e| e.to_string())?;
    let _ = d.window_log_max(27);
    let mut raw = Vec::new();
    std::io::Read::read_to_end(&mut d, &mut raw).map_err(|e| format!("hand-over: {e}"))?;
    Ok(raw)
}

/// Puts [`encode`]'s data back together from `ram` (the receiver's RAM
/// exactly as when its hashes were taken).
pub fn decode(enc: &[u8], ram: &[u8]) -> Result<Vec<u8>, String> {
    let raw = unpack_raw(enc)?;
    let bad = || "hand-over: damaged".to_string();
    let u = |o: usize| raw.get(o..o + 8).map(|b| u64::from_le_bytes(b.try_into().expect("8")) as usize).ok_or_else(bad);
    let (len, head, pages) = (u(0)?, u(8)?, u(16)?);
    if head > len || head + pages * PAGE > len {
        return Err(bad());
    }
    let ops_at = 24;
    let mut lit = ops_at + pages * 4;
    if lit > raw.len() {
        return Err(bad());
    }
    let mut out = Vec::with_capacity(len);
    let take = |lit: &mut usize, n: usize| -> Result<&[u8], String> {
        let s = raw.get(*lit..*lit + n).ok_or_else(bad)?;
        *lit += n;
        Ok(s)
    };
    out.extend_from_slice(take(&mut lit, head)?);
    for k in 0..pages {
        let o = u32::from_le_bytes(raw[ops_at + k * 4..ops_at + k * 4 + 4].try_into().expect("4"));
        if o == LITERAL {
            out.extend_from_slice(take(&mut lit, PAGE)?);
        } else {
            let at = o as usize * PAGE;
            out.extend_from_slice(ram.get(at..at + PAGE).ok_or_else(|| "hand-over: refers to memory this PC does not have".to_string())?);
        }
    }
    out.extend_from_slice(take(&mut lit, len - head - pages * PAGE)?);
    if out.len() != len || lit != raw.len() {
        return Err(bad());
    }
    Ok(out)
}

/// Where `ram` starts in `data` modulo [`PAGE`] (`data` holds a copy of
/// `ram` somewhere near its start), or 0. Found by a distinctive page
/// (not all one byte) of `ram`.
pub fn find_phase(data: &[u8], ram: &[u8]) -> usize {
    let n = ram.len() / PAGE;
    let Some(k) = (0x100.min(n / 2)..n).find(|&k| {
        let p = &ram[k * PAGE..(k + 1) * PAGE];
        p.iter().any(|&b| b != p[0])
    }) else {
        return 0;
    };
    let needle = &ram[k * PAGE..(k + 1) * PAGE];
    for o in 0..(1 << 16).min(data.len()) {
        let at = o + k * PAGE;
        if data.get(at..at + PAGE) == Some(needle) && data.get(o..o + PAGE) == ram.get(..PAGE) {
            return o % PAGE;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(n: usize, seed: u64) -> Vec<u8> {
        let mut s = seed | 1;
        (0..n)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                s as u8
            })
            .collect()
    }

    #[test]
    fn round_trip_with_moved_and_changed_pages() {
        let ram_rx = noise(64 * PAGE, 7);
        // The sender's data: a header, then a RAM that has the receiver's
        // pages in another order, some changed, then a tail.
        let mut ram_tx = Vec::new();
        for k in 0..64 {
            let src = (k * 5) % 64;
            let mut p = ram_rx[src * PAGE..(src + 1) * PAGE].to_vec();
            if k % 7 == 0 {
                p[100] ^= 0x55;
            }
            ram_tx.extend_from_slice(&p);
        }
        let mut data = b"header-of-37-bytes-something-here....".to_vec();
        let start = data.len();
        data.extend_from_slice(&ram_tx);
        data.extend_from_slice(&noise(1234, 9));
        assert_eq!(find_phase(&data, &ram_tx), start % PAGE);
        let enc = encode(&data, start, &page_hashes(&ram_rx), 3);
        let (refs, pages) = stats(&enc).unwrap();
        assert_eq!(pages, (data.len() - start) / PAGE);
        assert_eq!(refs, 64 - 10);
        assert!(enc.len() < 12 * PAGE, "{} bytes", enc.len());
        assert_eq!(decode(&enc, &ram_rx).unwrap(), data);
        // With nothing in common: everything as it is.
        let full = encode(&data, start, &[], 3);
        assert_eq!(stats(&full).unwrap().0, 0);
        assert_eq!(decode(&full, &[]).unwrap(), data);
        // A receiver whose RAM changed since its hashes: refused, never
        // silently wrong in length.
        assert!(decode(&enc, &ram_rx[..PAGE]).is_err());
    }

    #[test]
    fn short_data() {
        for n in [0, 1, PAGE - 1, PAGE, PAGE + 1] {
            let d = noise(n, n as u64 + 3);
            let e = encode(&d, 17, &[], 1);
            assert_eq!(decode(&e, &[]).unwrap(), d);
        }
    }
}
