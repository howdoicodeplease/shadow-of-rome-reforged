//! The game's model files (`MOD_HEAD`): characters, weapons and props
//! (format 0, skinned, drawn by the VU1 "model" programs) and level
//! geometry (format 1, "SCR", prelit). Offsets in a file are relative to
//! its start (`MOD_mapping` 0x222920 turns them into pointers at load).

/// A joint: its parent (`None` for a root) and its offset from the parent
/// in the bind pose (the game's skeletons carry no bind rotation).
#[derive(Debug, Clone, Copy)]
pub struct Joint {
    pub parent: Option<usize>,
    pub offset: [f32; 3],
}

/// One textured triangle list.
#[derive(Debug, Clone, Default)]
pub struct Prim {
    /// Picture and palette in the model's texture file.
    pub tex_no: u8,
    pub clut: u8,
    /// The texture's alpha cuts out pixels (the game keeps TEX0.TCC only
    /// for parts with attribute 0x4003; others take alpha from the vertex).
    pub alpha: bool,
    pub pos: Vec<[f32; 3]>,
    pub normal: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    /// Prelit vertex colour (levels), 1.0 = the texture as it is.
    pub color: Vec<[f32; 4]>,
    /// Two joints and weights per vertex (characters).
    pub joints: Vec<[u16; 2]>,
    pub weights: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct Model {
    pub format: u8,
    pub joints: Vec<Joint>,
    /// Primitives per part.
    pub parts: Vec<Vec<Prim>>,
}

fn u16_at(b: &[u8], o: usize) -> Option<u16> {
    b.get(o..o + 2).map(|x| u16::from_le_bytes([x[0], x[1]]))
}
fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()))
}
fn f32_at(b: &[u8], o: usize) -> Option<f32> {
    u32_at(b, o).map(f32::from_bits)
}
fn vec3(b: &[u8], o: usize) -> Option<[f32; 3]> {
    Some([f32_at(b, o)?, f32_at(b, o + 4)?, f32_at(b, o + 8)?])
}

/// True if `b` looks like a `MOD_HEAD` file.
pub fn is_model(b: &[u8]) -> bool {
    let (Some(parts), Some(fmt_ver)) = (u16_at(b, 0), b.get(6)) else { return false };
    let fmt = b.get(0x10 + 0x1a).copied().unwrap_or(9);
    parts > 0 && parts < 512 && *fmt_ver == 1 && fmt <= 1 && b.len() >= 0x10 + parts as usize * 0x50
}

/// Parses a model file. `None` if it is not one or is damaged.
pub fn parse(b: &[u8]) -> Option<Model> {
    if !is_model(b) {
        return None;
    }
    let parts_num = u16_at(b, 0)? as usize;
    let format = b[0x10 + 0x1a];
    let mut m = Model { format, ..Default::default() };
    // Skeleton (format 0): `pOfs_head` -> {parents offset, ?, offsets
    // offset, joint count}: one parent byte per joint (0xff = root), and
    // each joint's offset from its parent as a float4 (w = its length).
    let ofs = u32_at(b, 0xc)? as usize;
    if format == 0 && ofs != 0 {
        let n = u32_at(b, ofs + 0xc)? as usize;
        let par_at = u32_at(b, ofs)? as usize;
        let vec_at = u32_at(b, ofs + 8)? as usize;
        if n > 0 && n <= 128 {
            for j in 0..n {
                let p = *b.get(ofs + par_at + j)?;
                let parent = (p != 0xff && (p as usize) < n && (p as usize) != j).then_some(p as usize);
                m.joints.push(Joint { parent, offset: vec3(b, ofs + vec_at + j * 16)? });
            }
            // A parent must come before its child for the world positions
            // below; drop the skeleton if a file breaks that.
            if m.joints.iter().enumerate().any(|(j, jt)| jt.parent.is_some_and(|p| p >= j)) {
                m.joints.clear();
            }
        }
    }
    for pi in 0..parts_num {
        let p = 0x10 + pi * 0x50;
        let gt = u32_at(b, p + 0x20)? as usize;
        let gn = *b.get(p + 0x24)? as usize;
        let mut prims = Vec::new();
        for gi in 0..gn {
            let g = gt + gi * 0x1c;
            let n = u16_at(b, g)? as usize;
            let prim = if format == 0 { obj_group(b, g, n, m.joints.len()) } else { scr_group(b, g, n) };
            if let Some(mut pr) = prim {
                pr.alpha = format == 0 && u32_at(b, p + 0x1c)? & 0x4003 != 0;
                if !pr.indices.is_empty() {
                    prims.push(pr);
                }
            }
        }
        m.parts.push(prims);
    }
    Some(m)
}

