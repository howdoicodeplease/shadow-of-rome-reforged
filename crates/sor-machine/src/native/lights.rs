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

/// Reads the game's lights. `log`: print each one (`SOR_LIGHTS_LOG`).
pub fn read(ram: &Ram, log: bool) -> SceneLights {
    let mut out = SceneLights { area: area(ram), ..Default::default() };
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
