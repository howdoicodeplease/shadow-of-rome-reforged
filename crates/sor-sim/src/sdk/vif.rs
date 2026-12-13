//! libvifpk: the `sceVif1Packet` builder (`{ u32 *pCurrent; u128 *pBase;
//! u32 *pDmaTag; }`).

use crate::guest::Guest;
use crate::rt::sx;
use sor_ps2::Ps2F32;

fn a(int: &[u64], i: usize) -> u32 {
    int.get(i).copied().unwrap_or(0) as u32
}

/// `sceVif1PkInit(pk, base)` at 0x1025f8.
pub fn pk_init(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (pk, base) = (a(int, 0), a(int, 1));
    g.write_u32(pk, base);
    g.write_u32(pk.wrapping_add(8), 0);
    g.write_u32(pk.wrapping_add(4), base);
    (0, Ps2F32::ZERO)
}

/// `sceVif1PkReset(pk)` at 0x102608.
pub fn pk_reset(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let base = g.read_u32(pk.wrapping_add(4));
    g.write_u32(pk.wrapping_add(8), 0);
    g.write_u32(pk, base);
    (sx(base), Ps2F32::ZERO)
}

/// `sceVif1PkTerminate(pk)` at 0x102618: pads to a quadword with zero
/// words, closes the open DMA tag's QWC, returns the new current pointer.
pub fn pk_terminate(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let mut cur = g.read_u32(pk);
    let tag = g.read_u32(pk.wrapping_add(8));
    while cur & 0xc != 0 {
        g.write_u32(cur, 0);
        cur = cur.wrapping_add(4);
    }
    if tag != 0 {
        let qwc = ((cur.wrapping_sub(tag) as i32) >> 4).wrapping_sub(1) as u32;
        let w = g.read_u32(tag);
        g.write_u32(tag, w.wrapping_add(qwc));
    }
    g.write_u32(pk.wrapping_add(8), 0);
    g.write_u32(pk, cur);
    (sx(cur), Ps2F32::ZERO)
}

/// `sceVif1PkSize(pk)` at 0x102670: quadwords written since the base.
pub fn pk_size(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let base = g.read_u32(pk.wrapping_add(4));
    let cur = g.read_u32(pk);
    (sx(cur.wrapping_sub(base) >> 4), Ps2F32::ZERO)
}

/// 0x102688: appends a 64-bit value as two words (`sceVif1PkAddCode` /
/// `AddData` for a `u_long`).
pub fn pk_add_u64(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let v = int.get(1).copied().unwrap_or(0);
    let cur = g.read_u32(pk);
    g.write_u32(cur, v as u32);
    let next = cur.wrapping_add(4);
    g.write_u32(next, (v >> 32) as u32);
    g.write_u32(pk, next.wrapping_add(4));
    (sx(next), Ps2F32::ZERO)
}

// ---------- DMA tags, VIF codes and GIF tags (libvifpk, continued) ----------
//
// The packet record these use is `{ u32 *pCurrent; u128 *pBase;
// u128 *pDmaTag; u32 *pVifCode; u32 numlen; u_long *pGifTag; }`
// (offsets 0, 4, 8, 0xc, 0x10, 0x14).

const VOID: (u64, Ps2F32) = (0, Ps2F32::ZERO);

fn ret(v: u32) -> (u64, Ps2F32) {
    (sx(v), Ps2F32::ZERO)
}

/// `pk_terminate` as a value: the closed packet's current pointer.
fn terminate(g: &mut dyn Guest, pk: u32) -> u32 {
    pk_terminate(g, &[u64::from(pk)], &[]).0 as u32
}

