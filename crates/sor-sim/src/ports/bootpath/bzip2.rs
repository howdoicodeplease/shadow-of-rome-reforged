//! The game's bzip2 block decoder, written by hand.
//!
//! `decompress__FP6DState` at `0x2a13c0` has no C source in the decomp. It is
//! bzip2 1.0.2's `BZ2_decompress` (the public `decompress.c`) with the
//! game's changes, so this port follows that file, state for state:
//!
//! * no stream header: state 10 (`BZ_X_MAGIC_1`) sets `blockSize100k` to 1
//!   and allocates; there is no `"BZh"` magic, block magic or CRC to read;
//! * a block starts with one byte; `0x17` ends the stream (state 1, return
//!   `BZ_STREAM_END`), any other byte starts a block;
//! * the range checks on `origPtr`, `nInUse`, `nGroups`, `nSelectors`, code
//!   lengths, Huffman codes, run lengths and `nblock` inside a run are gone;
//!   the ones kept return `BZ_DATA_ERROR` (-4);
//! * a selector's MTF index is checked against 6, not `nGroups`;
//! * randomised blocks draw `rNToGo` from the game's `rand() % 904 + 48`
//!   instead of `BZ2_rNums`;
//! * `bz_stream` keeps one 32-bit `total_in` (offset 8), `bzalloc` at 0x1c
//!   and `opaque` at 0x24.
//!
//! Like the original, the decoder can stop at any bit read when input runs
//! out; its locals live in `DState`'s `save_*` fields between calls.

use crate::guest::Guest;
use crate::rt::{sx, Mem};
use sor_ps2::Ps2F32;

/// `makeMaps_d__FP6DState`.
const MAKE_MAPS_D: u32 = 0x002a_1370;
/// `hbCreateDecodeTables__FPiPiPiPUciii`.
const HB_CREATE_DECODE_TABLES: u32 = 0x002a_3920;
/// `indexsintoF__FiPi` (`BZ2_indexIntoF`).
const INDEX_INTO_F: u32 = 0x002a_08d0;
/// `retail_random`.
const RAND: u32 = 0x0012_6fe8;

// `DState` members (see `src/bzip2/bzlib_private.h` in the decomp).
const STRM: u32 = 0x0;
const STATE: u32 = 0x4;
const STATE_OUT_CH: u32 = 0x8;
const STATE_OUT_LEN: u32 = 0xc;
const BLOCK_RANDOMISED: u32 = 0x10;
const R_N_TO_GO: u32 = 0x14;
const BS_BUFF: u32 = 0x18;
const BS_LIVE: u32 = 0x1c;
const BLOCK_SIZE_100K: u32 = 0x20;
const SMALL_DECOMPRESS: u32 = 0x24;
const CURR_BLOCK_NO: u32 = 0x28;
const ORIG_PTR: u32 = 0x30;
const T_POS: u32 = 0x34;
const K0: u32 = 0x38;
const UNZFTAB: u32 = 0x3c;
const NBLOCK_USED: u32 = 0x43c;
const CFTAB: u32 = 0x440;
const CFTAB_COPY: u32 = 0x844;
const TT: u32 = 0xc48;
const LL16: u32 = 0xc4c;
const LL4: u32 = 0xc50;
const CALCULATED_BLOCK_CRC: u32 = 0xc5c;
const N_IN_USE: u32 = 0xc64;
const IN_USE: u32 = 0xc68;
const IN_USE16: u32 = 0x1068;
const SEQ_TO_UNSEQ: u32 = 0x10a8;
const MTFA: u32 = 0x11a8;
const MTFBASE: u32 = 0x21a8;
const SELECTOR: u32 = 0x21e8;
const SELECTOR_MTF: u32 = 0x683a;
const LEN: u32 = 0xae8c;
const LIMIT: u32 = 0xb498;
const BASE: u32 = 0xccc8;
const PERM: u32 = 0xe4f8;
const MIN_LENS: u32 = 0xfd28;
const SAVE: u32 = 0xfd40;

// `bz_stream` members, as the game lays them out.
const NEXT_IN: u32 = 0x0;
const AVAIL_IN: u32 = 0x4;
const TOTAL_IN: u32 = 0x8;
const BZALLOC: u32 = 0x1c;
const OPAQUE: u32 = 0x24;

/// One row of `len`, `limit`, `base` or `perm` (`BZ_MAX_ALPHA_SIZE`).
const ALPHA: u32 = 258;
/// `BZ_G_SIZE`.
const G_SIZE: i32 = 50;

const BZ_OK: i32 = 0;
const BZ_STREAM_END: i32 = 4;
const BZ_MEM_ERROR: i32 = -3;
const BZ_DATA_ERROR: i32 = -4;

