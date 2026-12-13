//! `c_mission_demo_task`: `classMISSION_DEMO_IMAGE`, the images of the
//! mission briefing demo. Each `img_move_NN` drives one image per frame
//! from the demo's cut frame counter `cut_no`.
//!
//! Layout used here: `mStep` +0x01, `mDisp` +0x02 (0 hidden, 1 shown,
//! 255 finished), `mScale` +0x04, `mTimer` +0x06, `mX`/`mScroll` +0x08,
//! `mY` +0x0c, `mUpos` +0x10, `mW` +0x14, `mH` +0x16, `mAlpha` +0x18
//! (0x8000 = opaque), `mpPos` +0x24 (image data: x +4, y +6, w +0xc,
//! h +0xe).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `DAT_00550129`: bits set by images that are mid-fade this frame.
const FADE_FLAGS: u32 = 0x55_0129;
/// `DAT_0055012a`: per-image start triggers.
const START_FLAGS: u32 = 0x55_012a;
/// Opaque alpha.
const ALPHA_MAX: u16 = 0x8000;
/// `32768.0f`.
const F_32768: Ps2F32 = Ps2F32::from_bits(0x4700_0000);

fn step(g: &mut dyn Guest, this: u32) -> u8 {
    g.read_u8(this.wrapping_add(1))
}

fn set_step(g: &mut dyn Guest, this: u32, v: u8) {
    g.write_u8(this.wrapping_add(1), v);
}

/// `mStep++` as a load, add, store.
fn next_step(g: &mut dyn Guest, this: u32) {
    let s = step(g, this);
    set_step(g, this, s.wrapping_add(1));
}

fn set_disp(g: &mut dyn Guest, this: u32, v: u8) {
    g.write_u8(this.wrapping_add(2), v);
}

fn alpha(g: &mut dyn Guest, this: u32) -> u16 {
    g.read_u16(this.wrapping_add(24))
}

fn set_alpha(g: &mut dyn Guest, this: u32, v: u16) {
    g.write_u16(this.wrapping_add(24), v);
}

/// Adds `d` to the word at `this + off` and returns the stored value
/// as read back.
fn add_word(g: &mut dyn Guest, this: u32, off: u32, d: i32) -> i32 {
    let a = this.wrapping_add(off);
    let v = g.read_u32(a).wrapping_add(d as u32);
    g.write_u32(a, v);
    g.read_i32(a)
}

/// `mAlpha += 256`, clamped to opaque. Returns true when it clamped.
fn fade_in_256(g: &mut dyn Guest, this: u32) -> bool {
    let a = alpha(g, this).wrapping_add(256);
    set_alpha(g, this, a);
    if alpha(g, this) >= ALPHA_MAX {
        set_alpha(g, this, ALPHA_MAX);
        true
    } else {
        false
    }
}

/// Sets bit `bit` of the fade flags.
fn flag_fade(g: &mut dyn Guest, bit: u8) {
    let f = g.read_u8(FADE_FLAGS);
    g.write_u8(FADE_FLAGS, f | bit);
}

/// `(unsigned short)(int)(32768.0f * (v / div))`.
fn alpha_of(v: Ps2F32, div: Ps2F32) -> u16 {
    (F_32768 * (v / div)).to_i32() as u16
}

/// Copies the image-data position (`mpPos->x`, `mpPos->y`) into
/// `mX`/`mY`.
fn load_pos(g: &mut dyn Guest, this: u32) {
    let p = g.read_u32(this.wrapping_add(36));
    let x = g.read_i16(p.wrapping_add(4)) as i32;
    g.write_u32(this.wrapping_add(8), x as u32);
    let p = g.read_u32(this.wrapping_add(36));
    let y = g.read_i16(p.wrapping_add(6)) as i32;
    g.write_u32(this.wrapping_add(12), y as u32);
}

/// Hides the image for good: alpha 0, `mDisp` 255.
fn finish(g: &mut dyn Guest, this: u32) {
    set_alpha(g, this, 0);
    set_disp(g, this, 255);
}

