//! Native gradation fog 5, random noise 11, colour correction 16 and heat
//! haze 17 (see `native_post`).
//!
//! What the game draws for each (`sor-sim` `gen/c_screfc.rs`), and how it
//! is drawn here:
//!
//! - Gradation fog (`screfc_gradation_fog` 0x2c04c0) and colour correction
//!   (`screfc_color_correction` 0x2bedf0) are a 256-entry table looked up by
//!   a byte of every pixel, then blended into the frame. The GS reads the
//!   byte as an 8-bit texture of a "shuffled" copy: for the fog, the depth
//!   level the helper `zbuffer24_to_cache` (0x2b9f10) makes (`255 - z
//!   bits 8..15`, 0 where z is above 0xffff); for colour correction, the
//!   pixel's own green. `type` 0 blends the table colour over the pixel by
//!   the table alpha, 1 adds it, 2 and up scale each channel by a factor
//!   made from the table. Here one pass does the same per pixel, with the
//!   GS's integer blend (`((A - B) * C >> 7) + D`, clamped).
//! - Random noise (`screfc_random_noise` 0x2c5580) uploads a 64x32 noise
//!   texture, then for each screen tile adds the texture, shifted by that
//!   tile's random offset, into a 64x32 work buffer (wrapping at 256), and
//!   stretches the buffer over the tile (bilinear, modulated, blended by
//!   the effect's alpha). The buffers are summed here on the CPU (they
//!   are tiny) and one pass draws every tile.
//! - Heat haze (`screfc_heat_haze` 0x2cde50) copies the frame with alpha
//!   from a table by depth level, then draws it back through a mesh whose
//!   texture coordinates `update_heat_haze` wobbles each frame, depth
//!   tested against the start depth. The same mesh, from the module, is
//!   drawn here.
//!
//! The tables, the noise texture and the mesh come from the game side
//! (`sor-machine` `native/post_color.rs`, `PostDraw::extra`).

use gpu::util::DeviceExt;

use crate::native_post::{PostCtx, FULLSCREEN_VS};
use crate::{DEPTH_FORMAT, TARGET_FORMAT};

/// The effects drawn here, a bit per `SCREFC_ID_*`.
pub(crate) const IDS: u32 = 1 << 5 | 1 << 11 | 1 << 16 | 1 << 17 | 1 << 21;

/// Draws the effect; false when it can't.
pub(crate) fn draw(c: &mut PostCtx) -> bool {
    match c.draw.id() {
        5 => fog(c),
        16 => color_correction(c),
        11 => noise(c),
        17 => heat_haze(c),
        21 => gamma(c),
        _ => false,
    }
}

/// `classSCREFC::mEnv` (`za_level`, then scissor t, b, r, l) and `za_cache`.
const MENV: u32 = 0x78b4;
const ZA_CACHE: u32 = 0x7844;

/// The effects' scissor (`SCREFC_ENV`) in GS pixels: left, top, right,
/// bottom (exclusive).
fn scissor(c: &PostCtx) -> [u32; 4] {
    let e = &c.draw.env;
    let (t, b, r, l) = (
        e.screfc_u32(MENV + 0xc),
        e.screfc_u32(MENV + 0x10),
        e.screfc_u32(MENV + 0x14),
        e.screfc_u32(MENV + 0x18),
    );
    if r <= l || b <= t {
        return [0, 0, c.gs[0], c.gs[1]];
    }
    [l.min(c.gs[0]), t.min(c.gs[1]), r.min(c.gs[0]), b.min(c.gs[1])]
}

/// A GS-pixel rectangle in target pixels.
fn to_px(c: &PostCtx, r: [u32; 4]) -> [u32; 4] {
    let sx = |v: u32| (v as u64 * c.px[0] as u64 / c.gs[0].max(1) as u64) as u32;
    let sy = |v: u32| (v as u64 * c.px[1] as u64 / c.gs[1].max(1) as u64) as u32;
    [sx(r[0]), sy(r[1]), sx(r[2]).min(c.px[0]), sy(r[3]).min(c.px[1])]
}

