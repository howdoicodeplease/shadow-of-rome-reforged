//! Dynamic lights (F1 > Display > "Dynamic lights"): copies the game's
//! light list (`classLIGHT`, see `sor_native::lights`) into each native
//! frame, so the renderer can trace fires and the moon. Render side only:
//! reads go straight to RAM, never through the guest bus, so the game sees
//! nothing (RAM hashes identical on or off).

use std::sync::atomic::{AtomicU8, Ordering};

use sor_native::lights::{classify, DirLight, PointLight, SceneLights};

use crate::mem::{Ram, RAM_SIZE};

/// The game's one `classLIGHT`.
const CLASS_LIGHT: u32 = 0x503b80;
/// The area being played.
const AREA_NO: u32 = 0x4be2e8;
const M_LIST: u32 = 0xc00;
const M_PDATA: u32 = 0xc84;
const HDR_LIST: u32 = 0x14;
/// Longest reach of a light treated as a local light (world units, ~cm).
const MAX_REACH: f32 = 6000.0;

/// 0 = unset (read `SOR_DYNAMIC_LIGHTS`), 1 = off, 2 = on.
static ON: AtomicU8 = AtomicU8::new(0);

/// Turns the reader on or off (the renderer's setting).
pub fn set_enabled(on: bool) {
    ON.store(if on { 2 } else { 1 }, Ordering::Relaxed);
}

/// The reader is on: [`set_enabled`], else `SOR_DYNAMIC_LIGHTS` (not `0`
/// or `off`), else off.
pub fn enabled() -> bool {
    match ON.load(Ordering::Relaxed) {
        0 => {
            let set = |k: &str| std::env::var(k).is_ok_and(|v| !matches!(v.trim(), "" | "0" | "off"));
            // Without the app's setting: any of the renderer's fire
            // switches turned on by env.
            let on = set("SOR_DYNAMIC_LIGHTS") || set("SOR_EMBERS") || set("SOR_FIRE_FLICKER") || set("SOR_STABLE_LIGHTS");
            ON.store(if on { 2 } else { 1 }, Ordering::Relaxed);
            on
        }
        v => v == 2,
    }
}

fn phys(addr: u32, len: usize) -> Option<usize> {
    let a = (addr & 0x1fff_ffff) as usize;
    (a >= 0x1000 && a + len <= RAM_SIZE).then_some(a)
}

fn rd8(ram: &Ram, addr: u32) -> u8 {
    phys(addr, 1).map_or(0, |a| ram.main[a])
}

fn rd32(ram: &Ram, addr: u32) -> u32 {
    phys(addr, 4).map_or(0, |a| u32::from_le_bytes(ram.main[a..a + 4].try_into().unwrap()))
}

fn rdf(ram: &Ram, addr: u32) -> f32 {
    f32::from_bits(rd32(ram, addr))
}

fn finite(v: &[f32]) -> bool {
    v.iter().all(|x| x.is_finite() && x.abs() < 1e7)
}

/// Linear colour of a light: `color` bytes (0x80 = the game's full light)
/// times `intensity`.
fn colour(ram: &Ram, hdr: u32) -> [f32; 3] {
    let c = rd32(ram, hdr + 8);
    let k = rdf(ram, hdr + 0xc);
    let k = if k.is_finite() && k > 0.0 { k.min(8.0) } else { 0.0 };
    let ch = |s: u32| ((c >> s) & 0xff) as f32 / 128.0 * k;
    [ch(0), ch(8), ch(16)]
}

/// The number of the area being played.
pub fn area(ram: &Ram) -> u16 {
    rd32(ram, AREA_NO) as u16
}

/// Where the players stand (their feet).
pub fn players(ram: &Ram) -> impl Iterator<Item = [f32; 3]> + '_ {
    (0..4).filter_map(|s| {
        let w = rd32(ram, crate::coop::PLAYER_SLOTS + 4 * s);
        let p = [0u32, 4, 8].map(|o| rdf(ram, w.wrapping_add(crate::PL_POS + o)));
        (w != 0 && phys(w, 0x100).is_some() && rd8(ram, w) & 8 == 0 && finite(&p)).then_some(p)
    })
}