/// The locals kept in `save_i` .. `save_gPerm` between calls, in that order.
#[derive(Default)]
struct Locals {
    i: i32,
    j: i32,
    t: i32,
    alpha_size: i32,
    n_groups: i32,
    n_selectors: i32,
    eob: i32,
    group_no: i32,
    group_pos: i32,
    next_sym: i32,
    nblock_max: i32,
    nblock: i32,
    es: i32,
    n: i32,
    curr: i32,
    zt: i32,
    zn: i32,
    zvec: i32,
    zj: i32,
    g_sel: i32,
    g_minlen: i32,
    g_limit: u32,
    g_base: u32,
    g_perm: u32,
}

impl Locals {
    fn load(m: &mut Mem<'_>, s: u32) -> Locals {
        let mut w = [0u32; 24];
        for (k, v) in w.iter_mut().enumerate() {
            *v = m.r_u32(s + SAVE + 4 * k as u32);
        }
        let i = |k: usize| w[k] as i32;
        Locals {
            i: i(0),
            j: i(1),
            t: i(2),
            alpha_size: i(3),
            n_groups: i(4),
            n_selectors: i(5),
            eob: i(6),
            group_no: i(7),
            group_pos: i(8),
            next_sym: i(9),
            nblock_max: i(10),
            nblock: i(11),
            es: i(12),
            n: i(13),
            curr: i(14),
            zt: i(15),
            zn: i(16),
            zvec: i(17),
            zj: i(18),
            g_sel: i(19),
            g_minlen: i(20),
            g_limit: w[21],
            g_base: w[22],
            g_perm: w[23],
        }
    }

    fn store(&self, m: &mut Mem<'_>, s: u32) {
        let w = [
            self.i as u32,
            self.j as u32,
            self.t as u32,
            self.alpha_size as u32,
            self.n_groups as u32,
            self.n_selectors as u32,
            self.eob as u32,
            self.group_no as u32,
            self.group_pos as u32,
            self.next_sym as u32,
            self.nblock_max as u32,
            self.nblock as u32,
            self.es as u32,
            self.n as u32,
            self.curr as u32,
            self.zt as u32,
            self.zn as u32,
            self.zvec as u32,
            self.zj as u32,
            self.g_sel as u32,
            self.g_minlen as u32,
            self.g_limit,
            self.g_base,
            self.g_perm,
        ];
        for (k, v) in w.iter().enumerate() {
            m.w_u32(s + SAVE + 4 * k as u32, *v);
        }
    }
}

/// `GET_BITS`: takes `n` bits from the bit buffer, refilling it a byte at a
/// time from `strm`. `None` when the input runs out first.
fn get_bits(m: &mut Mem<'_>, s: u32, n: i32) -> Option<i32> {
    loop {
        m.step();
        let live = m.r_i32(s + BS_LIVE);
        if live >= n {
            let live = live.wrapping_sub(n);
            let v = m.r_u32(s + BS_BUFF) >> (live as u32 & 31);
            m.w_i32(s + BS_LIVE, live);
            let mask = (1u32 << (n as u32 & 31)).wrapping_sub(1);
            return Some((v & mask) as i32);
        }
        let strm = m.r_u32(s + STRM);
        if m.r_u32(strm + AVAIL_IN) == 0 {
            return None;
        }
        let byte = { let p = m.r_u32(strm + NEXT_IN); m.r_u8(p) } as u32;
        let buff = m.r_u32(s + BS_BUFF) << 8 | byte;
        m.w_u32(s + BS_BUFF, buff);
        let live = m.r_i32(s + BS_LIVE).wrapping_add(8);
        m.w_i32(s + BS_LIVE, live);
        for (off, d) in [(NEXT_IN, 1u32), (AVAIL_IN, u32::MAX), (TOTAL_IN, 1)] {
            let strm = m.r_u32(s + STRM);
            let v = m.r_u32(strm + off).wrapping_add(d);
            m.w_u32(strm + off, v);
        }
    }
}

/// Where the state machine goes next: the numbered states are the places
/// the decoder can stop and resume (`BZ_X_*`), the rest are jump targets
/// between them.
#[derive(Clone, Copy)]
enum Pc {
    Magic1,
    BlkHdr1,
    RandBit,
    OrigPtr(i32),
    Mapping1Test,
    Mapping1,
    Mapping2Outer,
    Mapping2Inner,
    Mapping2,
    Selector1,
    Selector2,
    SelectorOuter,
    Selector3,
    SelectorsDone,
    CodingOuter,
    Coding1,
    CodingInner,
    CodingCheck,
    Coding2,
    Coding3,
    Tables,
    /// `GET_MTF_VAL` first read (36, 38, 40) and its follow-up bits (37,
    /// 39, 41), and the test after each read.
    MtfRead(i32),
    MtfMore(i32),
    MtfTest(i32),
    Symbol,
    Run,
    RunEnd,
    Literal,
    EndOfBlock,
}

