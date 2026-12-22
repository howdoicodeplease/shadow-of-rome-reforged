//! `SOR_RT_DUMP=DIR`: writes the level of the area on screen, with its
//! stored light, textures and light list, for `tools/relight-fit`, which
//! works out the area's real lights (`rt::relight`). A tool for the
//! developer: nothing here runs without the variable.
//!
//! `SOR_RT_DUMP_AREA` (hex) waits for that area, `SOR_RT_DUMP_FRAME` (30)
//! for that many traced frames in it; the process then ends.

use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::OnceLock;

use super::PreVertex;
use crate::items::{Blend, StageDraw, STAGE_UNSEEN};
use crate::lights::SceneLights;

fn dir() -> Option<&'static str> {
    static D: OnceLock<Option<String>> = OnceLock::new();
    D.get_or_init(|| std::env::var("SOR_RT_DUMP").ok()).as_deref()
}

pub(super) fn wanted() -> bool {
    dir().is_some()
}

/// Whether this frame is the one to write.
pub(super) fn due(area: u16) -> bool {
    static SEEN: AtomicU32 = AtomicU32::new(0);
    if !wanted() {
        return false;
    }
    let want = std::env::var("SOR_RT_DUMP_AREA").ok().and_then(|v| u16::from_str_radix(&v, 16).ok());
    if want.is_some_and(|w| w != area) {
        return false;
    }
    let at = std::env::var("SOR_RT_DUMP_FRAME").ok().and_then(|v| v.parse().ok()).unwrap_or(30);
    SEEN.fetch_add(1, Ordering::Relaxed) + 1 == at
}

/// One area's level, group by group: `level.bin` (see `group`),
/// `textures.bin` (id, width, height, texels) and `lights.txt`.
#[derive(Default)]
pub(super) struct Level {
    groups: Vec<u8>,
    textures: HashMap<u64, Vec<u8>>,
}

impl Level {
    /// Header: texture id (u64), flags, blend, mesh address, vertex count
    /// (u32); then per vertex the world position and texture coordinates
    /// (f32) and the stored light (4 bytes, 0x80 = 1.0).
    pub fn group(&mut self, d: &StageDraw, g: usize, sky: bool, tex: Option<(u64, u32, u32, &[u8])>, verts: &[PreVertex], to_world: &[f32; 12]) {
        let m = d.groups[g];
        let flags = sky as u32 | ((d.part.part & STAGE_UNSEEN != 0) as u32) << 1 | (m.alpha_ref.is_some() as u32) << 2 | (m.alpha_fail as u32) << 3;
        let blend = match m.blend {
            Blend::Opaque => 0u32,
            Blend::Alpha => 1,
            Blend::Add => 2,
            Blend::Subtract => 3,
            _ => 4,
        };
        self.groups.extend_from_slice(&tex.map_or(0, |t| t.0).to_le_bytes());
        for v in [flags, blend, d.mesh.addr, verts.len() as u32] {
            self.groups.extend_from_slice(&v.to_le_bytes());
        }
        for v in verts {
            for k in 0..3 {
                let r = &to_world[k * 4..k * 4 + 4];
                let p = r[0] * v.pos[0] + r[1] * v.pos[1] + r[2] * v.pos[2] + r[3];
                self.groups.extend_from_slice(&p.to_le_bytes());
            }
            for u in v.uv {
                self.groups.extend_from_slice(&u.to_le_bytes());
            }
            self.groups.extend_from_slice(&v.color);
        }
        if let Some((id, w, h, rgba)) = tex {
            self.textures.entry(id).or_insert_with(|| {
                let mut b = Vec::with_capacity(rgba.len() + 16);
                b.extend_from_slice(&id.to_le_bytes());
                b.extend_from_slice(&w.to_le_bytes());
                b.extend_from_slice(&h.to_le_bytes());
                b.extend_from_slice(rgba);
                b
            });
        }
    }

    pub fn write(self, lights: &SceneLights, eye: [f32; 3]) {
        let Some(dir) = dir() else { return };
        let dir = std::path::Path::new(dir);
        let put = || -> std::io::Result<()> {
            std::fs::create_dir_all(dir)?;
            std::fs::write(dir.join("level.bin"), &self.groups)?;
            let mut t = std::io::BufWriter::new(std::fs::File::create(dir.join("textures.bin"))?);
            for b in self.textures.values() {
                t.write_all(b)?;
            }
            t.flush()?;
            let mut l = format!("area {:x}\neye {} {} {}\n", lights.area, eye[0], eye[1], eye[2]);
            for i in &lights.infinite {
                l += &format!("sun {} {} {} {} {} {}\n", i.to_light[0], i.to_light[1], i.to_light[2], i.color[0], i.color[1], i.color[2]);
            }
            for p in &lights.points {
                l += &format!("point {} {} {} {} {} {} {} {} {:?}\n", p.pos[0], p.pos[1], p.pos[2], p.start, p.end, p.color[0], p.color[1], p.color[2], p.kind);
            }
            std::fs::write(dir.join("lights.txt"), l)
        };
        if let Err(e) = put() {
            eprintln!("level dump: {e}");
        }
        std::process::exit(0);
    }
}
