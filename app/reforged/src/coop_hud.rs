//! Local co-op: the other players' life bars (players 2..4), top right of
//! the picture, in the colours of the game's own gauge (player 1 keeps the
//! game's HUD, top left). Painted on a small canvas only when the numbers
//! or the window size change.

use crate::ui::{rgb, Canvas, Face, Fonts};

/// What the bars show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct P2Bar {
    /// Players 2..4: life and life max (`mLife` / `mLife_max`), when in.
    pub bars: [Option<(i16, i16)>; 3],
    /// A player who is down: (player number 1..4, revive progress 0..100).
    /// Not shown in Fight Each Other (no revives there).
    pub down: Option<(u8, u8)>,
}

impl P2Bar {
    /// Rows of bars.
    pub fn rows(&self) -> u32 {
        self.bars.iter().filter(|b| b.is_some()).count() as u32
    }
}

/// Reads the bars from guest RAM (`classWORK_MAN::mpPlayer_work[1..4]`).
pub fn read(m: &mut sor_machine::Machine, revives: bool) -> Option<P2Bar> {
    let rd = |m: &mut sor_machine::Machine, a: u32, n: u32| (0..n).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i));
    let mut bars = [None; 3];
    for slot in 1..4u32 {
        let w = rd(m, sor_machine::coop::PLAYER_SLOTS + 4 * slot, 4);
        if w == 0 || rd(m, w, 1) & 8 != 0 {
            continue;
        }
        let max = rd(m, w + 0x380, 2) as i16;
        let life = rd(m, w + sor_machine::coop::LIFE, 2) as i16;
        if max > 0 {
            bars[slot as usize - 1] = Some((life.max(0), max));
        }
    }
    if bars.iter().all(|b| b.is_none()) {
        return None;
    }
    let (fl, f1, f2, ft) = sor_machine::coop::DOWN_FIELDS;
    let mut down = None;
    for slot in (0..4u32).filter(|_| revives) {
        let p = rd(m, sor_machine::coop::PLAYER_SLOTS + 4 * slot, 4);
        if p == 0 {
            continue;
        }
        let st = sor_machine::coop::down_state(rd(m, p + fl, 2) as i16, rd(m, p + f1, 1) as u8, rd(m, p + f2, 1) as u8, rd(m, p + ft, 2) as i16);
        if let Some(prog) = st {
            let pct = (prog.unwrap_or(0).max(0) as u32 * 100 / sor_machine::coop::REVIVE_TICKS as u32).min(100) as u8;
            down = Some((slot as u8 + 1, pct));
            break;
        }
    }
    Some(P2Bar { bars, down })
}

/// Where the bars go for a picture rectangle `r` (x, y, w, h): canvas size
/// and top-left corner. One row per bar, then one for the revive line
/// (drawn only while someone is down).
/// The part of the picture `r` the HUD spreads over (`hud_aspect`, width
/// over height; infinite = the whole picture, as the renderer's
/// `Settings::hud_aspect`), centred.
pub fn hud_area(r: [f32; 4], hud_aspect: f32) -> [f32; 4] {
    let w = if hud_aspect.is_finite() && hud_aspect > 0.0 { r[2].min(r[3] * hud_aspect.max(4.0 / 3.0)) } else { r[2] };
    [r[0] + (r[2] - w) / 2.0, r[1], w, r[3]]
}

pub fn layout(r: [f32; 4], rows: u32) -> (u32, u32, u32, u32) {
    let w = (r[3] * 0.42).round().max(120.0) as u32;
    let h = (rows.max(1) + 1) * (r[3] * 0.05).round().max(18.0) as u32;
    let x = (r[0] + r[2] - w as f32 - r[3] * 0.04).max(0.0) as u32;
    let y = (r[1] + r[3] * 0.045).max(0.0) as u32;
    (w, h, x, y)
}

