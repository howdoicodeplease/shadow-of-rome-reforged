//! The mouse pointer: a small gladius, tip up-left, drawn here so the game
//! ships no image files. Steel blade, bronze guard and pommel, leather grip,
//! dark outline so it reads on the game's sepia screens.

/// RGBA pixels of a `size` x `size` pointer; the hotspot is the tip at (1, 1)
/// scaled by `size / 32`.
pub fn gladius(size: u32) -> Vec<u8> {
    let s = size as f32 / 32.0;
    let mut px = vec![0u8; (size * size * 4) as usize];
    const SS: u32 = 4;
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let p = (
                        (x as f32 + (sx as f32 + 0.5) / SS as f32) / s,
                        (y as f32 + (sy as f32 + 0.5) / SS as f32) / s,
                    );
                    if let Some(c) = sample(p, 1.0 / s) {
                        for i in 0..3 {
                            acc[i] += c[i] * c[3];
                        }
                        acc[3] += c[3];
                    }
                }
            }
            let n = (SS * SS) as f32;
            let a = acc[3] / n;
            let o = ((y * size + x) * 4) as usize;
            if a > 0.0 {
                for i in 0..3 {
                    px[o + i] = (acc[i] / acc[3] * 255.0).round().clamp(0.0, 255.0) as u8;
                }
                px[o + 3] = (a * 255.0).round() as u8;
            }
        }
    }
    px
}

/// Distance from `p` to segment a-b, and how far along it (0..1) p lies.
fn seg(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    let (qx, qy) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    ((qx * qx + qy * qy).sqrt(), t)
}

/// Colour at a point in the 32-unit design space; `outline` is the outline
/// width in design units (one screen pixel).
fn sample(p: (f32, f32), px: f32) -> Option<[f32; 4]> {
    let outline = px.max(0.9);
    // Signed distance (negative inside) and colour of each part, front first.
    let mut best: Option<(f32, [f32; 4])> = None;
    let mut consider = |d: f32, c: [f32; 4]| {
        if d < 0.0 && best.is_none() {
            best = Some((d, c));
        }
    };
    let (dp, _) = seg(p, (26.6, 26.6), (26.6, 26.6));
    let pommel = dp - 2.6;
    let (dg, tg) = seg(p, (19.0, 19.0), (24.6, 24.6));
    let grip = dg - 1.6;
    let (dq, tq) = seg(p, (13.6, 21.4), (21.4, 13.6));
    let guard = dq - 1.7;
    let (db, tb) = seg(p, (1.2, 1.2), (17.5, 17.5));
    let width = 2.7 * (tb / 0.22).min(1.0);
    let blade = db - width;

    // Bronze: light on the upper-left side, darker lower-right.
    let bronze = |shade: f32| [0.60 + 0.22 * shade, 0.42 + 0.16 * shade, 0.20 + 0.08 * shade, 1.0];
    let side = ((p.1 - p.0) / 6.0).clamp(-1.0, 1.0); // which side of the diagonal
    consider(pommel, bronze(0.6 - dp / 2.6));
    consider(guard, bronze(0.8 - tq * 0.6));
    if grip < 0.0 {
        // Leather wrap: bands across the grip.
        let band = ((tg * 5.6 * std::f32::consts::PI).sin() * 0.5 + 0.5) * 0.12;
        consider(grip, [0.36 + band, 0.20 + band * 0.7, 0.10, 1.0]);
    }
    if blade < 0.0 {
        // Steel with a bright fuller down the middle and a darker edge.
        let mid = 1.0 - (db / width.max(0.01)).min(1.0);
        let lift = if side > 0.0 { 0.06 } else { -0.04 };
        let v = 0.58 + 0.3 * mid + lift;
        consider(blade, [v * 1.03, v, v * 0.94, 1.0]);
    }
    if let Some((_, c)) = best {
        return Some(c);
    }
    // Outline: within `outline` of any part.
    let near = pommel.min(grip).min(guard).min(blade);
    (near < outline).then_some([0.10, 0.06, 0.03, 0.95])
}