const SHADER: &str = r#"
struct P {
    // mode, unused, za_cache, unused
    a: vec4<u32>,
    // GS size, target size
    size: vec4<u32>,
    // depth scale (f32 bits), noise: modulate r, g, b
    d: vec4<u32>,
    // noise: tile w, tile h, tiles down, fix
    n: vec4<u32>,
};
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var<uniform> lut: array<vec4<u32>, 64>;
@group(0) @binding(2) var frame: texture_2d<f32>;
@group(0) @binding(3) var depth: texture_depth_2d;
@group(0) @binding(4) var tiles: texture_2d<f32>;
@group(0) @binding(5) var samp: sampler;

fn lut_at(i: u32) -> u32 {
    return lut[i >> 2u][i & 3u];
}

fn to8(v: vec3<f32>) -> vec3<i32> {
    return vec3<i32>(round(clamp(v, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
}

fn clamp8(v: vec3<i32>) -> vec3<i32> {
    return clamp(v, vec3<i32>(0), vec3<i32>(255));
}

// The table blend of fog and colour correction, GS integer rules.
fn blend_lut(cd: vec3<i32>, idx: u32) -> vec3<i32> {
    let w = lut_at(idx);
    let a = i32(w >> 24u);
    let cs = vec3<i32>(i32(w & 255u), i32((w >> 8u) & 255u), i32((w >> 16u) & 255u));
    let mode = p.a.x;
    if mode == 0u {
        // (Cs - Cd) * As + Cd
        return clamp8(((cs - cd) * a >> vec3<u32>(7u)) + cd);
    }
    if mode == 1u {
        // Cs * As + Cd
        return clamp8((cs * a >> vec3<u32>(7u)) + cd);
    }
    // Cd * As per channel, As = ((channel - 128) * alpha >> 7) + 128 as
    // the game works it out (unsigned) and the GS keeps its low byte.
    let al = w >> 24u;
    let f = vec3<i32>(
        i32(((((w & 255u) - 128u) * al >> 7u) + 128u) & 255u),
        i32(((((((w >> 8u) & 255u) - 128u) * al) >> 7u) + 128u) & 255u),
        i32(((((((w >> 16u) & 255u) - 128u) * al) >> 7u) + 128u) & 255u),
    );
    return clamp8(cd * f >> vec3<u32>(7u));
}

// Depth level of a pixel as the GS helpers leave it.
fn depth_level(px: vec2<i32>) -> u32 {
    let dd = vec2<f32>(textureDimensions(depth));
    let fd = vec2<f32>(textureDimensions(frame));
    let dp = vec2<i32>((vec2<f32>(px) + 0.5) * dd / fd);
    let d = textureLoad(depth, dp, 0);
    let z = u32(round(d * bitcast<f32>(p.d.x)));
    if p.a.z != 0u {
        // zbuffer24_to_cache: 255 - z bits 8..15, 0 where z > 0xffff.
        if z > 0xffffu {
            return 0u;
        }
        return 255u - ((z >> 8u) & 255u);
    }
    return (z >> 8u) & 255u;
}

@fragment
fn fs_green(i: FsOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.pos.xy);
    let src = textureLoad(frame, px, 0);
    let cd = to8(src.rgb);
    let rgb = blend_lut(cd, u32(cd.y));
    return vec4<f32>(vec3<f32>(rgb) / 255.0, src.a);
}

// Gamma correct: each open channel (p.a.y bits: red, green, blue) through
// its byte of the table, indexed by its own value. (The GS path gets the
// red and blue passes wrong: its emulation of the PSMT8 channel-shuffle
// read in `rgb_to_alpha` modes 0/2 leaves green's index in the work buffer
// and writes a stray block into its first page.)
@fragment
fn fs_gamma(i: FsOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.pos.xy);
    let src = textureLoad(frame, px, 0);
    var c = to8(src.rgb);
    let open = p.a.y;
    let ix = vec3<u32>(c);
    if (open & 1u) != 0u {
        c.x = i32(lut_at(ix.x) & 255u);
    }
    if (open & 2u) != 0u {
        c.y = i32((lut_at(ix.y) >> 8u) & 255u);
    }
    if (open & 4u) != 0u {
        c.z = i32((lut_at(ix.z) >> 16u) & 255u);
    }
    return vec4<f32>(vec3<f32>(c) / 255.0, src.a);
}

@fragment
fn fs_depth(i: FsOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.pos.xy);
    let src = textureLoad(frame, px, 0);
    let cd = to8(src.rgb);
    let rgb = blend_lut(cd, depth_level(px));
    return vec4<f32>(vec3<f32>(rgb) / 255.0, src.a);
}

