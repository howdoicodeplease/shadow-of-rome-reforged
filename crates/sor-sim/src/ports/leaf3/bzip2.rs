//! `bzip2`: the CPK archive header accessors and the byte-stream reader
//! that feeds the bzip2 decoder.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `g_pBuffer_base` (gp-27988): start of the buffer given to `BS_open`.
const G_BUFFER_BASE: u32 = 0x4b_1d1c;
/// `g_pBuffer` (gp-27984): the byte-stream cursor.
const G_BUFFER: u32 = 0x4b_1d20;

/// `CPK_get_original_size(void*)` at 0x29fc70.
///
/// Returns the uncompressed size stored at +8 of a CPK header.
pub fn cpk_get_original_size(g: &mut dyn Guest, cpk: u32) -> u32 {
    g.read_u32(cpk.wrapping_add(8))
}

pub fn cpk_get_original_size_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = cpk_get_original_size(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `CPK_get_type(void*)` at 0x29ff40.
///
/// Returns the compression type digit of a `"CPK<n>"` header (`n - '0'`),
/// or 0xffffffff when the magic does not match.
pub fn cpk_get_type(g: &mut dyn Guest, src: u32) -> u32 {
    if g.read_u8(src) != b'C' || g.read_u8(src.wrapping_add(1)) != b'P' {
        return u32::MAX;
    }
    if g.read_u8(src.wrapping_add(2)) != b'K' {
        return u32::MAX;
    }
    (g.read_u8(src.wrapping_add(3)) as u32).wrapping_sub(48)
}

pub fn cpk_get_type_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = cpk_get_type(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `BS_open(unsigned char*)` at 0x29fc80.
///
/// Starts reading bytes from `p`: sets both the base and the cursor.
/// Returns 0.
pub fn bs_open(g: &mut dyn Guest, p: u32) -> u32 {
    g.write_u32(G_BUFFER_BASE, p);
    g.write_u32(G_BUFFER, p);
    0
}

pub fn bs_open_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = bs_open(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `BS_get_byte()` at 0x29fc90.
///
/// Reads one byte at the cursor and advances it.
pub fn bs_get_byte(g: &mut dyn Guest) -> u8 {
    let p = g.read_u32(G_BUFFER);
    g.write_u32(G_BUFFER, p.wrapping_add(1));
    g.read_u8(p)
}

pub fn bs_get_byte_run(g: &mut dyn Guest, _: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    (bs_get_byte(g) as u64, Ps2F32::ZERO)
}

/// `BS_close()` at 0x29fcb0.
///
/// Returns the number of bytes consumed since `BS_open`.
pub fn bs_close(g: &mut dyn Guest) -> u32 {
    let cur = g.read_u32(G_BUFFER);
    let base = g.read_u32(G_BUFFER_BASE);
    cur.wrapping_sub(base)
}

pub fn bs_close_run(g: &mut dyn Guest, _: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    (bs_close(g) as i32 as i64 as u64, Ps2F32::ZERO)
}

/// `indexIntoF(int, int*)` at 0x2a08d0.
///
/// Binary search of the 257-entry cumulative frequency table: returns
/// the byte value whose range holds `indx`.
pub fn index_into_f(g: &mut dyn Guest, indx: i32, cftab: u32) -> i32 {
    let mut nb = 0i32;
    let mut na = 256i32;
    loop {
        let mid = nb.wrapping_add(na) >> 1;
        let v = g.read_i32(cftab.wrapping_add((mid as u32) << 2));
        if indx < v {
            na = mid;
        } else {
            nb = mid;
        }
        if na.wrapping_sub(nb) == 1 {
            return nb;
        }
    }
}

pub fn index_into_f_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = index_into_f(g, i[0] as i32, i[1] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `makeMaps_d(DState*)` at 0x2a1370.
///
/// Builds `seqToUnseq` (+0x10a8) from the `inUse` flags (+0xc68) and
/// counts the symbols in use (`nInUse`, +0xc64).
pub fn make_maps_d(g: &mut dyn Guest, s: u32) {
    g.write_u32(s.wrapping_add(3172), 0);
    for i in 0..256u32 {
        if g.read_u32(s.wrapping_add(i * 4).wrapping_add(3176)) != 0 {
            let n = g.read_u32(s.wrapping_add(3172));
            g.write_u8(s.wrapping_add(n).wrapping_add(4264), i as u8);
            let n = g.read_u32(s.wrapping_add(3172));
            g.write_u32(s.wrapping_add(3172), n.wrapping_add(1));
        }
    }
}

pub fn make_maps_d_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    make_maps_d(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// Address of `p[i]` for an `int` array.
fn int_at(p: u32, i: i32) -> u32 {
    p.wrapping_add((i as u32).wrapping_mul(4))
}

/// `hbCreateDecodeTables(int*, int*, int*, unsigned char*, int, int, int)`
/// at 0x2a3920.
///
/// Builds the canonical Huffman decode tables of one bzip2 coding table
/// from its code lengths: `perm` lists symbols by length, `base` (23
/// entries) and `limit` (23 entries) give each length's first code and
/// last code.
#[allow(clippy::too_many_arguments)] // matches the original signature
pub fn hb_create_decode_tables(
    g: &mut dyn Guest,
    limit: u32,
    base: u32,
    perm: u32,
    length: u32,
    min_len: i32,
    max_len: i32,
    alpha_size: i32,
) {
    let mut pp = 0i32;
    for i in min_len..=max_len {
        for j in 0..alpha_size {
            if g.read_u8(length.wrapping_add(j as u32)) as i32 == i {
                g.write_u32(int_at(perm, pp), j as u32);
                pp = pp.wrapping_add(1);
            }
        }
    }
    for i in 0..23 {
        g.write_u32(int_at(base, i), 0);
    }
    for i in 0..alpha_size {
        let len = g.read_u8(length.wrapping_add(i as u32)) as i32;
        let a = int_at(base, len + 1);
        let v = g.read_u32(a);
        g.write_u32(a, v.wrapping_add(1));
    }
    for i in 1..23 {
        let a = int_at(base, i);
        let v = g.read_u32(a);
        let prev = g.read_u32(int_at(base, i - 1));
        g.write_u32(a, v.wrapping_add(prev));
    }
    for i in 0..23 {
        g.write_u32(int_at(limit, i), 0);
    }
    let mut vec = 0u32;
    for i in min_len..=max_len {
        let hi = g.read_u32(int_at(base, i.wrapping_add(1)));
        let lo = g.read_u32(int_at(base, i));
        vec = vec.wrapping_add(hi.wrapping_sub(lo));
        g.write_u32(int_at(limit, i), vec.wrapping_sub(1));
        vec <<= 1;
    }
    for i in min_len.wrapping_add(1)..=max_len {
        let l = g.read_u32(int_at(limit, i.wrapping_sub(1)));
        let a = int_at(base, i);
        let b = g.read_u32(a);
        g.write_u32(a, (l.wrapping_add(1) << 1).wrapping_sub(b));
    }
}

pub fn hb_create_decode_tables_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    hb_create_decode_tables(
        g,
        i[0] as u32,
        i[1] as u32,
        i[2] as u32,
        i[3] as u32,
        i[4] as i32,
        i[5] as i32,
        i[6] as i32,
    );
    (0, Ps2F32::ZERO)
}
