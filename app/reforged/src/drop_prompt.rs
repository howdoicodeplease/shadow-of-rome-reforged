//! The drop prompt: while Octavianus holds a jug, a stone or anything else
//! he can put down, the key or controller button that drops it, under his
//! item box (F1 "Drop prompt"). The game never says which button it is.

use crate::gamepad::{button_label, PadKind};
use crate::input::{display_name, Controls};
use crate::prompts::{DPAD_LEFT, DPAD_RIGHT};
use crate::ui::{rgb, Canvas, Face, Fonts};
use gilrs::Button;

/// The item in each hand: `classPLAYER::mpWeapon_rh` / `mpWeapon_lh`.
const RIGHT_HAND: u32 = 0x51c;
const LEFT_HAND: u32 = 0x520;
/// `classWEAPON::mAttr`, and its bit for "can be dropped".
const WEAPON_ATTR: u32 = 0x4e8;
const CAN_DROP: u64 = 0x1_0000_0000;
const RAM_END: u32 = 0x0200_0000;

/// The hand whose item would drop. The game drops the right hand's with
/// d-pad right and the left hand's with d-pad left (`0x15ccd0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    Right,
    Left,
}

/// What Octavianus can drop now, from main RAM (`player` = his work).
pub fn held(ram: &[u8], player: u32) -> Option<Hand> {
    let rd = |a: u32, n: u32| {
        let at = a as usize;
        ram.get(at..at + n as usize).map_or(0u64, |b| b.iter().rev().fold(0, |v, &x| v << 8 | x as u64))
    };
    if player == 0 || player >= RAM_END {
        return None;
    }
    let can = |hand: u32| {
        let w = rd(player + hand, 4) as u32;
        w != 0 && w < RAM_END && rd(w + WEAPON_ATTR, 8) & CAN_DROP != 0
    };
    if can(RIGHT_HAND) {
        Some(Hand::Right)
    } else if can(LEFT_HAND) {
        Some(Hand::Left)
    } else {
        None
    }
}

/// What to press.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Press {
    /// A key, mouse button or controller button, by name.
    Named(String),
    /// The d-pad, one arm lit: right (`true`) or left.
    Dpad(bool),
}

/// The input that drops `hand`'s item on the device in use; None when the
/// player left it without a key.
pub fn press(c: &Controls, device: Option<PadKind>, hand: Hand) -> Option<Press> {
    let action = if hand == Hand::Right { DPAD_RIGHT } else { DPAD_LEFT };
    let Some(kind) = device else {
        return c.bindings(action).first().map(|&i| Press::Named(display_name(i)));
    };
    let name = if hand == Hand::Right { "pad_dpad_right" } else { "pad_dpad_left" };
    let i = crate::gamepad::PS2_BUTTONS.iter().position(|b| b.1 == name)?;
    Some(match c.pad_map.0[i] {
        Button::DPadRight => Press::Dpad(true),
        Button::DPadLeft => Press::Dpad(false),
        b => Press::Named(button_label(b, Some(kind))),
    })
}

/// Under the slot of the item box that shows `hand`'s item (the right
/// one is the right hand's), for the HUD area `r` (x, y, w, h) and the
/// HUD's size: the row's height and its top-left corner.
pub fn layout(r: [f32; 4], scale: f32, hand: Hand) -> (u32, u32, u32) {
    // In picture heights, measured on the game's own box.
    let left = if hand == Hand::Right { 0.19 } else { 0.05 };
    let top = 0.205;
    let h = (r[3] * 0.05 * scale).round().max(18.0) as u32;
    let x = (r[0] + r[3] * left * scale).max(0.0) as u32;
    let y = (r[1] + r[3] * top * scale).max(0.0) as u32;
    (h, x, y)
}