/// The DMA tags that carry no address (`cnt`, `ret`, `end`): closes the
/// open tag, opens a new one with `id` in bits 28-30, and leaves the
/// second word 0. Returns the pointer past the tag's first two words.
fn tag_no_addr(g: &mut dyn Guest, int: &[u64], id: u32) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let flag = a(int, 1);
    let t = terminate(g, pk);
    let cur = g.read_u32(pk);
    g.write_u32(pk.wrapping_add(8), t);
    g.write_u32(cur, flag | id);
    g.write_u32(pk.wrapping_add(0xc), 0);
    g.write_u32(pk, cur.wrapping_add(8));
    g.write_u32(cur.wrapping_add(4), 0);
    ret(cur.wrapping_add(8))
}

/// The DMA tags with an address (`next`, `call`): as [`tag_no_addr`] with
/// the address (bits 31 and 29-30 cleared) in the second word. Returns
/// the closed packet's pointer.
fn tag_addr(g: &mut dyn Guest, int: &[u64], id: u32) -> (u64, Ps2F32) {
    let (pk, addr, flag) = (a(int, 0), a(int, 1), a(int, 2));
    let t = terminate(g, pk);
    let cur = g.read_u32(pk);
    g.write_u32(cur, flag | id);
    g.write_u32(pk.wrapping_add(8), t);
    g.write_u32(cur.wrapping_add(4), addr & 0x9fff_ffff);
    g.write_u32(pk, cur.wrapping_add(8));
    g.write_u32(pk.wrapping_add(0xc), 0);
    ret(t)
}

/// `sceVif1PkCnt(pk, flag)` at 0x102728.
pub fn pk_cnt(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    tag_no_addr(g, int, 0x1000_0000)
}

/// `sceVif1PkNext(pk, addr, flag)` at 0x102780.
pub fn pk_next(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    tag_addr(g, int, 0x2000_0000)
}

/// `sceVif1PkCall(pk, addr, flag)` at 0x102888.
pub fn pk_call(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    tag_addr(g, int, 0x5000_0000)
}

/// `sceVif1PkRet(pk, flag)` at 0x1028f8.
pub fn pk_ret(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    tag_no_addr(g, int, 0x6000_0000)
}

/// `sceVif1PkEnd(pk, flag)` at 0x102950.
pub fn pk_end(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    tag_no_addr(g, int, 0x7000_0000)
}

/// `sceVif1PkRef(pk, addr, qwc_flag, vif0, vif1, opt)` at 0x1027f0: a
/// `ref` tag (id 3) with `opt | qwc_flag` in the first word and the two
/// VIF codes after the address. The open tag is not closed. Returns the
/// pointer to the tag's second word.
pub fn pk_ref(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let (addr, qwc, v0, v1, opt) = (a(int, 1), a(int, 2), a(int, 3), a(int, 4), a(int, 5));
    terminate(g, pk);
    let cur = g.read_u32(pk);
    g.write_u32(cur, opt | qwc | 0x3000_0000);
    let p = cur.wrapping_add(4);
    g.write_u32(p, addr & 0x9fff_ffff);
    g.write_u32(pk, p.wrapping_add(0xc));
    g.write_u32(p.wrapping_add(4), v0);
    g.write_u32(p.wrapping_add(8), v1);
    ret(p)
}

/// `sceVif1PkOpenUnpack(pk, addr, vnvl, cl, wl)` at 0x1029a8: writes
/// `STCYCL cl, wl` and an `UNPACK` code with no count yet, remembers the
/// code in `pVifCode` and the element size in `numlen` (wl in the high
/// half, bits per element times cl or 1 in the low half). Returns
/// `numlen`. A zero `cl` or `wl` counts as 256.
pub fn pk_open_unpack(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let (addr, vnvl) = (a(int, 1), a(int, 2));
    let (cl, wl) = (int.get(3).copied().unwrap_or(0), int.get(4).copied().unwrap_or(0));
    let cur = g.read_u32(pk);
    g.write_u32(cur, ((wl as u32) << 8) | cl as u32 | 0x0100_0000);
    let code = cur.wrapping_add(4);
    let bits = (32i32 >> (vnvl & 3)).wrapping_mul(((vnvl >> 2) & 3) as i32 + 1);
    let cl = if cl != 0 { cl } else { 256 };
    let wl = if wl != 0 { wl } else { 256 };
    g.write_u32(code, (vnvl << 24) | (addr & 0xffff));
    g.write_u32(pk, code.wrapping_add(4));
    g.write_u32(pk.wrapping_add(0xc), code);
    let numlen = if cl < wl {
        ((wl as u32) << 16) | bits.wrapping_mul(cl as i32) as u32
    } else {
        0x1_0000 | bits as u32
    };
    g.write_u32(pk.wrapping_add(0x10), numlen);
    ret(numlen)
}

