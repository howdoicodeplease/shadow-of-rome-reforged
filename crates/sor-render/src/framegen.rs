//! What DLSS frame generation (NVIDIA Streamline DLSS-G, `sor-framegen`)
//! needs from each real frame, gathered while the frame is drawn:
//!
//! - **Motion vectors and depth**: the anti-aliasing targets of the frame
//!   buffer that is shown (`taa`), noted at the display copy's resolve with
//!   the copied rectangle. So frame generation needs anti-aliasing on
//!   (the app turns TAA on with it).
//! - **The picture without the HUD**: present drawn a second time into a
//!   picture-sized texture with the HUD hidden (the flag VR uses).
//! - **The HUD with its alpha**: the UI layers drawn into a picture-sized
//!   texture, premultiplied (VR's HUD panel pass).
//! - **The camera**: the game's screen matrix Ws (world to GS pixels, row
//!   vectors) and its offset; "clip" here is Ws followed by the GS pixel
//!   rectangle shown mapped to [-1, 1]. View space is taken as world space,
//!   so view-to-clip is that whole matrix.
//!
//! Everything is handed over in [`FgFrame`] through a shared slot, tagged
//! with the picture it belongs to; the app tags it to Streamline just
//! before it presents that picture. Images are in `GENERAL` layout
//! (`sor-gpu` keeps them there between commands).

use std::any::Any;
use std::sync::{Arc, Mutex};

use sor_native::interp::{inverse, mul};
use sor_native::items::{Camera, Mat4};

use crate::Renderer;

/// One tagged image: raw Vulkan handles and what Streamline must know.
#[derive(Clone)]
pub struct FgImage {
    pub image: u64,
    pub view: u64,
    pub format: i32,
    pub usage: u32,
    pub size: (u32, u32),
    /// The part holding the picture: x, y, w, h (texels).
    pub rect: [u32; 4],
    _keep: Arc<dyn Any + Send + Sync>,
}

impl FgImage {
    fn new(view: &gpu::TextureView, rect: [u32; 4]) -> FgImage {
        let t = view.texture();
        FgImage {
            image: rhi_vk::ash::vk::Handle::as_raw(t.raw_vk()),
            view: rhi_vk::ash::vk::Handle::as_raw(view.raw_vk()),
            format: t.raw_vk_format().as_raw(),
            usage: t.raw_vk_usage().as_raw(),
            size: (t.width(), t.height()),
            rect,
            _keep: view.keep_alive(),
        }
    }
}

/// One real frame's inputs for frame generation.
#[derive(Clone)]
pub struct FgFrame {
    /// The Vulkan image of the picture `Renderer::present` returned.
    pub picture: u64,
    /// `None` while there is no 3D (menus, movies, loading): frame
    /// generation then holds back.
    pub depth: Option<FgImage>,
    pub motion: Option<FgImage>,
    pub hudless: Option<FgImage>,
    pub ui: Option<FgImage>,
    /// Where the picture sits in the presented image (x, y, w, h).
    pub picture_rect: [u32; 4],
    /// Motion vector units (GS pixels) to screen fractions.
    pub mv_scale: [f32; 2],
    pub jitter: [f32; 2],
    /// Row-vector matrices (see the module docs).
    pub view_to_clip: Mat4,
    pub clip_to_view: Mat4,
    pub clip_to_prev_clip: Mat4,
    pub prev_clip_to_clip: Mat4,
    pub aspect: f32,
    /// History means nothing (camera cut, first frame).
    pub reset: bool,
}

/// Where the app picks up the newest [`FgFrame`].
pub type FgSlot = Arc<Mutex<Option<FgFrame>>>;

const IDENTITY: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// Motion noted at the display copy's resolve.
struct Note {
    motion: gpu::TextureView,
    depth: gpu::TextureView,
    /// Texels of the motion/depth targets that hold the shown picture.
    rect: [u32; 4],
    /// The same rectangle in GS pixels.
    gs: [f32; 4],
    camera: Option<Camera>,
    jitter: [f32; 2],
    reset: bool,
    frame: u64,
}