/// Paints the bars on a `w` x `h` canvas.
pub fn paint(fonts: &Fonts, w: u32, h: u32, bar: P2Bar) -> Canvas {
    let mut c = Canvas::new(w, h);
    let rows = bar.rows().max(1);
    let (wf, hf) = (w as f32, (h / (rows + 1)) as f32);
    let label = hf * 0.8;
    let lw = Canvas::measure(fonts, Face::Belleza, label, "P4") + hf * 0.4;
    let gx = lw;
    let gw = (wf - lw).max(1.0);
    let mut row = 0.0;
    for (k, b) in bar.bars.iter().enumerate() {
        let Some((life, max)) = *b else { continue };
        let top = row * hf;
        row += 1.0;
        // The game's sword life bar, drawn in code (sor_hudart) and
        // pointing left (the bar sits top right), the life in its blade,
        // emptying towards the point like player 1's.
        let sh = (hf * 0.92).round().max(8.0) as u32;
        let sw = gw.round().max(sor_hudart::sword_ends(sh) + 8.0) as u32;
        let (img, fl) = sor_hudart::paint_sword(sw, sh, true);
        let tex: Vec<[f32; 4]> = img.chunks_exact(4).map(|p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, p[3] as f32 / 255.0]).collect();
        let sy = top + (hf - sh as f32) / 2.0;
        c.image_part(&tex, sw, sh, [0.0, 0.0, sw as f32, sh as f32], [gx, sy, sw as f32, sh as f32], [1.0; 4]);
        let f = (life as f32 / max as f32).clamp(0.0, 1.0);
        if f > 0.0 {
            let fw = (fl[2] - fl[0]) * f;
            let (fx, fy, fh) = (gx + fl[2] - fw, sy + fl[1], fl[3] - fl[1]);
            // Gold, light on top (as the Modern HUD's own bar).
            c.rect_with(fx, fy, fw, fh, |_, v| {
                let (a, b) = ([1.0, 0.957, 0.408], [0.91, 0.627, 0.063]);
                let t = v.clamp(0.0, 1.0);
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, 1.0]
            });
        }
        // (text y is the baseline)
        c.text(fonts, Face::Belleza, label, 0.0, top + hf * 0.5 + label * 0.36, &format!("P{}", k + 2), rgb(0xf0e0b0, 1.0));
    }
    // Someone down: "P1 DOWN" and how far the revive has got (a partner
    // stands close to fill it).
    if let Some((n, pct)) = bar.down {
        let y = row * hf;
        let small = hf * 0.55;
        let text = if pct > 0 { format!("P{n} DOWN  reviving") } else { format!("P{n} DOWN  stand close to revive") };
        c.text(fonts, Face::Belleza, small, gx, y + small * 0.95, &text, rgb(0xff6050, 1.0));
        let py = y + hf * 0.8;
        c.rect(gx, py, gw, hf * 0.14, rgb(0x2a2620, 0.9));
        if pct > 0 {
            c.rect(gx, py, gw * pct as f32 / 100.0, hf * 0.14, rgb(0xf0f0f0, 1.0));
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_sits_top_right_inside_the_picture() {
        let r = [240.0, 0.0, 1440.0, 1080.0];
        let bar = P2Bar { bars: [Some((1000, 2048)), Some((500, 2048)), None], down: Some((1, 40)) };
        let (w, h, x, y) = layout(r, bar.rows());
        assert!(x as f32 + w as f32 <= r[0] + r[2]);
        assert!(x as f32 > r[0] + r[2] / 2.0);
        assert!(y < 100 && h > 0);
        let c = paint(&Fonts::new(), w, h, bar);
        assert_eq!((c.w, c.h), (w, h));
    }

    #[test]
    fn bar_follows_the_hud_area_on_ultrawide() {
        let r = [0.0, 0.0, 5120.0, 1440.0];
        assert_eq!(hud_area(r, f32::INFINITY), r);
        let a = hud_area(r, 16.0 / 9.0);
        assert_eq!(a, [1280.0, 0.0, 2560.0, 1440.0]);
        let (w, _, x, _) = layout(a, 1);
        assert!(x + w <= 3840 && x > 2560);
        assert_eq!(hud_area([0.0, 0.0, 1920.0, 1080.0], 21.0 / 9.0), [0.0, 0.0, 1920.0, 1080.0]);
    }

    /// `SOR_MENU_SHOTS=dir cargo test -p reforged coop_hud_shot -- --ignored`
    #[test]
    #[ignore]
    fn coop_hud_shot() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let two = [Some((1300, 2048)), None, None];
        let four = [Some((1300, 2048)), Some((400, 2048)), Some((2048, 2048))];
        for (name, bars, down) in [("coop-hud", two, None), ("coop-hud-down", two, Some((1u8, 0u8))), ("coop-hud-revive", two, Some((2, 60))), ("coop-hud-4", four, None)] {
            let bar = P2Bar { bars, down };
            let (w, h, _, _) = layout([0.0, 0.0, 1920.0, 1080.0], bar.rows());
            let c = paint(&Fonts::new(), w, h, bar);
            let f = std::fs::File::create(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        }
    }
}