// Heat haze source: the frame's colour with the depth table's alpha
// (alpha stored as value / 255 here).
@fragment
fn fs_haze_src(i: FsOut) -> @location(0) vec4<f32> {
    let fd = vec2<f32>(textureDimensions(frame));
    let rgb = textureSampleLevel(frame, samp, i.uv, 0.0).rgb;
    let px = vec2<i32>(i.uv * fd);
    let a = lut_at(depth_level(px)) >> 24u;
    return vec4<f32>(rgb, f32(a) / 255.0);
}

fn tile_texel(x: i32, y: i32, tile: i32) -> vec3<i32> {
    return to8(textureLoad(tiles, vec2<i32>(x & 63, (y & 31) + tile * 32), 0).rgb);
}

@fragment
fn fs_noise(i: FsOut) -> @location(0) vec4<f32> {
    let px = vec2<i32>(i.pos.xy);
    let src = textureLoad(frame, px, 0);
    var g = vec2<i32>(floor(i.pos.xy * vec2<f32>(p.size.xy) / vec2<f32>(p.size.zw)));
    if HD {
        // One grain per rendered pixel (the PS2's grain is a GS pixel, a
        // 7x7 block at 4K): the same noise, tiled over the screen.
        let cover = vec2<i32>(i32(p.size.x), i32(p.n.y) * i32(p.n.z));
        g = vec2<i32>(i.pos.xy) % max(cover, vec2<i32>(1));
    }
    let sw = i32(p.n.x);
    let sh = i32(p.n.y);
    let ny = i32(p.n.z);
    let tx = g.x / sw;
    let ty = g.y / sh;
    if ty >= ny {
        return src;
    }
    let tile = tx * ny + ty;
    if (tile + 1) * 32 > i32(textureDimensions(tiles).y) {
        return src;
    }
    // The sprite's UV, 1/16 texel: 0.5 at the tile's first pixel, 64.5625
    // (32.5625) at its far edge; bilinear at u - 0.5.
    let uu = ((g.x - tx * sw) * (0x409 - 8)) / sw;
    let vv = ((g.y - ty * sh) * (0x209 - 8)) / sh;
    let u0 = uu >> 4u;
    let v0 = vv >> 4u;
    let fu = uu & 15;
    let fv = vv & 15;
    let t = tile_texel(u0, v0, tile) * ((16 - fu) * (16 - fv))
        + tile_texel(u0 + 1, v0, tile) * (fu * (16 - fv))
        + tile_texel(u0, v0 + 1, tile) * ((16 - fu) * fv)
        + tile_texel(u0 + 1, v0 + 1, tile) * (fu * fv);
    let tex = t >> vec3<u32>(8u);
    let m = vec3<i32>(i32(p.d.y), i32(p.d.z), i32(p.d.w));
    let cs = min((tex * m) >> vec3<u32>(7u), vec3<i32>(255));
    let cd = to8(src.rgb);
    let fix = i32(p.n.w);
    var rgb: vec3<i32>;
    if p.a.x == 1u {
        // Cd - Cs * FIX
        rgb = clamp8(cd - (cs * fix >> vec3<u32>(7u)));
    } else {
        // (Cs - Cd) * FIX + Cd
        rgb = clamp8(((cs - cd) * fix >> vec3<u32>(7u)) + cd);
    }
    return vec4<f32>(vec3<f32>(rgb) / 255.0, src.a);
}

"#;

const HAZE_SHADER: &str = r#"
fn to8(v: vec3<f32>) -> vec3<i32> {
    return vec3<i32>(round(clamp(v, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0));
}

struct HazeOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) st: vec2<f32>,
};

struct H {
    // GS size, uv scale
    size: vec4<f32>,
    // modulate colour r, g, b, a (0..255)
    color: vec4<f32>,
};
@group(0) @binding(0) var<uniform> h: H;
@group(0) @binding(1) var hsrc: texture_2d<f32>;
@group(0) @binding(2) var hsamp: sampler;

@vertex
fn haze_vs(@location(0) xyz: vec3<f32>, @location(1) st: vec2<f32>) -> HazeOut {
    var o: HazeOut;
    // GS pixel k is drawn when k lies in the primitive; here when k + 0.5.
    let xy = (xyz.xy + 0.5) / h.size.xy;
    o.pos = vec4<f32>(xy.x * 2.0 - 1.0, 1.0 - xy.y * 2.0, xyz.z, 1.0);
    o.st = st * h.size.zw;
    return o;
}

