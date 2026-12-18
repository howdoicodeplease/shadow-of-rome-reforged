//! Specular parts (VU1 model[12], `make_specular_parts_trans3` 0x21eff0):
//! the lit pass and the light-map pass the program draws from one kick,
//! as two native draws per texture group (docs/vu1/model-effects.md,
//! "model[12] 0x40c340").
//!
//! Inputs, all read after `classMODEL::draw_entry` ran:
//!
//! - the part's per-frame packet `pMem` (0x170 bytes from the frame
//!   allocator), found the way `parts_tag_link` links it: the tag the
//!   walk holds when it reaches the part gets `addr = pMem`. It carries
//!   VU 0x3e7 (constant RGBA, +0x30), 0x3e8-0x3ea (R, +0x40..), 0x3eb (H,
//!   +0x70) and 0x3ec.w (Rate, +0x8c);
//! - each group's env-plus block (`ppGroup_env_p_tbl[wb]`, 0xe0 bytes):
//!   GS block A (pass 1: group texture, part TEST/ALPHA/PRIM) and block B
//!   (pass 2: light-map texture, CLAMP, TEST 0x5020a, the light-map ALPHA,
//!   PRIM | ABE), the two A+D blocks the program copies from VU 0x1ae and
//!   0x1b5.

use sor_native::items::*;
use sor_sim::guest::Guest;

use super::model::{material, PartEnv, PART_STRIDE};

/// What one specular part needs beyond the plain part's inputs.
pub(super) struct SpecPart {
    /// The per-frame packet (claimed with the part's chain).
    pub(super) packet: u32,
    /// VU 0x3e8-0x3eb: R columns 0-2, then H.
    pub(super) rh: Mat4,
    pub(super) rate: f32,
    pub(super) rgba: [u8; 4],
}

pub(super) const PACKET_SIZE: u32 = 0x170;

/// `parts_tag_link`'s walk over the parts (the branches that move its
/// tag), giving each model[12]/[13] part its packet. `attr` is the model's
/// `mAttribute` (models with 0x80000000, walked backwards, are not native).
pub(super) fn packets(g: &mut dyn Guest, attr: u32, parts: u32, parts_num: u32, wb: u32) -> Vec<Option<SpecPart>> {
    let mut out: Vec<Option<SpecPart>> = (0..parts_num).map(|_| None).collect();
    let mut tag = g.read_u32(parts + 0x30 + wb * 4);
    for i in 0..parts_num {
        // Walked backwards for the near-camera fade, as `parts_tag_link`.
        let p = if attr & 0x8000_0000 != 0 { parts_num - 1 - i } else { i };
        let part = parts + p * PART_STRIDE;
        let mut pattr = g.read_u32(part + 4);
        if g.read_u8(part) == 0 || pattr & 0x800_0000 != 0 {
            continue;
        }
        if attr & 0x20_0000 != 0 {
            pattr = (pattr & 0xfffd_dfff) | 4;
        }
        if attr & 0x80 != 0 || g.read_u8(part + 2) == 11 {
            pattr = (pattr & 0xfffd_dfff) | 0x100;
        }
        let next = g.read_u32(part + 0x38 + wb * 4);
        if pattr & (0x400 | 0x200 | 0x100) != 0 {
            continue;
        }
        if pattr & 0x2_0000 != 0 {
            let pkt = g.read_u32(tag + 4);
            tag = next;
            // The packet starts with a ref tag to this part's env.
            let want = (((part + 0x90) & 0x0fff_ffff) as u64) << 32 | 0x3000_0007;
            if pkt == 0 || g.read_u64(pkt) != want {
                if std::env::var_os("SOR_NATIVE_SPEC_TRACE").is_some() {
                    eprintln!("spec: part {p} at {part:#x}: tag {tag:#x} packet {pkt:#x} does not start with {want:#x}");
                }
                continue;
            }
            let f = |g: &mut dyn Guest, at: u32| f32::from_bits(g.read_u32(at));
            let mut rh = [[0.0f32; 4]; 4];
            for (c, col) in rh.iter_mut().enumerate() {
                for (r, v) in col.iter_mut().enumerate() {
                    *v = f(g, pkt + 0x40 + c as u32 * 16 + r as u32 * 4);
                }
            }
            out[p as usize] = Some(SpecPart {
                packet: pkt,
                rh,
                rate: f(g, pkt + 0x8c),
                rgba: g.read_u32(pkt + 0x30).to_le_bytes(),
            });
            continue;
        }
        if pattr & (0x80 | 0x1) != 0 {
            continue;
        }
        tag = next;
    }
    out
}

/// One GS A+D block of an env-plus entry: TEST, ALPHA, PRIM, TEX0, CLAMP.
struct Block {
    env: PartEnv,
    tex0: u64,
    clamp: u64,
}

fn block(g: &mut dyn Guest, at: u32) -> Block {
    let mut b = Block { env: PartEnv { test: 0x5020a, alpha: 0x44, prim: 0x3c }, tex0: 0, clamp: 0 };
    // GIF tag, then six A+D pairs.
    for i in 1..7 {
        let (data, addr) = (g.read_u64(at + i * 16), g.read_u64(at + i * 16 + 8) & 0xff);
        match addr {
            0x47 => b.env.test = data,
            0x42 => b.env.alpha = data,
            0x00 => b.env.prim = data,
            0x06 => b.tex0 = data,
            0x08 => b.clamp = data,
            _ => {}
        }
    }
    b
}

