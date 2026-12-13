//! `c_event`: `classEVENT`, the cutscene/event script interpreter.
//!
//! Each `ev_*` handler runs one script command. `mpProc` (+0x2b0) points at
//! the command byte; handlers step over it and their operands, and return
//! 1 to continue, 2 to stop the script for a scene jump, or 0 to wait.
//!
//! Fields used here: flags (+0x284; 0x1 = waiting, 0x802 = skipping),
//! return address (+0x2b4), current work object (+0x2b8), work table of
//! object pointers (+0x2c0), event frame (+0x2a0, half) and the wait
//! counter (+0x2bc, half).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

const FLAGS: u32 = 0x284;
const PROC: u32 = 0x2b0;
const RET_PROC: u32 = 0x2b4;
const WORK: u32 = 0x2b8;
const WAIT: u32 = 0x2bc;
const WORK_TBL: u32 = 0x2c0;
const FRAME: u32 = 0x2a0;
/// Flags set while the event is being skipped; most visual commands do
/// nothing then.
const SKIPPING: u32 = 0x802;
const WAITING: u32 = 0x1;
/// Remaining-frames counter, decremented on each waiting frame.
const REMAIN: u32 = 0x3bc;

/// Global scene-transition request block.
const REQ_STORY_TELOP: u32 = 0x4be2d9;
const REQ_MOVIE_NO: u32 = 0x4be2da;
const REQ_MOVIE_ARG: u32 = 0x4be2de;
const REQ_SCENE: u32 = 0x4be2e0;
const REQ_EVENT_SUB: u32 = 0x4be2e6;
const REQ_JUMP_NO: u32 = 0x4be2ea;
const REQ_EVENT_NO: u32 = 0x4be2ec;
const REQ_AREA: u32 = 0x4be2f5;
const REQ_EVENT_AREA: u32 = 0x4be2f6;
const REQ_RESULT: u32 = 0x4be2fe;
const REQ_CPSAVE: u32 = 0x4be2ff;
const REQ_STORY: u32 = 0x4be300;

/// Script table (`count` word, pointer array) used by `ev_script_call`.
const SCRIPT_COUNT: u32 = 0x4bfa04;
const SCRIPT_TBL: u32 = 0x4bf9e4;
/// Camera table used by `ev_camera`.
const CAMERA_COUNT: u32 = 0x4bfb2c;
const CAMERA_TBL: u32 = 0x4bfa8c;

fn field(ev: u32, off: u32) -> u32 {
    ev.wrapping_add(off)
}

/// `mpProc++` (load, add, store).
fn proc_skip(g: &mut dyn Guest, ev: u32, n: u32) {
    let p = g.read_u32(field(ev, PROC));
    g.write_u32(field(ev, PROC), p.wrapping_add(n));
}

/// `*mpProc++`.
fn proc_byte(g: &mut dyn Guest, ev: u32) -> u8 {
    let p = g.read_u32(field(ev, PROC));
    g.write_u32(field(ev, PROC), p.wrapping_add(1));
    g.read_u8(p)
}

/// Little-endian half from two script bytes at `p`.
fn le16(g: &mut dyn Guest, p: u32) -> u16 {
    let hi = g.read_u8(p.wrapping_add(1)) as u16;
    let lo = g.read_u8(p) as u16;
    lo | hi << 8
}

/// The little-endian half at `mpProc` (not consumed).
fn proc_peek16(g: &mut dyn Guest, ev: u32) -> u16 {
    let p = g.read_u32(field(ev, PROC));
    le16(g, p)
}

fn set_flags(g: &mut dyn Guest, ev: u32, bits: u32) {
    let f = g.read_u32(field(ev, FLAGS));
    g.write_u32(field(ev, FLAGS), f | bits);
}

fn skipping(g: &mut dyn Guest, ev: u32) -> bool {
    g.read_u32(field(ev, FLAGS)) & SKIPPING != 0
}

fn work_slot(ev: u32, n: u32) -> u32 {
    ev.wrapping_add(n << 2).wrapping_add(WORK_TBL)
}