@fragment
fn haze_fs(v: HazeOut) -> @location(0) vec4<f32> {
    let t = textureSampleLevel(hsrc, hsamp, v.st, 0.0);
    let tc = vec3<f32>(to8(t.rgb));
    let cs = min(floor(tc * h.color.rgb / 128.0), vec3<f32>(255.0));
    let a = floor(round(t.a * 255.0) * h.color.a / 128.0);
    return vec4<f32>(cs / 255.0, min(a / 128.0, 1.0));
}
"#;

fn module(device: &gpu::Device) -> gpu::ShaderModule {
    device.create_shader_module(gpu::ShaderModuleDescriptor {
        label: Some("post color"),
        source: gpu::ShaderSource::Wgsl(format!("{}\n{FULLSCREEN_VS}\n{SHADER}", crate::native_post::hd_prelude()).into()),
    })
}

fn fullscreen(device: &gpu::Device, fs: &str) -> gpu::RenderPipeline {
    crate::native_post::fullscreen_pipeline(device, fs, &module(device), fs, TARGET_FORMAT, None)
}

/// The uniform block `P`.
fn params(c: &PostCtx, mode: u32, noise: [u32; 7]) -> [u32; 16] {
    let za_cache = c.draw.env.screfc.get((ZA_CACHE - 0x7800) as usize).copied().unwrap_or(0) as u32;
    let scale = (2f64.powf(c.zbits as f64)) as f32;
    [
        mode, 0, za_cache, 0,
        c.gs[0], c.gs[1], c.px[0], c.px[1],
        scale.to_bits(), noise[0], noise[1], noise[2],
        noise[3], noise[4], noise[5], noise[6],
    ]
}

fn buffer(c: &PostCtx, label: &str, words: &[u32]) -> gpu::Buffer {
    c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(words),
        usage: gpu::BufferUsages::UNIFORM,
    })
}

/// One pass into the frame, inside `rect` (target pixels), loading what
/// is there; `depth`: the frame's depth buffer attached (tested, kept).
#[allow(clippy::too_many_arguments)]
fn pass(
    c: &mut PostCtx,
    label: &str,
    pipeline: &gpu::RenderPipeline,
    bind: &gpu::BindGroup,
    rect: [u32; 4],
    vertices: u32,
    vbuf: Option<&gpu::Buffer>,
    depth: bool,
) {
    if rect[2] <= rect[0] || rect[3] <= rect[1] {
        return;
    }
    let depth_view = if depth { c.depth_view } else { None };
    let mut pass = c.enc.begin_render_pass(&gpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(gpu::RenderPassColorAttachment {
            view: c.color_view,
            depth_slice: None,
            resolve_target: None,
            ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
        })],
        depth_stencil_attachment: depth_view.map(|v| gpu::RenderPassDepthStencilAttachment {
            view: v,
            depth_ops: Some(gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_scissor_rect(rect[0], rect[1], rect[2] - rect[0], rect[3] - rect[1]);
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind, &[]);
    if let Some(v) = vbuf {
        pass.set_vertex_buffer(0, v.slice(..));
    }
    pass.draw(0..vertices, 0..1);
}

/// The table passes (fog by depth level, colour correction by green).
fn lut_pass(c: &mut PostCtx, by_depth: bool, mode: u32) -> bool {
    let table = &c.draw.extra;
    if table.len() < 256 {
        return false;
    }
    let lut = buffer(c, "post color lut", &table[..256]);
    let p = buffer(c, "post color params", &params(c, mode, [0; 7]));
    let copy = c.frame_copy();
    let copy_view = copy.create_view(&Default::default());
    let (key, fs) = if by_depth { ("post color fog", "fs_depth") } else { ("post color correction", "fs_green") };
    let pipeline = c.pipeline(key, |d| fullscreen(d, fs));
    let mut entries = vec![
        gpu::BindGroupEntry { binding: 0, resource: p.as_entire_binding() },
        gpu::BindGroupEntry { binding: 1, resource: lut.as_entire_binding() },
        gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(&copy_view) },
    ];
    let depth_view;
    if by_depth {
        let Some(d) = c.depth_copy() else {
            return false;
        };
        depth_view = d.create_view(&Default::default());
        entries.push(gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&depth_view) });
    }
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some(key),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    });
    let rect = to_px(c, scissor(c));
    pass(c, key, &pipeline, &bind, rect, 3, None, false);
    true
}