/// Shared body of `img_move_09` and `img_move_02`: a 30-frame slide by
/// (320, `dy`) from cut 32, a snap to (0x1240, `y_end`) on the strip's
/// second frame, then a scroll right from cut 64 until x reaches 0x2000.
fn slide_then_scroll(g: &mut dyn Guest, this: u32, cut_no: u8, a0: u16, dy: i32, y_end: u32) {
    let s = step(g, this);
    if s == 2 {
        if cut_no >= 64 {
            set_disp(g, this, 0);
            if add_word(g, this, 8, 32) >= 8192 {
                finish(g, this);
            }
        }
        return;
    }
    if s == 0 {
        set_alpha(g, this, a0);
        g.write_u16(this.wrapping_add(6), 30);
        set_disp(g, this, 1);
        next_step(g, this);
    } else if s != 1 {
        return;
    }
    if cut_no < 32 {
        return;
    }
    let t = g.read_u16(this.wrapping_add(6)).wrapping_sub(1);
    g.write_u16(this.wrapping_add(6), t);
    if t != 0 {
        set_disp(g, this, 0);
        add_word(g, this, 8, 320);
        add_word(g, this, 12, dy);
    } else {
        g.write_u32(this.wrapping_add(8), 4672);
        g.write_u32(this.wrapping_add(12), y_end);
        g.write_u16(this.wrapping_add(22), 2176);
        let w = g.read_i16(this.wrapping_add(20));
        let u = g.read_i16(this.wrapping_add(16));
        g.write_u16(this.wrapping_add(16), u.wrapping_add(w) as u16);
        set_disp(g, this, 1);
        next_step(g, this);
    }
}

/// `classMISSION_DEMO_IMAGE::img_move_09(unsigned char)` at 0x2eb490.
///
/// Starts half transparent with a 30-frame wait; from cut 32 slides by
/// (320, -200) per frame, then shows the strip's second frame; from cut
/// 64 scrolls right by 32 per frame and finishes at x 0x2000.
pub fn mission_demo_image_img_move_09(g: &mut dyn Guest, this: u32, cut_no: u8) {
    slide_then_scroll(g, this, cut_no, 0x4000, -200, 688);
}

pub fn mission_demo_image_img_move_09_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    mission_demo_image_img_move_09(g, i[0] as u32, i[1] as u8);
    (0, Ps2F32::ZERO)
}

/// `classMISSION_DEMO_IMAGE::img_move_02(unsigned char)` at 0x2ebdf0.
///
/// As `img_move_09`, but opaque and sliding by (320, +200).
pub fn mission_demo_image_img_move_02(g: &mut dyn Guest, this: u32, cut_no: u8) {
    slide_then_scroll(g, this, cut_no, ALPHA_MAX, 200, 768);
}

pub fn mission_demo_image_img_move_02_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    mission_demo_image_img_move_02(g, i[0] as u32, i[1] as u8);
    (0, Ps2F32::ZERO)
}

/// `classMISSION_DEMO_IMAGE::img_move_08(unsigned char)` at 0x2eb5b0.
///
/// Fades in by 2048 per frame over a 256-frame hold, then from cut 131
/// fades out by 2048 per frame.
pub fn mission_demo_image_img_move_08(g: &mut dyn Guest, this: u32, cut_no: u8) {
    let mut s = step(g, this);
    if s == 0 {
        set_disp(g, this, 0);
        g.write_u16(this.wrapping_add(6), 256);
        next_step(g, this);
        s = 1;
    }
    if s == 1 {
        let a = alpha(g, this).wrapping_add(2048);
        set_alpha(g, this, a);
        if alpha(g, this) >= ALPHA_MAX {
            set_alpha(g, this, ALPHA_MAX);
        }
        let t = g.read_u16(this.wrapping_add(6)).wrapping_sub(1);
        g.write_u16(this.wrapping_add(6), t);
        if t == 0 {
            set_disp(g, this, 1);
            next_step(g, this);
        }
        return;
    }
    if s == 2 {
        if cut_no < 131 {
            return;
        }
        set_disp(g, this, 0);
        next_step(g, this);
        s = 3;
    }
    if s == 3 {
        let a = alpha(g, this);
        if a < 2049 {
            set_alpha(g, this, 0);
            set_disp(g, this, 1);
            next_step(g, this);
        } else {
            set_alpha(g, this, a.wrapping_sub(2048));
        }
    }
}

