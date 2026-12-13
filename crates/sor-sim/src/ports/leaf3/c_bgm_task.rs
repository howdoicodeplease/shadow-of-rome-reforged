//! `c_bgm_task`: the BGM/voice stream task. Four stream slots, each with a
//! status byte (+0x30), routine byte (+0x34), attribute bits (+0x38: 2 =
//! playing, 4 = paused, 0x10 = fading out), voice id (+0x44, s16) and a fade
//! timer/volume (+0x4c, f32).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

const STATUS: u32 = 0x30;
const RNO: u32 = 0x34;
const ATTR: u32 = 0x38;
const VOICE_ID: u32 = 0x44;
const TIMER: u32 = 0x4c;

/// Number of entries in the on-memory stream table (u32 at 0x4bfb40).
const ONMEM_COUNT: u32 = 0x004b_fb40;
/// On-memory stream table (u32 entries at 0x4bfb30).
const ONMEM_TABLE: u32 = 0x004b_fb30;

/// Stream status written when a slot starts fading out.
const STATUS_END: u8 = 3;
/// Stream status written when a slot is being paused.
const STATUS_PAUSE: u8 = 4;
/// Stream status written when a slot is being resumed.
const STATUS_RESUME: u8 = 5;

/// `classBGM_TASK::play_end` as inlined by `bgm_play_end`/`bgm_play_end_all`:
/// fade out slot `no` over `time`, or idle it if it is not playing.
fn play_end(g: &mut dyn Guest, this: u32, no: u32, time: Ps2F32) {
    let slot = this.wrapping_add(no);
    if g.read_u8(slot.wrapping_add(ATTR)) & 2 != 0 {
        g.write_u8(slot.wrapping_add(STATUS), STATUS_END);
        let a = g.read_u8(slot.wrapping_add(ATTR));
        g.write_u8(slot.wrapping_add(ATTR), a & 0xfb);
        let a = g.read_u8(slot.wrapping_add(ATTR));
        g.write_u8(slot.wrapping_add(ATTR), a | 0x10);
        g.write_u8(slot.wrapping_add(RNO), 0);
        let timer = this.wrapping_add(no << 2).wrapping_add(TIMER);
        g.write_f32(timer, time);
        if g.read_u8(slot.wrapping_add(ATTR)) & 4 != 0 {
            g.write_u32(timer, 0);
        }
    } else {
        g.write_u8(slot.wrapping_add(STATUS), 0);
    }
}

/// Starts a pause fade on slot `no` if it is playing and not yet paused.
fn pause(g: &mut dyn Guest, this: u32, no: u32, vol: Ps2F32) {
    let slot = this.wrapping_add(no);
    let attr = g.read_u8(slot.wrapping_add(ATTR));
    if attr & 2 != 0 && attr & 4 == 0 {
        g.write_u8(slot.wrapping_add(STATUS), STATUS_PAUSE);
        g.write_u8(slot.wrapping_add(RNO), 0);
        g.write_f32(this.wrapping_add(no << 2).wrapping_add(TIMER), vol);
    }
}

/// Starts a resume fade on slot `no` if it is paused.
fn resume(g: &mut dyn Guest, this: u32, no: u32, vol: Ps2F32) {
    let slot = this.wrapping_add(no);
    if g.read_u8(slot.wrapping_add(ATTR)) & 4 != 0 {
        g.write_u8(slot.wrapping_add(STATUS), STATUS_RESUME);
        g.write_u8(slot.wrapping_add(RNO), 0);
        g.write_f32(this.wrapping_add(no << 2).wrapping_add(TIMER), vol);
    }
}

/// `classBGM_TASK::voice_stop()` at 0x2f74a0.
///
/// Stops the two voice slots (1 and 2) that hold a voice (id >= 0): each is
/// faded out with a zero timer (or idled if not playing) and its voice id
/// reset to -1.
pub fn bgm_task_voice_stop(g: &mut dyn Guest, this: u32) {
    for no in 1..=2u32 {
        let id = this.wrapping_add(VOICE_ID + 2 * no);
        if g.read_i16(id) < 0 {
            continue;
        }
        let slot = this.wrapping_add(no);
        if g.read_u8(slot.wrapping_add(ATTR)) & 2 != 0 {
            g.write_u8(slot.wrapping_add(STATUS), STATUS_END);
            let a = g.read_u8(slot.wrapping_add(ATTR));
            g.write_u8(slot.wrapping_add(ATTR), a & 0xfb);
            let a = g.read_u8(slot.wrapping_add(ATTR));
            g.write_u8(slot.wrapping_add(ATTR), a | 0x10);
            g.write_u8(slot.wrapping_add(RNO), 0);
            let timer = this.wrapping_add(TIMER + 4 * no);
            g.write_u32(timer, 0);
            if g.read_u8(slot.wrapping_add(ATTR)) & 4 != 0 {
                g.write_f32(timer, Ps2F32::ZERO);
            }
        } else {
            g.write_u8(slot.wrapping_add(STATUS), 0);
        }
        g.write_u16(id, 0xffff);
    }
}