/// Gamma correct 21: the game's table per channel over the frame's
/// 512x224 corner (`trans_alpha` draws all of it, not the scissor).
fn gamma(c: &mut PostCtx) -> bool {
    let e = &c.draw.extra;
    if e.len() != 257 {
        return false;
    }
    let lut = buffer(c, "post gamma lut", &e[..256]);
    let mut pw = params(c, 0, [0; 7]);
    pw[1] = e[256];
    let p = buffer(c, "post gamma params", &pw);
    let copy = c.frame_copy();
    let copy_view = copy.create_view(&Default::default());
    let pipeline = c.pipeline("post gamma", |d| fullscreen(d, "fs_gamma"));
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some("post gamma"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: p.as_entire_binding() },
            gpu::BindGroupEntry { binding: 1, resource: lut.as_entire_binding() },
            gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(&copy_view) },
        ],
    });
    let rect = to_px(c, [0, 0, 512.min(c.gs[0]), 224.min(c.gs[1])]);
    pass(c, "post gamma", &pipeline, &bind, rect, 3, None, false);
    true
}

/// Gradation fog (SCREFC_GRADATION_FOG: `type` +0x90).
fn fog(c: &mut PostCtx) -> bool {
    let mode = c.draw.u32(0x90).min(2);
    lut_pass(c, true, mode)
}

/// Colour correction (SCREFC_COLOR_CORRECTION: `type` +0x10). With fewer
/// than two keys the game leaves its last table: nothing is drawn then.
fn color_correction(c: &mut PostCtx) -> bool {
    let mode = c.draw.u32(0x10).min(2);
    lut_pass(c, false, mode)
}

/// `make_clut` 0x2b9260: the noise colour table by green, colour keys only
/// (SCREFC_RANDOM_NOISE: color +0x2c, color_t +0x6c, color_num +0x7c).
fn noise_clut(c: &PostCtx) -> Option<[u32; 256]> {
    let d = c.draw;
    let num = d.u32(0x7c).min(16);
    if num < 2 {
        return None;
    }
    let mut out = [0u32; 256];
    for (i, o) in out.iter_mut().enumerate() {
        let i = i as i32;
        let (mut tr, mut tg, mut tb) = (128u32, 128u32, 128u32);
        for j in 0..num as usize {
            let kj = d.u8(0x6c + j) as i32;
            if i <= kj {
                let k = j.saturating_sub(1);
                let kk = d.u8(0x6c + k) as i32;
                let t = if i == kk { 0 } else { ((i - kk) << 7).wrapping_div(kj - kk) };
                let (c0, c1) = (d.u32(0x2c + k * 4), d.u32(0x2c + j * 4));
                let ch = |s: u32| {
                    let a = (c0 >> s) & 255;
                    a.wrapping_add((t as u32).wrapping_mul(((c1 >> s) & 255).wrapping_sub(a)) >> 7)
                };
                (tr, tg, tb) = (ch(0), ch(8), ch(16));
                break;
            }
        }
        *o = tr.wrapping_add(tg << 8).wrapping_add(tb << 16).wrapping_add(0x8000_0000);
    }
    Some(out)
}