/// Paints the row, `h` pixels tall: the key or button, then "Drop".
pub fn paint(fonts: &Fonts, h: u32, press: &Press) -> Canvas {
    const WORD: &str = "Drop";
    let hf = h as f32;
    let (small, word) = (hf * 0.6, hf * 0.72);
    let cap = match press {
        Press::Named(n) => (Canvas::measure(fonts, Face::Belleza, small, n) + hf * 0.55).max(hf * 0.92),
        Press::Dpad(_) => hf * 0.92,
    };
    let pad = (hf * 0.05).max(1.0);
    let word_x = pad + cap + hf * 0.28;
    let w = word_x + Canvas::measure(fonts, Face::Belleza, word, WORD) + hf * 0.2;
    let mut c = Canvas::new(w.ceil() as u32, h);
    let (gold, dark) = (rgb(0xe8d6a0, 1.0), rgb(0x1a1712, 0.88));
    let line = (hf * 0.045).max(1.0);
    match press {
        Press::Named(n) => {
            let (y, ch) = (pad, hf - 2.0 * pad);
            c.rrect(pad, y, cap, ch, hf * 0.2, dark);
            c.rrect_line(pad, y, cap, ch, hf * 0.2, line, gold);
            c.text_centred(fonts, Face::Belleza, small, pad + cap / 2.0, hf * 0.5 + small * 0.34, n, gold);
        }
        Press::Dpad(right) => {
            // The whole pad dark with a thin edge, the arm to press lit.
            let (cx, cy) = (pad + cap / 2.0, hf / 2.0);
            let (arm, t) = (hf * 0.45, hf * 0.3);
            let r = hf * 0.05;
            for (g, col) in [(0.0, gold), (line, rgb(0x1a1712, 1.0))] {
                c.rrect(cx - arm + g, cy - t / 2.0 + g, 2.0 * (arm - g), t - 2.0 * g, r, col);
                c.rrect(cx - t / 2.0 + g, cy - arm + g, t - 2.0 * g, 2.0 * (arm - g), r, col);
            }
            let x = if *right { cx + t / 2.0 } else { cx - arm };
            c.rrect(x, cy - t / 2.0, arm - t / 2.0, t, r, gold);
        }
    }
    // Readable over any picture: a dark edge round the word.
    let (y, o) = (hf * 0.5 + word * 0.34, (hf * 0.045).max(1.0));
    for (dx, dy) in [(-o, 0.0), (o, 0.0), (0.0, -o), (0.0, o), (o, o)] {
        c.text(fonts, Face::Belleza, word, word_x + dx, y + dy, WORD, rgb(0x000000, 0.7));
    }
    c.text(fonts, Face::Belleza, word, word_x, y, WORD, rgb(0xf4ecd8, 1.0));
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_can_be_dropped_counts() {
        let mut ram = vec![0u8; 0x10000];
        let (pl, w) = (0x1000u32, 0x4000u32);
        assert_eq!(held(&ram, pl), None);
        ram[(pl + LEFT_HAND) as usize..][..4].copy_from_slice(&w.to_le_bytes());
        assert_eq!(held(&ram, pl), None);
        ram[(w + WEAPON_ATTR + 4) as usize] = 1;
        assert_eq!(held(&ram, pl), Some(Hand::Left));
        ram[(pl + RIGHT_HAND) as usize..][..4].copy_from_slice(&w.to_le_bytes());
        assert_eq!(held(&ram, pl), Some(Hand::Right));
        assert_eq!((held(&ram, 0), held(&ram, 0xffff_fff0)), (None, None));
    }

    #[test]
    fn it_names_the_device_in_use() {
        let c = Controls::load(std::path::Path::new("/nonexistent"));
        assert_eq!(press(&c, None, Hand::Right), Some(Press::Named("G".into())));
        assert_eq!(press(&c, None, Hand::Left), Some(Press::Named("Left Arrow".into())));
        assert_eq!(press(&c, Some(PadKind::Xbox), Hand::Right), Some(Press::Dpad(true)));
        assert_eq!(press(&c, Some(PadKind::PlayStation), Hand::Left), Some(Press::Dpad(false)));
    }

    /// `SOR_MENU_SHOTS=dir cargo test -p reforged drop_prompt_shots -- --ignored`
    #[test]
    #[ignore]
    fn drop_prompt_shots() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let f = Fonts::new();
        for (k, p) in [Press::Named("G".into()), Press::Dpad(true), Press::Named("Left Arrow".into())].iter().enumerate() {
            let c = paint(&f, layout([0.0, 0.0, 3840.0, 2160.0], 1.0, Hand::Right).0, p);
            let file = std::fs::File::create(std::path::Path::new(&dir).join(format!("drop-prompt-{k}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        }
    }
}