pub fn mission_demo_image_img_move_08_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    mission_demo_image_img_move_08(g, i[0] as u32, i[1] as u8);
    (0, Ps2F32::ZERO)
}

/// Shared body of `img_move_07` and `img_move_04`: waits for start
/// trigger `start_bit`, fades in while scrolling right by 6, then keeps
/// scrolling and fades out over x in -768..0, setting fade flag
/// `fade_bit`; past x 0 it starts over. Hidden from cut `cut_end`.
fn scroll_right_fade(
    g: &mut dyn Guest,
    this: u32,
    cut_no: u8,
    cut_end: u8,
    start_bit: u8,
    fade_bit: u8,
) {
    if cut_no >= cut_end {
        finish(g, this);
        return;
    }
    let mut s = step(g, this);
    if s == 3 {
        let v = add_word(g, this, 8, 6);
        if v > 0 {
            set_alpha(g, this, 0);
            set_step(g, this, 1);
        } else if v < -767 {
            set_alpha(g, this, ALPHA_MAX);
        } else {
            flag_fade(g, fade_bit);
            // `lwc1` then `cvt.s.w`: the raw int bits, not flushed.
            let x = Ps2F32::from_i32(g.read_i32(this.wrapping_add(8)));
            let a = alpha_of(x, Ps2F32::from_bits(0xc440_0000));
            set_alpha(g, this, a);
        }
        return;
    }
    if s == 0 {
        set_step(g, this, 1);
        set_disp(g, this, 1);
        s = 1;
    }
    if s == 1 {
        if g.read_u8(START_FLAGS) & start_bit == 0 {
            return;
        }
        next_step(g, this);
        load_pos(g, this);
        s = 2;
    }
    if s == 2 {
        add_word(g, this, 8, 6);
        if fade_in_256(g, this) {
            next_step(g, this);
        }
    }
}

/// `classMISSION_DEMO_IMAGE::img_move_07(unsigned char)` at 0x2eb6c0.
///
/// Start trigger bit 3, fade flag bit 2, hidden from cut 128.
pub fn mission_demo_image_img_move_07(g: &mut dyn Guest, this: u32, cut_no: u8) {
    scroll_right_fade(g, this, cut_no, 128, 8, 4);
}

pub fn mission_demo_image_img_move_07_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    mission_demo_image_img_move_07(g, i[0] as u32, i[1] as u8);
    (0, Ps2F32::ZERO)
}

/// `classMISSION_DEMO_IMAGE::img_move_04(unsigned char)` at 0x2ebba0.
///
/// Start trigger bit 0, fade flag bit 1, hidden from cut 112.
pub fn mission_demo_image_img_move_04(g: &mut dyn Guest, this: u32, cut_no: u8) {
    scroll_right_fade(g, this, cut_no, 112, 1, 2);
}

pub fn mission_demo_image_img_move_04_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    mission_demo_image_img_move_04(g, i[0] as u32, i[1] as u8);
    (0, Ps2F32::ZERO)
}