/// `sceVif1PkCloseUnpack(pk)` at 0x102a38: adds the element count of the
/// data written since the open `UNPACK` code to its NUM field. Returns the
/// count. A zero element size traps (`break 7`) in the original.
pub fn pk_close_unpack(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let cur = g.read_u32(pk);
    let code = g.read_u32(pk.wrapping_add(0xc));
    let numlen = g.read_u32(pk.wrapping_add(0x10));
    let words = (cur.wrapping_sub(4).wrapping_sub(code) as i32) >> 2;
    let bits = (words as u32) << 5;
    let size = numlen & 0xffff;
    let n = bits.checked_div(size).unwrap_or(0);
    let w = g.read_u32(code);
    g.write_u32(pk.wrapping_add(0xc), 0);
    g.write_u32(code, w.wrapping_add((numlen & 0xffff_0000).wrapping_mul(n)));
    ret(n)
}

/// `sceVif1PkAlign(pk, bit, pos)` at 0x102be8: zero words until the
/// current pointer sits `pos` words before a `2^(bit+2)`-byte boundary.
/// Returns 0.
pub fn pk_align(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let (bit, pos) = (a(int, 1), a(int, 2));
    let mask = u32::MAX >> (32u32.wrapping_sub(bit.wrapping_add(2) & 0x1f) & 0x1f);
    let mut cur = g.read_u32(pk);
    let mut end = (cur & !mask).wrapping_add(pos << 2);
    if end < cur {
        end = end.wrapping_add(1).wrapping_add(mask);
    }
    while cur < end {
        g.write_u32(cur, 0);
        cur = cur.wrapping_add(4);
        g.write_u32(pk, cur);
    }
    VOID
}

/// Opens a `DIRECT` (`DIRECTHL` with `code` 0x51) VIF code: aligns so the
/// GIF data after it starts on a quadword, writes the code (bit 31 set
/// with `irq`) and remembers it in `pVifCode`. Returns the interrupt form
/// of the code, as the original leaves it in `$v0`.
fn open_direct(g: &mut dyn Guest, int: &[u64], code: u32) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let irq = int.get(1).copied().unwrap_or(0) != 0;
    pk_align(g, &[u64::from(pk), 2, 3], &[]);
    let cur = g.read_u32(pk);
    g.write_u32(pk, cur.wrapping_add(4));
    g.write_u32(pk.wrapping_add(0xc), cur);
    g.write_u32(cur, if irq { code | 0x8000_0000 } else { code });
    ret(code | 0x8000_0000)
}

/// `sceVif1PkOpenDirectCode(pk, irq)` at 0x102a88.
pub fn pk_open_direct(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    open_direct(g, int, 0x5000_0000)
}

/// `sceVif1PkOpenDirectHLCode(pk, irq)` at 0x102f00.
pub fn pk_open_direct_hl(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    open_direct(g, int, 0x5100_0000)
}

/// `sceVif1PkCloseDirectCode(pk)` (0x102ae0) and its HL twin (0x102f58):
/// adds the quadwords written since the open code to its IMMEDIATE field.
pub fn pk_close_direct(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let cur = g.read_u32(pk);
    let code = g.read_u32(pk.wrapping_add(0xc));
    g.write_u32(pk.wrapping_add(0xc), 0);
    let qw = ((cur.wrapping_sub(4).wrapping_sub(code) as i32) >> 2) as u32 >> 2;
    let w = g.read_u32(code);
    g.write_u32(code, w.wrapping_add(qw));
    ret(qw)
}