/// The target's life shown on the lock-on marker.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkerLife {
    /// How it is drawn: 1 = a bar the ribbon is tied over, 2 = a ring
    /// inside the wreath, filling up both sides from the ribbon.
    pub style: u8,
    /// Life left, 0..1.
    pub now: f32,
    /// The life lost just now, still shown pale while it drains (>= now).
    pub ghost: f32,
}

/// The lock-on marker: a golden laurel wreath, open at the top and tied
/// with a red ribbon at the bottom, `size` pixels square; with `life`, the
/// target's life merged into it.
pub fn wreath(size: u32, life: Option<MarkerLife>) -> crate::ui::Canvas {
    use crate::ui::{rgb, Canvas};
    let mut c = Canvas::new(size, size);
    let s = size as f32;
    let (cx, cy) = (s / 2.0, s * 0.48);
    let r = s * 0.30;
    let shade = rgb(0x2a1a06, 0.75);
    let gold = rgb(0xe2b64c, 1.0);
    let light = rgb(0xf8e3a0, 1.0);
    let stem = rgb(0xa77a24, 1.0);
    // One leaf: an ellipse `len` long, `wid` wide, at (x, y), pointing `ang`.
    let leaf = |c: &mut Canvas, x: f32, y: f32, len: f32, wid: f32, ang: f32, col| {
        let (sa, ca) = ang.sin_cos();
        let m = wid.min(len);
        let e = len.max(wid) + 1.0;
        c.sdf(x - e, y - e, x + e, y + e, col, |px, py| {
            let (dx, dy) = (px - x, py - y);
            let (u, v) = ((dx * ca + dy * sa) / len, (-dx * sa + dy * ca) / wid);
            (u.hypot(v) - 1.0) * m
        });
    };
    // Branch angles, from the top of the circle going round: each side
    // runs from the bottom up to a gap at the top.
    let point = |a: f32| (cx + r * a.sin(), cy - r * a.cos());
    let n = 8;
    for side in [1.0f32, -1.0] {
        // The stem.
        let steps = 24;
        for i in 0..steps {
            let a0 = side * (3.0 - 2.45 * i as f32 / steps as f32);
            let a1 = side * (3.0 - 2.45 * (i + 1) as f32 / steps as f32);
            c.line(point(a0), point(a1), (s / 36.0).max(1.0), stem);
        }
        for pass in 0..3 {
            for i in 0..n {
                let t = i as f32 / (n - 1) as f32;
                let a = side * (2.8 - 2.2 * t);
                let (x, y) = point(a);
                // A pair of leaves at each node, pointing on up the
                // branch, one to each side; smaller towards the tips.
                let along = a + side * std::f32::consts::FRAC_PI_2;
                let dir = (along.sin() * -side, -along.cos() * -side);
                let tang = dir.1.atan2(dir.0);
                let len = s * (0.085 - 0.025 * t);
                let wid = len * 0.4;
                for out in [0.62f32, -0.62] {
                    let ang = tang + out;
                    let (lx, ly) = (x + ang.cos() * len * 0.9, y + ang.sin() * len * 0.9);
                    match pass {
                        0 => leaf(&mut c, lx, ly, len + 1.0, wid + 1.0, ang, shade),
                        1 => leaf(&mut c, lx, ly, len, wid, ang, gold),
                        _ => leaf(&mut c, lx - ang.sin() * wid * 0.3, ly + ang.cos() * wid * 0.3, len * 0.55, wid * 0.28, ang, light),
                    }
                }
            }
        }
    }
    // The ribbon where the branches meet.
    let (bx, by) = point(std::f32::consts::PI);
    let red = rgb(0xb3261e, 1.0);
    match life {
        Some(l) if l.style == 1 => life_bar(&mut c, s, bx, by, l),
        Some(l) => {
            life_ring(&mut c, s, cx, cy, r * 0.62, l);
            c.triangle((bx, by), (bx - s * 0.07, by + s * 0.1), (bx - s * 0.015, by + s * 0.11), red);
            c.triangle((bx, by), (bx + s * 0.07, by + s * 0.1), (bx + s * 0.015, by + s * 0.11), red);
        }
        None => {
            c.triangle((bx, by), (bx - s * 0.07, by + s * 0.1), (bx - s * 0.015, by + s * 0.11), red);
            c.triangle((bx, by), (bx + s * 0.07, by + s * 0.1), (bx + s * 0.015, by + s * 0.11), red);
        }
    }
    c.diamond(bx, by, s * 0.045, shade);
    c.diamond(bx, by, s * 0.032, red);
    c
}