/// `classEVENT::ev_camera_sub(_EVCAM_DATA*, unsigned char*)` at 0x2a7b80.
///
/// Evaluates one camera channel at the current event frame (+0x2a6). The
/// channel's key list (`count` at +0xc, 24-byte keys at `base + [+8]`) is
/// searched for the keys around the frame; the value (+4) is then held
/// (key mode 1), linearly interpolated (2) or Hermite-interpolated using
/// the keys' tangents (3). Outside the key range the nearest key's value
/// is used.
pub fn event_ev_camera_sub(g: &mut dyn Guest, ev: u32, cam: u32, base: u32) {
    let count = g.read_u32(cam.wrapping_add(12));
    if count == 0 {
        g.write_u32(cam.wrapping_add(4), 0);
        return;
    }
    let ofs = g.read_u32(cam.wrapping_add(8));
    let t = g.read_u16(field(ev, 678)) as i32;
    let mut next: u32 = 0;
    let mut prev: u32 = 0;
    let mut key = base.wrapping_add(ofs);
    for _ in 0..count {
        let kt = g.read_u16(key) as i32;
        if kt == t {
            prev = key;
            break;
        }
        if kt < t {
            prev = key;
        } else if t < kt {
            next = key;
            break;
        }
        key = key.wrapping_add(24);
    }
    if prev != 0 && next != 0 {
        match g.read_u16(prev.wrapping_add(2)) {
            1 => {
                // lwc1/swc1: a register move, so the bits pass unchanged.
                let v = g.read_u32(prev.wrapping_add(4));
                g.write_u32(cam.wrapping_add(4), v);
            }
            2 => {
                let t0 = g.read_u16(prev) as i32;
                let t1 = g.read_u16(next) as i32;
                let v0 = g.read_f32(prev.wrapping_add(4));
                let v1 = g.read_f32(next.wrapping_add(4));
                let num = Ps2F32::from_i32(t.wrapping_sub(t0));
                let d = v1 - v0;
                let den = Ps2F32::from_i32(t1.wrapping_sub(t0));
                let s = num / den;
                g.write_f32(cam.wrapping_add(4), v0 + s * d);
            }
            3 => {
                let one = Ps2F32::ONE;
                let three = Ps2F32::from_bits(0x4040_0000);
                let t0 = g.read_u16(prev) as i32;
                let t1 = g.read_u16(next) as i32;
                let p0 = g.read_f32(prev.wrapping_add(4));
                let out0 = g.read_f32(prev.wrapping_add(20));
                let num = Ps2F32::from_i32(t.wrapping_sub(t0));
                let den = Ps2F32::from_i32(t1.wrapping_sub(t0));
                let s = num / den;
                let r = one - s;
                let p1 = g.read_f32(next.wrapping_add(4));
                let in1 = g.read_f32(next.wrapping_add(16));
                let c0 = out0 + p0;
                let r2 = r * r;
                let c1 = in1 + p1;
                let b1 = three * s * r2;
                let acc = c0 * b1;
                let b0 = r * r2;
                let s2 = s * s;
                let part = p0.mul_add(b0, acc);
                let b2 = r * (three * s2);
                let acc = c1 * b2 + part;
                let b3 = s * s2;
                g.write_f32(cam.wrapping_add(4), p1.mul_add(b3, acc));
            }
            _ => {}
        }
    } else if prev == 0 {
        let v = g.read_u32(next.wrapping_add(4));
        g.write_u32(cam.wrapping_add(4), v);
    } else if next == 0 {
        let v = g.read_u32(prev.wrapping_add(4));
        g.write_u32(cam.wrapping_add(4), v);
    }
}

pub fn event_ev_camera_sub_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    event_ev_camera_sub(g, i[0] as u32, i[1] as u32, i[2] as u32);
    (0, Ps2F32::ZERO)
}

/// Declares a `_run` adapter for an `fn(&mut dyn Guest, u32) -> i32` handler.
macro_rules! handler_run {
    ($run:ident, $f:ident) => {
        pub fn $run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
            let r = $f(g, i[0] as u32);
            (r as i64 as u64, Ps2F32::ZERO)
        }
    };
}

