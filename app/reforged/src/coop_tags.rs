//! Co-op name tags: "P1".."P4" floating over each player, in the colour
//! they picked (see `coop_menu`). Positions come from the game's own
//! perspective (`Machine::project`), a little over the head; a tag's
//! small canvas is painted once and only moved as the player moves.

use crate::ui::{Canvas, Face, Fonts, Rgba};

/// Over the head: this much above the player's height.
const LIFT: f32 = 18.0;

/// One tag this frame: player (0..3), text, colour, and where it sits on
/// the game's picture (0..1).
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    pub player: usize,
    pub text: String,
    pub colour: Rgba,
    pub at: (f32, f32),
}

/// Where each wanted player's head is on the picture (players off the
/// picture or behind the camera get none).
pub fn read(m: &mut sor_machine::Machine, want: &[(usize, String, Rgba)]) -> Vec<Tag> {
    let mut out = Vec::new();
    for (k, text, colour) in want {
        let w = rd(m, sor_machine::coop::PLAYER_SLOTS + 4 * *k as u32);
        if w == 0 {
            continue;
        }
        if let Some(at) = over_head(m, w) {
            out.push(Tag { player: *k, text: text.clone(), colour: *colour, at });
        }
    }
    out
}

/// Where the point over a character's head is on the picture.
fn over_head(m: &mut sor_machine::Machine, w: u32) -> Option<(f32, f32)> {
    let f = |m: &mut sor_machine::Machine, o: u32| f32::from_bits(rd(m, w + o));
    let (x, y, z, height) = (f(m, 0x90), f(m, 0x94), f(m, 0x98), f(m, 0x300));
    if !(x.is_finite() && y.is_finite() && z.is_finite()) {
        return None;
    }
    let h = if height.is_finite() && height > 0.0 { height } else { 170.0 };
    // Up is +y (the game's own lock-on looks from y + 0.95 height).
    m.project([x, y + h + LIFT, z])
}

fn rd(m: &mut sor_machine::Machine, a: u32) -> u32 {
    (0..4).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i))
}

/// Marks over Team Fights' computer fighters: (work, colour). They are
/// numbered after the players.
pub fn read_marks(m: &mut sor_machine::Machine, want: &[(u32, Rgba)]) -> Vec<Tag> {
    want.iter()
        .take(MAX - 4)
        .enumerate()
        .filter_map(|(i, &(w, colour))| Some(Tag { player: 4 + i, text: String::new(), colour, at: over_head(m, w)? }))
        .collect()
}

/// Tags and marks on screen at once.
pub const MAX: usize = 4 + 2 * sor_machine::team_fights::MAX_SIZE as usize;

/// A tag's canvas size for a picture `ph` pixels tall.
pub fn size(ph: f32) -> (u32, u32) {
    let h = (ph * 0.045).round().max(16.0);
    ((h * 2.2) as u32, h as u32)
}

/// Paints one tag: the text in its colour with a dark outline and a
/// small pointer under it.
pub fn paint(fonts: &Fonts, w: u32, h: u32, text: &str, colour: Rgba) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    if text.is_empty() {
        // A mark: only the arrow, bolder, outlined.
        let tip = (wf / 2.0, hf * 0.95);
        for (t, col) in [(hf * 0.2, [0.0, 0.0, 0.0, 0.75]), (hf * 0.12, colour)] {
            for s in [-1.0f32, 1.0] {
                c.line((tip.0 + s * hf * 0.2, tip.1 - hf * 0.26), tip, t, col);
            }
        }
        return c;
    }
    let size = hf * 0.62;
    let cy = hf * 0.62;
    let o = (size * 0.07).max(1.0);
    for (dx, dy) in [(-o, 0.0), (o, 0.0), (0.0, -o), (0.0, o), (o, o)] {
        c.text_centred(fonts, Face::Cinzel, size, wf / 2.0 + dx, cy + dy, text, [0.0, 0.0, 0.0, 0.75]);
    }
    c.text_centred(fonts, Face::Cinzel, size, wf / 2.0, cy, text, colour);
    let t = (hf * 0.08).max(1.0);
    let tip = hf * 0.97;
    c.line((wf / 2.0 - hf * 0.12, tip - hf * 0.14), (wf / 2.0, tip), t, colour);
    c.line((wf / 2.0 + hf * 0.12, tip - hf * 0.14), (wf / 2.0, tip), t, colour);
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SOR_MENU_SHOTS=dir cargo test -p reforged coop_tag_shots -- --ignored`
    #[test]
    #[ignore]
    fn coop_tag_shots() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let f = Fonts::new();
        let (w, h) = size(1080.0);
        for (k, col) in [0xe02a24u32, 0x2a6cff].iter().enumerate() {
            let rgba = [(col >> 16 & 255) as f32 / 255.0, (col >> 8 & 255) as f32 / 255.0, (col & 255) as f32 / 255.0, 1.0];
            let c = paint(&f, w, h, "", rgba);
            let file = std::fs::File::create(std::path::Path::new(&dir).join(format!("team-mark-{k}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        }
        for (k, col) in [0x2a6cffu32, 0xe03030, 0x30c040, 0xe8c020].iter().enumerate() {
            let rgba = [(col >> 16 & 255) as f32 / 255.0, (col >> 8 & 255) as f32 / 255.0, (col & 255) as f32 / 255.0, 1.0];
            let c = paint(&f, w, h, &format!("P{}", k + 1), rgba);
            let file = std::fs::File::create(std::path::Path::new(&dir).join(format!("coop-tag-{}.png", k + 1))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        }
    }
}