/// Reads the game's lights. `log`: print each one (`SOR_LIGHTS_LOG`).
pub fn read(ram: &Ram, log: bool) -> SceneLights {
    let mut out = SceneLights { area: area(ram), players: players(ram).collect(), ..Default::default() };
    let mut seen: Vec<u32> = Vec::new();
    let data = rd32(ram, CLASS_LIGHT + M_PDATA);
    let mut lists = vec![CLASS_LIGHT + M_LIST];
    if data != 0 {
        lists.push(data + HDR_LIST);
    }
    for list in lists {
        let n = rd32(ram, list).min(32);
        for i in 0..n {
            let hdr = rd32(ram, list + 4 + i * 4);
            if hdr == 0 || seen.contains(&hdr) || phys(hdr, 0x60).is_none() {
                continue;
            }
            seen.push(hdr);
            let kind = rd8(ram, hdr) & 7;
            let attr = rd8(ram, hdr + 1);
            let color = colour(ram, hdr);
            if log {
                eprintln!(
                    "lights: {hdr:#x} kind {kind} groups {:#x} attr {attr:#x} color {:#08x} x {:.2} -> {:.2?} words {:?}",
                    rd8(ram, hdr) >> 3,
                    rd32(ram, hdr + 8),
                    rdf(ram, hdr + 0xc),
                    color,
                    (4..16).map(|k| rdf(ram, hdr + k * 4)).collect::<Vec<_>>()
                );
            }
            // Off, or a cover (darkening) light.
            if attr & 0x23 != 0 || color.iter().all(|&c| c <= 0.004) {
                continue;
            }
            match kind {
                1 => {
                    let d = [rdf(ram, hdr + 0x10), rdf(ram, hdr + 0x14), rdf(ram, hdr + 0x18)];
                    let w = rdf(ram, hdr + 0x1c);
                    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    // The game's vector points at the light (the endless
                    // arena's sun 0.50 0.81 0.30 is exactly the key light
                    // characters get), and its w weighs the light: a w of
                    // 0 lights nothing (the arena's warm 0,0,1 light never
                    // reaches a character).
                    if finite(&d) && l > 1e-6 && w.is_finite() && w > 0.0 {
                        let w = w.min(4.0);
                        out.infinite.push(DirLight { to_light: [d[0] / l, d[1] / l, d[2] / l], color: color.map(|c| c * w) });
                    }
                }
                2 | 3 => {
                    let start = rdf(ram, hdr + 0x14);
                    let end = rdf(ram, hdr + 0x18);
                    let pos = [rdf(ram, hdr + 0x20), rdf(ram, hdr + 0x24), rdf(ram, hdr + 0x28)];
                    // Local lights only: the forest's night fill is a "point"
                    // light kilometres up with a 5 km reach, and its moonlit
                    // spot lights are wide cool cones; both are the moon's
                    // job (the key light), so only warm spots are kept.
                    let local = end.is_finite() && end > 1.0 && end <= MAX_REACH;
                    let spot_ok = kind == 2 || classify(color) == sor_native::lights::LightKind::Fire;
                    if finite(&pos) && local && spot_ok {
                        out.points.push(PointLight {
                            pos,
                            start: if start.is_finite() { start.clamp(0.0, end) } else { 0.0 },
                            end,
                            color,
                            kind: classify(color),
                            id: hdr,
                        });
                    }
                }
                _ => {}
            }
        }
    }
    out
}

/// Which of the game's lights a place gets.
#[derive(Clone, Copy, PartialEq)]
pub enum Pick {
    /// All of them, as a character standing there would (`get_light_matrix`
    /// 0x225780): the four that count most, dimmed by the "cover" light
    /// there (the shade of a wall).
    Place,
    /// The sun, sky and ground fill alone: a crowd spread over a whole
    /// arena stands in no single lamp's light and no single wall's shade.
    Sky,
}

/// `SOR_CROWD_LIGHT=borrowed`: the 3D crowds take the first drawn
/// character's lights, as before (checks).
pub fn crowd_borrows() -> bool {
    super::env_is!("SOR_CROWD_LIGHT", "borrowed")
}

/// A base colour as most characters have it (0x98 grey), as `ModelLights`
/// carries it in the light colours.
const BASE: f32 = 152.0;