/// Random noise (SCREFC_RANDOM_NOISE: blend +0x1c, modulate +0x20,
/// scale_x +0x24, scale_y +0x28).
fn noise(c: &mut PostCtx) -> bool {
    let d = c.draw;
    let x = &d.extra;
    if x.len() < 2049 {
        return false;
    }
    let tiles = x[2048] as usize;
    if tiles == 0 || x.len() < 2049 + tiles * 2 {
        return false;
    }
    let sw = d.u32(0x24).wrapping_shl(6) / 100;
    let sh = d.u32(0x28).wrapping_shl(5) / 100;
    if sw == 0 || sh == 0 {
        return false;
    }
    let ny = 224u32.div_ceil(sh);
    let blend = d.u32(0x1c);
    let modulate = d.u32(0x20);
    let clut = if blend > 1 { noise_clut(c) } else { None };
    // The work buffer after each tile's add (alpha is never written).
    let noise = &x[..2048];
    let mut buf: Vec<u32> = noise.to_vec();
    // COLCLAMP is off for the adds, so the PS2 wraps each channel at 256.
    // SOR_NOISE_SATURATE=1 clamps instead (what a GS model without
    // COLCLAMP=0 draws), for comparisons.
    let saturate = sor_fast::env::var("SOR_NOISE_SATURATE").is_ok_and(|v| v == "1");
    let mut rgba = Vec::with_capacity(tiles * 2048 * 4);
    for t in 0..tiles {
        let (ou, ov) = (x[2049 + t * 2] as usize & 63, x[2050 + t * 2] as usize & 31);
        for y in 0..32 {
            for xx in 0..64 {
                let s = noise[((y + ov) & 31) * 64 + ((xx + ou) & 63)];
                let o = &mut buf[y * 64 + xx];
                let add = |sh: u32| {
                    let v = ((*o >> sh) & 255) + ((s >> sh) & 255);
                    (if saturate { v.min(255) } else { v & 255 }) << sh
                };
                *o = (*o & 0xff00_0000) | add(0) | add(8) | add(16);
            }
        }
        for &w in &buf {
            let w = match &clut {
                // The green byte picks the colour (shuffled into an 8-bit
                // texture by the game).
                Some(cl) => cl[((w >> 8) & 255) as usize],
                None => w,
            };
            rgba.extend_from_slice(&[w as u8, (w >> 8) as u8, (w >> 16) as u8, 255]);
        }
    }
    let tex = c.scratch("post noise tiles", 0, [64, 32 * tiles as u32], gpu::TextureFormat::Rgba8Unorm);
    c.queue.write_texture(
        tex.as_image_copy(),
        &rgba,
        gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(64 * 4), rows_per_image: None },
        gpu::Extent3d { width: 64, height: 32 * tiles as u32, depth_or_array_layers: 1 },
    );
    let tex_view = tex.create_view(&Default::default());
    let p = buffer(
        c,
        "post noise params",
        &params(
            c,
            blend & 1,
            [modulate & 255, (modulate >> 8) & 255, (modulate >> 16) & 255, sw, sh, ny, modulate >> 24],
        ),
    );
    let copy = c.frame_copy();
    let copy_view = copy.create_view(&Default::default());
    let pipeline = c.pipeline("post noise", |d| fullscreen(d, "fs_noise"));
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some("post noise"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: p.as_entire_binding() },
            gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(&copy_view) },
            gpu::BindGroupEntry { binding: 4, resource: gpu::BindingResource::TextureView(&tex_view) },
        ],
    });
    let rect = to_px(c, scissor(c));
    pass(c, "post noise", &pipeline, &bind, rect, 3, None, false);
    true
}

