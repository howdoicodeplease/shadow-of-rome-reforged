// Skins the frame's model draws for ray tracing (`rt::skin`): one dispatch,
// one workgroup per 64 vertices of a draw. Writes the traced vertices
// (`RtVertex`: BLAS input and hit shading) and the prepass vertices
// (`PreVertex`, or `PtVertex` with last frame's positions for the path
// tracer). The same sums as `reference::skin`, `skin_model` and `game_light`.

struct SkinDraw {
    src_first: u32,
    count: u32,
    out_first: u32,
    // 1 vertices in world space, 2 unlit, 4 the game's light wanted,
    // 8 path tracer vertices, 16 last frame's positions exist, 32 not in the rays:
    // of the traced vertices only the positions are written.
    flags: u32,
    joint_first: u32,
    joint_count: u32,
    prev_first: u32,
    pad: u32,
    lv: mat4x4<f32>,
    lc: mat4x4<f32>,
}

// `n` chunks, then (draw, first vertex) pairs from `at[1]`.
struct Chunks {
    n: vec2<u32>,
    at: array<vec2<u32>>,
}

@group(0) @binding(0) var<storage, read> chunks: Chunks;
@group(0) @binding(1) var<storage, read> draws: array<SkinDraw>;
@group(0) @binding(2) var<storage, read> joints: array<mat4x4<f32>>;
@group(0) @binding(3) var<storage, read> src: array<u32>;
@group(0) @binding(4) var<storage, read_write> out_rt: array<u32>;
@group(0) @binding(5) var<storage, read_write> out_pre: array<u32>;
@group(0) @binding(6) var<storage, read> prev_rt: array<u32>;

const SRC_WORDS: u32 = 10u;
const RT_WORDS: u32 = 12u;
const PRE_WORDS: u32 = 9u;
const PT_WORDS: u32 = 12u;
const GROUPS_X: u32 = 1024u;
// 1 / 248 as the VU has it (`reference::weight_scale`).
const WEIGHT_SCALE: u32 = 0x3b842108u;

const IDENTITY = mat4x4<f32>(
    vec4<f32>(1.0, 0.0, 0.0, 0.0),
    vec4<f32>(0.0, 1.0, 0.0, 0.0),
    vec4<f32>(0.0, 0.0, 1.0, 0.0),
    vec4<f32>(0.0, 0.0, 0.0, 1.0),
);

fn joint(first: u32, count: u32, addr: u32) -> mat4x4<f32> {
    let i = addr / 4u;
    if i >= count {
        return IDENTITY;
    }
    return joints[first + i];
}

// The game's bytes: cut off, not rounded; no number is no light.
fn to_byte(x: f32) -> u32 {
    if !(x > 0.0) || x > 3.0e38 {
        return 0u;
    }
    return u32(min(x, 255.0));
}

@compute @workgroup_size(64)
fn main(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let c = wg.y * GROUPS_X + wg.x;
    if c >= chunks.n.x {
        return;
    }
    let chunk = chunks.at[c];
    let di = chunk.x;
    let i = chunk.y + li;
    if i >= draws[di].count {
        return;
    }
    let flags = draws[di].flags;
    let s = (draws[di].src_first + i) * SRC_WORDS;
    let pos = vec3<f32>(bitcast<f32>(src[s]), bitcast<f32>(src[s + 1u]), bitcast<f32>(src[s + 2u]));
    let nrm = vec3<f32>(bitcast<f32>(src[s + 4u]), bitcast<f32>(src[s + 5u]), bitcast<f32>(src[s + 6u]));
    let mat_a = src[s + 3u];
    let mat_b = src[s + 7u];
    let uv16 = src[s + 8u];
    let h = src[s + 9u];

    var m = IDENTITY;
    if (flags & 1u) == 0u {
        let jf = draws[di].joint_first;
        let jc = draws[di].joint_count;
        m = joint(jf, jc, mat_a);
        if mat_b != 0u {
            let k = bitcast<f32>(WEIGHT_SCALE);
            let wa = f32((h & 31u) << 3u) * k;
            let wb = f32(((h >> 5u) & 31u) << 3u) * k;
            m = m * wa + joint(jf, jc, mat_b) * wb;
        }
    }
    let p = (m * vec4<f32>(pos, 1.0)).xyz;
    let nw = m * vec4<f32>(nrm, 0.0);
    let l = length(nw.xyz);
    var n = vec3<f32>(0.0, 1.0, 0.0);
    if l > 1e-12 {
        n = nw.xyz / l;
    }
    let uv = vec2<f32>(f32(uv16 & 0xffffu), f32(uv16 >> 16u)) / 4096.0;

    let v = draws[di].out_first + i;
    let r = v * RT_WORDS;
    out_rt[r] = bitcast<u32>(p.x);
    out_rt[r + 1u] = bitcast<u32>(p.y);
    out_rt[r + 2u] = bitcast<u32>(p.z);
    if (flags & 32u) == 0u {
        out_rt[r + 3u] = 0xffffffffu;
        out_rt[r + 4u] = bitcast<u32>(n.x);
        out_rt[r + 5u] = bitcast<u32>(n.y);
        out_rt[r + 6u] = bitcast<u32>(n.z);
        out_rt[r + 7u] = 0u;
        out_rt[r + 8u] = bitcast<u32>(uv.x);
        out_rt[r + 9u] = bitcast<u32>(uv.y);
        out_rt[r + 10u] = 0u;
        out_rt[r + 11u] = 0u;
    }

    let pt = (flags & 8u) != 0u;
    var color = select(0x80808080u, 0xffffffffu, pt);
    if (flags & 4u) != 0u {
        let lc = draws[di].lc;
        var rgb = lc[3].xyz;
        if (flags & 2u) == 0u {
            let dl = max(draws[di].lv * vec4<f32>(nw.xyz, 1.0), vec4<f32>(0.0));
            rgb = lc[3].xyz * dl.w + lc[0].xyz * dl.x + lc[1].xyz * dl.y + lc[2].xyz * dl.z;
        }
        color = to_byte(rgb.x) | (to_byte(rgb.y) << 8u) | (to_byte(rgb.z) << 16u) | 0xff000000u;
    }
    let o = v * select(PRE_WORDS, PT_WORDS, pt);
    out_pre[o] = bitcast<u32>(p.x);
    out_pre[o + 1u] = bitcast<u32>(p.y);
    out_pre[o + 2u] = bitcast<u32>(p.z);
    out_pre[o + 3u] = bitcast<u32>(n.x);
    out_pre[o + 4u] = bitcast<u32>(n.y);
    out_pre[o + 5u] = bitcast<u32>(n.z);
    out_pre[o + 6u] = bitcast<u32>(uv.x);
    out_pre[o + 7u] = bitcast<u32>(uv.y);
    if pt {
        var q = vec3<u32>(bitcast<u32>(p.x), bitcast<u32>(p.y), bitcast<u32>(p.z));
        if (flags & 16u) != 0u {
            let w = (draws[di].prev_first + i) * RT_WORDS;
            q = vec3<u32>(prev_rt[w], prev_rt[w + 1u], prev_rt[w + 2u]);
        }
        out_pre[o + 8u] = q.x;
        out_pre[o + 9u] = q.y;
        out_pre[o + 10u] = q.z;
        out_pre[o + 11u] = color;
    } else {
        out_pre[o + 8u] = color;
    }
}