/// Pass 1 (block A) and pass 2 (block B) materials of a group, or `None`
/// when either uses a state the native pipeline does not draw exactly.
/// `tex1` is the group's (the program sends no TEX1).
/// Pass 1 (lit), its `TEST.AFAIL = RGB_ONLY` failing-pixel pass if any,
/// and pass 2 (the light map).
pub(super) fn materials(g: &mut dyn Guest, env_plus: u32, tex1: u64) -> Option<(Material, Option<Material>, Material)> {
    let a = block(g, env_plus);
    let b = block(g, env_plus + 0x70);
    let (mut ma, mut fail) = super::model::material_passes(&a.env, a.tex0, tex1)?;
    // `SOR_NATIVE_SPEC_CUTOUT=0`: cut-out shiny parts stay on the GS path.
    if fail.is_some() && !super::model::env_on("SOR_NATIVE_SPEC_CUTOUT") {
        return None;
    }
    ma.repeat = a.clamp & 0xf == 0;
    if let Some(f) = fail.as_mut() {
        f.repeat = ma.repeat;
    }
    // Pass 2's blend is one the plain-part table does not take: map it
    // here and let `material` check the rest with an ordinary blend.
    let al = b.env.alpha;
    let blend = match (al & 3, (al >> 2) & 3, (al >> 4) & 3, (al >> 6) & 3) {
        (0, 2, 2, 1) => Blend::AddFix((al >> 32) as u8),
        (0, 2, 1, 1) => Blend::AddDst,
        (0, 2, 0, 1) => Blend::Add,
        _ => return None,
    };
    let mut mb = material(&PartEnv { alpha: 0x44, ..b.env }, b.tex0, tex1)?;
    if mb.blend == Blend::Opaque {
        return None;
    }
    mb.blend = blend;
    mb.repeat = b.clamp & 0xf == 0;
    Some((ma, fail, mb))
}

/// model[11]'s inputs from its packet (`make_specular_parts_trans2`
/// 0x21fac0, 0x190 bytes): CLAMP at +0x40; VU 0x3e8-0x3eb (R, H) at
/// +0x60; the TEX0 packet at 0x3ec (+0xa0: GIF tag, Rate in its w; TEX0
/// +0xb0); the constant RGBA (VU 0x3e7, V4-8) at +0xdc; TEST, ALPHA, PRIM
/// at +0x100.
pub(super) struct Spec2 {
    rh: Mat4,
    rate: f32,
    pub(super) rgba: [u8; 4],
    tex0: u64,
    clamp: u64,
    env: PartEnv,
}

pub(super) fn spec2(g: &mut dyn Guest, pkt: u32) -> Spec2 {
    let f = |g: &mut dyn Guest, at: u32| f32::from_bits(g.read_u32(at));
    let mut rh = [[0.0f32; 4]; 4];
    for (c, col) in rh.iter_mut().enumerate() {
        for (r, v) in col.iter_mut().enumerate() {
            *v = f(g, pkt + 0x60 + c as u32 * 16 + r as u32 * 4);
        }
    }
    let mut env = PartEnv { test: 0x5020a, alpha: 0x80_0000_0068, prim: 0x5c };
    for i in 0..3 {
        let (data, addr) = (g.read_u64(pkt + 0x100 + i * 16), g.read_u64(pkt + 0x108 + i * 16) & 0xff);
        match addr {
            0x47 => env.test = data,
            0x42 => env.alpha = data,
            0x00 => env.prim = data,
            _ => {}
        }
    }
    Spec2 {
        rh,
        rate: f(g, pkt + 0xac),
        rgba: g.read_u32(pkt + 0xdc).to_le_bytes(),
        tex0: g.read_u64(pkt + 0xb0),
        clamp: g.read_u64(pkt + 0x40),
        env,
    }
}

impl Spec2 {
    pub(super) fn lights(&self) -> ModelLights {
        let mut lc = [[0.0f32; 4]; 4];
        lc[0][0] = self.rate;
        lc[3] = [self.rgba[0] as f32, self.rgba[1] as f32, self.rgba[2] as f32, 0.0];
        ModelLights { lv: self.rh, lc }
    }

    /// The light map's material (`tex1` the group's: the packet sends no
    /// TEX1), or `None` for a blend the native pipeline does not draw.
    pub(super) fn material(&self, tex1: u64) -> Option<Material> {
        let al = self.env.alpha;
        let blend = match (al & 3, (al >> 2) & 3, (al >> 4) & 3, (al >> 6) & 3) {
            (0, 2, 2, 1) => Blend::AddFix((al >> 32) as u8),
            (0, 2, 1, 1) => Blend::AddDst,
            (0, 2, 0, 1) => Blend::Add,
            _ => return None,
        };
        let mut m = material(&PartEnv { alpha: 0x44, ..self.env }, self.tex0, tex1)?;
        if self.env.prim & 0x40 != 0 && m.blend != Blend::Opaque {
            m.blend = blend;
        } else if self.env.prim & 0x40 != 0 {
            return None;
        }
        m.repeat = self.clamp & 0xf == 0;
        Some(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_map_blend_forms() {
        // Cs * FIX + Cd and Cs * Ad + Cd, as `make_specular_parts_trans3`
        // writes them.
        let fix = 0x80_0000_0068u64;
        assert_eq!((fix & 3, (fix >> 2) & 3, (fix >> 4) & 3, (fix >> 6) & 3), (0, 2, 2, 1));
        let dst = 0x58u64;
        assert_eq!((dst & 3, (dst >> 2) & 3, (dst >> 4) & 3, (dst >> 6) & 3), (0, 2, 1, 1));
    }
}