/// `decompress__FP6DState` at `0x2a13c0`.
pub fn decompress_2a13c0(m: &mut Mem<'_>, s: u32) -> i32 {
    let strm = m.r_u32(s + STRM);
    if m.r_i32(s + STATE) == 10 {
        for k in 0..24 {
            m.w_u32(s + SAVE + 4 * k, 0);
        }
    }
    let mut l = Locals::load(m, s);
    let ret = run(m, s, strm, &mut l);
    l.store(m, s);
    ret
}

/// The inline `if (groupPos == 0) {...} groupPos--; zn = gMinlen;` that
/// opens each `GET_MTF_VAL`.
fn next_group(m: &mut Mem<'_>, s: u32, l: &mut Locals) {
    if l.group_pos == 0 {
        l.group_no = l.group_no.wrapping_add(1);
        l.group_pos = G_SIZE;
        l.g_sel = m.r_u8(s.wrapping_add(SELECTOR).wrapping_add(l.group_no as u32)) as i32;
        l.g_minlen = m.r_i32(s.wrapping_add(MIN_LENS).wrapping_add((l.g_sel as u32) << 2));
        let row = s.wrapping_add((l.g_sel as u32).wrapping_mul(ALPHA * 4));
        l.g_limit = row.wrapping_add(LIMIT);
        l.g_perm = row.wrapping_add(PERM);
        l.g_base = row.wrapping_add(BASE);
    }
    l.group_pos = l.group_pos.wrapping_sub(1);
    l.zn = l.g_minlen;
}

/// The initial MTF list: `mtfa[kk] = ii * 16 + jj` from the top down, with
/// `mtfbase[ii]` at the start of each run of 16. With `rebuild`, the values
/// come from the current list instead (`MTFA_SIZE` compaction).
fn mtf_reset(m: &mut Mem<'_>, s: u32, rebuild: bool) {
    let mut kk: i32 = 4095;
    for ii in (0..16i32).rev() {
        for jj in (0..16i32).rev() {
            let v = if rebuild {
                let b = m.r_i32(s + MTFBASE + 4 * ii as u32);
                m.r_u8(s.wrapping_add(MTFA).wrapping_add(b.wrapping_add(jj) as u32))
            } else {
                (ii * 16 + jj) as u8
            };
            m.w_u8(s.wrapping_add(MTFA).wrapping_add(kk as u32), v);
            kk -= 1;
        }
        m.w_i32(s + MTFBASE + 4 * ii as u32, kk + 1);
    }
}

