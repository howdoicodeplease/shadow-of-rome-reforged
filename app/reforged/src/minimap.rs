//! Mini map (F1 > Game > "Mini map"): a round radar in the top right of
//! the 16:9 picture with the player in the middle, the guards around them
//! and each guard's field of view as the game's AI tests it
//! (`sor_machine::minimap`). Up is where the camera looks. Cones are pale
//! while a guard is calm, orange while its suspicion rises and red once
//! it is on alert. A faint ring shows how far a stealth guard hears.
//! Guards beyond the map's edge that are suspicious or alert get a mark on
//! the rim pointing at them.

use sor_machine::minimap::{Awareness, Guard, View, NEAR_HALF, NEAR_RAD};

use crate::ui::{rgb, Canvas, Rgba};

/// When the map shows (`display.ini` `minimap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// The original game: no map.
    #[default]
    Off,
    /// Only where guards follow the stealth rules (Octavianus's missions).
    Stealth,
    /// Whenever an area is being played.
    Always,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Off, Mode::Stealth, Mode::Always];

    pub fn parse(s: &str) -> Option<Mode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" | "original" | "0" | "false" | "no" => Some(Mode::Off),
            "stealth" | "missions" | "on" | "1" | "true" | "yes" => Some(Mode::Stealth),
            "always" => Some(Mode::Always),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Stealth => "stealth",
            Mode::Always => "always",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Off => "Off",
            Mode::Stealth => "Stealth missions",
            Mode::Always => "Always",
        }
    }

    /// Whether `v` is a view this mode shows.
    pub fn shows(self, v: &View) -> bool {
        match self {
            Mode::Off => false,
            Mode::Stealth => v.stealth(),
            Mode::Always => true,
        }
    }
}

/// Map sizes (`display.ini` `minimap_size`): diameter as a share of the
/// picture height.
pub const SIZES: [(&str, f32); 3] = [("small", 0.22), ("medium", 0.28), ("large", 0.36)];
/// Map zoom (`display.ini` `minimap_range`): game units (~1 cm) from the
/// middle to the rim.
pub const RANGES: [(&str, f32); 3] = [("near", 1500.0), ("normal", 2500.0), ("far", 4000.0)];

/// Where the map goes for a picture rectangle `r` (x, y, w, h): canvas
/// side and top-left corner, top right inside the picture.
pub fn layout(r: [f32; 4], size: u8) -> (u32, u32, u32) {
    let k = SIZES[(size as usize).min(SIZES.len() - 1)].1;
    let side = (r[3] * k).round().clamp(96.0, 1200.0) as u32;
    let x = (r[0] + r[2] - side as f32 - r[3] * 0.035).max(0.0) as u32;
    let y = (r[1] + r[3] * 0.035).max(0.0) as u32;
    (side, x, y)
}

fn colour(a: Awareness) -> u32 {
    match a {
        Awareness::Calm => 0xf2e6b0,
        Awareness::Suspicious => 0xffa028,
        Awareness::Alert => 0xff3a28,
    }
}

/// iq's pie: signed distance to a sector of radius `r` and half-angle
/// `h` (radians) around +y, at local point (x, y).
fn pie(x: f32, y: f32, h: f32, r: f32) -> f32 {
    let (s, c) = h.min(std::f32::consts::PI).sin_cos();
    let x = x.abs();
    let l = x.hypot(y) - r;
    let k = (x * s + y * c).clamp(0.0, r);
    let m = (x - s * k).hypot(y - c * k);
    let side = c * x - s * y;
    l.max(if side >= 0.0 { m } else { -m })
}

/// Signed distance (map pixels) to the area a guard sees, as the game
/// tests it: its view cone out to its sight reach, and a half disc in
/// front of it out to 250 units. `(x, y)` is relative to the guard on the
/// map (y down), `phi` the map angle it looks at, `k` pixels per unit.
fn seen(g: &Guard, x: f32, y: f32, phi: f32, k: f32) -> f32 {
    let (s, c) = phi.sin_cos();
    let up = -y;
    let fwd = x * s + up * c;
    let side = x * c - up * s;
    let cone = pie(side, fwd, g.half, g.sight * k);
    let near = pie(side, fwd, NEAR_HALF, NEAR_RAD.min(g.sight) * k);
    cone.min(near)
}