/// `sceVif1PkOpenGifTag(pk, tag)` at 0x102b10: stores the 128-bit GIF tag
/// (`int[1]` low half, `int[2]` high half) at the current quadword and
/// remembers it in `pGifTag`. Returns the tag's address.
pub fn pk_open_gif_tag(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let tag = u128::from(int.get(1).copied().unwrap_or(0))
        | (u128::from(int.get(2).copied().unwrap_or(0)) << 64);
    let cur = g.read_u32(pk);
    g.write_u128(cur & !15, tag);
    g.write_u32(pk, cur.wrapping_add(16));
    g.write_u32(pk.wrapping_add(0x14), cur);
    ret(cur)
}

/// `sceVif1PkCloseGifTag(pk)` at 0x102b28: puts the loop count of the
/// data written since the open GIF tag into its NLOOP field (by FLG:
/// PACKED counts quadwords per NREG registers, REGLIST doublewords, IMAGE
/// quadwords), then pads to a quadword with zero words.
pub fn pk_close_gif_tag(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let tag = g.read_u32(pk.wrapping_add(0x14));
    let mut cur = g.read_u32(pk);
    let lo = g.read_u64(tag);
    let flg = ((lo >> 58) & 3) as u32;
    let mut n = (((cur.wrapping_sub(tag) as i32) >> 3) as u32).wrapping_sub(2);
    if flg != 1 {
        n >>= 1;
    }
    if flg != 2 {
        let nreg = match (lo >> 60) as u32 {
            0 => 16,
            r => r,
        };
        n = n.wrapping_add(nreg).wrapping_sub(1) / nreg;
    }
    g.write_u32(pk.wrapping_add(0x14), 0);
    let new = lo.wrapping_add(u64::from(n));
    g.write_u64(tag, new);
    if cur & 0xc == 0 {
        g.write_u32(pk, cur);
        return (new, Ps2F32::ZERO);
    }
    while cur & 0xc != 0 {
        g.write_u32(cur, 0);
        cur = cur.wrapping_add(4);
    }
    g.write_u32(pk, cur);
    VOID
}

/// `sceVif1PkReserve(pk, words)` at 0x102bd0: skips `words` words.
/// Returns the old current pointer.
pub fn pk_reserve(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let cur = g.read_u32(pk);
    g.write_u32(pk, cur.wrapping_add(a(int, 1) << 2));
    ret(cur)
}

/// `sceVif1PkAddCode(pk, code)` (0x102c68) and `sceVif1PkAddData(pk,
/// word)` (0x102c80): one word. Returns the new current pointer.
pub fn pk_add_u32(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let pk = a(int, 0);
    let cur = g.read_u32(pk);
    g.write_u32(cur, a(int, 1));
    g.write_u32(pk, cur.wrapping_add(4));
    ret(cur.wrapping_add(4))
}

/// Four words of a quadword at `cur` in the order the original stores
/// them around the `pCurrent` update. Returns `cur + 4`, as left in `$v0`.
fn add_quad(g: &mut dyn Guest, pk: u32, w: [u32; 4]) -> u32 {
    let cur = g.read_u32(pk);
    g.write_u32(cur, w[0]);
    let p = cur.wrapping_add(4);
    g.write_u32(p, w[1]);
    g.write_u32(pk, p.wrapping_add(0xc));
    g.write_u32(p.wrapping_add(4), w[2]);
    g.write_u32(p.wrapping_add(8), w[3]);
    p
}

/// `sceVif1PkAddDataQ(pk, data)` at 0x102c98: a 128-bit value (`int[1]`
/// low half, `int[2]` high half) as four words.
pub fn pk_add_u128(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (lo, hi) = (int.get(1).copied().unwrap_or(0), int.get(2).copied().unwrap_or(0));
    let p = add_quad(g, a(int, 0), [lo as u32, (lo >> 32) as u32, hi as u32, (hi >> 32) as u32]);
    ret(p)
}

