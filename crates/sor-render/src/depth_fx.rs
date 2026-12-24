//! Modern depth of field, focus blur and mist (F1 > Display), in place of
//! the PS2 passes for them (`SCREFC` 3, 4, 19), which blur the picture by a
//! texel or two of a 512x224 image and slide a flat noise over the screen.
//!
//! - **Depth of field** and **focus blur** (`dof.wgsl`): one lens blur. A
//!   half-size gather over each texel's circle of confusion, so its cost is
//!   the same with either or both.
//! - **Mist** (`mist.wgsl`): banks in the world, marched at quarter size.
//!
//! How far, how strong and what colour come from the area
//! (`sor_native::areafx`): the game's designers set them place by place. An
//! area without a depth of field gets a slight blur far away; focus blur and
//! mist are drawn only where the game has them.
//!
//! Drawn by [`crate::photo`]'s `atmos_run`, after the fog and before motion
//! blur, on the frame buffer. Off: nothing runs. With anti-aliasing the lens
//! blur waits ([`Late`]) and goes over the resolved picture instead
//! (`taa_resolve`): blurred before it, the background would go into the
//! upscaler's history, where trails of what moves in front of it show.
//!
//! Environment overrides: `SOR_DOF=off|low|high`, `SOR_FOCUS_BLUR=0|1`,
//! `SOR_MIST=0|1`, `SOR_DOF_LATE=0` (lens blur always before anti-aliasing), `SOR_DEPTH_FX_LOG=1`, and for looking at a value
//! `SOR_DEPTH_FX_TUNE=k=v,..` (radius, near, mist). For timing them in one
//! run: `SOR_DEPTH_FX_FORCE=1`, `SOR_DEPTH_FX_AB=SECONDS` (below).

use sor_native::areafx::{AreaFx, Dof, Focus, Mist};
use sor_native_rhi::fs::FsShader;

use crate::photo::{image, m4, pass, view, Hook, Layouts, FORMAT};

/// Depth of field levels, in ini order.
pub const DOF_LEVELS: [&str; 3] = ["off", "low", "high"];

/// Largest blur radius per level, as a share of the picture's height.
const RADIUS: [f32; 3] = [0.0, 0.0045, 0.009];
/// Gather taps per level (more for a wider disc).
const TAPS: [f32; 3] = [16.0, 16.0, 28.0];
/// Where the game set no depth of field: the far distance only.
const PLAIN: Dof = Dof { start: 3000.0, end: 18_000.0, strength: 0.6 };
/// High also blurs what is right in front of the camera: from, full at.
/// Short, and never for focus blur: the game's focus blurs everything
/// nearer than a fixed distance, which takes in the player when a wall
/// pushes the camera close.
const NEAR: [f32; 2] = [120.0, 30.0];
/// Real frames an effect takes to come or go when the area switches it.
const EASE: f32 = 1.0 / 30.0;
/// How far mist is marched, in world units.
const MIST_FAR: f32 = 9000.0;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DofU {
    world_from_pixel: m4::Mat4,
    eye: [f32; 4],
    forward: [f32; 4],
    size: [f32; 4],
    dof: [f32; 4],
    near: [f32; 4],
    focus_far: [f32; 4],
    map: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MistU {
    world_from_pixel: m4::Mat4,
    eye: [f32; 4],
    size: [f32; 4],
    thin: [f32; 4],
    thick: [f32; 4],
}

/// One effect's value in use: the last one the area gave, fading in and
/// out as the area turns it on and off.
#[derive(Default)]
struct Eased<T> {
    value: Option<T>,
    amount: f32,
}

impl<T: Copy> Eased<T> {
    /// A new real frame, with what the area has now. `cut`: at once.
    fn step(&mut self, want: Option<T>, cut: bool) {
        // From nothing there is no picture to ease from.
        let cut = cut || (self.value.is_none() && want.is_some());
        if want.is_some() {
            self.value = want;
        }
        let to = if want.is_some() { 1.0 } else { 0.0 };
        self.amount = if cut { to } else { self.amount + (to - self.amount).clamp(-EASE, EASE) };
        if self.amount <= 0.0 {
            self.value = None;
        }
    }

    fn now(&self) -> Option<(T, f32)> {
        self.value.map(|v| (v, self.amount))
    }
}

/// The settings and what is kept between frames.
#[derive(Default)]
pub(crate) struct DepthFx {
    /// 0 off, 1 low, 2 high ([`DOF_LEVELS`]).
    pub(crate) dof: u8,
    pub(crate) focus: bool,
    pub(crate) mist: bool,
    /// What the area has, from the newest frame drawn.
    pub(crate) area: AreaFx,
    at_dof: Eased<Dof>,
    at_focus: Eased<Focus>,
    at_mist: Eased<Mist>,
    /// The ground's height along up, as the camera sees it, eased so
    /// looking up and down does not lift the mist.
    ground: Option<f32>,
    dof_tex: Option<[gpu::Texture; 2]>,
    /// Lens blurs waiting for anti-aliasing: a tick's, and an in-between
    /// frame's (drawn before the tick's display copy).
    late: [Option<Late>; 2],
    /// The last one was not taken: nothing resolves these pictures now, so
    /// the blur is drawn at once until something does.
    missed: [bool; 2],
    late_out: Option<gpu::Texture>,
    mist_tex: Option<gpu::Texture>,
    layouts: Layouts,
}

/// A lens blur to draw over the anti-aliased picture.
struct Late {
    uni: DofU,
    /// The depth the picture was drawn with, the picture as it was then
    /// (flames, smoke and sparks come later, with no depth), and its
    /// jitter in texels.
    depth: gpu::Texture,
    before: gpu::Texture,
    jitter: [f32; 2],
    waiting: bool,
}

/// `SOR_DOF_LATE=0`: the lens blur before anti-aliasing, to compare.
fn late_on() -> bool {
    sor_fast::env::var("SOR_DOF_LATE").map_or(true, |v| v.trim() != "0")
}

/// One frame's picture, for either effect.
pub(crate) struct Job<'a> {
    pub(crate) target: (&'a gpu::Texture, &'a gpu::TextureView),
    /// The 3D area at its top, in texels.
    pub(crate) area: (u32, u32),
    /// A scratch copy of the area, and its depth.
    pub(crate) colour: &'a gpu::Texture,
    pub(crate) depth: &'a gpu::TextureView,
    pub(crate) wfp: m4::Mat4,
    pub(crate) eye: [f32; 3],
    pub(crate) forward: [f32; 3],
    pub(crate) up: f32,
    /// Seconds of game time.
    pub(crate) time: f32,
}

