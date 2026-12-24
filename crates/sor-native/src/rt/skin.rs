//! Skinning for ray tracing on the GPU.
//!
//! Every model draw used to be skinned on the CPU each frame, turned into
//! prepass vertices there, and both uploaded: megabytes a frame and most of
//! the tracer's CPU time. Now a mesh's own vertices and indices are uploaded
//! once and stay ([`Store`]); a frame uploads the joint matrices, a small
//! record per draw and the list of 64-vertex chunks, and one dispatch
//! (`rt_skin.wgsl`) writes the traced and the prepass vertices.
//!
//! In-between frames need nothing else: their draws carry the lerped joints.
//!
//! `SOR_RT_GPU_SKIN=0`: skinned on the CPU, as before.

use sor_fast::HashMap;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};

use super::gpu::{Bind, Buffer, BufferUsage, Pipeline, Res, RtGpu};
use super::scene::RtVertex;
use crate::items::{Joints, Mat4, MeshKey, ModelDraw, ModelProgram, ModelVertex};

pub(crate) const SHADER: &str = include_str!("../backend/rt_skin.wgsl");
const SRC_STRIDE: u64 = std::mem::size_of::<ModelVertex>() as u64;
const RT_STRIDE: u64 = std::mem::size_of::<RtVertex>() as u64;
/// Bytes of a hybrid prepass vertex (`PreVertex`).
pub const PRE_STRIDE: u64 = 36;
/// Bytes of a path tracer prepass vertex (`PtVertex`).
pub const PT_STRIDE: u64 = 48;
/// Vertices a workgroup skins.
const CHUNK: u32 = 64;
/// Workgroups in a dispatch row (`GROUPS_X` in the shader).
const GROUPS_X: u32 = 1024;
/// Frames an unused mesh keeps its place.
const KEEP: u64 = 600;

/// The kept meshes' buffer shrinks when at most this much is in it: 8 MB
/// are sent in under a millisecond.
const SHRINK_SEND: u64 = 8 << 20;

const WORLD: u32 = 1;
const UNLIT: u32 = 2;
const FILL: u32 = 4;
const PT: u32 = 8;
const PREV: u32 = 16;
/// Not in the rays: of the traced vertices only the positions, which next
/// frame's motion reads.
const PLACE_ONLY: u32 = 32;

/// `SOR_RT_GPU_SKIN`, on by default.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_GPU_SKIN").map_or(true, |v| v.trim() != "0"))
}

/// A mesh as the skinning reads it: the same `Arc` means the same bytes.
pub trait SkinMesh: Send + Sync {
    fn vertices(&self) -> &[ModelVertex];
    fn indices(&self) -> &[u32];
}

/// `SOR_RT_SHARE_CORNERS`, on by default ([`shared_corners`]).
pub fn share_corners_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_SHARE_CORNERS").map_or(true, |v| v.trim() != "0"))
}

/// The same triangles over each different corner once, in the order they
/// come up. The game's meshes are triangle strips, which repeat a corner in
/// every strip that touches it; each copy was skinned.
pub fn shared_corners(vertices: &[ModelVertex], indices: &[u32]) -> (Vec<ModelVertex>, Vec<u32>) {
    // The bits of `h` above the weights only say how strips turn.
    const WEIGHTS: u32 = 0x3ff;
    crate::weld::weld(vertices, indices, WEIGHTS)
}

/// `SkinDraw` in `rt_skin.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuDraw {
    src_first: u32,
    count: u32,
    out_first: u32,
    flags: u32,
    joint_first: u32,
    joint_count: u32,
    prev_first: u32,
    _pad: u32,
    lv: Mat4,
    lc: Mat4,
}

/// A growing buffer handed out in ranges.
#[derive(Default)]
struct Ranges {
    /// Free (first, count), by first, never touching.
    free: Vec<(u32, u32)>,
    end: u32,
}

impl Ranges {
    fn alloc(&mut self, n: u32) -> u32 {
        if let Some(i) = self.free.iter().position(|f| f.1 >= n) {
            let at = self.free[i].0;
            if self.free[i].1 == n {
                self.free.remove(i);
            } else {
                self.free[i].0 += n;
                self.free[i].1 -= n;
            }
            return at;
        }
        let at = self.end;
        self.end += n;
        at
    }