/// `sceVif1PkAddGsAD(pk, addr, data)` at 0x102ce8: an A+D quadword.
pub fn pk_add_gs_ad(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let data = int.get(2).copied().unwrap_or(0);
    let p = add_quad(g, a(int, 0), [data as u32, (data >> 32) as u32, a(int, 1), 0]);
    ret(p)
}

/// `sceVif1PkAddDataN(pk, src, n)` at 0x102f88: copies `n` quadwords
/// (read as two doublewords each) into the packet.
pub fn pk_add_data_n(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let (pk, mut src) = (a(int, 0), a(int, 1));
    let n = int.get(2).copied().unwrap_or(0);
    if n == 0 {
        return VOID;
    }
    let mut cur = g.read_u32(pk);
    for _ in 0..(n as u32) {
        let lo = g.read_u64(src);
        let hi = g.read_u64(src.wrapping_add(8));
        src = src.wrapping_add(16);
        for (i, w) in [lo as u32, (lo >> 32) as u32, hi as u32, (hi >> 32) as u32].into_iter().enumerate() {
            g.write_u32(cur.wrapping_add(4 * i as u32), w);
        }
        cur = cur.wrapping_add(16);
    }
    g.write_u32(pk, cur);
    VOID
}

/// The GIF tag `Cms_MovieSetImage`'s packet starts with (0x4968d8):
/// NLOOP 0 (filled on close), PACKED, NREG 1, register A+D.
const LOAD_IMAGE_TAG: u32 = 0x0049_68d8;

/// 0x102d18 (`Cms_MovieSetImage`'s image upload): a `cnt` tag with a
/// `DIRECTHL` GIF packet setting BITBLTBUF, TRXPOS, TRXREG and TRXDIR,
/// then the image itself from `src` as `ref` tags of at most 0x7fff
/// quadwords, each with an IMAGE GIF tag (EOP on the last).
///
/// Arguments: pk, dbp, dpsm, dbw, src, qwc, dsax, dsay, then rrw and rrh
/// on the stack (`int[8]`, `int[9]`).
pub fn movie_load_image(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let w = |i: usize| int.get(i).copied().unwrap_or(0);
    let pk = a(int, 0);
    let (dbp, dpsm, dbw) = (w(1) & 0xffff, w(2) & 0xff, w(3) & 0xffff);
    let mut src = a(int, 4);
    let mut left = w(5);
    let (x, y) = (w(6), w(7));
    let (rrw, rrh) = (w(8) as u32, w(9) as u32);
    let tag_lo = g.read_u64(LOAD_IMAGE_TAG);
    let tag_hi = g.read_u64(LOAD_IMAGE_TAG + 8);
    let pk64 = u64::from(pk);
    pk_cnt(g, &[pk64, 0], &[]);
    pk_open_direct_hl(g, &[pk64, 0], &[]);
    pk_open_gif_tag(g, &[pk64, tag_lo, tag_hi], &[]);
    pk_add_gs_ad(g, &[pk64, 0x50, (dbp << 32) | (dbw << 48) | (dpsm << 56)], &[]);
    pk_add_gs_ad(g, &[pk64, 0x51, (x << 32) | (y << 48)], &[]);
    pk_add_gs_ad(g, &[pk64, 0x52, u64::from(rrw) | (u64::from(rrh) << 32)], &[]);
    pk_add_gs_ad(g, &[pk64, 0x53, 0], &[]);
    pk_close_gif_tag(g, &[pk64], &[]);
    pk_close_direct(g, &[pk64], &[]);
    while left != 0 {
        let n = left.min(0x7fff);
        pk_cnt(g, &[pk64, 0], &[]);
        pk_align(g, &[pk64, 2, 3], &[]);
        pk_add_u32(g, &[pk64, 0x5100_0001], &[]);
        let at = pk_reserve(g, &[pk64, 4], &[]).0 as u32;
        let nloop = n & 0xffff_ffff;
        // IMAGE GIF tag: FLG 2, with EOP on the last piece.
        let image = if n == left { nloop | (1 << 59) | 0x8000 } else { nloop | (1 << 59) };
        g.write_u64(at.wrapping_add(8), 0);
        g.write_u64(at, image);
        pk_ref(g, &[pk64, u64::from(src), n, 0, n | 0x5100_0000, 0], &[]);
        left = sx((left as u32).wrapping_sub(n as u32));
        src = src.wrapping_add((n as u32) << 4);
    }
    VOID
}