/// Life fill colours: red, a deeper red at the bottom; pale gold for the
/// life just lost.
const LIFE_TOP: [f32; 3] = [0.93, 0.25, 0.18];
const LIFE_LOW: [f32; 3] = [0.55, 0.07, 0.05];
const LIFE_LOST: [f32; 3] = [1.0, 0.86, 0.55];

/// The life bar under the wreath: a gold-rimmed bar the ribbon's knot is
/// tied over, so the bar hangs from the wreath like the ribbon did.
fn life_bar(c: &mut crate::ui::Canvas, s: f32, bx: f32, by: f32, l: MarkerLife) {
    use crate::ui::rgb;
    let w = s * 0.66;
    let h = (s * 0.085).max(4.0);
    let rim = (s / 60.0).max(1.0);
    let (x, y) = (bx - w / 2.0, by + s * 0.035);
    // Short ribbon ends falling from the knot behind the bar.
    let red = rgb(0xb3261e, 1.0);
    c.triangle((bx, by), (bx - s * 0.09, y + h * 0.5), (bx - s * 0.03, y + h * 0.5), red);
    c.triangle((bx, by), (bx + s * 0.09, y + h * 0.5), (bx + s * 0.03, y + h * 0.5), red);
    // Shadow, gold rim, dark well.
    c.rrect(x - rim * 1.5, y - rim * 1.5, w + rim * 3.0, h + rim * 3.0, h * 0.5 + rim * 1.5, rgb(0x2a1a06, 0.75));
    c.rrect(x - rim, y - rim, w + rim * 2.0, h + rim * 2.0, h * 0.5 + rim, rgb(0xc99a3a, 1.0));
    c.rrect(x, y, w, h, h * 0.5, rgb(0x1c0d08, 0.92));
    let inset = (rim * 0.5).max(0.5);
    let (ix, iy, iw, ih) = (x + inset, y + inset, w - 2.0 * inset, h - 2.0 * inset);
    let fill = |c: &mut crate::ui::Canvas, frac: f32, col: &dyn Fn(f32) -> [f32; 4]| {
        if frac <= 0.0 {
            return;
        }
        // The rounded well, cut off at the filled length.
        let end = ix + iw * frac.min(1.0);
        let (cx, cy, hx, hy) = (ix + iw / 2.0, iy + ih / 2.0, iw / 2.0, ih / 2.0);
        let r = (ih * 0.5).min(hx).min(hy);
        let shape = move |px: f32, py: f32| {
            let qx = (px - cx).abs() - hx + r;
            let qy = (py - cy).abs() - hy + r;
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
            d.max(px - end)
        };
        // Colour by height: a lit top line over a deeper base.
        let bands = 6;
        for b in 0..bands {
            let v0 = iy + ih * b as f32 / bands as f32;
            let v1 = iy + ih * (b + 1) as f32 / bands as f32;
            let col = col((b as f32 + 0.5) / bands as f32);
            c.sdf(ix, v0, end, v1, col, |px, py| if py < v0 || py >= v1 { 1.0 } else { shape(px, py) });
        }
    };
    fill(c, l.ghost, &|_| [LIFE_LOST[0], LIFE_LOST[1], LIFE_LOST[2], 0.9]);
    fill(c, l.now, &|v| {
        let k = if v < 0.3 { 1.0 } else { 1.0 - (v - 0.3) / 0.7 };
        let m = |i: usize| LIFE_LOW[i] + (LIFE_TOP[i] - LIFE_LOW[i]) * k;
        let lift = if v < 0.25 { 0.18 } else { 0.0 };
        [(m(0) + lift).min(1.0), m(1) + lift, m(2) + lift, 1.0]
    });
}