/// `classEVENT::ev_roll_jmp()` at 0x2a82e0: requests the staff roll (flag
/// 0x10000) and stops the script.
pub fn event_ev_roll_jmp(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    set_flags(g, ev, 0x10000);
    2
}
handler_run!(event_ev_roll_jmp_run, event_ev_roll_jmp);

/// `classEVENT::ev_camera_spd()` at 0x2a8310: sets the camera speed (+0x3c0)
/// from a 16-bit operand.
pub fn event_ev_camera_spd(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let v = proc_peek16(g, ev);
    g.write_u16(field(ev, 0x3c0), v);
    proc_skip(g, ev, 2);
    1
}
handler_run!(event_ev_camera_spd_run, event_ev_camera_spd);

/// `classEVENT::ev_parent_set()` at 0x2a83c0: attaches work object `b` to
/// work object `a` (the child's parent pointer at +0x6b0 is set to the
/// parent's +0x50 matrix).
pub fn event_ev_parent_set(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let a = proc_byte(g, ev) as u32;
    let child = g.read_u32(work_slot(ev, a));
    let b = proc_byte(g, ev) as u32;
    let parent = g.read_u32(work_slot(ev, b));
    g.write_u32(child.wrapping_add(1712), parent.wrapping_add(80));
    1
}
handler_run!(event_ev_parent_set_run, event_ev_parent_set);

/// `classEVENT::ev_status_set()` at 0x2a8420: sets (op 3 nonzero) or clears
/// the bits `mask` of status byte `n` (+0x380 + n).
pub fn event_ev_status_set(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let n = proc_byte(g, ev) as u32;
    let mask = proc_byte(g, ev);
    let set = proc_byte(g, ev);
    let at = ev.wrapping_add(n).wrapping_add(896);
    let v = g.read_u8(at);
    g.write_u8(at, if set == 0 { v & !mask } else { v | mask });
    1
}
handler_run!(event_ev_status_set_run, event_ev_status_set);

/// `classEVENT::ev_se_call()` at 0x2a8570: queues a sound effect (16-bit id,
/// 32-bit parameter) unless skipping. Queue count at +0x3c8, parameters at
/// +0x3d0, ids at +0x450.
pub fn event_ev_se_call(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let p = g.read_u32(field(ev, PROC));
    let id = le16(g, p);
    g.write_u32(field(ev, PROC), p.wrapping_add(2));
    let p = g.read_u32(field(ev, PROC));
    let flags = g.read_u32(field(ev, FLAGS));
    let b1 = g.read_u8(p.wrapping_add(1)) as u32;
    let b2 = g.read_u8(p.wrapping_add(2)) as u32;
    let b0 = g.read_u8(p) as u32;
    let b3 = g.read_u8(p.wrapping_add(3)) as u32;
    let param = b3 << 24 | (b2 << 16 | (b0 | b1 << 8));
    if flags & SKIPPING == 0 {
        let n = g.read_u8(field(ev, 968)) as u32;
        g.write_u32(ev.wrapping_add(n << 2).wrapping_add(976), param);
        let n = g.read_u8(field(ev, 968));
        g.write_u8(field(ev, 968), n.wrapping_add(1));
        g.write_u16(ev.wrapping_add((n as u32) << 1).wrapping_add(1104), id);
    }
    proc_skip(g, ev, 4);
    1
}
handler_run!(event_ev_se_call_run, event_ev_se_call);

/// `classEVENT::ev_movie_play()` at 0x2a86a0: unless skipping, requests FMV
/// `n` with a 16-bit argument (flags 0x4800), clears byte +0 and the frame
/// base (+0x3c4). Consumes 4 bytes.
pub fn event_ev_movie_play(g: &mut dyn Guest, ev: u32) -> i32 {
    if !skipping(g, ev) {
        let p = g.read_u32(field(ev, PROC));
        let n = g.read_u8(p.wrapping_add(1));
        g.write_u8(REQ_MOVIE_NO, n);
        let p = g.read_u32(field(ev, PROC));
        let lo = g.read_u8(p.wrapping_add(2)) as u16;
        let hi = g.read_u8(p.wrapping_add(3)) as u16;
        g.write_u16(REQ_MOVIE_ARG, lo | hi << 8);
        set_flags(g, ev, 0x4800);
        g.write_u8(ev, 0);
        g.write_u16(field(ev, 964), 0);
    }
    proc_skip(g, ev, 4);
    1
}
handler_run!(event_ev_movie_play_run, event_ev_movie_play);

