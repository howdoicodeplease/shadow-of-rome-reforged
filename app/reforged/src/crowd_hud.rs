//! HUD style Modern: the arena's crowd meter drawn by the PC, in place of
//! the game's (`sor_machine::native::hud::pc::crowd`). The game's meter is
//! a picture whose fill jumps by a few pixels every frame (it adds a
//! random -3..+4 px on purpose); this one shows the true excitement,
//! moves smoothly, glows as the crowd nears its peak, pulses when it is
//! full, and rolls the salvo total up with a "+N" for each new salvo.
//! While the player builds hype the bar bursts at the seams (swells,
//! shakes, light racing along it and cracking through the rim, sparks);
//! while the game drains it (nobody fighting) it greys, sags, smoulders
//! where the fill was and sheds ash.
//! Drawn in code (shapes and the Cinzel/Belleza fonts), sharp at any size,
//! bottom right of the HUD area.

use sor_machine::native::hud::pc::Crowd;

use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

/// Room around the meter for sparks, glow and ash (in meter heights).
const PAD_TOP: f32 = 0.45;
const PAD_SIDE: f32 = 0.14;
const PAD_BOTTOM: f32 = 0.08;
/// The meter is 290 x 100 units (u = meter height / 100).
const W_U: f32 = 290.0;
/// The bar, in units: x, y, width, height.
const BAR: [f32; 4] = [4.0, 32.0, W_U - 8.0, 20.0];

/// Canvas size and top-left corner for HUD area `r` (x, y, w, h). The
/// canvas holds the meter plus room around it for its sparks and glow.
pub fn layout(r: [f32; 4]) -> (u32, u32, u32, u32) {
    let h = (r[3] * 0.125).round().max(60.0);
    let w = (h * W_U / 100.0).round();
    let m = r[3] * 0.035;
    let x = (r[0] + r[2] - w - m).max(0.0);
    let y = (r[1] + r[3] - h - m).max(0.0);
    let (px, pt, pb) = ((PAD_SIDE * h).round(), (PAD_TOP * h).round(), (PAD_BOTTOM * h).round());
    ((w + 2.0 * px) as u32, (h + pt + pb) as u32, (x - px).max(0.0) as u32, (y - pt).max(0.0) as u32)
}

/// A spark (flies up off the bar while the crowd builds) or a flake of
/// ash (drifts down off it while the crowd loses interest). Units, u/s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bit {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub ash: bool,
}

/// The meter between frames: what it shows (eased toward the game's
/// numbers) and its little animations. Times in seconds.
#[derive(Debug, Clone, Default)]
pub struct CrowdHud {
    /// Fill shown, 0..1.
    frac: Option<f32>,
    /// The game's value last frame and state.
    last: Option<(f32, u8)>,
    /// What the crowd gained lately (decays), 0..1 of the bar.
    surge: f32,
    /// Seconds since the meter last drained a step.
    since_drop: f32,
    /// Hype shown: 0 calm .. 1 bursting.
    heat: f32,
    /// Boredom shown: 0 .. 1 dwindling.
    drain: f32,
    /// Where the fill was lately; the bar between here and the fill
    /// smoulders after a drop.
    peak: f32,
    bits: Vec<Bit>,
    /// Bits owed (fractions carried between frames).
    owed: (f32, f32),
    seed: u32,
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
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub frac: f32,
    pub total: i64,
    pub state: u8,
    pub glow: f32,
    pub gain: f32,
    pub pop: Option<(i32, f32)>,
    pub t: f32,
    /// 0 calm .. 1 bursting at the seams.
    pub heat: f32,
    /// 0 .. 1 dwindling.
    pub drain: f32,
    /// Smouldering trail end (>= frac).
    pub peak: f32,
    pub bits: Vec<Bit>,
}