fn run(m: &mut Mem<'_>, s: u32, strm: u32, l: &mut Locals) -> i32 {
    macro_rules! bits {
        ($st:expr, $n:expr) => {{
            m.w_i32(s + STATE, $st);
            match get_bits(m, s, $n) {
                Some(v) => v,
                None => return BZ_OK,
            }
        }};
    }
    let mut pc = match m.r_i32(s + STATE) {
        10 => Pc::Magic1,
        14 => Pc::BlkHdr1,
        24 => Pc::RandBit,
        st @ 25..=27 => Pc::OrigPtr(st),
        28 => Pc::Mapping1,
        29 => Pc::Mapping2,
        30 => Pc::Selector1,
        31 => Pc::Selector2,
        32 => Pc::Selector3,
        33 => Pc::Coding1,
        34 => Pc::Coding2,
        35 => Pc::Coding3,
        st @ (36 | 38 | 40) => Pc::MtfRead(st),
        st @ (37 | 39 | 41) => Pc::MtfMore(st - 1),
        _ => return BZ_OK,
    };
    loop {
        m.step();
        pc = match pc {
            Pc::Magic1 => {
                m.w_i32(s + BLOCK_SIZE_100K, 1);
                let alloc = m.r_u32(strm + BZALLOC);
                let opaque = m.r_u32(strm + OPAQUE);
                if m.r_u32(s + SMALL_DECOMPRESS) != 0 {
                    let n = m.r_i32(s + BLOCK_SIZE_100K).wrapping_mul(100_000);
                    let p = m.call(alloc, &[sx(opaque), sx((n << 1) as u32), 1], &[]).0;
                    m.w_u32(s + LL16, p as u32);
                    let alloc = m.r_u32(strm + BZALLOC);
                    let opaque = m.r_u32(strm + OPAQUE);
                    let n = m.r_i32(s + BLOCK_SIZE_100K).wrapping_mul(100_000);
                    let p = m.call(alloc, &[sx(opaque), sx((n.wrapping_add(1) >> 1) as u32), 1], &[]).0;
                    m.w_u32(s + LL4, p as u32);
                    if m.r_u32(s + LL16) == 0 || m.r_u32(s + LL4) == 0 {
                        return BZ_MEM_ERROR;
                    }
                } else {
                    let n = m.r_i32(s + BLOCK_SIZE_100K).wrapping_mul(400_000);
                    let p = m.call(alloc, &[sx(opaque), sx(n as u32), 1], &[]).0;
                    m.w_u32(s + TT, p as u32);
                    if m.r_u32(s + TT) == 0 {
                        return BZ_MEM_ERROR;
                    }
                }
                Pc::BlkHdr1
            }
            Pc::BlkHdr1 => {
                let uc = bits!(14, 8);
                if uc & 0xff == 0x17 {
                    m.w_i32(s + STATE, 1);
                    return BZ_STREAM_END;
                }
                let n = m.r_i32(s + CURR_BLOCK_NO).wrapping_add(1);
                m.w_i32(s + CURR_BLOCK_NO, n);
                Pc::RandBit
            }
            Pc::RandBit => {
                let v = bits!(24, 1);
                m.w_i32(s + BLOCK_RANDOMISED, v);
                m.w_i32(s + ORIG_PTR, 0);
                Pc::OrigPtr(25)
            }
            Pc::OrigPtr(st) => {
                let uc = bits!(st, 8);
                let v = m.r_i32(s + ORIG_PTR) << 8 | (uc & 0xff);
                m.w_i32(s + ORIG_PTR, v);
                if st < 27 {
                    Pc::OrigPtr(st + 1)
                } else {
                    l.i = 0;
                    Pc::Mapping1Test
                }
            }
            Pc::Mapping1Test => {
                if l.i < 16 {
                    Pc::Mapping1
                } else {
                    for k in 0..256 {
                        m.w_u32(s + IN_USE + 4 * k, 0);
                    }
                    l.i = 0;
                    Pc::Mapping2Outer
                }
            }
            Pc::Mapping1 => {
                let uc = bits!(28, 1);
                let a = s.wrapping_add(IN_USE16).wrapping_add((l.i as u32) << 2);
                m.w_u32(a, u32::from(uc & 0xff == 1));
                l.i = l.i.wrapping_add(1);
                Pc::Mapping1Test
            }
            Pc::Mapping2Outer => {
                if l.i < 16 {
                    let a = s.wrapping_add(IN_USE16).wrapping_add((l.i as u32) << 2);
                    if m.r_u32(a) != 0 {
                        l.j = 0;
                        Pc::Mapping2Inner
                    } else {
                        l.i = l.i.wrapping_add(1);
                        Pc::Mapping2Outer
                    }
                } else {
                    m.call(MAKE_MAPS_D, &[sx(s)], &[]);
                    l.alpha_size = m.r_i32(s + N_IN_USE).wrapping_add(2);
                    Pc::Selector1
                }
            }
            Pc::Mapping2Inner => {
                if l.j < 16 {
                    Pc::Mapping2
                } else {
                    l.i = l.i.wrapping_add(1);
                    Pc::Mapping2Outer
                }
            }
            Pc::Mapping2 => {
                let uc = bits!(29, 1);
                if uc & 0xff == 1 {
                    let k = ((l.i << 4).wrapping_add(l.j) as u32) << 2;
                    m.w_u32(s.wrapping_add(IN_USE).wrapping_add(k), 1);
                }
                l.j = l.j.wrapping_add(1);
                Pc::Mapping2Inner
            }
            Pc::Selector1 => {
                l.n_groups = bits!(30, 3);
                Pc::Selector2
            }
            Pc::Selector2 => {
                l.n_selectors = bits!(31, 15);
                l.i = 0;
                Pc::SelectorOuter
            }
            Pc::SelectorOuter => {
                if l.i < l.n_selectors {
                    l.j = 0;
                    Pc::Selector3
                } else {
                    Pc::SelectorsDone
                }
            }
            Pc::Selector3 => {
                let uc = bits!(32, 1);
                if uc & 0xff != 0 {
                    l.j = l.j.wrapping_add(1);
                    if l.j < 6 {
                        Pc::Selector3
                    } else {
                        return BZ_DATA_ERROR;
                    }
                } else {
                    let a = s.wrapping_add(SELECTOR_MTF).wrapping_add(l.i as u32);
                    m.w_u8(a, l.j as u8);
                    l.i = l.i.wrapping_add(1);
                    Pc::SelectorOuter
                }
            }
            Pc::SelectorsDone => {
                // Undo the MTF on the selectors. `pos` is a byte array on
                // the stack, sized for the 6 groups bzip2 allows.
                let mut pos = [0u8; 8];
                let mut v: u8 = 0;
                while (v as i32) < l.n_groups {
                    m.step();
                    pos[v as usize & 7] = v;
                    v = v.wrapping_add(1);
                }
                l.i = 0;
                while l.i < l.n_selectors {
                    m.step();
                    let a = s.wrapping_add(l.i as u32);
                    let mut v = m.r_u8(a.wrapping_add(SELECTOR_MTF));
                    let tmp = pos[v as usize & 7];
                    while v > 0 {
                        pos[v as usize & 7] = pos[(v - 1) as usize & 7];
                        v -= 1;
                    }
                    pos[0] = tmp;
                    m.w_u8(a.wrapping_add(SELECTOR), tmp);
                    l.i += 1;
                }
                l.t = 0;
                Pc::CodingOuter
            }
            Pc::CodingOuter => {
                if l.t < l.n_groups {
                    Pc::Coding1
                } else {
                    Pc::Tables
                }
            }
            Pc::Coding1 => {
                l.curr = bits!(33, 5);
                l.i = 0;
                Pc::CodingInner
            }
            Pc::CodingInner => {
                if l.i < l.alpha_size {
                    Pc::CodingCheck
                } else {
                    l.t = l.t.wrapping_add(1);
                    Pc::CodingOuter
                }
            }
            Pc::CodingCheck => {
                if l.curr <= 0 || l.curr >= 21 {
                    return BZ_DATA_ERROR;
                }
                Pc::Coding2
            }
            Pc::Coding2 => {
                let uc = bits!(34, 1);
                if uc & 0xff == 0 {
                    let row = (l.t as u32).wrapping_mul(ALPHA);
                    let a = s.wrapping_add(LEN).wrapping_add(row).wrapping_add(l.i as u32);
                    m.w_u8(a, l.curr as u8);
                    l.i = l.i.wrapping_add(1);
                    Pc::CodingInner
                } else {
                    Pc::Coding3
                }
            }
            Pc::Coding3 => {
                let uc = bits!(35, 1);
                l.curr = if uc & 0xff == 0 { l.curr.wrapping_add(1) } else { l.curr.wrapping_sub(1) };
                Pc::CodingCheck
            }
            Pc::Tables => {
                // Huffman decoding tables, one group at a time. The
                // compiler keeps the row offsets in the registers of `i`
                // (t * 1032), `zn` (t * 258) and `nblock` (minLen), so
                // those end with these values until they are set again.
                l.t = 0;
                while l.t < l.n_groups {
                    m.step();
                    let row = (l.t as u32).wrapping_mul(ALPHA);
                    let mut min_len: i32 = 32;
                    let mut max_len: i32 = 0;
                    for k in 0..l.alpha_size {
                        let v = m.r_u8(s.wrapping_add(LEN).wrapping_add(row).wrapping_add(k as u32)) as i32;
                        if max_len < v {
                            max_len = v;
                        }
                        if v < min_len {
                            min_len = v;
                        }
                    }
                    let row4 = s.wrapping_add(row << 2);
                    m.call(
                        HB_CREATE_DECODE_TABLES,
                        &[
                            sx(row4.wrapping_add(LIMIT)),
                            sx(row4.wrapping_add(BASE)),
                            sx(row4.wrapping_add(PERM)),
                            sx(s.wrapping_add(LEN).wrapping_add(row)),
                            sx(min_len as u32),
                            sx(max_len as u32),
                            sx(l.alpha_size as u32),
                        ],
                        &[],
                    );
                    m.w_i32(s.wrapping_add(MIN_LENS).wrapping_add((l.t as u32) << 2), min_len);
                    l.t += 1;
                }
                // `nblockMAX = 100000 * blockSize100k`, the counts cleared.
                l.eob = m.r_i32(s + N_IN_USE).wrapping_add(1);
                l.nblock_max = m.r_i32(s + BLOCK_SIZE_100K).wrapping_mul(100_000);
                l.group_no = -1;
                l.group_pos = 0;
                for k in 0..256 {
                    m.w_u32(s + UNZFTAB + 4 * k, 0);
                }
                l.i = 256;
                mtf_reset(m, s, false);
                l.nblock = 0;
                next_group(m, s, l);
                Pc::MtfRead(36)
            }
            Pc::MtfRead(st) => {
                l.zvec = bits!(st, l.zn);
                Pc::MtfTest(st)
            }
            Pc::MtfMore(st) => {
                l.zj = bits!(st + 1, 1);
                l.zvec = l.zvec << 1 | l.zj;
                Pc::MtfTest(st)
            }
            Pc::MtfTest(st) => {
                let lim = m.r_i32(l.g_limit.wrapping_add((l.zn as u32) << 2));
                if lim < l.zvec {
                    l.zn = l.zn.wrapping_add(1);
                    Pc::MtfMore(st)
                } else {
                    let b = m.r_i32(l.g_base.wrapping_add((l.zn as u32) << 2));
                    let k = (l.zvec.wrapping_sub(b) as u32) << 2;
                    l.next_sym = m.r_i32(l.g_perm.wrapping_add(k));
                    match st {
                        36 | 40 => Pc::Symbol,
                        _ => {
                            if (l.next_sym as u32) < 2 {
                                Pc::Run
                            } else {
                                Pc::RunEnd
                            }
                        }
                    }
                }
            }
            Pc::Symbol => {
                if l.next_sym == l.eob {
                    Pc::EndOfBlock
                } else if l.next_sym == 0 || l.next_sym == 1 {
                    l.es = -1;
                    l.n = 1;
                    Pc::Run
                } else {
                    Pc::Literal
                }
            }
            Pc::Run => {
                if l.next_sym == 0 {
                    l.es = l.es.wrapping_add(l.n);
                } else if l.next_sym == 1 {
                    l.es = l.es.wrapping_add(l.n << 1);
                }
                l.n <<= 1;
                next_group(m, s, l);
                Pc::MtfRead(38)
            }
            Pc::RunEnd => {
                l.es = l.es.wrapping_add(1);
                let b0 = m.r_u32(s + MTFBASE);
                let uc = m.r_u8(s.wrapping_add(MTFA).wrapping_add(b0));
                let uc = m.r_u8(s.wrapping_add(SEQ_TO_UNSEQ).wrapping_add(uc as u32));
                let a = s.wrapping_add(UNZFTAB).wrapping_add((uc as u32) << 2);
                let v = m.r_i32(a).wrapping_add(l.es);
                m.w_i32(a, v);
                let small = m.r_u32(s + SMALL_DECOMPRESS) != 0;
                while l.es > 0 {
                    m.step();
                    l.es -= 1;
                    if small {
                        let p = m.r_u32(s + LL16).wrapping_add((l.nblock as u32) << 1);
                        m.w_u16(p, uc as u16);
                    } else {
                        let p = m.r_u32(s + TT).wrapping_add((l.nblock as u32) << 2);
                        m.w_u32(p, uc as u32);
                    }
                    l.nblock = l.nblock.wrapping_add(1);
                }
                if l.nblock_max < l.nblock {
                    return BZ_DATA_ERROR;
                }
                Pc::Symbol
            }
            Pc::Literal => {
                if l.nblock_max < l.nblock {
                    return BZ_DATA_ERROR;
                }
                let uc = mtf_take(m, s, (l.next_sym as u32).wrapping_sub(1));
                let su = s.wrapping_add(SEQ_TO_UNSEQ).wrapping_add(uc as u32);
                let k = m.r_u8(su);
                let a = s.wrapping_add(UNZFTAB).wrapping_add((k as u32) << 2);
                let v = m.r_i32(a).wrapping_add(1);
                m.w_i32(a, v);
                if m.r_u32(s + SMALL_DECOMPRESS) != 0 {
                    let p = m.r_u32(s + LL16).wrapping_add((l.nblock as u32) << 1);
                    let k = m.r_u8(su);
                    m.w_u16(p, k as u16);
                } else {
                    let p = m.r_u32(s + TT).wrapping_add((l.nblock as u32) << 2);
                    let k = m.r_u8(su);
                    m.w_u32(p, k as u32);
                }
                l.nblock = l.nblock.wrapping_add(1);
                next_group(m, s, l);
                Pc::MtfRead(40)
            }
            Pc::EndOfBlock => return end_of_block(m, s, l),
        };
    }
}