/// `classEVENT::ev_scene_set()` at 0x2a8710: sets the requested scene.
pub fn event_ev_scene_set(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let b = proc_byte(g, ev);
    g.write_u16(REQ_SCENE, b as u16);
    1
}
handler_run!(event_ev_scene_set_run, event_ev_scene_set);

/// `classEVENT::ev_event_jmp()` at 0x2a8740: sets the next event number
/// (16-bit), its area and its sub-number.
pub fn event_ev_event_jmp(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let v = proc_peek16(g, ev);
    g.write_u16(REQ_EVENT_NO, v);
    proc_skip(g, ev, 2);
    let b = proc_byte(g, ev);
    g.write_u8(REQ_EVENT_AREA, b);
    let b = proc_byte(g, ev);
    g.write_u16(REQ_EVENT_SUB, b as u16);
    1
}
handler_run!(event_ev_event_jmp_run, event_ev_event_jmp);

/// Shared shape of the scene-jump commands: one byte to `first`, a 16-bit
/// jump number, an area byte, then `flag` is raised and the script stops.
fn jump_cmd(g: &mut dyn Guest, ev: u32, first: u32, flag: u32) -> i32 {
    proc_skip(g, ev, 1);
    let b = proc_byte(g, ev);
    g.write_u8(first, b);
    let v = proc_peek16(g, ev);
    g.write_u16(REQ_JUMP_NO, v);
    proc_skip(g, ev, 2);
    let b = proc_byte(g, ev);
    g.write_u8(REQ_AREA, b);
    set_flags(g, ev, flag);
    2
}

/// `classEVENT::ev_cpsave_jmp()` at 0x2a8810: jumps to the checkpoint-save
/// screen (flag 0x100).
pub fn event_ev_cpsave_jmp(g: &mut dyn Guest, ev: u32) -> i32 {
    jump_cmd(g, ev, REQ_CPSAVE, 0x100)
}
handler_run!(event_ev_cpsave_jmp_run, event_ev_cpsave_jmp);

/// `classEVENT::ev_area_return()` at 0x2a8890: returns to the area (flag
/// 0x400) and stops the script.
pub fn event_ev_area_return(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    proc_skip(g, ev, 1);
    set_flags(g, ev, 0x400);
    2
}
handler_run!(event_ev_area_return_run, event_ev_area_return);

/// `classEVENT::ev_camera_adj()` at 0x2a88c0: sets the three camera
/// adjustment halves (+0x3b0..+0x3b4).
pub fn event_ev_camera_adj(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    for k in 0..3 {
        let v = proc_peek16(g, ev);
        g.write_u16(field(ev, 944 + 2 * k), v);
        proc_skip(g, ev, 2);
    }
    1
}
handler_run!(event_ev_camera_adj_run, event_ev_camera_adj);

/// `classEVENT::ev_result_jmp()` at 0x2a8940: jumps to the result screen
/// (flag 0x1000).
pub fn event_ev_result_jmp(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let b = proc_byte(g, ev);
    g.write_u8(REQ_RESULT, b);
    set_flags(g, ev, 0x1000);
    2
}
handler_run!(event_ev_result_jmp_run, event_ev_result_jmp);

/// `classEVENT::ev_mapselect_jmp()` at 0x2a8980: jumps to map select (flag
/// 0x200).
pub fn event_ev_mapselect_jmp(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    set_flags(g, ev, 0x200);
    2
}
handler_run!(event_ev_mapselect_jmp_run, event_ev_mapselect_jmp);