    fn free(&mut self, at: u32, n: u32) {
        if n == 0 {
            return;
        }
        let i = self.free.partition_point(|f| f.0 < at);
        self.free.insert(i, (at, n));
        if i + 1 < self.free.len() && at + n == self.free[i + 1].0 {
            self.free[i].1 += self.free[i + 1].1;
            self.free.remove(i + 1);
        }
        if i > 0 && self.free[i - 1].0 + self.free[i - 1].1 == at {
            self.free[i - 1].1 += self.free[i].1;
            self.free.remove(i);
        }
        // A free tail goes back.
        if let Some(&(a, c)) = self.free.last() {
            if a + c == self.end {
                self.end = a;
                self.free.pop();
            }
        }
    }
}

struct Kept {
    mesh: Arc<dyn SkinMesh>,
    first_vertex: u32,
    first_index: u32,
    vertices: u32,
    indices: u32,
    used: u64,
    /// Its bytes are not on the GPU yet.
    dirty: bool,
    /// A new number each time its bytes change.
    stamp: u64,
}

/// Where a draw's results are: its vertices in [`GpuSkin::traced`] and the
/// prepass buffer, its mesh's indices (from 0) in [`GpuSkin::indices`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub first_vertex: u32,
    pub vertices: u32,
    pub first_index: u32,
    pub indices: u32,
    /// The same number, the same traced vertices as when it was last seen.
    pub shape: u64,
    /// The same number, the same triangles (corner for corner).
    pub triangles: u64,
}

/// A pose of this frame, shared by the parts of a model ([`Joints`]).
struct Pose {
    /// Held: its id is only its own while it is alive.
    _joints: Joints,
    /// Its place in [`GpuSkin::joints`].
    first: u32,
    /// A hash of it, once a draw in the rays asked.
    hash: Option<u64>,
}

/// The meshes kept on the GPU and this frame's draws. See the module docs.
#[derive(Default)]
pub struct GpuSkin {
    pipeline: Option<Pipeline>,
    /// The shader could not be made.
    failed: bool,
    meshes: HashMap<MeshKey, Kept>,
    v: Ranges,
    i: Ranges,
    src: Option<Buffer>,
    idx: Option<Buffer>,

    draws: Vec<GpuDraw>,
    joints: Vec<Mat4>,
    /// Which poses are in `joints`, by [`Joints::id`].
    poses: HashMap<usize, Pose>,
    /// The header, then (draw, first vertex).
    chunks: Vec<[u32; 2]>,
    out_end: u32,
    draw_buf: Option<Buffer>,
    joint_buf: Option<Buffer>,
    chunk_buf: Option<Buffer>,
    /// Traced vertices of this frame and the last (path tracing swaps them
    /// for the motion vectors; the hybrid tracer stays on one).
    traced: [Option<Buffer>; 2],
    cur: usize,
    prepass: Option<Buffer>,
    /// Bound where there is no last frame.
    none: Option<Buffer>,
    /// Path tracing: where each draw's vertices were last frame, and are
    /// this frame, by (draw key, occurrence).
    prev: HashMap<(u64, u32), (u32, u32)>,
    now: HashMap<(u64, u32), (u32, u32)>,
    /// The most this frame and the ones before it needed of the buffers that
    /// change size with the scene, for shrinking them ([`Need`]).
    src_need: Need,
    out_need: Need,
    frame: u64,
    /// The last [`Kept::stamp`] given out.
    stamps: u64,
}