/// `SOR_DEPTH_FX_FORCE=1`: focus blur and mist everywhere (the villa's,
/// area 032), to time them or look at them where the game has none.
const FORCED: (Focus, Mist) = (
    Focus { dist: 770.0, far: [1748.0, 9941.0], strength: 0.3125 },
    Mist { thin: [0.22, 0.186, 0.11], thick: [0.986, 1.0, 0.731], cover: 0.14 },
);

/// `SOR_DEPTH_FX_AB=SECONDS`: the effects go off and on by the clock (on in
/// odd stretches of Unix time / SECONDS), to compare frame times in one run.
fn ab_on() -> bool {
    let Some(s) = sor_fast::env::var("SOR_DEPTH_FX_AB").ok().and_then(|v| v.trim().parse::<u64>().ok()).filter(|&s| s > 0) else { return true };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    (now / s) % 2 == 1
}

fn tune(name: &'static str) -> Option<f32> {
    let v = sor_fast::env::var("SOR_DEPTH_FX_TUNE").ok()?;
    v.split(',').find_map(|kv| {
        let (k, x) = kv.split_once('=')?;
        (k.trim() == name).then(|| x.trim().parse().ok()).flatten()
    })
}

fn switch(name: &'static str, set: bool) -> bool {
    sor_fast::env::var(name).map_or(set, |v| v.trim() != "0")
}

impl DepthFx {
    fn dof(&self) -> usize {
        let set = self.dof.min(2) as usize;
        sor_fast::env::var("SOR_DOF").ok().and_then(|v| DOF_LEVELS.iter().position(|&n| n == v.trim())).unwrap_or(set)
    }

    fn focus(&self) -> bool {
        switch("SOR_FOCUS_BLUR", self.focus)
    }

    fn mist(&self) -> bool {
        switch("SOR_MIST", self.mist)
    }

    /// Any of them switched on.
    pub(crate) fn on(&self) -> bool {
        self.dof() > 0 || self.focus() || self.mist()
    }

