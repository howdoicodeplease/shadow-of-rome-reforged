//! HUD style Modern: the arena's crowd meter drawn by the PC, in place of
//! the game's (`sor_machine::native::hud::pc::crowd`). The game's meter is
//! a picture whose fill jumps by a few pixels every frame (it adds a
//! random -3..+4 px on purpose); this one shows the true excitement,
//! moves smoothly, glows as the crowd nears its peak, pulses when it is
//! full, and rolls the salvo total up with a "+N" for each new salvo.
//! Drawn in code (shapes and the Cinzel/Belleza fonts), sharp at any size,
//! bottom right of the HUD area.

use sor_machine::native::hud::pc::Crowd;

use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

/// Canvas size and top-left corner for HUD area `r` (x, y, w, h).
pub fn layout(r: [f32; 4]) -> (u32, u32, u32, u32) {
    let h = (r[3] * 0.125).round().max(60.0);
    let w = (h * 2.9).round();
    let m = r[3] * 0.035;
    let x = (r[0] + r[2] - w - m).max(0.0);
    let y = (r[1] + r[3] - h - m).max(0.0);
    (w as u32, h as u32, x as u32, y as u32)
}

/// The meter between frames: what it shows (eased toward the game's
/// numbers) and its little animations. Times in seconds.
#[derive(Debug, Clone, Default)]
pub struct CrowdHud {
    /// Fill shown, 0..1.
    frac: Option<f32>,
    /// Salvo total shown (rolls up to the game's).
    total: Option<f32>,
    /// A new salvo: its size and how long ago it came.
    pop: Option<(i32, f32)>,
    /// Bright where the fill just grew (fades).
    gain: f32,
    /// Running clock for pulses.
    t: f32,
}

/// What to paint this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub frac: f32,
    pub total: i64,
    pub state: u8,
    pub glow: f32,
    pub gain: f32,
    pub pop: Option<(i32, f32)>,
    pub t: f32,
}

impl CrowdHud {
    /// Moves on by `dt` seconds toward the game's numbers `c`.
    pub fn step(&mut self, c: &Crowd, dt: f32) -> Look {
        let dt = dt.clamp(0.0, 0.1);
        self.t += dt;
        let target = if c.max > 0 { (c.meter.clamp(0, c.max) as f32 / c.max as f32).clamp(0.0, 1.0) } else { 0.0 };
        let k = 1.0 - (-dt * 9.0).exp();
        let frac = match self.frac {
            Some(f) if (f - target).abs() < 0.5 => {
                if target > f + 0.002 {
                    self.gain = (self.gain + (target - f) * 6.0).min(1.0);
                }
                f + (target - f) * k
            }
            _ => target,
        };
        self.frac = Some(frac);
        self.gain *= (-dt * 2.5).exp();
        let goal = c.total.max(0) as f32;
        let total = match self.total {
            Some(s) if goal >= s && goal - s < 100_000.0 => {
                if goal > s + 0.5 && self.pop.is_none_or(|p| p.1 > 0.2) {
                    let n = (goal - s).round() as i32;
                    self.pop = Some((if c.salvo > 0 { c.salvo } else { n }, 0.0));
                }
                // About half a second to roll up, whatever the size.
                let s2 = s + (goal - s) * (1.0 - (-dt * 7.0).exp());
                if goal - s2 < 0.5 { goal } else { s2 }
            }
            _ => goal,
        };
        self.total = Some(total);
        if let Some(p) = self.pop.as_mut() {
            p.1 += dt;
        }
        if self.pop.is_some_and(|p| p.1 > 1.6) {
            self.pop = None;
        }
        let glow = match c.state {
            1 => 0.65 + 0.35 * (self.t * 5.0).sin(),
            0 if frac > 0.75 => (frac - 0.75) / 0.25 * (0.55 + 0.25 * (self.t * 6.0).sin()),
            4 => 0.4 + 0.3 * (self.t * 8.0).sin(),
            _ => 0.0,
        };
        Look { frac, total: total.round() as i64, state: c.state, glow: glow.clamp(0.0, 1.0), gain: self.gain, pop: self.pop, t: self.t }
    }
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}