/// One splitmix64 step over a word.
fn mix(h: u64, w: u64) -> u64 {
    let mut z = (h ^ w).wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The most a buffer had to hold in a while. The arena's crowd leaves 320 MB
/// of buffers behind that the next area uses a tenth of; but the need also
/// swings as the camera turns, so only a whole quiet while counts.
#[derive(Default)]
struct Need {
    seen: u32,
    most: u64,
    /// The most in the last whole while.
    last: Option<u64>,
}

impl Need {
    /// Frames in a while (about 30 s).
    const WHILE: u32 = 1800;

    fn note(&mut self, bytes: u64) {
        self.most = self.most.max(bytes);
        self.seen += 1;
        if self.seen >= Self::WHILE {
            (self.seen, self.last) = (0, Some(std::mem::take(&mut self.most)));
        }
    }

    /// Whether a buffer of `size` is over twice what it needs to be.
    fn too_big(&self, size: u64) -> bool {
        self.last.is_some_and(|l| size > 1 << 20 && size > 2 * stepped(l.max(self.most)))
    }
}

/// The size a buffer is made with to hold `need`: the next quarter of a
/// power of two (a power of two alone left up to half of it empty).
fn stepped(need: u64) -> u64 {
    let p = need.next_power_of_two().max(4096);
    need.next_multiple_of(p / 8).max(4096)
}

/// Drops `buf` when the scene no longer needs its size; [`room_stepped`]
/// makes it anew.
fn shrink(gpu: &mut dyn RtGpu, buf: &mut Option<Buffer>, need: &Need, scale: u64) {
    if buf.is_some_and(|b| need.too_big(gpu.buffer_size(b) / scale)) {
        gpu.destroy_buffer(buf.take().expect("checked"));
    }
}

/// [`room`] in finer steps, for buffers written anew every frame.
fn room_stepped(gpu: &mut dyn RtGpu, buf: &mut Option<Buffer>, label: &str, need: u64, usage: BufferUsage) {
    if buf.is_some_and(|b| gpu.buffer_size(b) >= need) {
        return;
    }
    if let Some(old) = buf.take() {
        gpu.destroy_buffer(old);
    }
    *buf = Some(gpu.create_buffer(label, stepped(need), usage));
}

/// Makes `buf` hold at least `need` bytes (contents are lost if it grows).
fn room(gpu: &mut dyn RtGpu, buf: &mut Option<Buffer>, label: &str, need: u64, usage: BufferUsage) -> bool {
    if buf.is_some_and(|b| gpu.buffer_size(b) >= need) {
        return false;
    }
    if let Some(old) = buf.take() {
        gpu.destroy_buffer(old);
    }
    *buf = Some(gpu.create_buffer(label, need.next_power_of_two().max(4096), usage));
    true
}

/// `SOR_SKIN_COPY=0`: when a buffer of kept meshes grows, every mesh is sent
/// again (the old way) and that picture came 6 to 11 ms late.
fn copy_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_SKIN_COPY").map_or(true, |v| v != "0"))
}

/// Like [`room`], keeping the contents: the graphics card copies them to the
/// bigger buffer. True: they are lost and must be sent again.
fn room_kept(gpu: &mut dyn RtGpu, buf: &mut Option<Buffer>, label: &str, need: u64, usage: BufferUsage) -> bool {
    let Some(old) = buf.filter(|_| copy_on()) else {
        return room(gpu, buf, label, need, usage);
    };
    let size = gpu.buffer_size(old);
    if size >= need {
        return false;
    }
    // In finer steps than doubling: growing again only costs a copy.
    let new = gpu.create_buffer(label, stepped(need), usage);
    let kept = gpu.copy_buffer(old, new, size);
    gpu.destroy_buffer(old);
    *buf = Some(new);
    !kept
}

impl GpuSkin {
    /// Whether this device can do it: the shader is made on the first call.
    /// When it can't be, the message says so once and the caller skins on
    /// the CPU from then on.
    pub fn ready(&mut self, gpu: &mut dyn RtGpu) -> bool {
        self.ready_with(gpu, SHADER)
    }

    /// [`ready`](Self::ready) with another shader (the tests break it).
    pub fn ready_with(&mut self, gpu: &mut dyn RtGpu, wgsl: &str) -> bool {
        if self.pipeline.is_none() && !self.failed {
            match gpu.try_compute_pipeline("rt skin", wgsl, "main") {
                Ok(p) => self.pipeline = Some(p),
                Err(e) => {
                    self.failed = true;
                    eprintln!("ray tracing: no skinning on the graphics card, the processor does it instead: {e}");
                }
            }
        }
        !self.failed
    }

    /// The shader was made, or not tried yet.
    pub fn works(&self) -> bool {
        !self.failed
    }