/// Heat haze (SCREFC_HEAT_HAZE: color +0x20, reduction +0x58).
fn heat_haze(c: &mut PostCtx) -> bool {
    let d = c.draw;
    let x = &d.extra;
    if x.len() < 257 || c.depth_view.is_none() {
        return false;
    }
    let n = x[256] as usize;
    if n < 3 || x.len() < 257 + n * 5 {
        return false;
    }
    let reduction = d.u32(0x58);
    let (dw, dh) = if reduction != 0 { (256u32, 112u32) } else { (512, 224) };
    let calc_2n = |v: u32| 32 - v.saturating_sub(1).leading_zeros();
    // GS texel = st * 2^TW in the (maybe halved) copy; the source covers
    // the whole target, so normalise by the target's GS size.
    let uv_scale = [
        (1u32 << calc_2n(dw)) as f32 * (512 / dw) as f32 / c.gs[0] as f32,
        (1u32 << calc_2n(dh)) as f32 * (224 / dh) as f32 / c.gs[1] as f32,
    ];
    // The source: the frame (half size when the game reduces it) with the
    // depth table's alpha.
    let size = if reduction != 0 { [(c.px[0] / 2).max(1), (c.px[1] / 2).max(1)] } else { c.px };
    let src = c.scratch("post haze source", 0, size, TARGET_FORMAT);
    let src_view = src.create_view(&Default::default());
    {
        let lut = buffer(c, "post haze lut", &x[..256]);
        let p = buffer(c, "post haze params", &params(c, 0, [0; 7]));
        let copy = c.frame_copy();
        let copy_view = copy.create_view(&Default::default());
        let Some(dc) = c.depth_copy() else {
            return false;
        };
        let dc_view = dc.create_view(&Default::default());
        let samp = c.sampler(true);
        let pipeline = c.pipeline("post haze source", |d| fullscreen(d, "fs_haze_src"));
        let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("post haze source"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                gpu::BindGroupEntry { binding: 0, resource: p.as_entire_binding() },
                gpu::BindGroupEntry { binding: 1, resource: lut.as_entire_binding() },
                gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::TextureView(&copy_view) },
                gpu::BindGroupEntry { binding: 3, resource: gpu::BindingResource::TextureView(&dc_view) },
                gpu::BindGroupEntry { binding: 5, resource: gpu::BindingResource::Sampler(&samp) },
            ],
        });
        crate::native_post::run_pass(c.enc, "post haze source", &src_view, false, &pipeline, &bind, 3);
    }
    // The mesh: GS 12.4 positions (XYOFFSET 0x700, 0x790), z, s, t.
    let zscale = 2f64.powf(c.zbits as f64);
    let mut verts: Vec<f32> = Vec::with_capacity(n * 5);
    for v in x[257..257 + n * 5].chunks_exact(5) {
        verts.push(v[2] as f32 / 16.0 - 0x700 as f32);
        verts.push(v[3] as f32 / 16.0 - 0x790 as f32);
        verts.push((v[4] as f64 / zscale).min(1.0) as f32);
        verts.push(f32::from_bits(v[0]));
        verts.push(f32::from_bits(v[1]));
    }
    let vbuf = c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
        label: Some("post haze mesh"),
        contents: bytemuck::cast_slice(&verts),
        usage: gpu::BufferUsages::VERTEX,
    });
    let color = d.u32(0x20);
    let h: [f32; 8] = [
        c.gs[0] as f32,
        c.gs[1] as f32,
        uv_scale[0],
        uv_scale[1],
        (color & 255) as f32,
        ((color >> 8) & 255) as f32,
        ((color >> 16) & 255) as f32,
        (color >> 24) as f32,
    ];
    let hb = c.device.create_buffer_init(&gpu::util::BufferInitDescriptor {
        label: Some("post haze params"),
        contents: bytemuck::cast_slice(&h),
        usage: gpu::BufferUsages::UNIFORM,
    });
    let samp = c.sampler(true);
    let pipeline = c.pipeline("post haze mesh", |device| {
        let m = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("post haze"),
            source: gpu::ShaderSource::Wgsl(HAZE_SHADER.into()),
        });
        device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("post haze mesh"),
            layout: None,
            vertex: gpu::VertexState {
                module: &m,
                entry_point: Some("haze_vs"),
                buffers: &[Some(gpu::VertexBufferLayout {
                    array_stride: 20,
                    step_mode: gpu::VertexStepMode::Vertex,
                    attributes: &gpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(gpu::FragmentState {
                module: &m,
                entry_point: Some("haze_fs"),
                targets: &[Some(gpu::ColorTargetState {
                    format: TARGET_FORMAT,
                    blend: Some(gpu::BlendState {
                        color: gpu::BlendComponent {
                            src_factor: gpu::BlendFactor::SrcAlpha,
                            dst_factor: gpu::BlendFactor::OneMinusSrcAlpha,
                            operation: gpu::BlendOperation::Add,
                        },
                        alpha: gpu::BlendComponent::OVER,
                    }),
                    write_mask: gpu::ColorWrites::COLOR,
                })],
                compilation_options: Default::default(),
            }),
            primitive: gpu::PrimitiveState { topology: gpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: Some(gpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(gpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: gpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    });
    let bind = c.device.create_bind_group(&gpu::BindGroupDescriptor {
        label: Some("post haze mesh"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            gpu::BindGroupEntry { binding: 0, resource: hb.as_entire_binding() },
            gpu::BindGroupEntry { binding: 1, resource: gpu::BindingResource::TextureView(&src_view) },
            gpu::BindGroupEntry { binding: 2, resource: gpu::BindingResource::Sampler(&samp) },
        ],
    });
    let rect = to_px(c, scissor(c));
    pass(c, "post haze mesh", &pipeline, &bind, rect, n as u32, Some(&vbuf), true);
    true
}