/// `classEVENT::ev_story_jmp()` at 0x2a89a0: jumps to a story scene (flag
/// 0x80).
pub fn event_ev_story_jmp(g: &mut dyn Guest, ev: u32) -> i32 {
    jump_cmd(g, ev, REQ_STORY, 0x80)
}
handler_run!(event_ev_story_jmp_run, event_ev_story_jmp);

/// `classEVENT::ev_telop_jmp()` at 0x2a8a20: jumps to a caption card (flag
/// 0x2000).
pub fn event_ev_telop_jmp(g: &mut dyn Guest, ev: u32) -> i32 {
    jump_cmd(g, ev, REQ_STORY_TELOP, 0x2000)
}
handler_run!(event_ev_telop_jmp_run, event_ev_telop_jmp);

/// `classEVENT::ev_scene_chg()` at 0x2a8e00: changes area (flag 0x40).
pub fn event_ev_scene_chg(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let b = proc_byte(g, ev);
    g.write_u8(REQ_AREA, b);
    set_flags(g, ev, 0x40);
    2
}
handler_run!(event_ev_scene_chg_run, event_ev_scene_chg);

/// `classEVENT::ev_set_end_cut()` at 0x2a8ef0: sets the end cut (+0x293).
pub fn event_ev_set_end_cut(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let b = proc_byte(g, ev);
    g.write_u8(field(ev, 659), b);
    1
}
handler_run!(event_ev_set_end_cut_run, event_ev_set_end_cut);

/// `classEVENT::ev_set_begin_cut()` at 0x2a8f20: sets the begin cut
/// (+0x292).
pub fn event_ev_set_begin_cut(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let b = proc_byte(g, ev);
    g.write_u8(field(ev, 658), b);
    1
}
handler_run!(event_ev_set_begin_cut_run, event_ev_set_begin_cut);

/// `classEVENT::ev_parts_set()` at 0x2a90d0: unless skipping, hides (next
/// byte 0: bit set at +0x6d0) or shows (bit set at +0x6c0) model part `n`
/// of the current work object.
pub fn event_ev_parts_set(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let p = g.read_u32(field(ev, PROC));
    g.write_u32(field(ev, PROC), p.wrapping_add(1));
    let flags = g.read_u32(field(ev, FLAGS));
    let n = g.read_u8(p) as u32;
    if flags & SKIPPING == 0 {
        let work = g.read_u32(field(ev, WORK));
        if work != 0xffff_ffff {
            let q = g.read_u32(field(ev, PROC));
            let base = if g.read_u8(q) == 0 { 1744 } else { 1728 };
            let at = work.wrapping_add((n >> 5) << 2).wrapping_add(base);
            let v = g.read_u32(at);
            g.write_u32(at, v | 1 << (n & 31));
        }
    }
    proc_skip(g, ev, 1);
    1
}
handler_run!(event_ev_parts_set_run, event_ev_parts_set);

/// `classEVENT::ev_frame_base_set()` at 0x2a9180: sets the frame base
/// (+0x3c4).
pub fn event_ev_frame_base_set(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let v = proc_peek16(g, ev);
    g.write_u16(field(ev, 964), v);
    proc_skip(g, ev, 2);
    1
}
handler_run!(event_ev_frame_base_set_run, event_ev_frame_base_set);

/// `classEVENT::ev_no_set()` at 0x2a92a0: sets the event numbers at +0x28a
/// and +0x28c.
pub fn event_ev_no_set(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let b = proc_byte(g, ev);
    g.write_u16(field(ev, 650), b as u16);
    let b = proc_byte(g, ev);
    g.write_u16(field(ev, 652), b as u16);
    1
}
handler_run!(event_ev_no_set_run, event_ev_no_set);

/// `classEVENT::ev_work_except()` at 0x2a9b80: removes work slot `n` (sets
/// it to -1).
pub fn event_ev_work_except(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let n = proc_byte(g, ev) as u32;
    g.write_u32(work_slot(ev, n), 0xffff_ffff);
    1
}
handler_run!(event_ev_work_except_run, event_ev_work_except);