    /// Starts a frame's draws.
    pub fn begin(&mut self) {
        self.frame += 1;
        self.draws.clear();
        self.joints.clear();
        self.poses.clear();
        self.chunks.clear();
        self.chunks.push([0, 0]);
        self.out_end = 0;
        self.now.clear();
        if self.frame % 64 == 0 {
            let old = self.frame.saturating_sub(KEEP);
            let gone: Vec<MeshKey> = self.meshes.iter().filter(|(_, k)| k.used < old).map(|(k, _)| *k).collect();
            for k in gone {
                self.drop_mesh(k);
            }
        }
    }

    fn drop_mesh(&mut self, key: MeshKey) {
        if let Some(k) = self.meshes.remove(&key) {
            self.v.free(k.first_vertex, k.vertices);
            self.i.free(k.first_index, k.indices);
        }
    }

    fn mesh(&mut self, key: MeshKey, mesh: &Arc<dyn SkinMesh>) -> (u32, u32, u64) {
        let (nv, ni) = (mesh.vertices().len() as u32, mesh.indices().len() as u32);
        if let Some(k) = self.meshes.get_mut(&key) {
            if k.vertices == nv && k.indices == ni {
                k.used = self.frame;
                if !Arc::ptr_eq(&k.mesh, mesh) {
                    // Sent again (cloth, every tick): new bytes, same place.
                    k.mesh = Arc::clone(mesh);
                    k.dirty = true;
                    self.stamps += 1;
                    k.stamp = self.stamps;
                }
                return (k.first_vertex, k.first_index, k.stamp);
            }
            self.drop_mesh(key);
        }
        self.stamps += 1;
        let (first_vertex, first_index) = (self.v.alloc(nv), self.i.alloc(ni));
        self.meshes.insert(key, Kept { mesh: Arc::clone(mesh), first_vertex, first_index, vertices: nv, indices: ni, used: self.frame, dirty: true, stamp: self.stamps });
        (first_vertex, first_index, self.stamps)
    }

    /// Adds a draw. `fill`: with the game's light on each vertex. `motion`:
    /// the draw's key and occurrence for the path tracer's vertices (all of
    /// a frame's draws, or none). `rays`: the draw goes into the rays too;
    /// without it only the prepass vertices are whole and
    /// [`Placed::shape`] says nothing.
    pub fn draw(&mut self, d: &ModelDraw, mesh: &Arc<dyn SkinMesh>, fill: bool, motion: Option<(u64, u32)>, rays: bool) -> Placed {
        let (src_first, first_index, stamp) = self.mesh(d.mesh, mesh);
        let count = mesh.vertices().len() as u32;
        let out_first = self.out_end;
        self.out_end += count;
        let mut flags = 0;
        let world = d.program == ModelProgram::World;
        for (on, bit) in [(world, WORLD), (matches!(d.program, ModelProgram::Unlit), UNLIT), (fill, FILL), (motion.is_some(), PT), (!rays, PLACE_ONLY)] {
            if on {
                flags |= bit;
            }
        }
        let mut prev_first = 0;
        if let Some(k) = motion {
            // Another vertex count is another shape: camera motion only.
            if let Some(&(first, _)) = self.prev.get(&k).filter(|p| p.1 == count) {
                prev_first = first;
                flags |= PREV;
            }
            self.now.insert(k, (out_first, count));
        }
        let (mut joint_first, mut joint_count) = (0, 0);
        let mut shape = mix(stamp, world as u64);
        if !world {
            let all = &mut self.joints;
            let pose = self.poses.entry(d.joints.id()).or_insert_with(|| {
                let first = all.len() as u32;
                all.extend_from_slice(&d.joints);
                Pose { _joints: d.joints.clone(), first, hash: None }
            });
            (joint_first, joint_count) = (pose.first, d.joints.len() as u32);
            if rays {
                shape = mix(shape, *pose.hash.get_or_insert_with(|| {
                    d.joints.iter().flatten().fold(0, |h, c| {
                        let h = mix(h, c[0].to_bits() as u64 | (c[1].to_bits() as u64) << 32);
                        mix(h, c[2].to_bits() as u64 | (c[3].to_bits() as u64) << 32)
                    })
                }));
            }
        }
        let slot = self.draws.len() as u32;
        self.draws.push(GpuDraw {
            src_first,
            count,
            out_first,
            flags,
            joint_first,
            joint_count,
            prev_first,
            _pad: 0,
            lv: d.lights.lv,
            lc: d.lights.lc,
        });
        self.chunks.extend((0..count.div_ceil(CHUNK)).map(|c| [slot, c * CHUNK]));
        Placed { first_vertex: out_first, vertices: count, first_index, indices: mesh.indices().len() as u32, shape, triangles: stamp }
    }