    /// Takes in the area's values; true when something is to be drawn.
    /// `real`: a game tick's frame, not one in between.
    pub(crate) fn begin(&mut self, real: bool, cut: bool) -> bool {
        if real {
            let mut a = self.area;
            if sor_fast::env::var_os("SOR_DEPTH_FX_FORCE").is_some() {
                a.focus = a.focus.or(Some(FORCED.0));
                a.mist = a.mist.or(Some(FORCED.1));
            }
            if !ab_on() {
                a = AreaFx::default();
            }
            let dof = (self.dof() > 0 && ab_on()).then(|| a.dof.unwrap_or(PLAIN));
            self.at_dof.step(dof, cut);
            self.at_focus.step(a.focus.filter(|_| self.focus()), cut);
            self.at_mist.step(a.mist.filter(|_| self.mist()), cut);
            if sor_fast::env::var_os("SOR_DEPTH_FX_LOG").is_some() {
                eprintln!("depth fx: area {a:?}, amounts {} {} {}", self.at_dof.amount, self.at_focus.amount, self.at_mist.amount);
            }
        }
        let any = self.at_dof.value.is_some() || self.at_focus.value.is_some() || self.at_mist.value.is_some();
        if let (false, Some(l)) = (any, &mut self.late[usize::from(!real)]) {
            l.waiting = false;
        }
        any
    }

    /// Mist over `job.target`, before the lens blur. True when drawn.
    pub(crate) fn draw_mist(&mut self, device: &gpu::Device, enc: &mut gpu::CommandEncoder, hook: Hook, job: &Job) -> bool {
        let below = job.eye[1] * job.up - 250.0;
        let ground = self.ground.map_or(below, |g| if (g - below).abs() > 3000.0 { below } else { g + (below - g) * 0.01 });
        self.ground = Some(ground);
        let Some((m, amount)) = self.at_mist.now() else { return false };
        let (w, h) = job.area;
        let (mw, mh) = (w.div_ceil(4), h.div_ceil(4));
        if self.mist_tex.as_ref().is_none_or(|t| (t.width(), t.height()) != (mw, mh)) {
            self.mist_tex = Some(image(device, "mist", mw, mh, FORMAT));
        }
        let lin = |c: [f32; 3], a: f32| [c[0].powf(2.2), c[1].powf(2.2), c[2].powf(2.2), a];
        // The PS2's flat share of the whole picture becomes what a view
        // about 4000 units deep holds, a little less: farther views hold
        // more.
        let density = m.cover.min(0.35) / 4000.0 * tune("mist").unwrap_or(0.7) * amount;
        let uni = MistU {
            world_from_pixel: job.wfp,
            eye: [job.eye[0], job.eye[1], job.eye[2], job.up],
            size: [w as f32, h as f32, job.time, ground],
            thin: lin(paler(m.thin), density),
            thick: lin(paler(m.thick), MIST_FAR),
        };
        copy(enc, job);
        let ub = bytemuck::bytes_of(&uni);
        let mv = view(self.mist_tex.as_ref().expect("made above"));
        let l = &mut self.layouts;
        pass(device, l, enc, &mut *hook, FsShader::Mist, "fs_march", (&mv, [mw, mh], None), ub, &[(3, job.depth)], false)
            && pass(device, l, enc, hook, FsShader::Mist, "fs_mist", whole(job), ub, &[(1, &view(job.colour)), (3, job.depth), (4, &mv)], false)
    }

    /// The lens blur's values for a frame; `None` when there is none.
    fn lens(&self, job: &Job) -> Option<DofU> {
        let (dof, focus) = (self.at_dof.now(), self.at_focus.now());
        if dof.is_none() && focus.is_none() {
            return None;
        }
        let (w, h) = job.area;
        // Focus blur alone is as wide as Low; switched off, the level the
        // depth of field had is gone, so it fades out as Low too.
        let level = self.dof().max(1);
        let radius = tune("radius").unwrap_or(RADIUS[level]) * h as f32;
        let (d, da) = dof.unwrap_or((PLAIN, 0.0));
        let (f, fa) = focus.unwrap_or_default();
        let near = tune("near").unwrap_or(0.8) * if self.dof() == 2 { da } else { 0.0 };
        Some(DofU {
            world_from_pixel: job.wfp,
            eye: [job.eye[0], job.eye[1], job.eye[2], 0.0],
            forward: [job.forward[0], job.forward[1], job.forward[2], 0.0],
            size: [w as f32, h as f32, radius, TAPS[level]],
            dof: [d.start, d.end, blur_share(d.strength) * da, 0.0],
            near: [NEAR[0], NEAR[1], near, blur_share(f.strength) * fa],
            focus_far: [f.dist + f.far[0], f.dist + f.far[1], 0.0, 0.0],
            map: [0.0, 0.0, 1.0, 1.0],
        })
    }

