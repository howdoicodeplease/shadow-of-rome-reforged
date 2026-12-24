//! DLSS Ray Reconstruction as denoiser *and* upscaler (`SOR_RR_UP=1`).
//!
//! The usual way cleans the path tracer's colour at the render size right
//! after tracing, and DLSS Super Resolution upscales the finished picture at
//! the display copy: two networks per picture. Here the colour goes into the
//! picture still noisy ([`super::game::GameRt::composite_pt_noisy`]), what is
//! drawn after it (sky, fog, smoke, sparks) goes over it as always, and Ray
//! Reconstruction cleans and upscales the finished picture in Super
//! Resolution's place.
//!
//! - [`RrUp::capture`], right after the noisy composite: RR's guides and a
//!   copy of the picture. Kept apart for real and in-between pictures: a real
//!   picture reaches its display copy after the next in-between was traced.
//! - [`RrUp::colour`], at the display copy: the picture as linear light.
//! - The host runs RR ([`RrUpInputs`]), or [`RrUp::stand_in`] in tests.
//! - [`RrUp::finish`]: the result, tone mapped, into the shown picture and
//!   back into the one it came from.

use bytemuck::{Pod, Zeroable};

use super::game::{PtCamera, PtOutputs};
use super::gpu::*;

/// `RrUp` in `rr_up.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GpuRrUp {
    misc: [f32; 4],
    size: [f32; 4],
    move_by: [f32; 4],
}

const U_SIZE: u64 = std::mem::size_of::<GpuRrUp>() as u64;

pub fn source() -> String {
    format!("{}\n{}", include_str!("../backend/pt_match.wgsl"), include_str!("../backend/rr_up.wgsl"))
}

/// One traced picture's guides, until its display copy.
struct Set {
    size: [u32; 2],
    diffuse: Image,
    specular: Image,
    normal: Image,
    depth: Image,
    /// The picture right after the composite.
    before: Image,
    before_size: [u32; 2],
    camera: Option<PtCamera>,
    /// Not taken by a display copy yet.
    fresh: bool,
}

impl Set {
    fn destroy(self, gpu: &mut dyn RtGpu) {
        for i in [self.diffuse, self.specular, self.normal, self.depth, self.before] {
            gpu.destroy_image(i);
        }
    }
}

#[derive(Clone, Copy)]
struct Pipes {
    guides: Pipeline,
    colour: Pipeline,
    show: Pipeline,
    back: Pipeline,
    linear: Sampler,
}

/// The pictures at the display copy, by their sizes.
struct Work {
    size: [u32; 2],
    colour: Image,
    before: Image,
}

/// What Ray Reconstruction reads and writes for one display copy. Images may
/// be larger than `render`; the picture is their top-left part.
#[derive(Clone, Copy)]
pub struct RrUpInputs {
    pub render: [u32; 2],
    pub output: [u32; 2],
    pub color: Image,
    /// The colour with nothing drawn over the traced surfaces yet.
    pub color_before: Image,
    pub diffuse_albedo: Image,
    pub specular_albedo: Image,
    pub normal_roughness: Image,
    pub depth: Image,
    pub result: Image,
    pub camera: Option<PtCamera>,
}

#[derive(Default)]
pub struct RrUp {
    sets: [Option<Set>; 2],
    pipes: Option<Pipes>,
    work: Option<Work>,
    /// RR's result at the output size, and the stand-in's history.
    result: Option<(Image, [u32; 2])>,
    history: Option<(Image, [u32; 2])>,
    stand_in: Option<Pipeline>,
    /// One buffer per use in a frame.
    bufs: Vec<Buffer>,
    next: usize,
}

const RGBA16: Format = Format::Rgba16Float;

fn target(gpu: &mut dyn RtGpu, label: &str, size: [u32; 2], format: Format) -> Image {
    gpu.create_image(&ImageDesc { label, width: size[0], height: size[1], layers: 1, format, usage: ImageUsage { sampled: true, storage: false, target: true } })
}

fn tex(binding: u32, image: Image) -> Bind {
    Bind::new(0, binding, Res::Texture(image))
}

impl RrUp {
    fn pipes(&mut self, gpu: &mut dyn RtGpu) -> Pipes {
        *self.pipes.get_or_insert_with(|| {
            let src = source();
            let mut make = |label: &str, fs: &str, targets: &[ColorTarget]| {
                gpu.raster_pipeline(&RasterDesc { label, wgsl: &src, vs: "vs_rr", fs, vertex_stride: 0, attributes: &[], targets, depth: None })
            };
            let all = |format| ColorTarget { format, write_alpha: true };
            Pipes {
                guides: make("rr guides", "fs_guides", &[all(Format::Rgba8Unorm), all(Format::Rgba8Unorm), all(RGBA16), all(Format::R32Float)]),
                colour: make("rr colour", "fs_colour", &[all(RGBA16), all(RGBA16)]),
                show: make("rr show", "fs_show", &[all(RGBA16)]),
                back: make("rr back", "fs_back", &[ColorTarget { format: RGBA16, write_alpha: false }]),
                linear: gpu.create_sampler(true, false),
            }
        })
    }