/// The life ring inside the wreath: from the ribbon up both sides, meeting
/// at the top when the target is unhurt.
fn life_ring(c: &mut crate::ui::Canvas, s: f32, cx: f32, cy: f32, rad: f32, l: MarkerLife) {
    use crate::ui::rgb;
    use std::f32::consts::PI;
    let t = (s * 0.05).max(2.5);
    let e = rad + t;
    // Angle from the top, 0..PI either side.
    let arc = move |frac: f32, thick: f32| {
        let open = PI * (1.0 - frac.clamp(0.0, 1.0));
        move |px: f32, py: f32| {
            let (dx, dy) = (px - cx, py - cy);
            let ring = (dx.hypot(dy) - rad).abs() - thick / 2.0;
            let ang = dx.atan2(-dy).abs();
            ring.max((open - ang) * rad)
        }
    };
    c.sdf(cx - e, cy - e, cx + e, cy + e, rgb(0x2a1a06, 0.75), arc(1.0, t + 2.0));
    c.sdf(cx - e, cy - e, cx + e, cy + e, rgb(0x1c0d08, 0.85), arc(1.0, t));
    if l.ghost > 0.0 {
        c.sdf(cx - e, cy - e, cx + e, cy + e, [LIFE_LOST[0], LIFE_LOST[1], LIFE_LOST[2], 0.9], arc(l.ghost, t * 0.8));
    }
    if l.now > 0.0 {
        let hurt = l.now < 0.25;
        let col = if hurt { [1.0, 0.36, 0.26, 1.0] } else { [LIFE_TOP[0], LIFE_TOP[1], LIFE_TOP[2], 1.0] };
        c.sdf(cx - e, cy - e, cx + e, cy + e, col, arc(l.now, t * 0.8));
    }
}

#[cfg(test)]
mod tests {
    /// Writes the wreath to the temp folder to look at:
    /// `cargo test -p reforged wreath_png -- --ignored`.
    #[test]
    #[ignore]
    fn wreath_png() {
        use super::MarkerLife;
        let cases = [
            ("wreath.png", 96, None),
            ("wreath-bar.png", 96, Some(MarkerLife { style: 1, now: 0.6, ghost: 0.75 })),
            ("wreath-ring.png", 96, Some(MarkerLife { style: 2, now: 0.6, ghost: 0.75 })),
            ("wreath-small-bar.png", 60, Some(MarkerLife { style: 1, now: 0.2, ghost: 0.2 })),
            ("wreath-small-ring.png", 60, Some(MarkerLife { style: 2, now: 1.0, ghost: 1.0 })),
        ];
        for (name, size, life) in cases {
            let c = super::wreath(size, life);
            let f = std::fs::File::create(std::env::temp_dir().join(name)).unwrap();
            let mut e = png::Encoder::new(f, c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.write_header().unwrap().write_image_data(&c.straight()).unwrap();
        }
    }

    #[test]
    fn tip_is_the_hotspot_and_corners_are_clear() {
        let px = super::gladius(32);
        let a = |x: usize, y: usize| px[(y * 32 + x) * 4 + 3];
        assert!(a(1, 1) > 0, "tip drawn at the hotspot");
        assert_eq!(a(31, 0), 0);
        assert_eq!(a(0, 31), 0);
        assert!(a(10, 10) == 255);
    }
}