/// Paints the map on a `side` square canvas, `range` game units to the
/// rim.
pub fn paint(side: u32, v: &View, range: f32, stealth_only: bool) -> Canvas {
    let mut cv = Canvas::new(side, side);
    let s = side as f32;
    let (cx, cy) = (s / 2.0, s / 2.0);
    let rim = s / 2.0 - s * 0.03;
    let k = rim / range.max(1.0);
    let disc = move |x: f32, y: f32| (x - cx).hypot(y - cy) - rim;
    // Backing and rings.
    cv.ellipse(cx, cy, rim, rim, rgb(0x0c0f12, 0.62));
    let t = (s / 220.0).max(1.0);
    cv.ellipse_line(cx, cy, rim * 0.5, rim * 0.5, t, rgb(0xe8dcb8, 0.12));
    cv.line((cx, cy - rim), (cx, cy + rim), t, rgb(0xe8dcb8, 0.07));
    cv.line((cx - rim, cy), (cx + rim, cy), t, rgb(0xe8dcb8, 0.07));
    // Calm cones first, alert ones on top.
    let mut order: Vec<&Guard> = v.guards.iter().collect();
    order.sort_by_key(|g| g.awareness as u8);
    for g in &order {
        let (mx, my) = v.to_map(g.pos);
        let (gx, gy) = (cx + mx * k, cy - my * k);
        let phi = v.map_angle(g.look);
        let col = colour(g.awareness);
        if g.stealth && g.hearing > 0.0 && g.sight > 0.0 {
            let hr = g.hearing * k;
            if (gx - cx).hypot(gy - cy) - hr < rim {
                cv.sdf(gx - hr - 2.0, gy - hr - 2.0, gx + hr + 2.0, gy + hr + 2.0, rgb(col, 0.16), |x, y| {
                    let d = ((x - gx).hypot(y - gy) - hr).abs() - t * 0.5;
                    d.max(disc(x, y))
                });
            }
        }
        let reach = g.sight * k;
        // In stealth missions only the guards that follow the stealth
        // rules get cones (townsfolk and senators notice nothing).
        if reach <= 0.0 || (stealth_only && !g.stealth) || (gx - cx).hypot(gy - cy) - reach > rim {
            continue;
        }
        let a = match g.awareness {
            Awareness::Calm => 0.26,
            Awareness::Suspicious => 0.36,
            Awareness::Alert => 0.44,
        };
        let (x0, y0, x1, y1) = ((gx - reach).max(0.0), (gy - reach).max(0.0), (gx + reach).min(s), (gy + reach).min(s));
        cv.sdf(x0, y0, x1, y1, rgb(col, a), |x, y| seen(g, x - gx, y - gy, phi, k).max(disc(x, y)));
        // A brighter edge.
        cv.sdf(x0, y0, x1, y1, rgb(col, a + 0.25), |x, y| {
            (seen(g, x - gx, y - gy, phi, k).abs() - t * 0.6).max(disc(x, y))
        });
    }
    // Guards: a dot with a nose where the head points; off the map, a
    // mark on the rim for the ones that are after the player.
    let dot = (s * 0.022).max(3.0);
    for g in &order {
        let (mx, my) = v.to_map(g.pos);
        let (gx, gy) = (cx + mx * k, cy - my * k);
        let col = if stealth_only && !g.stealth { 0x9a9a9a } else { colour(g.awareness) };
        let dot = if stealth_only && !g.stealth { dot * 0.7 } else { dot };
        let dist = (gx - cx).hypot(gy - cy);
        if dist > rim - dot {
            if g.awareness != Awareness::Calm && (g.stealth || !stealth_only) {
                let (ux, uy) = ((gx - cx) / dist, (gy - cy) / dist);
                let tip = (cx + ux * (rim + dot * 0.2), cy + uy * (rim + dot * 0.2));
                let base = (cx + ux * (rim - dot * 1.6), cy + uy * (rim - dot * 1.6));
                let (px, py) = (-uy * dot, ux * dot);
                cv.triangle(tip, (base.0 + px, base.1 + py), (base.0 - px, base.1 - py), rgb(col, 0.95));
            }
            continue;
        }
        let phi = v.map_angle(g.look);
        let (sx, sy) = (phi.sin(), -phi.cos());
        cv.triangle(
            (gx + sx * dot * 1.9, gy + sy * dot * 1.9),
            (gx - sy * dot * 0.8, gy + sx * dot * 0.8),
            (gx + sy * dot * 0.8, gy - sx * dot * 0.8),
            rgb(0x101010, 0.9),
        );
        cv.ellipse(gx, gy, dot + t, dot + t, rgb(0x101010, 0.9));
        cv.ellipse(gx, gy, dot, dot, rgb(col, 1.0));
    }
    // The player: an arrow the way they face.
    let phi = v.map_angle(v.facing);
    let (sx, sy) = (phi.sin(), -phi.cos());
    let (px, py) = (-sy, sx);
    let a = dot * 2.2;
    let arrow = |cv: &mut Canvas, a: f32, c: Rgba| {
        let tip = (cx + sx * a, cy + sy * a);
        let l = (cx - sx * a * 0.7 + px * a * 0.75, cy - sy * a * 0.7 + py * a * 0.75);
        let r = (cx - sx * a * 0.7 - px * a * 0.75, cy - sy * a * 0.7 - py * a * 0.75);
        let n = (cx - sx * a * 0.3, cy - sy * a * 0.3);
        cv.triangle(tip, l, n, c);
        cv.triangle(tip, n, r, c);
    };
    arrow(&mut cv, a + t * 2.0, rgb(0x101010, 0.9));
    arrow(&mut cv, a, rgb(0x8fd8ff, 1.0));
    // Rim.
    cv.ellipse_line(cx, cy, rim, rim, t * 2.0, rgb(0xc8b07a, 0.85));
    // A small tick at the top: the camera's way.
    cv.triangle((cx, cy - rim + t * 3.0), (cx - dot, cy - rim + dot * 2.0), (cx + dot, cy - rim + dot * 2.0), rgb(0xc8b07a, 0.85));
    cv
}