/// The MTF step for a symbol: moves entry `nn` of the list to the front and
/// returns it.
fn mtf_take(m: &mut Mem<'_>, s: u32, mut nn: u32) -> u8 {
    let mtfa = s.wrapping_add(MTFA);
    let uc;
    if nn < 16 {
        let pp = m.r_u32(s + MTFBASE);
        uc = m.r_u8(mtfa.wrapping_add(pp).wrapping_add(nn));
        while nn >= 4 {
            m.step();
            let z = mtfa.wrapping_add(pp).wrapping_add(nn);
            for d in 0..4u32 {
                let v = m.r_u8(z.wrapping_sub(d + 1));
                m.w_u8(z.wrapping_sub(d), v);
            }
            nn -= 4;
        }
        while nn != 0 {
            m.step();
            let z = mtfa.wrapping_add(pp).wrapping_add(nn);
            let v = m.r_u8(z.wrapping_sub(1));
            m.w_u8(z, v);
            nn -= 1;
        }
        m.w_u8(mtfa.wrapping_add(pp), uc);
    } else {
        let mut lno = (nn >> 4) as i32;
        let off = nn & 15;
        let base_l = s.wrapping_add(MTFBASE).wrapping_add((lno as u32) << 2);
        let mut pp = m.r_i32(base_l).wrapping_add(off as i32);
        uc = m.r_u8(mtfa.wrapping_add(pp as u32));
        while m.r_i32(base_l) < pp {
            m.step();
            let v = m.r_u8(mtfa.wrapping_add(pp as u32).wrapping_sub(1));
            m.w_u8(mtfa.wrapping_add(pp as u32), v);
            pp = pp.wrapping_sub(1);
        }
        let v = m.r_i32(base_l).wrapping_add(1);
        m.w_i32(base_l, v);
        let mut bl = base_l;
        while lno > 0 {
            m.step();
            lno -= 1;
            let v = m.r_i32(bl).wrapping_sub(1);
            m.w_i32(bl, v);
            let prev = m.r_i32(bl.wrapping_sub(4));
            let cur = m.r_i32(bl);
            let v = m.r_u8(mtfa.wrapping_add(prev.wrapping_add(15) as u32));
            m.w_u8(mtfa.wrapping_add(cur as u32), v);
            bl = bl.wrapping_sub(4);
        }
        let b0 = m.r_i32(s + MTFBASE).wrapping_sub(1);
        m.w_i32(s + MTFBASE, b0);
        let b0 = m.r_u32(s + MTFBASE);
        m.w_u8(mtfa.wrapping_add(b0), uc);
        if m.r_u32(s + MTFBASE) == 0 {
            mtf_reset(m, s, true);
        }
    }
    uc
}