/// `classMISSION_DEMO_IMAGE::img_move_06(unsigned char)` at 0x2eb830.
///
/// Opens by growing its height by 14 per frame (from cut 96, scrolling
/// left by 6) up to the image data height; then loops: waits for start
/// trigger bit 2, fades in while scrolling left, and fades out over x in
/// -5472..-4704 (fade flag bit 3). Hidden from cut 128.
pub fn mission_demo_image_img_move_06(g: &mut dyn Guest, this: u32, cut_no: u8) {
    if cut_no >= 128 {
        finish(g, this);
        return;
    }
    let mut s = step(g, this);
    match s {
        4 => {
            let v = add_word(g, this, 8, -6);
            if v < -5471 {
                set_alpha(g, this, 0);
                set_step(g, this, 2);
            } else if v >= -4703 {
                set_alpha(g, this, ALPHA_MAX);
            } else {
                flag_fade(g, 8);
                let x = g.read_i32(this.wrapping_add(8));
                let d = Ps2F32::from_i32((-5472i32).wrapping_sub(x));
                let a = alpha_of(d, Ps2F32::from_bits(0xc440_0000));
                set_alpha(g, this, a);
            }
            return;
        }
        3 | 2 => {}
        0 | 1 => {
            if s == 0 {
                set_disp(g, this, 1);
                set_alpha(g, this, ALPHA_MAX);
                set_step(g, this, 1);
                g.write_u16(this.wrapping_add(22), 1792);
            }
            if cut_no < 96 {
                return;
            }
            add_word(g, this, 8, -6);
            let h = g.read_u16(this.wrapping_add(22)).wrapping_add(14);
            g.write_u16(this.wrapping_add(22), h);
            let p = g.read_u32(this.wrapping_add(36));
            let h = g.read_u16(this.wrapping_add(22));
            let h_end = g.read_u16(p.wrapping_add(14));
            if h >= h_end {
                g.write_u16(this.wrapping_add(22), h_end);
                set_step(g, this, 4);
            }
            return;
        }
        _ => return,
    }
    if s == 2 {
        if g.read_u8(START_FLAGS) & 4 == 0 {
            return;
        }
        set_step(g, this, 3);
        load_pos(g, this);
        s = 3;
    }
    if s == 3 {
        add_word(g, this, 8, -6);
        if fade_in_256(g, this) {
            let p = g.read_u32(this.wrapping_add(36));
            let w = g.read_u16(p.wrapping_add(12));
            g.write_u16(this.wrapping_add(20), w);
            next_step(g, this);
        }
    }
}

pub fn mission_demo_image_img_move_06_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    mission_demo_image_img_move_06(g, i[0] as u32, i[1] as u8);
    (0, Ps2F32::ZERO)
}

/// `classMISSION_DEMO_IMAGE::img_move_05(unsigned char)` at 0x2eba20.
///
/// Waits for start trigger bit 1, fades in while scrolling up by 4, then
/// fades out over y in -4096..-3584 (fade flag bit 0); past -4096 it
/// starts over. Hidden from cut 112.
pub fn mission_demo_image_img_move_05(g: &mut dyn Guest, this: u32, cut_no: u8) {
    if cut_no >= 112 {
        finish(g, this);
        return;
    }
    let mut s = step(g, this);
    if s == 3 {
        let v = add_word(g, this, 12, -4);
        if v < -4095 {
            set_alpha(g, this, 0);
            set_step(g, this, 1);
        } else if v >= -3583 {
            set_alpha(g, this, ALPHA_MAX);
        } else {
            flag_fade(g, 1);
            let y = g.read_i32(this.wrapping_add(12));
            let d = Ps2F32::from_i32((-4096i32).wrapping_sub(y));
            let a = alpha_of(d, Ps2F32::from_bits(0xc400_0000));
            set_alpha(g, this, a);
        }
        return;
    }
    if s == 0 {
        set_step(g, this, 1);
        set_disp(g, this, 1);
        s = 1;
    }
    if s == 1 {
        if g.read_u8(START_FLAGS) & 2 == 0 {
            return;
        }
        next_step(g, this);
        load_pos(g, this);
        s = 2;
    }
    if s == 2 {
        add_word(g, this, 12, -4);
        if fade_in_256(g, this) {
            next_step(g, this);
        }
    }
}

pub fn mission_demo_image_img_move_05_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    mission_demo_image_img_move_05(g, i[0] as u32, i[1] as u8);
    (0, Ps2F32::ZERO)
}

/// `classMISSION_DEMO_IMAGE::img_move_03(unsigned char)` at 0x2ebd10.
///
/// From cut 64 scrolls left by 14 per frame, fading out over x in
/// 0..2048 (fade flag bit 0) and finishing at x 0.
pub fn mission_demo_image_img_move_03(g: &mut dyn Guest, this: u32, cut_no: u8) {
    let s = step(g, this);
    if s == 0 {
        set_alpha(g, this, ALPHA_MAX);
        next_step(g, this);
        set_disp(g, this, 0);
    } else if s != 1 {
        return;
    }
    if cut_no < 64 {
        return;
    }
    let v = add_word(g, this, 8, -14);
    if v <= 0 {
        set_alpha(g, this, 0);
        set_disp(g, this, 255);
    } else if v >= 2049 {
        set_alpha(g, this, ALPHA_MAX);
    } else {
        flag_fade(g, 1);
        // `lwc1` then `cvt.s.w`: the raw int bits, not flushed.
        let x = Ps2F32::from_i32(g.read_i32(this.wrapping_add(8)));
        let a = alpha_of(x, Ps2F32::from_bits(0x4500_0000));
        set_alpha(g, this, a);
    }
}