    /// Uploads what the frame's draws need and records the dispatch. The
    /// buffers ([`traced`](Self::traced) and the rest) are valid after it.
    /// `pt`: the draws were added with `motion`.
    pub fn run(&mut self, gpu: &mut dyn RtGpu, pt: bool) {
        let index = BufferUsage { index: true, ..BufferUsage::GEOMETRY };
        // Kept meshes: every one is sent again to a new buffer, so it only
        // shrinks once there is little to send.
        let src_need = self.v.end as u64 * SRC_STRIDE;
        self.src_need.note(src_need);
        if src_need <= SHRINK_SEND {
            shrink(gpu, &mut self.src, &self.src_need, 1);
        }
        if room_kept(gpu, &mut self.src, "rt skin meshes", self.v.end as u64 * SRC_STRIDE, BufferUsage::STORAGE) {
            self.meshes.values_mut().for_each(|k| k.dirty = true);
        }
        if room_kept(gpu, &mut self.idx, "rt skin indices", self.i.end as u64 * 4, index) {
            self.meshes.values_mut().for_each(|k| k.dirty = true);
        }
        let (src, idx) = (self.src.expect("made"), self.idx.expect("made"));
        for k in self.meshes.values_mut().filter(|k| k.dirty) {
            gpu.write_buffer(src, k.first_vertex as u64 * SRC_STRIDE, bytemuck::cast_slice(k.mesh.vertices()));
            gpu.write_buffer(idx, k.first_index as u64 * 4, bytemuck::cast_slice(k.mesh.indices()));
            k.dirty = false;
        }

        if pt {
            self.cur ^= 1;
        }
        // In vertices. Only this frame's traced buffer may be remade: the
        // other one still holds last frame's.
        self.out_need.note(self.out_end as u64);
        shrink(gpu, &mut self.traced[self.cur], &self.out_need, RT_STRIDE);
        room_stepped(gpu, &mut self.traced[self.cur], "rt skinned", self.out_end as u64 * RT_STRIDE, BufferUsage::GEOMETRY);
        let stride = if pt { PT_STRIDE } else { PRE_STRIDE };
        shrink(gpu, &mut self.prepass, &self.out_need, stride);
        room_stepped(gpu, &mut self.prepass, "rt skinned prepass", self.out_end as u64 * stride, BufferUsage { vertex: true, ..BufferUsage::STORAGE });
        if !pt {
            // The hybrid tracer keeps no last frame.
            self.prev.clear();
            self.now.clear();
        } else {
            std::mem::swap(&mut self.prev, &mut self.now);
        }
        let n = self.chunks.len() as u32 - 1;
        if n == 0 {
            return;
        }
        self.chunks[0][0] = n;
        if self.joints.is_empty() {
            self.joints.push(Mat4::zeroed());
        }
        room(gpu, &mut self.draw_buf, "rt skin draws", std::mem::size_of_val(&self.draws[..]) as u64, BufferUsage::STORAGE);
        room(gpu, &mut self.joint_buf, "rt skin joints", std::mem::size_of_val(&self.joints[..]) as u64, BufferUsage::STORAGE);
        room(gpu, &mut self.chunk_buf, "rt skin chunks", std::mem::size_of_val(&self.chunks[..]) as u64, BufferUsage::STORAGE);
        room(gpu, &mut self.none, "rt skin no last frame", 4096, BufferUsage::STORAGE);
        let b = |b: Option<Buffer>| b.expect("made");
        gpu.write_buffer(b(self.draw_buf), 0, bytemuck::cast_slice(&self.draws));
        gpu.write_buffer(b(self.joint_buf), 0, bytemuck::cast_slice(&self.joints));
        gpu.write_buffer(b(self.chunk_buf), 0, bytemuck::cast_slice(&self.chunks));
        let last = if pt { self.traced[self.cur ^ 1].or(self.none) } else { self.none };
        let pipeline = self.pipeline.expect("ready() before the frame's draws");
        gpu.dispatch(
            pipeline,
            &[
                Bind::new(0, 0, Res::Storage(b(self.chunk_buf))),
                Bind::new(0, 1, Res::Storage(b(self.draw_buf))),
                Bind::new(0, 2, Res::Storage(b(self.joint_buf))),
                Bind::new(0, 3, Res::Storage(src)),
                Bind::new(0, 4, Res::Storage(b(self.traced[self.cur]))),
                Bind::new(0, 5, Res::Storage(b(self.prepass))),
                Bind::new(0, 6, Res::Storage(b(last))),
            ],
            [n.min(GROUPS_X), n.div_ceil(GROUPS_X), 1],
        );
    }