/// The block is decoded: set up the output state and the inverse BWT, and
/// fetch the first byte.
fn end_of_block(m: &mut Mem<'_>, s: u32, l: &mut Locals) -> i32 {
    m.w_i32(s + STATE_OUT_LEN, 0);
    m.w_u8(s + STATE_OUT_CH, 0);
    m.w_i32(s + CALCULATED_BLOCK_CRC, -1);
    m.w_i32(s + STATE, 2);
    m.w_i32(s + CFTAB, 0);
    for k in 1..=256u32 {
        let v = m.r_u32(s + UNZFTAB + 4 * (k - 1));
        m.w_u32(s + CFTAB + 4 * k, v);
    }
    for k in 1..=256u32 {
        let v = m.r_i32(s + CFTAB + 4 * k).wrapping_add(m.r_i32(s + CFTAB + 4 * (k - 1)));
        m.w_i32(s + CFTAB + 4 * k, v);
    }
    let set_ll4 = |m: &mut Mem<'_>, i: i32, n: i32| {
        let a = m.r_u32(s + LL4).wrapping_add((i >> 1) as u32);
        let b = m.r_u8(a);
        let v = if i & 1 == 0 { (b & 0xf0) as i32 | n } else { n << 4 | (b & 0x0f) as i32 };
        m.w_u8(a, v as u8);
    };
    let get_ll = |m: &mut Mem<'_>, i: u32, signed: bool| -> u32 {
        let half = if signed { ((i as i32) >> 1) as u32 } else { i >> 1 };
        let b = { let p = m.r_u32(s + LL4).wrapping_add(half); m.r_u8(p) } as u32;
        let lo = { let p = m.r_u32(s + LL16).wrapping_add(i << 1); m.r_u16(p) } as u32;
        lo | ((b >> ((i << 2) & 4)) & 0xf) << 16
    };
    if m.r_u32(s + SMALL_DECOMPRESS) != 0 {
        for k in 0..=256u32 {
            let v = m.r_u32(s + CFTAB + 4 * k);
            m.w_u32(s + CFTAB_COPY + 4 * k, v);
        }
        let mut k: i32 = 0;
        while k < l.nblock {
            m.step();
            let p = m.r_u32(s + LL16).wrapping_add((k as u32) << 1);
            let uc = m.r_u8(p) as u32;
            let cc = s.wrapping_add(CFTAB_COPY).wrapping_add(uc << 2);
            let lo = m.r_u16(cc);
            m.w_u16(p, lo);
            let hi = m.r_i32(cc) >> 16;
            set_ll4(m, k, hi);
            let v = m.r_i32(cc).wrapping_add(1);
            m.w_i32(cc, v);
            k += 1;
        }
        // Make the links point forwards.
        l.i = m.r_i32(s + ORIG_PTR);
        l.j = get_ll(m, l.i as u32, true) as i32;
        loop {
            m.step();
            let j = l.j as u32;
            let b = { let p = m.r_u32(s + LL4).wrapping_add((l.j >> 1) as u32); m.r_u8(p) } as u32;
            let p = m.r_u32(s + LL16).wrapping_add(j << 1);
            let lo = m.r_u16(p) as u32;
            m.w_u16(p, l.i as u16);
            let tmp = lo | ((b >> ((j << 2) & 4)) & 0xf) << 16;
            set_ll4(m, l.j, l.i >> 16);
            let orig = m.r_i32(s + ORIG_PTR);
            l.i = l.j;
            l.j = tmp as i32;
            if l.i == orig {
                break;
            }
        }
        m.w_i32(s + T_POS, l.i);
        m.w_i32(s + NBLOCK_USED, 0);
        let get_small = |m: &mut Mem<'_>| {
            let tpos = m.r_u32(s + T_POS);
            let k0 = m.call(INDEX_INTO_F, &[sx(tpos), sx(s + CFTAB)], &[]).0 as u32;
            m.w_u32(s + K0, k0);
            let tpos = m.r_u32(s + T_POS);
            let v = get_ll(m, tpos, false);
            m.w_u32(s + T_POS, v);
            let n = m.r_i32(s + NBLOCK_USED).wrapping_add(1);
            m.w_i32(s + NBLOCK_USED, n);
        };
        if m.r_u32(s + BLOCK_RANDOMISED) != 0 {
            m.w_i32(s + R_N_TO_GO, 0);
            get_small(m);
            rand_mask(m, s);
        } else {
            get_small(m);
        }
    } else {
        l.i = 0;
        while l.i < l.nblock {
            m.step();
            let tt = m.r_u32(s + TT);
            let uc = m.r_u8(tt.wrapping_add((l.i as u32) << 2)) as u32;
            let cf = s.wrapping_add(CFTAB).wrapping_add(uc << 2);
            let p = tt.wrapping_add((m.r_u32(cf)) << 2);
            let v = m.r_u32(p) | (l.i as u32) << 8;
            m.w_u32(p, v);
            let v = m.r_i32(cf).wrapping_add(1);
            m.w_i32(cf, v);
            l.i += 1;
        }
        let orig = m.r_u32(s + ORIG_PTR);
        let v = { let p = m.r_u32(s + TT).wrapping_add(orig << 2); m.r_u32(p) } >> 8;
        m.w_u32(s + T_POS, v);
        m.w_i32(s + NBLOCK_USED, 0);
        let get_fast = |m: &mut Mem<'_>| {
            let tpos = m.r_u32(s + T_POS);
            let v = { let p = m.r_u32(s + TT).wrapping_add(tpos << 2); m.r_u32(p) };
            m.w_u32(s + T_POS, v);
            let k0 = m.r_u8(s + T_POS);
            m.w_u32(s + K0, k0 as u32);
            let v = m.r_u32(s + T_POS) >> 8;
            m.w_u32(s + T_POS, v);
            let n = m.r_i32(s + NBLOCK_USED).wrapping_add(1);
            m.w_i32(s + NBLOCK_USED, n);
        };
        if m.r_u32(s + BLOCK_RANDOMISED) != 0 {
            m.w_i32(s + R_N_TO_GO, 0);
            get_fast(m);
            rand_mask(m, s);
        } else {
            get_fast(m);
        }
    }
    BZ_OK
}

/// `BZ_RAND_UPD_MASK` and `k0 ^= BZ_RAND_MASK`, with the game's `rand()`.
fn rand_mask(m: &mut Mem<'_>, s: u32) {
    if m.r_i32(s + R_N_TO_GO) == 0 {
        let r = m.call(RAND, &[], &[]).0 as i32;
        m.w_i32(s + R_N_TO_GO, r.wrapping_rem(904).wrapping_add(48));
    }
    let v = m.r_i32(s + R_N_TO_GO).wrapping_sub(1);
    m.w_i32(s + R_N_TO_GO, v);
    let mask = u32::from(m.r_i32(s + R_N_TO_GO) == 1);
    let k0 = m.r_u32(s + K0) ^ mask;
    m.w_u32(s + K0, k0);
}

pub(super) fn run_2a13c0(g: &mut dyn Guest, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
    let m = &mut Mem::with_args(g, int, float);
    let s = int[0] as u32;
    (sx(decompress_2a13c0(m, s) as u32), Ps2F32::ZERO)
}
