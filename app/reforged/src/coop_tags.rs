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
    /// Over a guard who is noticing the player (F1 "Guards notice you"),
    /// instead of a name: `at` may then lie outside the picture, and the
    /// mark goes to the nearest edge.
    pub notice: Option<Noticing>,
    /// Whose head, and the point over it in the world.
    pub work: u32,
    pub point: [f32; 3],
}

/// How far along a guard is, in steps worth a new picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Noticing {
    /// 0..=[`FILL_STEPS`].
    pub fill: u8,
    /// He is sure: the alarm is on.
    pub sure: bool,
}

/// Pictures of a filling mark, empty to full.
pub const FILL_STEPS: u8 = 30;

/// Where each wanted player's head is on the picture (players off the
/// picture or behind the camera get none).
pub fn read(m: &mut sor_machine::Machine, want: &[(usize, String, Rgba)]) -> Vec<Tag> {
    let mut out = Vec::new();
    for (k, text, colour) in want {
        let w = rd(m, sor_machine::coop::PLAYER_SLOTS + 4 * *k as u32);
        if w == 0 {
            continue;
        }
        if let Some((point, at)) = over_head(m, w) {
            out.push(Tag { player: *k, text: text.clone(), colour: *colour, at, notice: None, work: w, point });
        }
    }
    out
}

/// The point over a character's head, and where it is on the picture.
fn over_head(m: &mut sor_machine::Machine, w: u32) -> Option<([f32; 3], (f32, f32))> {
    let p = head(m, w)?;
    Some((p, m.project(p)?))
}

/// The point over a character's head in the world.
fn head(m: &mut sor_machine::Machine, w: u32) -> Option<[f32; 3]> {
    let f = |m: &mut sor_machine::Machine, o: u32| f32::from_bits(rd(m, w + o));
    let (x, y, z, height) = (f(m, 0x90), f(m, 0x94), f(m, 0x98), f(m, 0x300));
    if !(x.is_finite() && y.is_finite() && z.is_finite()) {
        return None;
    }
    let h = if height.is_finite() && height > 0.0 { height } else { 170.0 };
    // Up is +y (the game's own lock-on looks from y + 0.95 height).
    Some([x, y + h + LIFT, z])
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
        .filter_map(|(i, &(w, colour))| {
            let (point, at) = over_head(m, w)?;
            Some(Tag { player: 4 + i, text: String::new(), colour, at, notice: None, work: w, point })
        })
        .collect()
}

/// Marks over the guards noticing the player, from slot `first` on.
pub fn read_notices(m: &mut sor_machine::Machine, first: usize) -> Vec<Tag> {
    let mut want = sor_machine::guard_notice::global().notices(&m.ram.main);
    want.truncate(MAX.saturating_sub(first));
    // (Each guard keeps his slot while the others fill.)
    want.sort_by_key(|n| n.guard);
    let ws = m.screen_matrix();
    want.iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let point = head(m, n.guard)?;
            let notice = Noticing { fill: (n.fill * FILL_STEPS as f32).round() as u8, sure: n.sure };
            Some(Tag { player: first + i, text: String::new(), colour: [0.0; 4], at: anywhere(&ws, point), notice: Some(notice), work: n.guard, point })
        })
        .collect()
}

/// Like `Machine::project`, also for points off the picture; one behind
/// the camera counts as far out on the side it is on.
pub fn anywhere(ws: &[[f32; 4]; 4], p: [f32; 3]) -> (f32, f32) {
    let c = |i: usize| ws[0][i] * p[0] + ws[1][i] * p[1] + ws[2][i] * p[2] + ws[3][i];
    let w = c(3);
    // GS coordinates: the picture is 512 x 224 round (2048, 2048).
    let (x, y) = (c(0) - 2048.0 * w, c(1) - 2048.0 * w);
    if w > 1e-3 {
        (0.5 + x / w / 512.0, 0.5 + y / w / 224.0)
    } else {
        (if x < 0.0 { -100.0 } else { 100.0 }, 0.5)
    }
}