/// A character/prop group: 24-vertex batches, arrays contiguous.
fn obj_group(b: &[u8], g: usize, n: usize, joints: usize) -> Option<Prim> {
    let (vert, norm, tex, mat, matw) =
        (u32_at(b, g + 4)? as usize, u32_at(b, g + 8)? as usize, u32_at(b, g + 0xc)? as usize, u32_at(b, g + 0x10)? as usize, u32_at(b, g + 0x14)? as usize);
    let mut pr = Prim { tex_no: b[g + 2], clut: b[g + 3], ..Default::default() };
    let mut kick = Vec::with_capacity(n);
    let mut skin_ok = joints > 0;
    for i in 0..n {
        pr.pos.push(vec3(b, vert + i * 12)?);
        pr.normal.push(vec3(b, norm + i * 12)?);
        let (u, v) = (u16_at(b, tex + i * 4)?, u16_at(b, tex + i * 4 + 2)?);
        pr.uv.push([f32::from(u) / 4096.0, f32::from(v) / 4096.0]);
        let (ma, mb) = (*b.get(mat + i * 2)?, *b.get(mat + i * 2 + 1)?);
        let h = u16_at(b, matw + i * 2)?;
        let (ja, jb) = (u16::from(ma / 4), u16::from(mb / 4));
        let (mut wa, mut wb) = (f32::from((h & 31) << 3) / 248.0, f32::from(((h >> 5) & 31) << 3) / 248.0);
        if mb == 0 {
            (wa, wb) = (1.0, 0.0);
        }
        let s = wa + wb;
        if s > 0.0 {
            (wa, wb) = (wa / s, wb / s);
        } else {
            (wa, wb) = (1.0, 0.0);
        }
        if usize::from(ja) >= joints || (wb > 0.0 && usize::from(jb) >= joints) {
            skin_ok = false;
        }
        pr.joints.push([ja, if wb > 0.0 { jb } else { 0 }]);
        pr.weights.push([wa, wb]);
        // h bit 11: the vertex does not close a triangle.
        kick.push(h & 0x800 == 0);
    }
    if !skin_ok {
        pr.joints.clear();
        pr.weights.clear();
    }
    pr.indices = strip(&pr.pos, &pr.normal, &kick);
    Some(pr)
}

/// A level group: 20-vertex batches; UV and colour arrays padded per batch.
fn scr_group(b: &[u8], g: usize, n: usize) -> Option<Prim> {
    const BATCH: usize = 20;
    let (vert, norm, tex, rgbf) = (u32_at(b, g + 4)? as usize, u32_at(b, g + 8)? as usize, u32_at(b, g + 0xc)? as usize, u32_at(b, g + 0x10)? as usize);
    let mut pr = Prim { tex_no: b[g + 2], clut: b[g + 3], ..Default::default() };
    let mut kick = Vec::with_capacity(n);
    for i in 0..n {
        let (bi, k) = (i / BATCH, i % BATCH);
        pr.pos.push(vec3(b, vert + bi * 0xf0 + k * 12)?);
        let nm = if norm != 0 { vec3(b, norm + bi * 0xf0 + k * 12).unwrap_or([0.0, 1.0, 0.0]) } else { [0.0, 1.0, 0.0] };
        pr.normal.push(nm);
        let t = tex + bi * 0x50 + k * 4;
        pr.uv.push([f32::from(u16_at(b, t)?) / 4096.0, f32::from(u16_at(b, t + 2)?) / 4096.0]);
        let c = rgbf + bi * 0x50 + k * 4;
        let px = b.get(c..c + 4)?;
        pr.color.push([
            (f32::from(px[0]) / 128.0).min(1.0),
            (f32::from(px[1]) / 128.0).min(1.0),
            (f32::from(px[2]) / 128.0).min(1.0),
            1.0,
        ]);
        // flag bit 1: strip restart.
        kick.push(px[3] & 2 == 0);
    }
    pr.indices = strip(&pr.pos, &pr.normal, &kick);
    Some(pr)
}

/// Triangles of a GS triangle strip: vertex `i` closes (i-2, i-1, i)
/// unless its kick flag is off. Each triangle is wound to face the way its
/// vertex normals point (the GS draws both sides).
fn strip(pos: &[[f32; 3]], nrm: &[[f32; 3]], kick: &[bool]) -> Vec<u32> {
    let mut out = Vec::new();
    for i in 2..pos.len() {
        if !kick[i] {
            continue;
        }
        let (a, b, c) = (i - 2, i - 1, i);
        let (pa, pb, pc) = (pos[a], pos[b], pos[c]);
        let e1 = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let e2 = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
        let fnrm = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        let area = fnrm[0] * fnrm[0] + fnrm[1] * fnrm[1] + fnrm[2] * fnrm[2];
        if area == 0.0 || !area.is_finite() {
            continue;
        }
        let vn = [nrm[a][0] + nrm[b][0] + nrm[c][0], nrm[a][1] + nrm[b][1] + nrm[c][1], nrm[a][2] + nrm[b][2] + nrm[c][2]];
        let dot = fnrm[0] * vn[0] + fnrm[1] * vn[1] + fnrm[2] * vn[2];
        // Alternate strip winding when the normals do not say.
        let flip = if dot.abs() > 1e-6 { dot < 0.0 } else { i % 2 == 1 };
        if flip {
            out.extend_from_slice(&[a as u32, c as u32, b as u32]);
        } else {
            out.extend_from_slice(&[a as u32, b as u32, c as u32]);
        }
    }
    out
}

/// World (bind pose) position of every joint.
pub fn joint_world(joints: &[Joint]) -> Vec<[f32; 3]> {
    let mut w: Vec<[f32; 3]> = Vec::with_capacity(joints.len());
    for j in joints {
        let base = j.parent.map_or([0.0; 3], |p| w[p]);
        w.push([base[0] + j.offset[0], base[1] + j.offset[1], base[2] + j.offset[2]]);
    }
    w
}