    /// The lens blur (depth of field, focus blur). True when drawn.
    pub(crate) fn draw_blur(&mut self, device: &gpu::Device, enc: &mut gpu::CommandEncoder, hook: Hook, job: &Job) -> bool {
        let Some(uni) = self.lens(job) else { return false };
        copy(enc, job);
        self.blur(device, enc, hook, &uni, &view(job.colour), job.depth, None, whole(job))
    }

    /// The blur's passes: `src` with its depth, onto `dst`. `drawn`: the
    /// picture before and after what has no depth, which stays sharp.
    #[allow(clippy::too_many_arguments)]
    fn blur(&mut self, device: &gpu::Device, enc: &mut gpu::CommandEncoder, hook: Hook, uni: &DofU, src: &gpu::TextureView, depth: &gpu::TextureView, drawn: Option<[&gpu::TextureView; 2]>, dst: Dst) -> bool {
        let (hw, hh) = ((uni.size[0] as u32).div_ceil(2), (uni.size[1] as u32).div_ceil(2));
        if self.dof_tex.as_ref().is_none_or(|t| (t[0].width(), t[0].height()) != (hw, hh)) {
            self.dof_tex = Some([image(device, "dof half", hw, hh, FORMAT), image(device, "dof blurred", hw, hh, FORMAT)]);
        }
        let ub = bytemuck::bytes_of(uni);
        let [half, blurred] = self.dof_tex.as_ref().expect("made above").each_ref().map(view);
        let l = &mut self.layouts;
        let (mut pre, mut apply) = (vec![(1, src), (3, depth)], vec![(1, src), (3, depth), (4, &blurred), (5, &half)]);
        let mut names = ["fs_pre", "fs_apply"];
        if let Some([before, after]) = drawn {
            pre.extend([(6, before), (7, after)]);
            apply.extend([(6, before), (7, after)]);
            names = ["fs_pre_late", "fs_apply_late"];
        }
        pass(device, l, enc, &mut *hook, FsShader::Dof, names[0], (&half, [hw, hh], None), ub, &pre, false)
            && pass(device, l, enc, &mut *hook, FsShader::Dof, "fs_gather", (&blurred, [hw, hh], None), ub, &[(1, &half)], true)
            && pass(device, l, enc, hook, FsShader::Dof, names[1], dst, ub, &apply, false)
    }

    /// Leaves the frame's lens blur for [`crate::Renderer::lens_late`].
    /// `Now`: nobody took the last one (nothing resolves these pictures), or
    /// `SOR_DOF_LATE=0`. `Later`: [`Self::keep`] must follow.
    pub(crate) fn wait(&mut self, device: &gpu::Device, real: bool, job: &Job, jitter: [f32; 2]) -> Wait {
        let i = usize::from(!real);
        self.missed[i] |= self.late[i].as_mut().is_some_and(|l| std::mem::take(&mut l.waiting));
        let Some(uni) = self.lens(job) else { return Wait::Nothing };
        if self.missed[i] || !late_on() {
            return Wait::Now;
        }
        let l = &mut self.late[i];
        let (w, h) = job.area;
        let old = l.take().map(|l| (l.depth, l.before)).filter(|(t, _)| (t.width(), t.height()) == (w, h));
        let (depth, before) = old.unwrap_or_else(|| (image(device, "dof depth", w, h, crate::photo::DEPTH_COPY), image(device, "dof before", w, h, FORMAT)));
        *l = Some(Late { uni, depth, before, jitter, waiting: true });
        Wait::Later
    }

    /// Swaps the frame's depth copy into the blur that waits for it, and
    /// keeps the picture `now`, before anything without depth is drawn.
    pub(crate) fn keep(&mut self, enc: &mut gpu::CommandEncoder, real: bool, depth: &mut gpu::Texture, now: &gpu::Texture) {
        if let Some(l) = &mut self.late[usize::from(!real)] {
            enc.copy_texture_to_texture(now.as_image_copy(), l.before.as_image_copy(), l.before.size());
            std::mem::swap(&mut l.depth, depth);
        }
    }
}

/// What [`DepthFx::wait`] did with a frame's lens blur.
#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Wait {
    Nothing,
    Later,
    Now,
}

type Dst<'a> = (&'a gpu::TextureView, [u32; 2], Option<[f32; 4]>);

/// How wide the blur gets for how much of the sharp picture the game's own
/// replaced: its faint ones stay faint, none is lost.
fn blur_share(strength: f32) -> f32 {
    if strength > 0.0 { (0.4 + 0.6 * strength).min(1.0) } else { 0.0 }
}

/// The game's mist colours are strong because its mist is faint and flat;
/// hanging in the distance they would tint the whole view.
fn paler(c: [f32; 3]) -> [f32; 3] {
    let grey = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
    c.map(|v| (v + grey) * 0.5)
}