#[derive(Default)]
pub(crate) struct FrameGen {
    pub on: bool,
    pub slot: FgSlot,
    /// The newest 3D camera drawn (`photo_note`).
    pub camera: Option<Camera>,
    note: Option<Note>,
    hudless: Option<gpu::Texture>,
    ui: Option<gpu::Texture>,
    pub(crate) pipes: Option<crate::vr::Pipes>,
    prev_clip: Option<Mat4>,
}

/// GS pixel rectangle (x, y, w, h) to [-1, 1], y down, as a row-vector
/// matrix applied after Ws.
fn to_clip(gs: [f32; 4]) -> Mat4 {
    let (x, y, w, h) = (gs[0], gs[1], gs[2].max(1.0), gs[3].max(1.0));
    [
        [2.0 / w, 0.0, 0.0, 0.0],
        [0.0, -2.0 / h, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [-2.0 * x / w - 1.0, 2.0 * y / h + 1.0, 0.0, 1.0],
    ]
}

/// The camera's world-to-clip matrix for the shown rectangle.
fn clip_matrix(c: &Camera, gs: [f32; 4]) -> Mat4 {
    mul(&crate::photo::screen_matrix(c), &to_clip(gs))
}

impl Renderer {
    /// Frame generation on or off: while on, each real frame leaves an
    /// [`FgFrame`] in [`Renderer::frame_gen_slot`].
    pub fn set_frame_gen(&mut self, on: bool) {
        self.fg.on = on;
        if !on {
            self.fg.note = None;
            self.fg.prev_clip = None;
            self.fg.hudless = None;
            self.fg.ui = None;
            *self.fg.slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }

    pub fn frame_gen(&self) -> bool {
        self.fg.on
    }

    /// The slot the newest [`FgFrame`] is left in.
    pub fn frame_gen_slot(&self) -> FgSlot {
        self.fg.slot.clone()
    }

    /// Called by the TAA/DLSS resolve of a real frame's display copy:
    /// `mkey` names its motion target, `rect` the copied texels, `k` texels
    /// per GS pixel.
    pub(crate) fn fg_note_motion(&mut self, mkey: (u32, bool), rect: [u32; 4], k: [f32; 2]) {
        if !self.fg.on || mkey.1 {
            return;
        }
        let Some(m) = self.taa.motion_target(mkey) else {
            return;
        };
        let Some(depth) = self.depths.get(&m.1).map(|d| d.view.clone()) else {
            return;
        };
        let kx = k[0].max(1e-6);
        let ky = k[1].max(1e-6);
        self.fg.note = Some(Note {
            motion: m.0,
            depth,
            rect,
            gs: [
                rect[0] as f32 / kx,
                rect[1] as f32 / ky,
                rect[2] as f32 / kx,
                rect[3] as f32 / ky,
            ],
            camera: self.fg.camera,
            jitter: self.taa.jitter(),
            reset: self.taa.reset,
            frame: self.frame,
        });
    }

    /// Before present draws: the picture-sized targets for this real
    /// frame's HUD-less picture and HUD layer (`None` when frame
    /// generation is off or this is an in-between frame). `vp` is the
    /// picture's rectangle in the output.
    pub(crate) fn fg_targets(
        &mut self,
        vp: [f32; 4],
        format: gpu::TextureFormat,
    ) -> Option<(gpu::Texture, gpu::Texture)> {
        if !self.fg.on || self.replay_alpha().is_some() {
            return None;
        }
        let size = (vp[2].max(1.0) as u32, vp[3].max(1.0) as u32);
        let make = |device: &gpu::Device, label: &'static str, format: gpu::TextureFormat| {
            device.create_texture(&gpu::TextureDescriptor {
                label: Some(label),
                size: gpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format,
                usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let fits = |t: &Option<gpu::Texture>, f: gpu::TextureFormat| {
            t.as_ref()
                .is_some_and(|t| (t.width(), t.height()) == size && t.format() == f)
        };
        if !fits(&self.fg.hudless, format) {
            self.fg.hudless = Some(make(&self.device, "frame gen hudless", format));
        }
        // RGBA8: the UI tag's alpha needs real precision (not 10:10:10:2).
        let ui_format = gpu::TextureFormat::Rgba8Unorm;
        if !fits(&self.fg.ui, ui_format) {
            self.fg.ui = Some(make(&self.device, "frame gen ui", ui_format));
        }
        if self.fg.pipes.is_none() {
            self.fg.pipes = Some(crate::vr::Pipes::new(&self.device));
        }
        Some((self.fg.hudless.clone()?, self.fg.ui.clone()?))
    }

    /// After present drew `out` and the two targets: leaves this frame's
    /// [`FgFrame`] in the slot.
    pub(crate) fn fg_finish(
        &mut self,
        out: &gpu::Texture,
        vp: [f32; 4],
        hudless: &gpu::Texture,
        ui: &gpu::Texture,
    ) {
        let size = (hudless.width(), hudless.height());
        let pr = [vp[0].max(0.0) as u32, vp[1].max(0.0) as u32, size.0, size.1];
        // A note older than a frame: no 3D now (menus, movies).
        let note = self.fg.note.take().filter(|n| n.frame + 1 >= self.frame);
        let full = [0, 0, size.0, size.1];
        let mut f = FgFrame {
            picture: rhi_vk::ash::vk::Handle::as_raw(out.raw_vk()),
            depth: None,
            motion: None,
            hudless: Some(FgImage::new(
                &hudless.create_view(&Default::default()),
                full,
            )),
            ui: Some(FgImage::new(&ui.create_view(&Default::default()), full)),
            picture_rect: pr,
            mv_scale: [1.0, 1.0],
            jitter: [0.0, 0.0],
            view_to_clip: IDENTITY,
            clip_to_view: IDENTITY,
            clip_to_prev_clip: IDENTITY,
            prev_clip_to_clip: IDENTITY,
            aspect: size.0 as f32 / size.1.max(1) as f32,
            reset: true,
        };
        if let Some(n) = note {
            f.depth = Some(FgImage::new(&n.depth, n.rect));
            f.motion = Some(FgImage::new(&n.motion, n.rect));
            f.mv_scale = [1.0 / n.gs[2].max(1.0), 1.0 / n.gs[3].max(1.0)];
            f.jitter = n.jitter;
            f.reset = n.reset;
            if let Some(c) = n.camera {
                let clip = clip_matrix(&c, n.gs);
                let inv = inverse(&clip).unwrap_or(IDENTITY);
                let prev = if n.reset { None } else { self.fg.prev_clip };
                let prev = prev.unwrap_or(clip);
                f.view_to_clip = clip;
                f.clip_to_view = inv;
                f.clip_to_prev_clip = mul(&inv, &prev);
                f.prev_clip_to_clip = mul(&inverse(&prev).unwrap_or(IDENTITY), &clip);
                self.fg.prev_clip = Some(clip);
            }
        } else {
            self.fg.prev_clip = None;
        }
        *self.fg.slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(p: [f32; 4], m: &Mat4) -> [f32; 4] {
        std::array::from_fn(|c| (0..4).map(|r| p[r] * m[r][c]).sum())
    }

    #[test]
    fn gs_rect_maps_to_clip() {
        let m = to_clip([100.0, 50.0, 640.0, 448.0]);
        let tl = apply([100.0, 50.0, 0.0, 1.0], &m);
        let br = apply([740.0, 498.0, 0.0, 1.0], &m);
        assert!((tl[0] + 1.0).abs() < 1e-5 && (tl[1] - 1.0).abs() < 1e-5);
        assert!((br[0] - 1.0).abs() < 1e-5 && (br[1] + 1.0).abs() < 1e-5);
        // Homogeneous: the same point with w = 2 lands in the same place.
        let h = apply([200.0, 100.0, 0.0, 2.0], &m);
        assert!((h[0] / h[3] + 1.0).abs() < 1e-5);
    }
}
