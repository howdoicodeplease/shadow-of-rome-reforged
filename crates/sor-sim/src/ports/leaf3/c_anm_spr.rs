//! `c_anm_spr`: `classANM_SPR`, the 2D sprite animator. It owns an
//! animation file (header, sequence table, pattern list) and 32 playback
//! works of 0x3c bytes at +0x82c.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Offset of the first playback work.
const WORK_BASE: u32 = 0x82c;
/// Size of one playback work.
const WORK_SIZE: u32 = 0x3c;
/// Number of playback works.
const WORK_NUM: i32 = 32;
/// Capacity of the pattern-pointer list.
const PATTERN_MAX: u32 = 310;

/// Address of playback work `n` (no bounds check, as the original).
fn work_addr(this: u32, n: i32) -> u32 {
    this.wrapping_add((n as u32).wrapping_mul(WORK_SIZE))
        .wrapping_add(WORK_BASE)
}

/// `classANM_SPR::set_work_rgba(unsigned char, unsigned int)` at 0x335350.
///
/// Sets the colour of an active work. Returns 0, or -1 when `work_no` is
/// out of range or the work is idle.
pub fn anm_spr_set_work_rgba(g: &mut dyn Guest, this: u32, work_no: u8, rgba: u32) -> i32 {
    if (work_no as i32) < WORK_NUM {
        let w = work_addr(this, work_no as i32);
        if g.read_u8(w) != 0 {
            g.write_u32(w.wrapping_add(0x18), rgba);
            return 0;
        }
    }
    -1
}