/// `classEVENT::ev_work_set()` at 0x2a9c80: selects work slot `n` as the
/// current work object (number at +0x289).
pub fn event_ev_work_set(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let p = g.read_u32(field(ev, PROC));
    let b = g.read_u8(p);
    g.write_u8(field(ev, 649), b);
    let n = proc_byte(g, ev) as u32;
    let w = g.read_u32(work_slot(ev, n));
    g.write_u32(field(ev, WORK), w);
    1
}
handler_run!(event_ev_work_set_run, event_ev_work_set);

/// Selects work slot `n` (next script byte) as the current work object and
/// returns it.
fn select_work(g: &mut dyn Guest, ev: u32) {
    proc_skip(g, ev, 1);
    let b = proc_byte(g, ev);
    g.write_u8(field(ev, 649), b);
    let n = g.read_u8(field(ev, 649)) as u32;
    let w = g.read_u32(work_slot(ev, n));
    g.write_u32(field(ev, WORK), w);
}

/// Sets bit 1 of the current work object's flags (+6).
fn work_mark(g: &mut dyn Guest, ev: u32) {
    let w = g.read_u32(field(ev, WORK));
    let v = g.read_u16(w.wrapping_add(6));
    g.write_u16(w.wrapping_add(6), v | 2);
}

/// `classEVENT::ev_mot_set()` at 0x2a9cc0: selects a work object and, unless
/// skipping, starts motion `m` on it at frame `f` (16-bit) with play flags
/// `p | 1`.
pub fn event_ev_mot_set(g: &mut dyn Guest, ev: u32) -> i32 {
    select_work(g, ev);
    if g.read_u8(field(ev, 654)) < 2 {
        work_mark(g, ev);
    }
    if !skipping(g, ev) {
        let p = g.read_u32(field(ev, PROC));
        let w = g.read_u32(field(ev, WORK));
        let m = g.read_u8(p);
        g.write_u8(w.wrapping_add(25), m);
        let w = g.read_u32(field(ev, WORK));
        g.write_u8(w.wrapping_add(1703), 1);
        let p = g.read_u32(field(ev, PROC));
        let w = g.read_u32(field(ev, WORK));
        let lo = g.read_u8(p.wrapping_add(1)) as u16;
        let hi = g.read_u8(p.wrapping_add(2)) as u16;
        g.write_u16(w.wrapping_add(26), lo.wrapping_add(hi << 8));
        let p = g.read_u32(field(ev, PROC));
        let w = g.read_u32(field(ev, WORK));
        let fl = g.read_u8(p.wrapping_add(3));
        g.write_u8(w.wrapping_add(24), fl | 1);
    }
    proc_skip(g, ev, 4);
    1
}
handler_run!(event_ev_mot_set_run, event_ev_mot_set);

/// `classEVENT::ev_cap_mot_set()` at 0x2a9d90: selects a work object and,
/// unless skipping, starts captured motion `m` on it from frame 0.
pub fn event_ev_cap_mot_set(g: &mut dyn Guest, ev: u32) -> i32 {
    select_work(g, ev);
    if !skipping(g, ev) {
        if g.read_u8(field(ev, 654)) < 2 {
            work_mark(g, ev);
        }
        let w = g.read_u32(field(ev, WORK));
        g.write_u8(w.wrapping_add(24), 0);
        let p = g.read_u32(field(ev, PROC));
        let w = g.read_u32(field(ev, WORK));
        let m = g.read_u8(p);
        g.write_u8(w.wrapping_add(25), m);
        let w = g.read_u32(field(ev, WORK));
        g.write_u8(w.wrapping_add(1703), 1);
    }
    proc_skip(g, ev, 1);
    1
}
handler_run!(event_ev_cap_mot_set_run, event_ev_cap_mot_set);