/// `sceDmaGetChan(id)` at 0x101f08: the channel register block for DMA
/// channel `id` from the table at 0x41f5d0, or 0 past channel 9.
pub fn dma_get_chan(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let id = int.first().copied().unwrap_or(0);
    if id >= 10 {
        return VOID;
    }
    ret(g.read_u32(0x0041_f5d0 + 4 * id as u32))
}

/// `sceGsSetDefLoadImage(lp, dbp, dbw, dpsm, x, y, w, h)` at 0x1014e0
/// (libgraph; all arguments but `lp` are `short`): fills the
/// `sceGsLoadImage` record at `lp` (two GIF tags, BITBLTBUF, TRXPOS,
/// TRXREG, TRXDIR) and returns 6. An image of more than 0x7fff quadwords
/// prints "too big size" and returns 0.
pub fn gs_set_def_load_image(g: &mut dyn Guest, int: &[u64], _f: &[Ps2F32]) -> (u64, Ps2F32) {
    let s16 = |i: usize| i64::from(a(int, i) as u16 as i16);
    let lp = a(int, 0);
    let (dbp, dbw, psm, x, y, w, h) = (s16(1), s16(2), s16(3), s16(4), s16(5), s16(6), s16(7));
    let wh = (w as i32).wrapping_mul(h as i32);
    // Quadwords of image data, by pixel size. `psm` is compared unsigned,
    // so a negative one falls to the default.
    let qwc = match psm as u64 {
        0 | 0x30 => wh >> 2,
        1 | 0x31 => wh.wrapping_mul(3) >> 4,
        2 | 0x0a | 0x32 | 0x3a => wh >> 3,
        0x13 | 0x1b => wh >> 4,
        0x14 | 0x24 | 0x2c => wh >> 5,
        _ => 0,
    };
    if qwc > 0x7fff {
        g.call(0x1119c8, &[sx(0x0049_6710)], &[]);
        return VOID;
    }
    g.write_u128(lp.wrapping_add(0x50) & !15, 0);
    g.write_u128(lp & !15, 0);
    let tag1 = g.read_u64(lp.wrapping_add(0x50));
    let tag0 = g.read_u64(lp);
    let regs = g.read_u64(lp.wrapping_add(8));
    // Tag 1: NLOOP = qwc, EOP, FLG = IMAGE.
    let tag1 = (((tag1 & !0x7fff) | (qwc as u64 & 0x7fff) | 0x8000) & 0xf3ff_ffff_ffff_ffff) | (1 << 59);
    // Tag 0: NLOOP = 4, NREG = 1, register A+D.
    let tag0 = (((tag0 & !0x7fff) | 4) & (u64::MAX >> 4)) | (1 << 60);
    let regs = (regs & !15) | 0xe;
    let sh = |v: i64, n: u32| (v << n) as u64;
    let bitbltbuf = sh(dbp, 32) | sh(dbw, 48) | sh(psm, 56);
    let trxpos = sh(x, 32) | sh(y, 48);
    let trxreg = (w as u64) | sh(h, 32);
    for (o, v) in [
        (0x50, tag1),
        (0x00, tag0),
        (0x08, regs),
        (0x10, bitbltbuf),
        (0x18, 0x50),
        (0x20, trxpos),
        (0x28, 0x51),
        (0x30, trxreg),
        (0x38, 0x52),
        (0x48, 0x53),
        (0x40, 0),
    ] {
        g.write_u64(lp.wrapping_add(o), v);
    }
    (6, Ps2F32::ZERO)
}