    /// A uniform buffer holding `u`: a different one for each of the last
    /// few uses, as earlier ones may still be read this frame.
    fn uniform(&mut self, gpu: &mut dyn RtGpu, u: &GpuRrUp) -> Bind {
        const RING: usize = 16;
        if self.bufs.len() < RING {
            self.bufs.push(gpu.create_buffer("rr up", U_SIZE, BufferUsage::UNIFORM));
            self.next = self.bufs.len() - 1;
        } else {
            self.next = (self.next + 1) % RING;
        }
        let b = self.bufs[self.next];
        gpu.write_buffer(b, 0, bytemuck::bytes_of(u));
        Bind::new(0, 0, uniform(b, U_SIZE))
    }

    /// Takes the guides of the picture just traced into `picture` (the
    /// noisy composite done, nothing drawn over it yet).
    #[allow(clippy::too_many_arguments)]
    pub fn capture(&mut self, gpu: &mut dyn RtGpu, between: bool, picture: Image, game_depth: Image, pre_depth: Image, tol: [f32; 2], o: &PtOutputs, camera: Option<PtCamera>) {
        let pipes = self.pipes(gpu);
        let slot = between as usize;
        let before_size = gpu.image_size(picture);
        if self.sets[slot].as_ref().is_some_and(|s| s.size != o.size || s.before_size != before_size) {
            self.sets[slot].take().expect("just seen").destroy(gpu);
        }
        let mut set = self.sets[slot].take().unwrap_or_else(|| Set {
            size: o.size,
            diffuse: target(gpu, "rr diffuse", o.size, Format::Rgba8Unorm),
            specular: target(gpu, "rr specular", o.size, Format::Rgba8Unorm),
            normal: target(gpu, "rr normal", o.size, RGBA16),
            depth: target(gpu, "rr depth", o.size, Format::R32Float),
            before: target(gpu, "rr before", before_size, RGBA16),
            before_size,
            camera: None,
            fresh: false,
        });
        gpu.copy_image(picture, set.before);
        let u = self.uniform(gpu, &GpuRrUp { misc: [tol[0], tol[1], 0.0, 0.0], size: [0.0; 4], move_by: [0.0; 4] });
        let binds = [u, tex(1, set.before), tex(2, game_depth), tex(3, pre_depth), tex(4, o.diffuse_albedo), tex(5, o.specular_albedo), tex(6, o.normal_roughness)];
        let to = [set.diffuse, set.specular, set.normal, set.depth].map(|image| Attachment { image, clear: Some([0.0; 4]) });
        gpu.render(pipes.guides, &to, None, &[Draw { binds: &binds, vertices: None, indices: None, count: 3 }]);
        set.camera = camera;
        set.fresh = true;
        self.sets[slot] = Some(set);
    }

    /// Whether a traced picture of this kind waits for its display copy,
    /// large enough for `render`.
    pub fn waits(&self, between: bool, render: [u32; 2]) -> bool {
        self.sets[between as usize].as_ref().is_some_and(|s| s.fresh && s.size[0] >= render[0] && s.size[1] >= render[1])
    }

    /// The picture at its display copy as linear light, and everything RR
    /// needs beside it; RR writes `into` or an image of ours. `None`:
    /// nothing waits.
    pub fn colour(&mut self, gpu: &mut dyn RtGpu, between: bool, picture: Image, render: [u32; 2], output: [u32; 2], into: Option<Image>) -> Option<RrUpInputs> {
        if !self.waits(between, render) {
            return None;
        }
        let pipes = self.pipes(gpu);
        let size = self.sets[between as usize].as_ref()?.size;
        if self.work.as_ref().is_some_and(|w| w.size != size) {
            let w = self.work.take().expect("just seen");
            gpu.destroy_image(w.colour);
            gpu.destroy_image(w.before);
        }
        let work = self.work.get_or_insert_with(|| Work { size, colour: target(gpu, "rr colour", size, RGBA16), before: target(gpu, "rr colour before", size, RGBA16) });
        let (colour, before) = (work.colour, work.before);
        if self.result.is_some_and(|r| r.1 != output || into.is_some()) {
            gpu.destroy_image(self.result.take().expect("just seen").0);
        }
        let result = match into {
            Some(i) => i,
            None => self.result.get_or_insert_with(|| (Self::storage(gpu, "rr result", output), output)).0,
        };
        let set = self.sets[between as usize].as_mut()?;
        set.fresh = false;
        let binds = [tex(1, picture), tex(7, set.before), tex(8, set.diffuse)];
        let to = [colour, before].map(|image| Attachment { image, clear: Some([0.0; 4]) });
        gpu.render(pipes.colour, &to, None, &[Draw { binds: &binds, vertices: None, indices: None, count: 3 }]);
        Some(RrUpInputs {
            render,
            output,
            color: colour,
            color_before: before,
            diffuse_albedo: set.diffuse,
            specular_albedo: set.specular,
            normal_roughness: set.normal,
            depth: set.depth,
            result,
            camera: set.camera,
        })
    }