/// `classEVENT::ev_camera()` at 0x2a9e40: starts camera cut `n`. Looks the
/// cut up in the camera table, records the start frame (+0x3b8) and the
/// cut's length in frames (+0x3bc), counts the cut (+0x28f) and resets the
/// cut frame (+0x2a6). When not in a nested script, un-hides every work
/// object of type 3 whose status bit 0 is clear. While skipping it only
/// consumes its 3 bytes.
pub fn event_ev_camera(g: &mut dyn Guest, ev: u32) -> i32 {
    if g.read_u32(field(ev, FLAGS)) & 0x800 != 0 {
        proc_skip(g, ev, 3);
        return 1;
    }
    proc_skip(g, ev, 1);
    let b = proc_byte(g, ev);
    g.write_u8(field(ev, 660), b);
    let n = g.read_u8(field(ev, 660)) as u32;
    let cut = if n < g.read_u32(CAMERA_COUNT) {
        g.read_u32(CAMERA_TBL.wrapping_add(n << 2))
    } else {
        0
    };
    g.write_u32(field(ev, 668), cut);
    let t = g.read_u16(field(ev, FRAME)) as u32;
    g.write_u32(field(ev, 952), t);
    let cut = g.read_u32(field(ev, 668));
    let end = g.read_u16(cut.wrapping_add(18)) as u32;
    let start = g.read_u16(cut.wrapping_add(16)) as u32;
    g.write_u32(field(ev, REMAIN), end.wrapping_sub(start));
    let r = g.read_u32(field(ev, REMAIN));
    g.write_u32(field(ev, REMAIN), r.wrapping_add(1));
    let c = g.read_u8(field(ev, 655));
    g.write_u8(field(ev, 655), c.wrapping_add(1));
    g.write_u16(field(ev, 678), 0);
    proc_skip(g, ev, 1);
    if g.read_u8(field(ev, 654)) < 2 {
        let mut k: u32 = 0;
        while k < g.read_u8(field(ev, 702)) as u32 {
            let w = g.read_u32(work_slot(ev, k));
            if w != 0
                && g.read_u8(w.wrapping_add(1)) == 3
                && g.read_u8(ev.wrapping_add(k).wrapping_add(896)) & 1 == 0
            {
                let v = g.read_u16(w.wrapping_add(6));
                g.write_u16(w.wrapping_add(6), v & 0xfffd);
            }
            k += 1;
        }
    }
    1
}
handler_run!(event_ev_camera_run, event_ev_camera);

/// `classEVENT::ev_bgm_play()` at 0x2aa040: a no-op command (consumes its
/// byte).
pub fn event_ev_bgm_play(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    1
}
handler_run!(event_ev_bgm_play_run, event_ev_bgm_play);

/// Ends a wait: clears the waiting flag and consumes `len` bytes.
fn wait_done(g: &mut dyn Guest, ev: u32, len: u32) -> i32 {
    let f = g.read_u32(field(ev, FLAGS));
    g.write_u32(field(ev, FLAGS), f & !WAITING);
    proc_skip(g, ev, len);
    1
}

/// Waits one more frame: counts down the remaining frames.
fn wait_frame(g: &mut dyn Guest, ev: u32) -> i32 {
    let r = g.read_u32(field(ev, REMAIN));
    g.write_u32(field(ev, REMAIN), r.wrapping_sub(1));
    0
}

/// Decrements the wait counter; true when it reaches zero.
fn wait_tick(g: &mut dyn Guest, ev: u32) -> bool {
    let w = g.read_i16(field(ev, WAIT)).wrapping_sub(1);
    g.write_u16(field(ev, WAIT), w as u16);
    w == 0
}

/// `classEVENT::ev_camera_wait()` at 0x2aa800: waits until the current
/// camera cut has played out (its remaining frame count).
pub fn event_ev_camera_wait(g: &mut dyn Guest, ev: u32) -> i32 {
    let f = g.read_u32(field(ev, FLAGS));
    if f & WAITING == 0 {
        g.write_u32(field(ev, FLAGS), f | WAITING);
        let r = g.read_u32(field(ev, REMAIN));
        g.write_u16(field(ev, WAIT), r as u16);
        if !skipping(g, ev) {
            if g.read_i16(field(ev, WAIT)) >= 0 {
                return wait_frame(g, ev);
            }
            g.write_u16(field(ev, WAIT), 0);
        }
    } else if !wait_tick(g, ev) {
        return wait_frame(g, ev);
    }
    wait_done(g, ev, 1)
}
handler_run!(event_ev_camera_wait_run, event_ev_camera_wait);