pub fn bgm_task_voice_stop_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    bgm_task_voice_stop(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `classBGM_TASK::Set_onmemory_stream(unsigned char, unsigned short)` at
/// 0x2f75f0.
///
/// Points slot `no`'s stream handle (+0x8 + 4*no, field +0x18) at on-memory
/// stream `id` from the global table, or at nothing if `id` is out of range.
pub fn bgm_task_set_onmemory_stream(g: &mut dyn Guest, this: u32, no: u8, id: u16) {
    let id = u32::from(id);
    let data = if id < g.read_u32(ONMEM_COUNT) {
        g.read_u32(ONMEM_TABLE.wrapping_add(id << 2))
    } else {
        0
    };
    let handle = g.read_u32((u32::from(no) << 2).wrapping_add(this).wrapping_add(8));
    g.write_u32(handle.wrapping_add(0x18), data);
}

pub fn bgm_task_set_onmemory_stream_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    bgm_task_set_onmemory_stream(g, i[0] as u32, i[1] as u8, i[2] as u16);
    (0, Ps2F32::ZERO)
}

/// `classBGM_TASK::bgm_fade_ck_all()` at 0x2f7640.
///
/// Non-zero (0x10) while any slot is still fading out.
pub fn bgm_task_bgm_fade_ck_all(g: &mut dyn Guest, this: u32) -> i32 {
    let mut r = 0;
    for no in 0..4 {
        r |= i32::from(g.read_u8(this.wrapping_add(ATTR + no)) & 0x10);
    }
    r
}

pub fn bgm_task_bgm_fade_ck_all_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = bgm_task_bgm_fade_ck_all(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classBGM_TASK::bgm_play_ck_all()` at 0x2f76a0.
///
/// ORs the four slot statuses: non-zero while any slot is busy.
pub fn bgm_task_bgm_play_ck_all(g: &mut dyn Guest, this: u32) -> i32 {
    let mut r = 0;
    for no in 0..4 {
        r |= i32::from(g.read_u8(this.wrapping_add(STATUS + no)));
    }
    r
}

pub fn bgm_task_bgm_play_ck_all_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = bgm_task_bgm_play_ck_all(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `classBGM_TASK::bgm_play_end_all(unsigned char, float)` at 0x2f76f0.
///
/// Fades out every playing slot over `time`; idles the others.
pub fn bgm_task_bgm_play_end_all(g: &mut dyn Guest, this: u32, _no: u8, time: Ps2F32) {
    for no in 0..4 {
        play_end(g, this, no, time);
    }
}

pub fn bgm_task_bgm_play_end_all_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    bgm_task_bgm_play_end_all(g, i[0] as u32, i[1] as u8, f[0]);
    (0, Ps2F32::ZERO)
}

/// `classBGM_TASK::bgm_resume_all(unsigned char, float)` at 0x2f7780.
///
/// Starts a resume fade (over `vol`) on every paused slot.
pub fn bgm_task_bgm_resume_all(g: &mut dyn Guest, this: u32, _no: u8, vol: Ps2F32) {
    for no in 0..4 {
        resume(g, this, no, vol);
    }
}

pub fn bgm_task_bgm_resume_all_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    bgm_task_bgm_resume_all(g, i[0] as u32, i[1] as u8, f[0]);
    (0, Ps2F32::ZERO)
}

/// `classBGM_TASK::bgm_pause_all(unsigned char, float)` at 0x2f77d0.
///
/// Starts a pause fade (over `vol`) on every playing, unpaused slot.
pub fn bgm_task_bgm_pause_all(g: &mut dyn Guest, this: u32, _no: u8, vol: Ps2F32) {
    for no in 0..4 {
        pause(g, this, no, vol);
    }
}

pub fn bgm_task_bgm_pause_all_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    bgm_task_bgm_pause_all(g, i[0] as u32, i[1] as u8, f[0]);
    (0, Ps2F32::ZERO)
}

/// `classBGM_TASK::bgm_resume(unsigned char no, unsigned char, float)` at
/// 0x2f7830. Starts a resume fade on slot `no` if it is paused.
pub fn bgm_task_bgm_resume(g: &mut dyn Guest, this: u32, no: u8, _track: u8, vol: Ps2F32) {
    resume(g, this, u32::from(no), vol);
}

pub fn bgm_task_bgm_resume_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    bgm_task_bgm_resume(g, i[0] as u32, i[1] as u8, i[2] as u8, f[0]);
    (0, Ps2F32::ZERO)
}

/// `classBGM_TASK::bgm_pause(unsigned char no, unsigned char, float)` at
/// 0x2f7870. Starts a pause fade on slot `no` if it is playing, unpaused.
pub fn bgm_task_bgm_pause(g: &mut dyn Guest, this: u32, no: u8, _track: u8, vol: Ps2F32) {
    pause(g, this, u32::from(no), vol);
}

pub fn bgm_task_bgm_pause_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    bgm_task_bgm_pause(g, i[0] as u32, i[1] as u8, i[2] as u8, f[0]);
    (0, Ps2F32::ZERO)
}

/// `classBGM_TASK::bgm_play_end(unsigned char no, unsigned char, float)` at
/// 0x2f78b0. Fades out slot `no` over `time`, or idles it if not playing.
pub fn bgm_task_bgm_play_end(g: &mut dyn Guest, this: u32, no: u8, _track: u8, time: Ps2F32) {
    play_end(g, this, u32::from(no), time);
}

pub fn bgm_task_bgm_play_end_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    bgm_task_bgm_play_end(g, i[0] as u32, i[1] as u8, i[2] as u8, f[0]);
    (0, Ps2F32::ZERO)
}