    /// This frame's traced vertices ([`RtVertex`]).
    pub fn traced(&self) -> Buffer {
        self.traced[self.cur].expect("skinned")
    }

    /// Every kept mesh's indices, from 0 in each mesh.
    pub fn indices(&self) -> Buffer {
        self.idx.expect("skinned")
    }

    /// This frame's prepass vertices.
    pub fn prepass(&self) -> Buffer {
        self.prepass.expect("skinned")
    }

    /// Frees every GPU object (before the backend goes away).
    pub fn destroy(&mut self, gpu: &mut dyn RtGpu) {
        let [a, b] = self.traced;
        for b in [self.src, self.idx, self.draw_buf, self.joint_buf, self.chunk_buf, a, b, self.prepass, self.none].into_iter().flatten() {
            gpu.destroy_buffer(b);
        }
        *self = GpuSkin { pipeline: self.pipeline, failed: self.failed, ..Default::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_match_the_shader() {
        assert_eq!(std::mem::size_of::<GpuDraw>(), 160);
        assert_eq!(SRC_STRIDE, 40);
        assert_eq!(RT_STRIDE, 48);
    }

    #[test]
    fn shared_corners_keep_every_triangle() {
        let v = |x: f32, h: u32| ModelVertex { pos: [x, 0.0, 0.0], h, ..Default::default() };
        // 0 and 3 are one corner (another strip bit); 1 and 4 differ in
        // their weights; 5 is in no triangle.
        let vs = [v(0.0, 31), v(1.0, 31), v(2.0, 31), v(0.0, 31 | 0x800), v(1.0, 30), v(9.0, 0)];
        let idx = [0, 1, 2, 3, 2, 4];
        let (out, to) = shared_corners(&vs, &idx);
        assert_eq!((out.len(), &to[..]), (4, &[0u32, 1, 2, 0, 2, 3][..]));
        for (a, b) in idx.iter().zip(&to) {
            let (a, b) = (vs[*a as usize], out[*b as usize]);
            assert_eq!((a.pos, a.h & 0x3ff), (b.pos, b.h));
        }
    }

    #[test]
    fn buffers_shrink_after_a_long_quiet_while_only() {
        assert_eq!([0, 4097, 65 << 20, 128 << 20].map(stepped), [4096, 5120, 80 << 20, 128 << 20]);
        let (big, small) = (100u64 << 20, 10u64 << 20);
        let mut n = Need::default();
        // The need swings every few seconds: never.
        for k in 0..Need::WHILE * 4 {
            n.note(if k % 600 < 300 { big } else { small });
            assert!(!n.too_big(stepped(big)));
        }
        // It stays low: after the while that still saw it high and one more.
        let at = (0..Need::WHILE * 3).position(|_| {
            n.note(small);
            n.too_big(stepped(big))
        });
        assert_eq!(at, Some(Need::WHILE as usize - 1));
        assert!(!n.too_big(stepped(small)));
    }

    #[test]
    fn ranges_are_reused_and_joined() {
        let mut r = Ranges::default();
        let (a, b, c) = (r.alloc(10), r.alloc(20), r.alloc(5));
        assert_eq!((a, b, c), (0, 10, 30));
        r.free(a, 10);
        assert_eq!(r.alloc(4), 0);
        r.free(b, 20);
        // 4..30 is one hole now.
        assert_eq!(r.alloc(26), 4);
        r.free(c, 5);
        assert_eq!(r.end, 30);
        assert!(r.free.is_empty());
    }
}