/// Where a mark's canvas (`w` x `h`, its tip at the bottom centre) goes
/// for a tip at `(x, y)`: kept whole inside the picture `r`. One off to a
/// side stays clear of the corners, where the item box and the mini map are.
pub fn inside(r: [f32; 4], w: f32, h: f32, x: f32, y: f32) -> (u32, u32) {
    let edge = r[3] * 0.03;
    let put = |v: f32, lo: f32, hi: f32| v.min(hi).max(lo).max(0.0) as u32;
    let y = if (r[0]..=r[0] + r[2]).contains(&x) { y } else { y.min(r[1] + r[3] * 0.75).max(r[1] + r[3] * 0.4) };
    (
        put(x - w / 2.0, r[0] + edge, r[0] + r[2] - edge - w),
        put(y - h, r[1] + edge, r[1] + r[3] - edge - h),
    )
}

/// The canvas size of a guard's mark for a picture `ph` pixels tall.
pub fn notice_size(ph: f32) -> (u32, u32) {
    let h = (ph * 0.06).round().max(20.0);
    ((h * 1.1) as u32, h as u32)
}

/// Paints a guard's mark: an arrow point over his head that fills from its
/// tip, yellow to orange, and turns red when he is sure.
pub fn paint_notice(fonts: &Fonts, w: u32, h: u32, n: Noticing) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (cx, hf) = (w as f32 / 2.0, h as f32);
    let (top, tip, half) = (hf * 0.12, hf * 0.92, hf * 0.42);
    let point = |c: &mut Canvas, grow: f32, up: f32, col: Rgba| {
        // `up`: how much of it, from the tip.
        let y = tip - (tip - top) * up;
        c.triangle((cx - half * up - grow, y - grow * 0.6), (cx + half * up + grow, y - grow * 0.6), (cx, tip + grow), col);
    };
    point(&mut c, hf * 0.075, 1.0, [0.0, 0.0, 0.0, 0.85]);
    point(&mut c, hf * 0.03, 1.0, [0.95, 0.9, 0.78, 1.0]);
    point(&mut c, 0.0, 1.0, [0.1, 0.09, 0.07, 1.0]);
    let f = if n.sure { 1.0 } else { n.fill.min(FILL_STEPS) as f32 / FILL_STEPS as f32 };
    let col = if n.sure { [0.88, 0.08, 0.05, 1.0] } else { [1.0, 0.82 - 0.38 * f, 0.1 * (1.0 - f), 1.0] };
    if f > 0.0 {
        point(&mut c, 0.0, f, col);
    }
    if n.sure {
        c.text_centred(fonts, Face::Cinzel, hf * 0.5, cx, hf * 0.56, "!", [1.0, 1.0, 1.0, 1.0]);
    }
    c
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

    #[test]
    fn a_mark_behind_or_beside_stays_on_the_picture() {
        // Looking down +z: 2048 is the middle.
        let ws = [[512.0, 0.0, 0.0, 0.0], [0.0, 224.0, 0.0, 0.0], [2048.0, 2048.0, 0.0, 1.0], [0.0; 4]];
        assert_eq!(anywhere(&ws, [0.0, 0.0, 10.0]), (0.5, 0.5));
        assert_eq!(anywhere(&ws, [5.0, 0.0, 10.0]), (1.0, 0.5));
        assert!(anywhere(&ws, [20.0, 0.0, 10.0]).0 > 1.0);
        assert!(anywhere(&ws, [20.0, 0.0, -10.0]).0 > 1.0);
        assert!(anywhere(&ws, [-20.0, 0.0, -10.0]).0 < 0.0);
        let r = [0.0, 0.0, 1920.0, 1080.0];
        assert_eq!(inside(r, 100.0, 50.0, 960.0, 540.0), (910, 490));
        assert_eq!(inside(r, 100.0, 50.0, 960.0, -9e9), (910, 32));
        assert_eq!(inside(r, 100.0, 50.0, 9e9, -9e9), (1787, 382));
        assert_eq!(inside(r, 100.0, 50.0, -9e9, 9e9), (32, 760));
    }

    /// `SOR_MENU_SHOTS=dir cargo test -p reforged notice_shots -- --ignored`
    #[test]
    #[ignore]
    fn notice_shots() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let f = Fonts::new();
        let (w, h) = notice_size(2160.0);
        for (k, (fill, sure)) in [(3, false), (15, false), (28, false), (30, true)].into_iter().enumerate() {
            let c = paint_notice(&f, w, h, Noticing { fill, sure });
            let file = std::fs::File::create(std::path::Path::new(&dir).join(format!("notice-{k}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        }
    }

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