/// `classEVENT::ev_sleep_until()` at 0x2aa9d0: waits until event frame `t`
/// (16-bit operand, relative to the frame at +0x2a0).
pub fn event_ev_sleep_until(g: &mut dyn Guest, ev: u32) -> i32 {
    let f = g.read_u32(field(ev, FLAGS));
    if f & WAITING == 0 {
        g.write_u32(field(ev, FLAGS), f | WAITING);
        let p = g.read_u32(field(ev, PROC));
        let now = g.read_u16(field(ev, FRAME)) as i32;
        let lo = g.read_u8(p.wrapping_add(1)) as u16;
        let hi = g.read_u8(p.wrapping_add(2)) as u16;
        let t = (lo | hi << 8) as i16 as i32;
        g.write_u16(field(ev, WAIT), t.wrapping_sub(now) as u16);
        if g.read_i16(field(ev, WAIT)) > 0 {
            return wait_frame(g, ev);
        }
        g.write_u16(field(ev, WAIT), 0);
    } else if !wait_tick(g, ev) {
        return wait_frame(g, ev);
    }
    wait_done(g, ev, 3)
}
handler_run!(event_ev_sleep_until_run, event_ev_sleep_until);

/// `classEVENT::ev_sleep()` at 0x2aaa80: waits `n` frames (16-bit operand).
pub fn event_ev_sleep(g: &mut dyn Guest, ev: u32) -> i32 {
    let f = g.read_u32(field(ev, FLAGS));
    if f & WAITING == 0 {
        g.write_u32(field(ev, FLAGS), f | WAITING);
        let p = g.read_u32(field(ev, PROC));
        let lo = g.read_u8(p.wrapping_add(1)) as u16;
        let hi = g.read_u8(p.wrapping_add(2)) as u16;
        g.write_u16(field(ev, WAIT), lo | hi << 8);
        return wait_frame(g, ev);
    }
    if g.read_i16(field(ev, WAIT)) < 0 {
        return 0;
    }
    if !wait_tick(g, ev) {
        return wait_frame(g, ev);
    }
    wait_done(g, ev, 3)
}
handler_run!(event_ev_sleep_run, event_ev_sleep);

/// `classEVENT::ev_script_end()` at 0x2aab20: returns from a sub-script.
pub fn event_ev_script_end(g: &mut dyn Guest, ev: u32) -> i32 {
    let r = g.read_u32(field(ev, RET_PROC));
    g.write_u32(field(ev, PROC), r);
    1
}
handler_run!(event_ev_script_end_run, event_ev_script_end);

/// `classEVENT::ev_script_call()` at 0x2aab30: calls sub-script `n` from the
/// script table (saving the return point), takes its nesting level (+0x28e)
/// from the script header and resets the event frame.
pub fn event_ev_script_call(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    let n = proc_byte(g, ev) as u32;
    let p = g.read_u32(field(ev, PROC));
    g.write_u32(field(ev, RET_PROC), p);
    let script = if n < g.read_u32(SCRIPT_COUNT) {
        g.read_u32(SCRIPT_TBL.wrapping_add(n << 2))
    } else {
        0
    };
    g.write_u32(field(ev, PROC), script.wrapping_add(8));
    let lvl = g.read_u8(script.wrapping_add(4));
    g.write_u8(field(ev, 654), lvl);
    g.write_u16(field(ev, FRAME), 0);
    1
}
handler_run!(event_ev_script_call_run, event_ev_script_call);

/// `classEVENT::ev_nop()` at 0x2aaba0: does nothing but consume its byte.
pub fn event_ev_nop(g: &mut dyn Guest, ev: u32) -> i32 {
    proc_skip(g, ev, 1);
    1
}
handler_run!(event_ev_nop_run, event_ev_nop);

/// `classEVENT::init()` at 0x2abe20: does nothing.
pub fn event_init(_g: &mut dyn Guest, _ev: u32) {}

pub fn event_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    event_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