/// The fill colour at `u` along the bar: the game's green to gold, and a
/// hot orange at the top.
fn fill_colour(u: f32) -> Rgba {
    let stops = [(0.0, rgb(0x1f7a2e, 1.0)), (0.45, rgb(0x7cc43a, 1.0)), (0.8, rgb(0xf2d23a, 1.0)), (1.0, rgb(0xff8a26, 1.0))];
    for w in stops.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        if u <= b {
            return mix(ca, cb, (u - a) / (b - a));
        }
    }
    stops[3].1
}

/// "2,869".
pub fn grouped(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// The words over the bar for the crowd's state.
fn mood(l: &Look) -> &'static str {
    match l.state {
        1 => "ON THEIR FEET",
        2 | 3 => "A GIFT FROM THE CROWD",
        4 => "THE CROWD'S WEAPON",
        _ if l.frac >= 0.75 => "ROARING",
        _ if l.frac >= 0.4 => "CHEERING",
        _ => "WATCHING",
    }
}

/// Paints the meter on a `w` x `h` canvas.
pub fn paint(fonts: &Fonts, w: u32, h: u32, l: &Look) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    let u = hf / 100.0;
    let gold = rgb(0xf0dca0, 1.0);
    let shade = rgb(0x000000, 0.55);
    // A soft dark plate behind it, so it reads on bright sand.
    {
        let soft = 16.0 * u;
        let (cx, cy, hx, hy, rr) = (wf / 2.0, hf / 2.0, wf / 2.0 - soft, hf / 2.0 - soft, 10.0 * u);
        c.sdf(0.0, 0.0, wf, hf, rgb(0x000000, 0.34), |px, py| {
            let qx = (px - cx).abs() - hx + rr;
            let qy = (py - cy).abs() - hy + rr;
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rr;
            d / soft + 0.5
        });
    }
    // Words: CROWD and its mood, over the bar.
    let small = 15.0 * u;
    let top = 22.0 * u;
    c.text(fonts, Face::Cinzel, small, 4.0 * u + 1.5 * u, top + 1.5 * u, "CROWD", shade);
    c.text(fonts, Face::Cinzel, small, 4.0 * u, top, "CROWD", gold);
    let hot = mix(gold, rgb(0xffb040, 1.0), l.glow);
    let m = mood(l);
    c.text_right(fonts, Face::Belleza, small, wf - 4.0 * u + 1.5 * u, top + 1.5 * u, m, shade);
    c.text_right(fonts, Face::Belleza, small, wf - 4.0 * u, top, m, hot);
    // The bar: a rounded bronze track, the fill, ticks, a sheen.
    let (bx, by, bw, bh) = (4.0 * u, 32.0 * u, wf - 8.0 * u, 20.0 * u);
    let r = bh / 2.0;
    // Glow behind it near the top, and while it is full.
    if l.glow > 0.01 {
        let spread = 13.0 * u;
        let (cx, cy, hx, hy) = (bx + bw / 2.0, by + bh / 2.0, bw / 2.0, bh / 2.0);
        let gc = rgb(0xffc040, 0.85 * l.glow);
        c.sdf(bx - spread, by - spread, bx + bw + spread, by + bh + spread, gc, |px, py| {
            let qx = (px - cx).abs() - hx + r;
            let qy = (py - cy).abs() - hy + r;
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            // Soft: full at the edge, gone `spread` out.
            d / spread - 0.5
        });
    }
    c.rrect(bx - 3.0 * u, by - 3.0 * u, bw + 6.0 * u, bh + 6.0 * u, r + 3.0 * u, rgb(0x2b2116, 0.92));
    c.rrect_line(bx - 3.0 * u, by - 3.0 * u, bw + 6.0 * u, bh + 6.0 * u, r + 3.0 * u, 1.6 * u, rgb(0xb08a4a, 1.0));
    c.rrect(bx, by, bw, bh, r, rgb(0x120d08, 1.0));
    let fw = bw * l.frac;
    if fw > 0.5 {
        let (cx, cy, hy) = (bx + bw / 2.0, by + bh / 2.0, bh / 2.0);
        let hx = bw / 2.0;
        let bright = 0.25 * l.glow + 0.35 * l.gain;
        for px in (bx.floor() as i32)..((bx + fw).ceil() as i32) {
            let x0 = px as f32;
            let cov_x = ((bx + fw).min(x0 + 1.0) - bx.max(x0)).clamp(0.0, 1.0);
            if cov_x <= 0.0 {
                continue;
            }
            let along = ((x0 + 0.5 - bx) / bw).clamp(0.0, 1.0);
            let base = fill_colour(along);
            for py in (by.floor() as i32)..((by + bh).ceil() as i32) {
                let (fx, fy) = (x0 + 0.5, py as f32 + 0.5);
                let qx = (fx - cx).abs() - hx + r;
                let qy = (fy - cy).abs() - hy + r;
                let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                let cov = (0.5 - d).clamp(0.0, 1.0) * cov_x;
                if cov <= 0.0 {
                    continue;
                }
                // Rounded look: lighter at the top, darker at the bottom.
                let v = (fy - by) / bh;
                let shade_v = 1.15 - 0.45 * v;
                let sheen = if v < 0.35 { 0.25 * (1.0 - v / 0.35) } else { 0.0 };
                let mut col = [
                    (base[0] * shade_v + sheen + bright).min(1.0),
                    (base[1] * shade_v + sheen + bright).min(1.0),
                    (base[2] * shade_v + sheen + bright * 0.6).min(1.0),
                    1.0,
                ];
                // The leading edge burns bright.
                let edge = (bx + fw - fx) / (4.0 * u);
                if edge < 1.0 {
                    col = mix(col, rgb(0xfff4c8, 1.0), (1.0 - edge) * 0.8);
                }
                c.rect(x0, py as f32, 1.0, 1.0, [col[0], col[1], col[2], cov]);
            }
        }
    }
    // Quarter ticks.
    for q in 1..4 {
        let x = bx + bw * q as f32 / 4.0;
        c.rect(x - 0.6 * u, by + 2.0 * u, 1.2 * u, bh - 4.0 * u, rgb(0x000000, 0.35));
    }
    // Total salvos under it: TOTAL  2,869  SALVOS.
    let base_y = 86.0 * u;
    let big = 30.0 * u;
    let label = 13.0 * u;
    let sw = Canvas::measure(fonts, Face::Cinzel, label, "SALVOS");
    let num = grouped(l.total);
    let right = wf - 4.0 * u;
    c.text_right(fonts, Face::Cinzel, label, right + 1.5 * u, base_y + 1.5 * u, "SALVOS", shade);
    c.text_right(fonts, Face::Cinzel, label, right, base_y, "SALVOS", gold);
    let nx = right - sw - 4.0 * u;
    let popped = l.pop.map_or(0.0, |p| (1.0 - p.1 / 0.35).max(0.0));
    let ncol = mix(rgb(0xffffff, 1.0), rgb(0xffd060, 1.0), popped);
    c.text_right(fonts, Face::Cinzel, big, nx + 2.0 * u, base_y + 2.0 * u, &num, shade);
    c.text_right(fonts, Face::Cinzel, big, nx, base_y, &num, ncol);
    let numw = Canvas::measure(fonts, Face::Cinzel, big, &num);
    c.text_right(fonts, Face::Cinzel, label, nx - numw - 4.0 * u + 1.5 * u, base_y + 1.5 * u, "TOTAL", shade);
    c.text_right(fonts, Face::Cinzel, label, nx - numw - 4.0 * u, base_y, "TOTAL", gold);
    // The new salvo: "+120" rising from the bar and fading.
    if let Some((n, age)) = l.pop {
        let a = if age < 0.15 { age / 0.15 } else { (1.0 - (age - 0.9) / 0.7).clamp(0.0, 1.0) };
        // Left of TOTAL, drifting up as it fades.
        let y = base_y - age.min(1.6) * 6.0 * u;
        let s = format!("+{}", grouped(n as i64));
        let px = nx - numw - Canvas::measure(fonts, Face::Cinzel, label, "TOTAL") - 14.0 * u;
        c.text_right(fonts, Face::Cinzel, 24.0 * u, px + 1.5 * u, y + 1.5 * u, &s, [0.0, 0.0, 0.0, 0.55 * a]);
        c.text_right(fonts, Face::Cinzel, 24.0 * u, px, y, &s, rgb(0xffd060, a));
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crowd(meter: i32, state: u8, total: i32) -> Crowd {
        Crowd { meter, max: 6000, state, total, salvo: 120, seq: 1 }
    }

    #[test]
    fn shows_the_true_value_smoothly() {
        let mut m = CrowdHud::default();
        let l = m.step(&crowd(4218, 0, 2869), 1.0 / 60.0);
        assert!((l.frac - 4218.0 / 6000.0).abs() < 1e-6, "first frame shows the value");
        let mut l = m.step(&crowd(4800, 0, 2869), 1.0 / 60.0);
        assert!(l.frac > 0.703 && l.frac < 0.8, "eases, does not jump");
        for _ in 0..60 {
            l = m.step(&crowd(4800, 0, 2869), 1.0 / 60.0);
        }
        assert!((l.frac - 0.8).abs() < 1e-3);
        assert!(l.glow > 0.0, "glows near the top");
    }

    #[test]
    fn new_salvos_roll_up_with_a_pop() {
        let mut m = CrowdHud::default();
        m.step(&crowd(3000, 0, 2869), 1.0 / 60.0);
        let l = m.step(&crowd(3000, 0, 2989), 1.0 / 60.0);
        assert_eq!(l.pop.map(|p| p.0), Some(120));
        assert!(l.total > 2869 && l.total < 2989);
        let mut l = l;
        for _ in 0..120 {
            l = m.step(&crowd(3000, 0, 2989), 1.0 / 60.0);
        }
        assert_eq!(l.total, 2989);
        assert_eq!(grouped(2989), "2,989");
        assert_eq!(grouped(1234567), "1,234,567");
    }

    #[test]
    fn sits_bottom_right_of_the_hud_area() {
        let r = [0.0, 0.0, 1920.0, 1080.0];
        let (w, h, x, y) = layout(r);
        assert!(x + w <= 1920 && y + h <= 1080 && x > 960 && y > 540);
        let mut m = CrowdHud::default();
        let l = m.step(&crowd(6000, 1, 2869), 0.016);
        let c = paint(&Fonts::new(), w, h, &l);
        assert_eq!((c.w, c.h), (w, h));
    }

    /// `SOR_MENU_SHOTS=dir cargo test -p reforged crowd_hud_shots -- --ignored`
    #[test]
    #[ignore]
    fn crowd_hud_shots() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let (w, h, _, _) = layout([0.0, 0.0, 1920.0, 1080.0]);
        for (name, meter, state, steps) in [("crowd-watching", 1200, 0u8, 1), ("crowd-cheering", 4218, 0, 1), ("crowd-roaring", 5600, 0, 1), ("crowd-full", 6000, 1, 1), ("crowd-salvo", 4218, 0, 2)] {
            let mut m = CrowdHud::default();
            let mut l = m.step(&crowd(meter, state, 2869), 0.016);
            if steps == 2 {
                l = m.step(&crowd(meter, state, 2989), 0.1);
            }
            let c = paint(&Fonts::new(), w, h, &l);
            let f = std::fs::File::create(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.straight()).unwrap();
        }
    }
}