fn whole<'a>(job: &Job<'a>) -> Dst<'a> {
    let t = job.target;
    (t.1, [t.0.width(), t.0.height()], Some([0.0, 0.0, job.area.0 as f32, job.area.1 as f32]))
}

fn copy(enc: &mut gpu::CommandEncoder, job: &Job) {
    let ext = gpu::Extent3d { width: job.area.0, height: job.area.1, depth_or_array_layers: 1 };
    enc.copy_texture_to_texture(job.target.0.as_image_copy(), job.colour.as_image_copy(), ext);
}

impl crate::Renderer {
    /// A lens blur waits for this frame's resolved picture ([`Self::lens_late`]).
    pub(crate) fn lens_waits(&self) -> bool {
        let i = usize::from(self.replay.alpha.is_some());
        self.atmos.depth_fx.late[i].as_ref().is_some_and(|l| l.waiting)
    }

    /// The waiting lens blur over `v`, buffer `src` anti-aliased to size
    /// `out`; `base`, `render`: the part of the drawn picture it shows.
    /// Returns the blurred picture, or `v` when there is no blur.
    pub(crate) fn lens_late(&mut self, enc: &mut gpu::CommandEncoder, src: u32, v: gpu::TextureView, base: [u32; 2], render: [u32; 2], out: [u32; 2]) -> gpu::TextureView {
        let after = view(&self.targets[&src].tex);
        let fx = &mut self.atmos.depth_fx;
        let i = usize::from(self.replay.alpha.is_some());
        fx.missed[i] = false;
        let Some(l) = fx.late[i].as_mut().filter(|l| l.waiting) else { return v };
        l.waiting = false;
        let (mut uni, jitter, depth, before) = (l.uni, l.jitter, view(&l.depth), view(&l.before));
        let k = [render[0] as f32 / out[0].max(1) as f32, render[1] as f32 / out[1].max(1) as f32];
        // The radius is a share of the shown height.
        uni.size = [out[0] as f32, out[1] as f32, uni.size[2] / k[1], uni.size[3]];
        // The drawn picture is moved by the jitter, the resolved one is not.
        uni.map = [base[0] as f32 + jitter[0], base[1] as f32 + jitter[1], k[0], k[1]];
        if fx.late_out.as_ref().is_none_or(|t| (t.width(), t.height()) != (out[0], out[1])) {
            fx.late_out = Some(image(&self.device, "lens blur", out[0], out[1], FORMAT));
        }
        let dst = view(fx.late_out.as_ref().expect("made above"));
        let device = self.device.clone();
        let Some(mut hook) = crate::native_gs::fs_hook(&mut self.scene, &self.device, &self.queue) else { return v };
        let ok = self.atmos.depth_fx.blur(&device, enc, &mut hook, &uni, &v, &depth, Some([&before, &after]), (&dst, out, None));
        drop(hook);
        crate::gpu_prof::mark(&mut self.gprof, enc, "depth fx: lens blur");
        // A tick's blur is the first thing in its frame.
        self.gmark_wait(enc);
        if ok { dst } else { v }
    }

    /// Depth of field: 0 off, 1 low, 2 high. Focus blur and mist, drawn in
    /// the places the game has them.
    pub fn set_depth_fx(&mut self, dof: u8, focus: bool, mist: bool) {
        let d = &mut self.atmos.depth_fx;
        (d.dof, d.focus, d.mist) = (dof.min(2), focus, mist);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eases_in_and_out() {
        let mut e = Eased::default();
        // The first value shows at once; later changes are eased.
        e.step(Some(1u8), false);
        assert_eq!(e.now(), Some((1, 1.0)));
        e.step(None, false);
        let a = e.now().unwrap().1;
        assert!(a > 0.9 && a < 1.0);
        e.step(Some(2), false);
        assert_eq!(e.now().unwrap().0, 2);
        for _ in 0..40 {
            e.step(None, false);
        }
        assert_eq!(e.now(), None);
        // A camera cut does not wait.
        e.step(Some(3), true);
        e.step(None, true);
        assert_eq!(e.now(), None);
    }

    #[test]
    fn off_is_off() {
        let mut d = DepthFx::default();
        d.area.mist = Some(Mist::default());
        d.area.focus = Some(Focus::default());
        d.area.dof = Some(PLAIN);
        assert!(!d.on() && !d.begin(true, false));
        d.mist = true;
        assert!(d.on() && d.begin(true, false));
    }
}