    fn storage(gpu: &mut dyn RtGpu, label: &str, size: [u32; 2]) -> Image {
        gpu.create_image(&ImageDesc { label, width: size[0], height: size[1], layers: 1, format: RGBA16, usage: ImageUsage { sampled: true, storage: true, target: false } })
    }

    /// RR's place taken by a plain average over the pictures (`rr_up.wgsl`),
    /// told the same motion (`motion` times `mv_scale`: render pixels,
    /// previous minus current), jitter and resets.
    pub fn stand_in(&mut self, gpu: &mut dyn RtGpu, i: &RrUpInputs, motion: Image, mv_scale: [f32; 2], reset: bool) {
        let linear = self.pipes(gpu).linear;
        let pipe = *self.stand_in.get_or_insert_with(|| gpu.compute_pipeline("rr stand-in", &source(), "cs_stand_in"));
        if self.history.is_some_and(|h| h.1 != i.output) {
            gpu.destroy_image(self.history.take().expect("just seen").0);
        }
        let new = self.history.is_none();
        let history = self.history.get_or_insert_with(|| (Self::storage(gpu, "rr history", i.output), i.output)).0;
        let j = i.camera.map_or([0.0; 2], |c| c.jitter);
        let u = self.uniform(
            gpu,
            &GpuRrUp {
                misc: [0.0, 0.0, if reset || new { 1.0 } else { 0.0 }, 0.1],
                size: [i.render[0] as f32, i.render[1] as f32, i.output[0] as f32, i.output[1] as f32],
                move_by: [j[0], j[1], mv_scale[0], mv_scale[1]],
            },
        );
        let binds = [u, tex(1, i.color), Bind::new(0, 10, Res::Sampler(linear)), tex(11, motion), tex(12, history), Bind::new(0, 13, Res::StorageImage(i.result))];
        gpu.dispatch(pipe, &binds, [i.output[0].div_ceil(8), i.output[1].div_ceil(8), 1]);
        gpu.copy_image(i.result, history);
    }

    /// The result into `shown` (output size; `None`: the host shows it) and
    /// back into `picture`.
    pub fn finish(&mut self, gpu: &mut dyn RtGpu, i: &RrUpInputs, shown: Option<Image>, picture: Image) {
        let pipes = self.pipes(gpu);
        if let Some(shown) = shown {
            gpu.render(pipes.show, &[Attachment { image: shown, clear: None }], None, &[Draw { binds: &[tex(9, i.result)], vertices: None, indices: None, count: 3 }]);
        }
        let j = i.camera.map_or([0.0; 2], |c| c.jitter);
        let u = self.uniform(gpu, &GpuRrUp { misc: [0.0; 4], size: [i.render[0] as f32, i.render[1] as f32, i.output[0] as f32, i.output[1] as f32], move_by: [j[0], j[1], 0.0, 0.0] });
        let binds = [u, tex(9, i.result), Bind::new(0, 10, Res::Sampler(pipes.linear))];
        gpu.render(pipes.back, &[Attachment { image: picture, clear: None }], None, &[Draw { binds: &binds, vertices: None, indices: None, count: 3 }]);
    }

    pub fn destroy(&mut self, gpu: &mut dyn RtGpu) {
        for s in self.sets.iter_mut().filter_map(Option::take) {
            s.destroy(gpu);
        }
        if let Some(w) = self.work.take() {
            gpu.destroy_image(w.colour);
            gpu.destroy_image(w.before);
        }
        for i in [self.result.take(), self.history.take()].into_iter().flatten() {
            gpu.destroy_image(i.0);
        }
        for b in self.bufs.drain(..) {
            gpu.destroy_buffer(b);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_tone_curve_is_undone() {
        // `untonemap` and `pt_tonemap` of the shaders, one channel.
        let k = 0.8f32;
        let tone = |x: f32| if x > k { let t = (x - k) / (1.0 - k); k + (1.0 - k) * t / (1.0 + t) } else { x.max(0.0) };
        let un = |y: f32| { let s = ((y - k) / (1.0 - k)).clamp(0.0, 0.97); y.min(k) + (1.0 - k) * s / (1.0 - s) };
        for i in 0..=99 {
            let y = i as f32 / 100.0;
            assert!((tone(un(y)) - y).abs() < 6e-3, "{y}: {}", tone(un(y)));
        }
    }
}