/// The map painted off the main loop: a 4K map is ~600 px square and
/// costs 10-30 ms of CPU to paint, and it changes on almost every game
/// frame in a stealth area (guards turn and walk), which held the whole
/// main loop to the paint's pace (no in-between frames). One worker
/// thread paints the newest asked-for view; older asks it never started
/// are dropped. The main loop only uploads finished maps.
pub struct Painter {
    shared: std::sync::Arc<(std::sync::Mutex<Slot>, std::sync::Condvar)>,
}

/// A map to paint: the view, canvas side, range, stealth-only, and a tag
/// handed back with the result (key and place).
pub struct Job<T> {
    pub view: View,
    pub side: u32,
    pub range: f32,
    pub stealth_only: bool,
    pub tag: T,
}

type Tag = (Vec<i32>, u32, u32);

#[derive(Default)]
struct Slot {
    job: Option<Job<Tag>>,
    done: Option<(Tag, u32, Vec<u8>)>,
    quit: bool,
}

impl Painter {
    pub fn new() -> Painter {
        let shared = std::sync::Arc::new((std::sync::Mutex::new(Slot::default()), std::sync::Condvar::new()));
        let w = shared.clone();
        let spawned = std::thread::Builder::new().name("minimap paint".into()).spawn(move || {
            let (m, cv) = &*w;
            loop {
                let job = {
                    let mut g = m.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        if g.quit {
                            return;
                        }
                        if let Some(j) = g.job.take() {
                            break j;
                        }
                        g = cv.wait(g).unwrap_or_else(|e| e.into_inner());
                    }
                };
                let bytes = paint(job.side, &job.view, job.range, job.stealth_only).bytes();
                m.lock().unwrap_or_else(|e| e.into_inner()).done = Some((job.tag, job.side, bytes));
            }
        });
        if let Err(e) = spawned {
            eprintln!("reforged: mini map painter thread: {e}");
        }
        Painter { shared }
    }

    /// Asks for a map; replaces an ask the worker has not started yet.
    pub fn ask(&self, job: Job<Tag>) {
        let (m, cv) = &*self.shared;
        m.lock().unwrap_or_else(|e| e.into_inner()).job = Some(job);
        cv.notify_one();
    }

    /// The newest finished map, if one came since the last call: its tag,
    /// side and premultiplied RGBA8 pixels.
    pub fn take(&self) -> Option<(Tag, u32, Vec<u8>)> {
        self.shared.0.lock().unwrap_or_else(|e| e.into_inner()).done.take()
    }

    /// Drops any ask and any finished map (the map went away).
    pub fn clear(&self) {
        let mut g = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
        g.job = None;
        g.done = None;
    }
}

impl Default for Painter {
    fn default() -> Painter {
        Painter::new()
    }
}

impl Drop for Painter {
    fn drop(&mut self) {
        let (m, cv) = &*self.shared;
        m.lock().unwrap_or_else(|e| e.into_inner()).quit = true;
        cv.notify_one();
    }
}

/// What the map last showed, to repaint only on a change: positions in
/// pixels, angles in degrees, rounded.
pub fn key(v: &View, side: u32, range: f32) -> Vec<i32> {
    let k = side as f32 / 2.0 / range.max(1.0);
    let mut out = vec![side as i32, range as i32, (v.map_angle(v.facing).to_degrees()) as i32];
    for g in &v.guards {
        let (x, y) = v.to_map(g.pos);
        out.extend([(x * k) as i32, (y * k) as i32, v.map_angle(g.look).to_degrees() as i32, g.awareness as i32, (g.sight * k) as i32, (g.half.to_degrees()) as i32]);
    }
    out
}