/// The lights the game would give a character at `pos` (world space), for
/// people it does not know of: the 3D crowds. They used to borrow the
/// lights of whichever character was drawn first, so nine hundred
/// spectators went dark when the player stepped into the shade of a wall.
/// `None`: no light file, or no light reaches the place.
pub fn model_lights(ram: &Ram, pos: [f32; 3], pick: Pick) -> Option<sor_native::items::ModelLights> {
    // (priority, direction and weight, colour times strength)
    let mut found: Vec<(u32, [f32; 4], [f32; 3])> = Vec::new();
    let mut cover = 0f32;
    let mut lists = vec![CLASS_LIGHT + M_LIST];
    let data = rd32(ram, CLASS_LIGHT + M_PDATA);
    if data != 0 {
        // LIGHT_AREA: a grid of lists over the ground, the first for
        // places outside it.
        let area = rd32(ram, data + 8);
        let cell = |o: u32, p: f32| ((p - rdf(ram, area + o)) * rdf(ram, area + 8 + o)) as i32;
        let (w, h) = (rd32(ram, area + 0x10) as i32, rd32(ram, area + 0x14) as i32);
        let (x, z) = (cell(0, pos[0]), cell(4, pos[2]));
        let at = if x >= 0 && x < w && z >= 0 && z < h { (x + z * w) as u32 } else { 0 };
        if phys(area, 0x18).is_some() {
            lists.push(rd32(ram, area + 0x18 + at * 4));
        }
    }
    for list in lists {
        for i in 0..rd32(ram, list).min(32) {
            let hdr = rd32(ram, list + 4 + i * 4);
            if hdr == 0 || phys(hdr, 0x60).is_none() {
                continue;
            }
            let (id, attr) = (rd8(ram, hdr), rd8(ram, hdr + 1));
            if attr & 0x21 != 0 || id >> 3 == 0 {
                continue;
            }
            let f = |o: u32| rdf(ram, hdr + o);
            let v3 = |o: u32| [f(o), f(o + 4), f(o + 8)];
            let is_cover = attr & 2 != 0;
            let (pri, dir, weight, rate) = match id & 7 {
                1 => (1, v3(0x10), f(0x1c), 1.0),
                k @ (2 | 3) if pick == Pick::Place => {
                    let p = v3(0x20);
                    let d = [p[0] - pos[0], p[1] - pos[1], p[2] - pos[2]];
                    let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                    if !(dist <= f(0x18)) {
                        continue;
                    }
                    let to = d.map(|v| v / dist.max(1e-3));
                    let mut rate = 1.0 - (dist - f(0x14)).max(0.0) * f(0x10);
                    if k == 3 {
                        let s = v3(0x30);
                        let a = to[0] * s[0] + to[1] * s[1] + to[2] * s[2];
                        if a < f(0x58) {
                            continue;
                        }
                        if a < f(0x54) {
                            rate *= 1.0 - f(0x50) * (a - f(0x54));
                        }
                    }
                    (dist as u32 ^ 0xff_ffff, to, f(0x1c), rate)
                }
                _ => continue,
            };
            let strength = f(0xc) * rate;
            if !finite(&[dir[0], dir[1], dir[2], weight, strength]) {
                continue;
            }
            if is_cover {
                if pick == Pick::Place {
                    cover = cover.max(strength);
                }
                continue;
            }
            let c = rd32(ram, hdr + 8);
            let ch = |s: u32| ((c >> s) & 0xff) as f32 / 255.0 * strength;
            found.push((rd32(ram, hdr + 4) & 0xff00_0000 | pri, [dir[0] * weight, dir[1] * weight, dir[2] * weight, 1.0 - weight], [ch(0), ch(8), ch(16)]));
        }
    }
    // Highest priority first; equal ones in list order.
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.truncate(4);
    if found.is_empty() {
        return None;
    }
    let mut out = sor_native::items::ModelLights { lv: [[0.0; 4]; 4], lc: [[0.0; 4]; 4] };
    let k = (1.0 - cover).clamp(0.0, 1.0) * BASE;
    for (i, (_, d, c)) in found.iter().enumerate() {
        for (r, v) in d.iter().enumerate() {
            out.lv[r][i] = *v;
        }
        out.lc[i] = [c[0] * k, c[1] * k, c[2] * k, 0.0];
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(ram: &mut Ram, a: u32, v: &[u32]) {
        for (i, v) in v.iter().enumerate() {
            let a = a as usize + i * 4;
            ram.main[a..a + 4].copy_from_slice(&v.to_le_bytes());
        }
    }

    /// The first arena's sun and one patch of wall shade (0.3), as in its
    /// light file.
    fn arena() -> Box<Ram> {
        let mut ram = Box::new(Ram::new());
        let f = f32::to_bits;
        put(&mut ram, CLASS_LIGHT + M_PDATA, &[0x10_0000]);
        put(&mut ram, 0x10_0008, &[0x10_1000]);
        put(&mut ram, 0x10_1000, &[0, 0, f(0.001), f(0.001), 1, 1, 0x10_2000]);
        put(&mut ram, 0x10_2000, &[2, 0x10_3000, 0x10_4000]);
        put(&mut ram, 0x10_3000, &[0x08f9, 1, 0x80ff_ffff, f(1.5), f(0.500021), f(0.812491), f(0.29973), f(0.65)]);
        put(&mut ram, 0x10_4000, &[0x0afa, 0, 0x80ff_ffff, f(0.3), f(1.0 / 75.0), f(225.0), f(300.0), f(0.5), f(100.0), f(150.0), f(100.0), f(1.0)]);
        ram
    }

    #[test]
    fn a_place_gets_the_games_light_and_shade() {
        let ram = arena();
        let sun = model_lights(&ram, [900.0, 0.0, 900.0], Pick::Place).unwrap();
        assert_eq!(sun.lc[0], [228.0, 228.0, 228.0, 0.0]);
        assert!((sun.lv[1][0] - 0.528).abs() < 1e-3 && (sun.lv[3][0] - 0.35).abs() < 1e-6);
        let shade = model_lights(&ram, [100.0, 0.0, 100.0], Pick::Place).unwrap();
        assert!((shade.lc[0][0] - 159.6).abs() < 0.01, "{:?}", shade.lc);
    }

    #[test]
    fn a_crowd_stands_in_no_single_shade() {
        let ram = arena();
        let sky = model_lights(&ram, [100.0, 0.0, 100.0], Pick::Sky).unwrap();
        assert_eq!(sky.lc[0][0], 228.0);
        assert!(model_lights(&Ram::new(), [0.0; 3], Pick::Sky).is_none());
    }
}