impl Look {
    /// Whether it changes from frame to frame (needs repainting).
    pub fn animating(&self) -> bool {
        self.glow > 0.01 || self.pop.is_some() || self.gain > 0.005 || self.heat > 0.01 || self.drain > 0.01 || self.peak > self.frac + 0.002 || !self.bits.is_empty()
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl CrowdHud {
    fn rand(&mut self) -> f32 {
        if self.seed == 0 {
            self.seed = 0x9e37_79b9;
        }
        let mut s = self.seed;
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        self.seed = s;
        (s >> 8) as f32 / (1u32 << 24) as f32
    }

    fn spark(&mut self, frac: f32, burst: bool) {
        let [bx, by, bw, bh] = BAR;
        let (r1, r2, r3, r4, r5) = (self.rand(), self.rand(), self.rand(), self.rand(), self.rand());
        // Mostly off the leading edge, some from along the fill.
        let x = if r1 < 0.6 || burst { bx + bw * frac - r2 * 10.0 } else { bx + bw * frac * r2 };
        let up = if burst { 90.0 + 140.0 * r3 } else { 50.0 + 110.0 * r3 };
        self.bits.push(Bit {
            x: x.max(bx),
            y: by + bh * (0.15 + 0.5 * r4),
            vx: (r5 - 0.6) * if burst { 160.0 } else { 70.0 },
            vy: -up,
            age: 0.0,
            life: 0.45 + 0.6 * r4,
            size: 1.2 + 1.2 * r3,
            ash: false,
        });
    }

    fn ash(&mut self, frac: f32) {
        let [bx, by, bw, bh] = BAR;
        let (r1, r2, r3) = (self.rand(), self.rand(), self.rand());
        self.bits.push(Bit {
            x: bx + 6.0 + (bw * frac - 6.0).max(0.0) * r1,
            y: by + bh * 0.8,
            vx: (r2 - 0.5) * 10.0,
            vy: 8.0 + 14.0 * r3,
            age: 0.0,
            life: 1.3 + 1.0 * r2,
            size: 0.9 + 0.8 * r3,
            ash: true,
        });
    }

    /// Moves on by `dt` seconds toward the game's numbers `c`.
    pub fn step(&mut self, c: &Crowd, dt: f32) -> Look {
        let dt = dt.clamp(0.0, 0.1);
        self.t += dt;
        let target = if c.max > 0 { (c.meter.clamp(0, c.max) as f32 / c.max as f32).clamp(0.0, 1.0) } else { 0.0 };
        // What the game's number did since last frame: a gain builds the
        // surge, a drop (the game takes 10% every 3 s while nobody fights)
        // starts the dwindling. Weapon throws reset the meter: neither.
        self.since_drop += dt;
        if let Some((v, s)) = self.last {
            let calm_state = c.state <= 1 && s <= 1;
            if target > v && calm_state {
                self.surge += target - v;
            } else if target < v - 1e-4 && calm_state {
                self.since_drop = 0.0;
                self.surge = 0.0;
            }
        } else {
            self.since_drop = 99.0;
        }
        self.last = Some((target, c.state));
        self.surge *= (-dt / 1.2).exp();
        // Goes up fast, falls back over a second or so.
        let mut heat_goal = smooth(self.surge / 0.08) * (0.55 + 0.45 * target);
        if c.state == 1 {
            heat_goal = heat_goal.max(0.85);
        }
        let k_heat = if heat_goal > self.heat { 1.0 - (-dt * 10.0).exp() } else { 1.0 - (-dt * 1.4).exp() };
        self.heat += (heat_goal - self.heat) * k_heat;
        let drain_goal = if c.state == 0 && self.since_drop < 3.4 { 1.0 - self.heat } else { 0.0 };
        self.drain += (drain_goal - self.drain) * (1.0 - (-dt * if drain_goal > self.drain { 3.0 } else { 1.5 }).exp());
        if self.heat < 0.002 && heat_goal == 0.0 {
            self.heat = 0.0;
        }
        if self.drain < 0.002 && drain_goal == 0.0 {
            self.drain = 0.0;
        }
        // Fill: rises quickly, sinks slowly so a drop reads as dwindling.
        let frac = match self.frac {
            Some(f) if (f - target).abs() < 0.5 => {
                if target > f + 0.002 {
                    self.gain = (self.gain + (target - f) * 6.0).min(1.0);
                }
                let rate = if target > f { 9.0 } else { 1.6 };
                f + (target - f) * (1.0 - (-dt * rate).exp())
            }
            _ => target,
        };
        self.frac = Some(frac);
        self.gain *= (-dt * 2.5).exp();
        self.peak = if self.peak < frac || (self.peak - frac) > 0.5 { frac } else { self.peak + (frac - self.peak) * (1.0 - (-dt * 0.5).exp()) };
        if self.peak - frac < 0.001 {
            self.peak = frac;
        }
        let goal = c.total.max(0) as f32;
        let mut new_salvo = false;
        let total = match self.total {
            Some(s) if goal >= s && goal - s < 100_000.0 => {
                if goal > s + 0.5 && self.pop.is_none_or(|p| p.1 > 0.2) {
                    let n = (goal - s).round() as i32;
                    self.pop = Some((if c.salvo > 0 { c.salvo } else { n }, 0.0));
                    new_salvo = true;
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
        // Sparks and ash.
        if new_salvo {
            self.heat = self.heat.max(0.9);
            for _ in 0..24 {
                self.spark(frac, true);
            }
        }
        self.owed.0 += self.heat * self.heat * 140.0 * dt;
        self.owed.1 += self.drain * 14.0 * dt;
        while self.owed.0 >= 1.0 {
            self.owed.0 -= 1.0;
            self.spark(frac, false);
        }
        while self.owed.1 >= 1.0 {
            self.owed.1 -= 1.0;
            if frac > 0.02 {
                self.ash(frac);
            }
        }
        let t = self.t;
        for b in self.bits.iter_mut() {
            b.age += dt;
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            if b.ash {
                b.vx = 8.0 * (t * 2.3 + b.life * 7.0).sin();
                b.vy = (b.vy + 4.0 * dt).min(30.0);
            } else {
                b.vy += 220.0 * dt;
                b.vx *= (-dt * 1.5).exp();
            }
        }
        self.bits.retain(|b| b.age < b.life);
        if self.bits.len() > 160 {
            let n = self.bits.len() - 160;
            self.bits.drain(..n);
        }
        let glow = match c.state {
            1 => 0.65 + 0.35 * (self.t * 5.0).sin(),
            0 if frac > 0.75 => (frac - 0.75) / 0.25 * (0.55 + 0.25 * (self.t * 6.0).sin()) * (1.0 - 0.7 * self.drain),
            4 => 0.4 + 0.3 * (self.t * 8.0).sin(),
            _ => 0.0,
        };
        Look {
            frac,
            total: total.round() as i64,
            state: c.state,
            glow: glow.clamp(0.0, 1.0),
            gain: self.gain,
            pop: self.pop,
            t: self.t,
            heat: self.heat.clamp(0.0, 1.0),
            drain: self.drain.clamp(0.0, 1.0),
            peak: self.peak,
            bits: self.bits.clone(),
        }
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
        _ if l.heat > 0.6 => "ROARING!",
        _ if l.heat > 0.25 => "HEATING UP!",
        _ if l.drain > 0.4 && l.frac < 0.3 => "BORED",
        _ if l.drain > 0.4 => "LOSING INTEREST",
        _ if l.frac >= 0.75 => "ROARING",
        _ if l.frac >= 0.4 => "CHEERING",
        _ => "WATCHING",
    }
}

/// Rounded-box distance (negative inside).
fn rbox(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - hx + r;
    let qy = (py - cy).abs() - hy + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Paints the meter on a canvas of `cw` x `ch` (as `layout` gives).
pub fn paint(fonts: &Fonts, cw: u32, ch: u32, l: &Look) -> Canvas {
    let mut c = Canvas::new(cw, ch);
    let hf = ch as f32 / (1.0 + PAD_TOP + PAD_BOTTOM);
    let u = hf / 100.0;
    let wf = W_U * u;
    let (heat, drain) = (l.heat, l.drain);
    // Shakes while bursting.
    let shake = heat * heat * 1.6 * u;
    let ox = (PAD_SIDE * hf).round() + shake * (l.t * 53.0).sin();
    let oy = (PAD_TOP * hf).round() + shake * (l.t * 41.0 + 1.3).sin();
    let gold = mix(rgb(0xf0dca0, 1.0), rgb(0xb8b4a8, 1.0), drain * 0.7);
    let shade = rgb(0x000000, 0.55);
    // A soft dark plate behind it, so it reads on bright sand.
    {
        let soft = 16.0 * u;
        let (cx, cy, hx, hy, rr) = (ox + wf / 2.0, oy + hf / 2.0, wf / 2.0 - soft, hf / 2.0 - soft, 10.0 * u);
        c.sdf(ox, oy, ox + wf, oy + hf, rgb(0x000000, 0.34), |px, py| rbox(px, py, cx, cy, hx, hy, rr) / soft + 0.5);
    }
    // Words: CROWD and its mood, over the bar.
    let small = 15.0 * u;
    let top = oy + 22.0 * u;
    c.text(fonts, Face::Cinzel, small, ox + 4.0 * u + 1.5 * u, top + 1.5 * u, "CROWD", shade);
    c.text(fonts, Face::Cinzel, small, ox + 4.0 * u, top, "CROWD", gold);
    let hot = mix(mix(gold, rgb(0xffb040, 1.0), l.glow.max(heat)), rgb(0xfff0c0, 1.0), heat * (0.5 + 0.5 * (l.t * 16.0).sin()) * 0.6);
    let hot = mix(hot, rgb(0x8a8f99, 1.0), drain * 0.8);
    let m = mood(l);
    let msize = small * (1.0 + 0.12 * heat);
    let my = top + (msize - small) * 0.5;
    c.text_right(fonts, Face::Belleza, msize, ox + wf - 4.0 * u + 1.5 * u, my + 1.5 * u, m, shade);
    c.text_right(fonts, Face::Belleza, msize, ox + wf - 4.0 * u, my, m, hot);
    // The bar: swells and throbs with hype, sags when the crowd is bored.
    let swell = 1.0 + heat * (0.14 + 0.08 * (l.t * 14.0).sin()) - 0.1 * drain;
    let (bx, bw) = (ox + BAR[0] * u - heat * 1.5 * u, BAR[2] * u + heat * 3.0 * u);
    let bh = BAR[3] * u * swell;
    let by = oy + (BAR[1] + BAR[3] / 2.0) * u - bh / 2.0;
    let r = bh / 2.0;
    let (cx, cy, hx, hy) = (bx + bw / 2.0, by + bh / 2.0, bw / 2.0, bh / 2.0);
    // Glow behind it: near the top, while full, and big and hot with hype.
    let g = l.glow.max(heat);
    if g > 0.01 {
        let spread = 13.0 * u * (1.0 + 1.3 * heat);
        let gc = mix(rgb(0xffc040, 0.85 * g), rgb(0xff5a14, 0.95 * g), heat);
        c.sdf(bx - spread, by - spread, bx + bw + spread, by + bh + spread, gc, |px, py| rbox(px, py, cx, cy, hx, hy, r) / spread - 0.5);
    }
    let rim = mix(rgb(0xb08a4a, 1.0), rgb(0xffd27a, 1.0), heat * (0.6 + 0.4 * (l.t * 18.0).sin()));
    let rim = mix(rim, rgb(0x5f5a52, 1.0), drain * 0.8);
    c.rrect(bx - 3.0 * u, by - 3.0 * u, bw + 6.0 * u, bh + 6.0 * u, r + 3.0 * u, rgb(0x2b2116, 0.92));
    c.rrect_line(bx - 3.0 * u, by - 3.0 * u, bw + 6.0 * u, bh + 6.0 * u, r + 3.0 * u, (1.6 + 0.8 * heat) * u, rim);
    c.rrect(bx, by, bw, bh, r, rgb(0x120d08, 1.0));
    let fw = bw * l.frac;
    let pw = bw * l.peak;
    if pw > 0.5 {
        let bright = 0.25 * l.glow + 0.35 * l.gain;
        for px in (bx.floor() as i32).max(0)..((bx + pw).ceil() as i32) {
            let x0 = px as f32;
            let in_fill = ((bx + fw).min(x0 + 1.0) - bx.max(x0)).clamp(0.0, 1.0);
            let in_trail = ((bx + pw).min(x0 + 1.0) - (bx + fw).max(x0)).clamp(0.0, 1.0);
            if in_fill + in_trail <= 0.0 {
                continue;
            }
            let along = ((x0 + 0.5 - bx) / bw).clamp(0.0, 1.0);
            let mut base = fill_colour(along);
            // Bored: the colour goes out of it, toward ash.
            let grey = 0.3 * base[0] + 0.55 * base[1] + 0.15 * base[2];
            base = mix(base, [grey * 0.8, grey * 0.8, grey * 0.85, 1.0], drain * 0.75);
            // Hype: bands of light racing along it.
            let units = (x0 + 0.5 - bx) / u;
            let band = (units * 0.11 - l.t * 11.0).sin().max(0.0).powi(6) * heat * 0.55;
            // Smouldering trail where the fill was.
            let ember = 0.35 + 0.25 * (units * 0.7 + l.t * 9.0).sin() * (units * 0.23 - l.t * 5.0).sin();
            for py in (by.floor() as i32).max(0)..((by + bh).ceil() as i32) {
                let (fx, fy) = (x0 + 0.5, py as f32 + 0.5);
                let d = rbox(fx, fy, cx, cy, hx, hy, r);
                let inside = (0.5 - d).clamp(0.0, 1.0);
                if inside <= 0.0 {
                    continue;
                }
                let v = (fy - by) / bh;
                if in_trail > 0.0 {
                    let a = in_trail * inside * ember * (1.0 - v * 0.4);
                    c.rect(x0, py as f32, 1.0, 1.0, [0.55, 0.12, 0.04, a]);
                }
                if in_fill <= 0.0 {
                    continue;
                }
                // Rounded look: lighter at the top, darker at the bottom.
                let shade_v = 1.15 - 0.45 * v;
                let sheen = if v < 0.35 { 0.25 * (1.0 - v / 0.35) } else { 0.0 };
                let lift = bright + band;
                let mut col = [
                    (base[0] * shade_v + sheen + lift).min(1.0),
                    (base[1] * shade_v + sheen + lift * 0.9).min(1.0),
                    (base[2] * shade_v + sheen + lift * 0.5).min(1.0),
                    1.0,
                ];
                // The leading edge burns bright, a flare with hype.
                let edge = (bx + fw - fx) / ((4.0 + 10.0 * heat) * u);
                if edge < 1.0 {
                    col = mix(col, rgb(0xfff4c8, 1.0), (1.0 - edge).powf(1.5) * (0.8 - 0.5 * drain));
                }
                c.rect(x0, py as f32, 1.0, 1.0, [col[0], col[1], col[2], in_fill * inside]);
            }
        }
    }
    // Hype splits the rim: light bursting out through cracks.
    if heat > 0.15 && fw > 4.0 * u {
        let k = ((heat - 0.15) / 0.85).min(1.0);
        for i in 0..7 {
            let f = (i as f32 + 0.5) / 7.0;
            let x = bx + fw * f;
            let flick = 0.5 + 0.5 * (l.t * (17.0 + i as f32 * 3.1) + i as f32 * 2.0).sin();
            let len = (4.0 + 9.0 * flick) * u * k;
            let up = i % 2 == 0;
            let y0 = if up { by - 3.0 * u } else { by + bh + 3.0 * u };
            let lean = ((i as f32 * 1.7).sin()) * 0.6;
            let y1 = if up { y0 - len } else { y0 + len * 0.6 };
            let x1 = x + lean * len;
            c.line((x, y0 + if up { 2.0 * u } else { -2.0 * u }), (x1, y1), 4.0 * u * k, rgb(0xff7a1e, 0.55 * k * flick));
            c.line((x, y0 + if up { 2.0 * u } else { -2.0 * u }), (x1, y1), 1.6 * u * k, rgb(0xfff6d0, k * flick));
        }
    }
    // Quarter ticks.
    for q in 1..4 {
        let x = bx + bw * q as f32 / 4.0;
        c.rect(x - 0.6 * u, by + 2.0 * u, 1.2 * u, bh - 4.0 * u, rgb(0x000000, 0.35));
    }
    // Sparks and ash.
    for b in &l.bits {
        let (x, y) = (ox + b.x * u, oy + b.y * u);
        let life = (1.0 - b.age / b.life).clamp(0.0, 1.0);
        if b.ash {
            let a = 0.9 * life.min(b.age * 4.0).min(1.0);
            c.ellipse(x, y, 1.7 * b.size * u, 1.2 * b.size * u, rgb(0x3e3b38, a));
            c.ellipse(x - 0.3 * u, y - 0.3 * u, 0.9 * b.size * u, 0.6 * b.size * u, rgb(0x9a958c, a * 0.8));
        } else {
            let a = life.powf(0.7);
            let tail = (x - b.vx * 0.035 * u, y - b.vy * 0.035 * u);
            let col = mix(rgb(0xff5a14, a), rgb(0xffd060, a), life);
            c.ellipse(x, y, 2.6 * b.size * u, 2.6 * b.size * u, rgb(0xff8a26, 0.25 * a));
            c.line(tail, (x, y), 1.5 * b.size * u, col);
            c.ellipse(x, y, 0.8 * b.size * u, 0.8 * b.size * u, rgb(0xfff6d8, a));
        }
    }
    // Total salvos under it: TOTAL  2,869  SALVOS.
    let base_y = oy + 86.0 * u;
    let big = 30.0 * u;
    let label = 13.0 * u;
    let sw = Canvas::measure(fonts, Face::Cinzel, label, "SALVOS");
    let num = grouped(l.total);
    let right = ox + wf - 4.0 * u;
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
    // The new salvo: "+120" punching in, rising and fading.
    if let Some((n, age)) = l.pop {
        let a = if age < 0.15 { age / 0.15 } else { (1.0 - (age - 0.9) / 0.7).clamp(0.0, 1.0) };
        let size = 24.0 * u * (1.0 + 0.45 * (1.0 - age / 0.3).max(0.0));
        let y = base_y - age.min(1.6) * 6.0 * u;
        let s = format!("+{}", grouped(n as i64));
        let px = nx - numw - Canvas::measure(fonts, Face::Cinzel, label, "TOTAL") - 14.0 * u;
        c.text_right(fonts, Face::Cinzel, size, px + 1.5 * u, y + 1.5 * u, &s, [0.0, 0.0, 0.0, 0.55 * a]);
        c.text_right(fonts, Face::Cinzel, size, px, y, &s, rgb(0xffd060, a));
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

    #[test]
    fn bursts_while_building_and_dwindles_while_draining() {
        let mut m = CrowdHud::default();
        let dt = 1.0 / 60.0;
        let mut meter = 1500;
        let mut l = m.step(&crowd(meter, 0, 100), dt);
        assert!(l.heat == 0.0 && l.drain == 0.0 && l.bits.is_empty(), "calm at the start");
        for _ in 0..60 {
            meter += 30;
            l = m.step(&crowd(meter, 0, 100), dt);
        }
        assert!(l.heat > 0.7, "bursting while hype builds: {}", l.heat);
        assert!(l.bits.iter().any(|b| !b.ash), "sparks fly");
        assert!(l.animating());
        // Nobody fights: the game takes 10% every 3 s.
        for f in 0..600 {
            if f % 180 == 0 {
                meter = meter * 9 / 10;
            }
            l = m.step(&crowd(meter, 0, 100), dt);
        }
        assert!(l.heat < 0.1, "hype gone: {}", l.heat);
        assert!(l.drain > 0.5, "dwindling: {}", l.drain);
        assert!(l.bits.iter().any(|b| b.ash), "ash falls");
        assert!(mood(&l) == "LOSING INTEREST" || mood(&l) == "BORED");
        for _ in 0..600 {
            l = m.step(&crowd(meter, 0, 100), dt);
        }
        assert!(l.heat == 0.0 && l.drain == 0.0 && l.bits.is_empty(), "calm again");
        assert!(!l.animating(), "still: no repaints");
        // Weapon thrown resets the meter: not boredom.
        m.step(&crowd(1500, 2, 100), dt);
        let l = m.step(&crowd(1500, 2, 100), dt);
        assert_eq!(l.drain, 0.0);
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
            save(&dir, name, &paint(&Fonts::new(), w, h, &l));
        }
        // Building: hits landing for a second. Draining: 5 s of nobody fighting.
        let mut m = CrowdHud::default();
        let mut meter = 2400;
        let mut l = m.step(&crowd(meter, 0, 2869), 0.016);
        for i in 0..70 {
            meter += 28;
            l = m.step(&crowd(meter, 0, 2869), 1.0 / 60.0);
            if i % 20 == 19 {
                save(&dir, &format!("crowd-building-{}", i / 20), &paint(&Fonts::new(), w, h, &l));
            }
        }
        for f in 0..400 {
            if f % 180 == 0 {
                meter = meter * 9 / 10;
            }
            l = m.step(&crowd(meter, 0, 2869), 1.0 / 60.0);
        }
        save(&dir, "crowd-draining", &paint(&Fonts::new(), w, h, &l));
        fn save(dir: &std::ffi::OsStr, name: &str, c: &Canvas) {
            let f = std::fs::File::create(std::path::Path::new(dir).join(format!("{name}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.straight()).unwrap();
        }
    }
}