/// Reads a `describe()` log line block back into a view (headless shots).
#[cfg(test)]
pub fn parse_log(text: &str) -> Option<View> {
    let num = |s: &str| -> Vec<f32> {
        s.split(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.'))
            .filter(|t| !t.is_empty() && *t != "-" && *t != ".")
            .filter_map(|t| t.parse().ok())
            .collect()
    };
    let mut lines = text.lines().filter(|l| l.contains("player (") || l.contains("guard at"));
    let first = lines.next()?;
    let p = num(&first[first.find("player (")?..]);
    // player x y z, facing, fwd x z, right x z
    let mut v = View { player: [p[0], p[1], p[2]], facing: p[3].to_radians(), fwd: [p[4], p[5]], right: [p[6], p[7]], guards: vec![] };
    for l in lines {
        let n = num(&l[l.find("guard at")?..]);
        let aw = if l.contains("Alert") {
            Awareness::Alert
        } else if l.contains("Suspicious") {
            Awareness::Suspicious
        } else {
            Awareness::Calm
        };
        v.guards.push(Guard {
            pos: [n[0], n[1]],
            look: n[4].to_radians(),
            sight: n[5],
            half: n[6].to_radians(),
            hearing: n[7],
            awareness: aw,
            stealth: l.contains("stealth"),
        });
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        let g = |x: f32, z: f32, look: f32, a| Guard {
            pos: [x, z],
            look: look.to_radians(),
            sight: 1200.0,
            half: 30f32.to_radians(),
            hearing: 400.0,
            awareness: a,
            stealth: true,
        };
        View {
            player: [0.0, 0.0, 0.0],
            facing: 0.0,
            fwd: [0.0, 1.0],
            right: [1.0, 0.0],
            guards: vec![
                g(800.0, 900.0, 200.0, Awareness::Calm),
                g(-1200.0, 200.0, 90.0, Awareness::Suspicious),
                g(300.0, -700.0, 0.0, Awareness::Alert),
                g(5000.0, 0.0, 0.0, Awareness::Alert),
            ],
        }
    }

    #[test]
    fn modes_round_trip() {
        for m in Mode::ALL {
            assert_eq!(Mode::parse(m.as_str()), Some(m));
        }
        assert_eq!(Mode::parse("x"), None);
    }

    #[test]
    fn map_sits_top_right_inside_the_picture() {
        let r = [0.0, 0.0, 1920.0, 1080.0];
        for size in 0..3 {
            let (side, x, y) = layout(r, size);
            assert!(x as f32 + side as f32 <= r[2] && x as f32 > r[2] / 2.0);
            assert!(y as f32 + side as f32 <= r[3] / 2.0);
        }
    }

    #[test]
    fn pie_matches_the_sight_test() {
        let g = view().guards[0];
        // Painted area and the game's test agree away from the edges.
        let v = View { guards: vec![g], ..view() };
        let k = 0.1;
        for (x, z) in [(800.0, 1500.0), (1500.0, 900.0), (800.0, 300.0), (600.0, 400.0), (700.0, 800.0)] {
            let (mx, my) = v.to_map([x, z]);
            let (gx, gy) = v.to_map(g.pos);
            let d = seen(&g, (mx - gx) * k, -(my - gy) * k, v.map_angle(g.look), k);
            if d.abs() > 1.0 {
                assert_eq!(d < 0.0, sor_machine::minimap::sees(&g, [x, z]), "at ({x}, {z}) d {d}");
            }
        }
    }

    #[test]
    fn paints() {
        let c = paint(300, &view(), 2500.0, true);
        assert_eq!((c.w, c.h), (300, 300));
    }

    /// `SOR_MENU_SHOTS=dir [SOR_MINIMAP_LOG_FILE=log] cargo test -p reforged minimap_shot -- --ignored`
    #[test]
    #[ignore]
    fn minimap_shot() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let v = match std::env::var("SOR_MINIMAP_LOG_FILE") {
            Ok(f) => parse_log(&std::fs::read_to_string(f).unwrap()).expect("log"),
            Err(_) => view(),
        };
        for (name, range) in RANGES {
            let c = paint(300, &v, range, std::env::var_os("SOR_MINIMAP_ALL").is_none());
            let f = std::fs::File::create(std::path::Path::new(&dir).join(format!("minimap-{name}.png"))).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        }
    }
}