pub fn anm_spr_set_work_rgba_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = anm_spr_set_work_rgba(g, i[0] as u32, i[1] as u8, i[2] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classANM_SPR::get_work_seq_attr(int)` at 0x335390.
///
/// Returns the sub-sequence attribute (high nibble of the attribute byte)
/// of the sequence entry an active work is playing, or -1.
pub fn anm_spr_get_work_seq_attr(g: &mut dyn Guest, this: u32, work_no: i32) -> i32 {
    if work_no < WORK_NUM {
        let w = work_addr(this, work_no);
        if g.read_u8(w) != 0 {
            let seq = g.read_u32(w.wrapping_add(0x38));
            return ((g.read_u8(seq.wrapping_add(3)) >> 4) & 0xf) as i32;
        }
    }
    -1
}

pub fn anm_spr_get_work_seq_attr_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = anm_spr_get_work_seq_attr(g, i[0] as u32, i[1] as i32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classANM_SPR::work_kill(int)` at 0x3354f0.
///
/// Stops work `work_no`, or every work when it is negative. Returns how
/// many works were active.
pub fn anm_spr_work_kill(g: &mut dyn Guest, this: u32, work_no: i32) -> i32 {
    let (stt, end) = if work_no < 0 {
        (0, WORK_NUM - 1)
    } else if work_no < WORK_NUM {
        (work_no, work_no)
    } else {
        (-1, -1)
    };
    let mut killed = 0;
    if stt >= 0 {
        for n in stt..=end {
            let w = work_addr(this, n);
            if g.read_u8(w) != 0 {
                g.write_u8(w, 0);
                killed += 1;
            }
        }
    }
    killed
}

pub fn anm_spr_work_kill_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = anm_spr_work_kill(g, i[0] as u32, i[1] as i32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classANM_SPR::tex_data_set(classTEX_HANDLE*)` at 0x335950.
///
/// Attaches a texture handle (+8). Returns 1, or 0 for a null handle.
pub fn anm_spr_tex_data_set(g: &mut dyn Guest, this: u32, tex: u32) -> i32 {
    if tex == 0 {
        return 0;
    }
    g.write_u32(this.wrapping_add(8), tex);
    1
}

pub fn anm_spr_tex_data_set_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = anm_spr_tex_data_set(g, i[0] as u32, i[1] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classANM_SPR::anm_data_set(void*)` at 0x335970.
///
/// Attaches an animation file: header (+0), sequence table (+4, 8-byte
/// entries after the 8-byte header), pattern pointers (+0x24, at most
/// 310; each pattern is a count followed by 20-byte sprites), then splits
/// the sequence into sub-sequences at entries whose attribute high nibble
/// is set (`ANM_SUB_SEQ_INFO` at +0x500). Returns 1, or 0 for a null file.
pub fn anm_spr_anm_data_set(g: &mut dyn Guest, this: u32, ptn: u32) -> i32 {
    if ptn == 0 {
        return 0;
    }
    g.write_u32(this, ptn);
    let head = g.read_u32(this);
    let seq_num = g.read_u16(head.wrapping_add(6)) as u32;
    g.write_u32(this.wrapping_add(32), seq_num);
    let mut p = ptn.wrapping_add(8);
    if g.read_u32(this.wrapping_add(32)) != 0 {
        g.write_u32(this.wrapping_add(4), p);
    }
    let head = g.read_u32(this);
    let seq_num = g.read_u32(this.wrapping_add(32));
    let pat_num = g.read_u16(head.wrapping_add(4)) as u32;
    g.write_u32(this.wrapping_add(28), pat_num);
    p = p.wrapping_add(seq_num << 3);
    if g.read_u32(this.wrapping_add(28)) > PATTERN_MAX {
        g.write_u32(this.wrapping_add(28), PATTERN_MAX);
    }

    if g.read_u32(this.wrapping_add(28)) != 0 {
        let mut i = 0u32;
        loop {
            let slot = this.wrapping_add(36).wrapping_add(i << 2);
            g.write_u32(slot, p);
            let pat = g.read_u32(slot);
            i = i.wrapping_add(1);
            let n = g.read_u32(this.wrapping_add(28));
            let sprites = g.read_u32(pat);
            p = p.wrapping_add(4).wrapping_add(sprites.wrapping_mul(20));
            if i >= n {
                break;
            }
        }
    }

    if g.read_u32(this.wrapping_add(32)) != 0 {
        let mut entry = g.read_u32(this.wrapping_add(4));
        let mut frame_old = 0u32;
        let mut cnt = 0u32;
        g.write_u16(this.wrapping_add(1280), 0);
        let mut seq_num = g.read_u32(this.wrapping_add(32));
        let mut i = 0u32;
        while i < seq_num {
            let attr = (g.read_u8(entry.wrapping_add(3)) >> 4) & 0xf;
            if attr != 0 || i == seq_num.wrapping_sub(1) {
                let info = this.wrapping_add(cnt << 1);
                g.write_u16(info.wrapping_add(1282), frame_old as u16);
                g.write_u16(
                    info.wrapping_add(1346),
                    i.wrapping_sub(frame_old).wrapping_add(1) as u16,
                );
                let a = g.read_u8(entry.wrapping_add(3));
                frame_old = i.wrapping_add(1);
                g.write_u8(this.wrapping_add(cnt).wrapping_add(1410), a);
                cnt = cnt.wrapping_add(1);
            }
            seq_num = g.read_u32(this.wrapping_add(32));
            i = i.wrapping_add(1);
            entry = entry.wrapping_add(8);
        }
        g.write_u16(this.wrapping_add(1280), cnt as u16);
    }
    1
}

pub fn anm_spr_anm_data_set_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = anm_spr_anm_data_set(g, i[0] as u32, i[1] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classANM_SPR::init()` at 0x335ac0.
///
/// Detaches the animation file, texture and TSQ headers, clears the
/// pattern list and sub-sequence counters, and stops all 32 works.
/// Returns 0.
pub fn anm_spr_init(g: &mut dyn Guest, this: u32) -> i32 {
    g.write_u32(this, 0);
    g.write_u32(this.wrapping_add(4), 0);
    g.write_u32(this.wrapping_add(8), 0);
    g.write_u32(this.wrapping_add(28), 0);
    g.write_u16(this.wrapping_add(1280), 0);
    // Pattern list: 38 unrolled rounds of 8 words, then 6 more words
    // (+0x24..+0x4fc).
    let mut k = 0u32;
    while k < 304 {
        for j in 0..8 {
            g.write_u32(this.wrapping_add(36 + (k + j) * 4), 0);
        }
        k += 8;
    }
    for j in 0..6 {
        g.write_u32(this.wrapping_add(36 + (k + j) * 4), 0);
    }
    g.write_u32(this.wrapping_add(12), 0);
    g.write_u16(this.wrapping_add(1442), 0);
    g.write_u32(this.wrapping_add(16), 0);
    g.write_u16(this.wrapping_add(1604), 0);
    g.write_u32(this.wrapping_add(20), 0);
    g.write_u16(this.wrapping_add(1766), 0);
    g.write_u32(this.wrapping_add(24), 0);
    g.write_u16(this.wrapping_add(1928), 0);
    for n in 0..WORK_NUM {
        g.write_u8(work_addr(this, n), 0);
    }
    0
}

pub fn anm_spr_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = anm_spr_init(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classANM_SPR::get_spr_gp_size(int*, unsigned int, unsigned int, int)`
/// at 0x334a40.
///
/// Computes the bounding box `size = {x0, y0, w, h}` of pattern `id`
/// (one sprite `parts_no`, or all of them when it is out of range), in
/// texture pixels; with `attr` bit 2 the box is relative to the texture
/// centre. Returns 1, or 0 (and a zero box) when the pattern is missing.
pub fn anm_spr_get_spr_gp_size(
    g: &mut dyn Guest,
    this: u32,
    size: u32,
    id: u32,
    attr: u32,
    parts_no: i32,
) -> i32 {
    let ok = 'found: {
        let head = g.read_u32(this);
        if head == 0 {
            break 'found false;
        }
        if id >= g.read_u16(head.wrapping_add(4)) as u32 || id >= PATTERN_MAX {
            break 'found false;
        }
        let slot = this.wrapping_add(id << 2).wrapping_add(36);
        if g.read_u32(slot) == 0 {
            break 'found false;
        }
        g.write_u32(size.wrapping_add(4), 0xffff);
        g.write_u32(size, 0xffff);
        g.write_u32(size.wrapping_add(12), (-0xffff_i32) as u32);
        g.write_u32(size.wrapping_add(8), (-0xffff_i32) as u32);
        let pat = g.read_u32(slot);
        let spr_num = g.read_i32(pat);
        let (cx, cy) = if attr & 4 != 0 {
            let head = g.read_u32(this);
            let tex = g.read_u16(head.wrapping_add(2)) as i32;
            (
                ((((tex >> 2) & 0x1f) + 1) << 5) >> 1,
                ((((tex >> 7) & 0x1f) + 1) << 5) >> 1,
            )
        } else {
            (0, 0)
        };
        let (stt, end) = if parts_no < 0 || parts_no >= spr_num {
            (0, spr_num)
        } else {
            (parts_no, parts_no.wrapping_add(1))
        };
        let mut sp = pat
            .wrapping_add(4)
            .wrapping_add((stt as u32).wrapping_mul(20));
        let mut i = stt;
        while i < end {
            let hi = g.read_u16(sp.wrapping_add(4)) as i32;
            let u = g.read_u8(sp.wrapping_add(2)) as i32;
            let v = g.read_u8(sp.wrapping_add(3)) as i32;
            let x = u.wrapping_add((hi & 3) << 8).wrapping_sub(cx);
            let y = v.wrapping_add(((hi >> 2) & 3) << 8).wrapping_sub(cy);
            if x < g.read_i32(size) {
                g.write_u32(size, x as u32);
            }
            if y < g.read_i32(size.wrapping_add(4)) {
                g.write_u32(size.wrapping_add(4), y as u32);
            }
            let w = (g.read_i16(sp.wrapping_add(8)) as i32).wrapping_add(x);
            let h = (g.read_i16(sp.wrapping_add(10)) as i32).wrapping_add(y);
            if g.read_i32(size.wrapping_add(8)) < w {
                g.write_u32(size.wrapping_add(8), w as u32);
            }
            if g.read_i32(size.wrapping_add(12)) < h {
                g.write_u32(size.wrapping_add(12), h as u32);
            }
            i = i.wrapping_add(1);
            sp = sp.wrapping_add(20);
        }
        let x1 = g.read_u32(size.wrapping_add(8));
        let x0 = g.read_u32(size);
        g.write_u32(size.wrapping_add(8), x1.wrapping_sub(x0));
        let y0 = g.read_u32(size.wrapping_add(4));
        let y1 = g.read_u32(size.wrapping_add(12));
        g.write_u32(size.wrapping_add(12), y1.wrapping_sub(y0));
        true
    };
    if !ok {
        g.write_u32(size.wrapping_add(12), 0);
        g.write_u32(size.wrapping_add(8), 0);
        g.write_u32(size.wrapping_add(4), 0);
        g.write_u32(size, 0);
    }
    ok as i32
}

pub fn anm_spr_get_spr_gp_size_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = anm_spr_get_spr_gp_size(
        g,
        i[0] as u32,
        i[1] as u32,
        i[2] as u32,
        i[3] as u32,
        i[4] as i32,
    );
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classANM_SPR::work_move(int)` at 0x335580.
///
/// Advances one work (or all when `work_no` is negative) by a frame:
/// when its timer (+0x34) runs out it steps to the next sequence entry
/// (+0x38, `mPtn_no` +0x30); at the end of a sub-sequence (+0x2c top,
/// +0x2e length) the entry's attribute nibble decides: 4 loops, 8 stops
/// the work, 12 holds the last frame. Works with `mAttr` bit 0 (+0xc)
/// are paused. Returns the number of active works for `work_no < 0`,
/// otherwise the end-of-sequence attribute reached this frame (0 if
/// none).
pub fn anm_spr_work_move(g: &mut dyn Guest, this: u32, work_no: i32) -> i32 {
    let (stt, end) = if work_no < 0 {
        (0, WORK_NUM)
    } else if work_no < WORK_NUM {
        (work_no, work_no + 1)
    } else {
        (-1, -1)
    };
    let mut eos = 0i32;
    let mut cnt = 0i32;
    if stt >= 0 {
        for n in stt..end {
            let w = work_addr(this, n);
            if g.read_u8(w) == 0 {
                continue;
            }
            cnt += 1;
            if g.read_u32(w.wrapping_add(12)) & 1 != 0 {
                continue;
            }
            let t = g.read_u32(w.wrapping_add(52)).wrapping_sub(1);
            g.write_u32(w.wrapping_add(52), t);
            if (t as i32) >= 0 {
                continue;
            }
            let p = g.read_u16(w.wrapping_add(48)).wrapping_add(1);
            g.write_u16(w.wrapping_add(48), p);
            let top = g.read_u16(w.wrapping_add(44));
            let num = g.read_u16(w.wrapping_add(46)) as i32;
            let now = g.read_u16(w.wrapping_add(48)) as i32;
            if now < top as i32 + num {
                let ptn = g.read_u32(w.wrapping_add(56)).wrapping_add(8);
                g.write_u32(w.wrapping_add(56), ptn);
                let ptn = g.read_u32(w.wrapping_add(56));
                let time = g.read_u8(ptn.wrapping_add(2));
                g.write_u32(w.wrapping_add(52), time as u32);
                let ptn = g.read_u32(w.wrapping_add(56));
                let spr = g.read_u16(ptn);
                g.write_u16(w.wrapping_add(50), spr);
                continue;
            }
            let hold = if g.read_u32(w.wrapping_add(12)) & 1 != 0 {
                true
            } else {
                let ptn = g.read_u32(w.wrapping_add(56));
                match (g.read_u8(ptn.wrapping_add(3)) >> 4) & 0xf {
                    4 => {
                        g.write_u16(w.wrapping_add(48), top);
                        let num = g.read_u16(w.wrapping_add(46)) as u32;
                        let ptn = g.read_u32(w.wrapping_add(56));
                        g.write_u32(w.wrapping_add(56), ptn.wrapping_sub(num << 3));
                        let ptn = g.read_u32(w.wrapping_add(56));
                        let time = g.read_u8(ptn.wrapping_add(2));
                        g.write_u32(w.wrapping_add(52), time as u32);
                        false
                    }
                    8 => {
                        g.write_u8(w, 0);
                        false
                    }
                    12 => true,
                    _ => false,
                }
            };
            if hold {
                let t = g.read_u32(w.wrapping_add(52)).wrapping_add(1);
                g.write_u32(w.wrapping_add(52), t);
                let p = g.read_u16(w.wrapping_add(48)).wrapping_sub(1);
                g.write_u16(w.wrapping_add(48), p);
            }
            let ptn = g.read_u32(w.wrapping_add(56));
            eos = ((g.read_u8(ptn.wrapping_add(3)) >> 4) & 0xf) as i32;
        }
    }
    if work_no < 0 {
        cnt
    } else {
        eos
    }
}

pub fn anm_spr_work_move_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = anm_spr_work_move(g, i[0] as u32, i[1] as i32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// Starts work `w` on a sub-sequence: active, frame range from the
/// sub-sequence table at `info` (`m_frame_top` +2, `m_frame_num` +0x42,
/// indexed by `sub_seq_no`), current frame at the top, attributes.
fn work_start_sub_seq(g: &mut dyn Guest, w: u32, info: u32, sub_seq_no: i32, attr: u32) {
    let e = info.wrapping_add((sub_seq_no as u32).wrapping_mul(2));
    g.write_u8(w, 1);
    let top = g.read_u16(e.wrapping_add(2));
    g.write_u16(w.wrapping_add(44), top);
    let num = g.read_u16(e.wrapping_add(66));
    g.write_u16(w.wrapping_add(46), num);
    let top = g.read_u16(w.wrapping_add(44));
    g.write_u16(w.wrapping_add(48), top);
    g.write_u32(w.wrapping_add(12), attr);
}

/// `classANM_SPR::work_set(int, unsigned int, int, int, int, int,
/// unsigned int, int, int)` at 0x335750.
///
/// Starts sub-sequence `sub_seq_no` on the first free work. With `attr`
/// bit 1 the sequence comes from TSQ header `attr >> 8` (0..3) instead
/// of the animation file; with no sequence table, `sub_seq_no` is used as
/// a sprite group directly. Sets position, priority, colour and scale.
/// Returns the work number, or -1.
#[allow(clippy::too_many_arguments)] // matches the original signature
pub fn anm_spr_work_set(
    g: &mut dyn Guest,
    this: u32,
    sub_seq_no: i32,
    attr: u32,
    pos_x: i32,
    pos_y: i32,
    pos_z: i32,
    ot: i32,
    rgba: u32,
    scale_x: i32,
    scale_y: i32,
) -> i32 {
    let Some(n) = (0..WORK_NUM).find(|&n| g.read_u8(work_addr(this, n)) == 0) else {
        return -1;
    };
    let w = work_addr(this, n);
    let tsq = if attr & 2 != 0 {
        (attr >> 8) as i32
    } else {
        -1
    };
    let mut ret = -1;
    if tsq < 0 {
        if g.read_u32(this.wrapping_add(4)) == 0 {
            g.write_u8(w, 1);
            ret = n;
            g.write_u32(w.wrapping_add(12), attr);
            g.write_u16(w.wrapping_add(50), sub_seq_no as u16);
        } else if sub_seq_no < g.read_i16(this.wrapping_add(1280)) as i32 {
            ret = n;
            work_start_sub_seq(g, w, this.wrapping_add(1280), sub_seq_no, attr);
            let top = g.read_u16(w.wrapping_add(44)) as u32;
            let seq = g.read_u32(this.wrapping_add(4));
            g.write_u32(w.wrapping_add(56), seq.wrapping_add(top << 3));
            let seq_num = g.read_u32(this.wrapping_add(32));
            g.write_u16(w.wrapping_add(36), seq_num as u16);
            let ptn = g.read_u32(w.wrapping_add(56));
            let spr = g.read_u16(ptn);
            g.write_u16(w.wrapping_add(50), spr);
        }
    } else if tsq < 4 {
        let info = this.wrapping_add((tsq as u32) * 162).wrapping_add(1442);
        if sub_seq_no < g.read_i16(info) as i32 {
            let slot = this.wrapping_add((tsq as u32) << 2).wrapping_add(12);
            if g.read_u32(slot) != 0 {
                ret = n;
                work_start_sub_seq(g, w, info, sub_seq_no, attr);
                let top = g.read_u16(w.wrapping_add(44)) as u32;
                let hdr = g.read_u32(slot);
                g.write_u32(
                    w.wrapping_add(56),
                    (top << 3).wrapping_add(hdr).wrapping_add(4),
                );
                let hdr = g.read_u32(slot);
                let seq_num = g.read_u16(hdr.wrapping_add(2));
                g.write_u16(w.wrapping_add(36), seq_num);
                let ptn = g.read_u32(w.wrapping_add(56));
                let spr = g.read_u16(ptn);
                g.write_u16(w.wrapping_add(50), spr);
            }
        }
    }
    if ret < 0 {
        return ret;
    }
    if g.read_u32(w.wrapping_add(12)) & 1 != 0 {
        g.write_u32(w.wrapping_add(52), 0);
    } else {
        let ptn = g.read_u32(w.wrapping_add(56));
        let time = g.read_u8(ptn.wrapping_add(2));
        g.write_u32(w.wrapping_add(52), time as u32);
    }
    g.write_u16(w.wrapping_add(4), pos_x as u16);
    g.write_u16(w.wrapping_add(6), pos_y as u16);
    g.write_u32(w.wrapping_add(8), pos_z as u32);
    g.write_u32(w.wrapping_add(20), ot as u32);
    g.write_u32(w.wrapping_add(24), rgba);
    g.write_u32(w.wrapping_add(28), scale_x as u32);
    g.write_u32(w.wrapping_add(32), scale_y as u32);
    ret
}

pub fn anm_spr_work_set_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = anm_spr_work_set(
        g,
        i[0] as u32,
        i[1] as i32,
        i[2] as u32,
        i[3] as i32,
        i[4] as i32,
        i[5] as i32,
        i[6] as i32,
        i[7] as u32,
        i[8] as i32,
        i[9] as i32,
    );
    (r as i64 as u64, Ps2F32::ZERO)
}