pub fn mission_demo_image_img_move_03_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    mission_demo_image_img_move_03(g, i[0] as u32, i[1] as u8);
    (0, Ps2F32::ZERO)
}

/// `classMISSION_DEMO_IMAGE::img_move_01(unsigned char)` at 0x2ebf10.
///
/// From cut 16 fades in by 128 per frame; from cut 64 scrolls right by
/// 32 per frame and finishes at x 0x2000.
pub fn mission_demo_image_img_move_01(g: &mut dyn Guest, this: u32, cut_no: u8) {
    let s = step(g, this);
    if s == 2 {
        if cut_no >= 64 {
            set_disp(g, this, 0);
            if add_word(g, this, 8, 32) >= 8192 {
                finish(g, this);
                next_step(g, this);
            }
        }
        return;
    }
    if s == 0 {
        set_disp(g, this, 1);
        next_step(g, this);
    } else if s != 1 {
        return;
    }
    if cut_no < 16 {
        return;
    }
    if alpha(g, this) < ALPHA_MAX {
        set_disp(g, this, 0);
        let a = alpha(g, this).wrapping_add(128);
        set_alpha(g, this, a);
    } else {
        set_alpha(g, this, ALPHA_MAX);
        set_disp(g, this, 1);
        next_step(g, this);
    }
}

pub fn mission_demo_image_img_move_01_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    mission_demo_image_img_move_01(g, i[0] as u32, i[1] as u8);
    (0, Ps2F32::ZERO)
}

/// `classMISSION_DEMO_IMAGE::img_move_00(unsigned char)` at 0x2ebff0.
///
/// From cut 65 zooms (`mScale` +6 per frame) up to 2048; from cut 96
/// slides by (21, 14) for 128 frames and snaps to the image data
/// position + (2720, 1792); hidden from cut 128.
pub fn mission_demo_image_img_move_00(g: &mut dyn Guest, this: u32, cut_no: u8) {
    let mut s = step(g, this);
    match s {
        4 => {
            if cut_no >= 128 {
                finish(g, this);
            }
            return;
        }
        3 => {}
        2 => {
            if cut_no < 96 {
                return;
            }
            set_disp(g, this, 0);
            next_step(g, this);
            g.write_u16(this.wrapping_add(6), 128);
            g.write_u16(this.wrapping_add(20), 8192);
            s = 3;
        }
        0 | 1 => {
            if s == 0 {
                set_alpha(g, this, ALPHA_MAX);
                set_disp(g, this, 1);
                next_step(g, this);
            }
            if cut_no < 65 {
                return;
            }
            set_disp(g, this, 0);
            let sc = g.read_u16(this.wrapping_add(4)).wrapping_add(6);
            g.write_u16(this.wrapping_add(4), sc);
            if g.read_u16(this.wrapping_add(4)) < 2048 {
                return;
            }
            g.write_u16(this.wrapping_add(4), 2048);
            set_disp(g, this, 1);
            next_step(g, this);
            return;
        }
        _ => return,
    }
    if s == 3 {
        let t = g.read_u16(this.wrapping_add(6));
        g.write_u16(this.wrapping_add(6), t.wrapping_sub(1));
        if t != 0 {
            add_word(g, this, 8, 21);
            add_word(g, this, 12, 14);
        } else {
            let p = g.read_u32(this.wrapping_add(36));
            let x = g.read_i16(p.wrapping_add(4)) as i32;
            g.write_u32(this.wrapping_add(8), x.wrapping_add(2720) as u32);
            let p = g.read_u32(this.wrapping_add(36));
            let y = g.read_i16(p.wrapping_add(6)) as i32;
            g.write_u32(this.wrapping_add(12), y.wrapping_add(1792) as u32);
            set_disp(g, this, 1);
            next_step(g, this);
        }
    }
}

pub fn mission_demo_image_img_move_00_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    mission_demo_image_img_move_00(g, i[0] as u32, i[1] as u8);
    (0, Ps2F32::ZERO)
}
