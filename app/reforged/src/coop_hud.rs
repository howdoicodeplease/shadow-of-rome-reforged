//! Local co-op: player 2's life bar, top right of the picture, in the
//! colours of the game's own gauge (player 1 keeps the game's HUD, top
//! left). Painted on a small canvas only when the numbers or the window
//! size change.

use crate::ui::{rgb, Canvas, Face, Fonts};

/// What the bar shows: life and life max (the work's `mLife` / `mLife_max`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct P2Bar {
    pub life: i16,
    pub max: i16,
    /// A player who is down: (player number 1..2, revive progress 0..100).
    pub down: Option<(u8, u8)>,
}

/// Reads player 2's bar from guest RAM (`classWORK_MAN::mpPlayer_work[1]`).
pub fn read(m: &mut sor_machine::Machine) -> Option<P2Bar> {
    let rd = |m: &mut sor_machine::Machine, a: u32, n: u32| (0..n).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i));
    let w = rd(m, sor_machine::coop::PLAYER_SLOTS + 4, 4);
    if w == 0 || rd(m, w, 1) & 8 != 0 {
        return None;
    }
    let max = rd(m, w + 0x380, 2) as i16;
    let life = rd(m, w + sor_machine::coop::LIFE, 2) as i16;
    let (fl, f1, f2, ft) = sor_machine::coop::DOWN_FIELDS;
    let mut down = None;
    for (n, slot) in [(1u8, 0u32), (2, 1)] {
        let p = rd(m, sor_machine::coop::PLAYER_SLOTS + 4 * slot, 4);
        if p == 0 {
            continue;
        }
        let st = sor_machine::coop::down_state(rd(m, p + fl, 2) as i16, rd(m, p + f1, 1) as u8, rd(m, p + f2, 1) as u8, rd(m, p + ft, 2) as i16);
        if let Some(prog) = st {
            let pct = (prog.unwrap_or(0).max(0) as u32 * 100 / sor_machine::coop::REVIVE_TICKS as u32).min(100) as u8;
            down = Some((n, pct));
            break;
        }
    }
    (max > 0).then_some(P2Bar { life: life.max(0), max, down })
}

/// Where the bar goes for a picture rectangle `r` (x, y, w, h): its
/// canvas size and top-left corner.
/// Two rows: the bar, then (only while someone is down) the revive line.
pub fn layout(r: [f32; 4]) -> (u32, u32, u32, u32) {
    let w = (r[3] * 0.42).round().max(120.0) as u32;
    let h = 2 * (r[3] * 0.05).round().max(18.0) as u32;
    let x = (r[0] + r[2] - w as f32 - r[3] * 0.04).max(0.0) as u32;
    let y = (r[1] + r[3] * 0.045).max(0.0) as u32;
    (w, h, x, y)
}

/// Paints the bar on a `w` x `h` canvas.
pub fn paint(fonts: &Fonts, w: u32, h: u32, bar: P2Bar) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, (h / 2) as f32);
    let label = hf * 0.8;
    let lw = Canvas::measure(fonts, Face::Belleza, label, "P2") + hf * 0.4;
    // Frame, then the empty gauge, then the life (yellow, as the game's).
    let gx = lw;
    let gw = (wf - lw).max(1.0);
    let gy = hf * 0.25;
    let gh = hf * 0.5;
    c.rect(gx, gy - 2.0, gw, gh + 4.0, rgb(0x2a2620, 0.9));
    c.rect(gx + 2.0, gy, gw - 4.0, gh, rgb(0x5a1010, 0.9));
    let k = (bar.life as f32 / bar.max as f32).clamp(0.0, 1.0);
    if k > 0.0 {
        c.rect(gx + 2.0, gy, (gw - 4.0) * k, gh, rgb(0xf0e010, 1.0));
    }
    // (text y is the baseline)
    c.text(fonts, Face::Belleza, label, 0.0, hf * 0.5 + label * 0.36, "P2", rgb(0xf0e0b0, 1.0));
    // Someone down: "P1 DOWN" and how far the revive has got (the
    // partner stands close to fill it).
    if let Some((n, pct)) = bar.down {
        let y = hf;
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
        let (w, h, x, y) = layout(r);
        assert!(x as f32 + w as f32 <= r[0] + r[2]);
        assert!(x as f32 > r[0] + r[2] / 2.0);
        assert!(y < 100 && h > 0);
        let c = paint(&Fonts::new(), w, h, P2Bar { life: 1000, max: 2048, down: Some((1, 40)) });
        assert_eq!((c.w, c.h), (w, h));
    }

    /// `SOR_MENU_SHOTS=dir cargo test -p reforged coop_hud_shot -- --ignored`
    #[test]
    #[ignore]
    fn coop_hud_shot() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let (w, h, _, _) = layout([0.0, 0.0, 1920.0, 1080.0]);
        for (name, down) in [("coop-hud", None), ("coop-hud-down", Some((1u8, 0u8))), ("coop-hud-revive", Some((2, 60)))] {
            let c = paint(&Fonts::new(), w, h, P2Bar { life: 1300, max: 2048, down });
            let f = std::fs::File::create(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        }
    }
}
