// Native light scattering (SCREFC 12): see post_scatter.rs.

struct U {
    // x, y: frame size in GS pixels; z: 2^zbits; w: za_cache (depth level kind)
    size: vec4<f32>,
    // x, y: texture pixels per GS pixel; z: extinction passes; w: unused
    k: vec4<f32>,
    // extinction area (GS pixels): x0, y0, x1, y1
    ra: vec4<f32>,
    // in-scatter area (GS pixels): x0, y0, x1, y1
    rb: vec4<f32>,
    // FRAME mask of each extinction pass (a channel is written where its byte is 0)
    masks: vec4<u32>,
    // extinction tables: pass k, depth level i at k * 256 + i (alpha 0..128)
    att: array<vec4<u32>, 192>,
    // in-scatter table: RGBA by depth level
    ins: array<vec4<u32>, 64>,
};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var frame: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_2d;

fn word(a: vec4<u32>, k: u32) -> u32 {
    return select(select(select(a.w, a.z, k == 2u), a.y, k == 1u), a.x, k == 0u);
}

fn att(pass_: u32, i: u32) -> f32 {
    let n = pass_ * 256u + i;
    return f32(word(u.att[n >> 2u], n & 3u));
}

fn ins(i: u32) -> vec3<f32> {
    let c = word(u.ins[i >> 2u], i & 3u);
    return vec3<f32>(f32(c & 0xffu), f32((c >> 8u) & 0xffu), f32((c >> 16u) & 0xffu));
}

// The depth level the game's helper leaves for an 8-bit read (same as the
// gradation fog): with za_cache, 255 - z bits 8..15 (0 above 0xffff); else
// z bits 8..15.
fn depth_level(px: vec2<i32>) -> u32 {
    let dd = vec2<f32>(textureDimensions(depth));
    let fd = vec2<f32>(textureDimensions(frame));
    let dp = vec2<i32>((vec2<f32>(px) + 0.5) * dd / fd);
    let z = u32(round(textureLoad(depth, dp, 0) * u.size.z));
    if u.size.w != 0.0 {
        if z > 0xffffu {
            return 0u;
        }
        return 255u - ((z >> 8u) & 255u);
    }
    return (z >> 8u) & 255u;
}

struct VIn {
    // GS pixels (with the GS path's half-pixel offset)
    @location(0) pos: vec2<f32>,
    // GS units
    @location(1) color: vec4<f32>,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_scatter(v: VIn) -> VOut {
    var o: VOut;
    o.pos = vec4<f32>(v.pos.x / u.size.x * 2.0 - 1.0, 1.0 - v.pos.y / u.size.y * 2.0, 0.0, 1.0);
    o.color = v.color;
    return o;
}

// One extinction pass: the channels its FRAME mask leaves open scaled by
// the table's alpha (Cd * As >> 7).
fn extinction(c: vec3<f32>, k: u32, idx: u32) -> vec3<f32> {
    let m = word(u.masks, k);
    let open = vec3<bool>((m & 0xffu) == 0u, ((m >> 8u) & 0xffu) == 0u, ((m >> 16u) & 0xffu) == 0u);
    return select(c, floor(c * att(k, idx) / 128.0), open);
}

fn inside(g: vec2<f32>, r: vec4<f32>) -> bool {
    return g.x >= r.x && g.y >= r.y && g.x < r.z && g.y < r.w;
}

// Both halves per pixel, with the GS's integer blends: extinction
// Cd * As >> 7 per pass and channel, then in-scatter Cd + (Cv * T >> 7)
// (ALPHA 0x68 with FIX 0x80), clamped. Alpha stays (FRAME masks it).
@fragment
fn fs_scatter(i: VOut) -> @location(0) vec4<f32> {
    let p = vec2<i32>(i.pos.xy);
    let f = textureLoad(frame, p, 0);
    var c = round(clamp(f.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 255.0);
    let g = floor(i.pos.xy / u.k.xy);
    let idx = depth_level(p);
    // No loops: FXC (DX12) can't take a loop that writes a vector lane by
    // a variable index. At most three extinction passes.
    if inside(g, u.ra) {
        let n = u32(u.k.z);
        if n > 0u {
            c = extinction(c, 0u, idx);
        }
        if n > 1u {
            c = extinction(c, 1u, idx);
        }
        if n > 2u {
            c = extinction(c, 2u, idx);
        }
    }
    if inside(g, u.rb) {
        let cs = floor(floor(i.color.rgb) * ins(idx) / 128.0);
        c = min(c + cs, vec3<f32>(255.0));
    }
    return vec4<f32>(c / 255.0, f.a);
}
