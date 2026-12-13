//! Native Vulkan render targets and textures: the `sor-render` objects a
//! frame needs, without wgpu.
//!
//! The GS path treats frame buffers as memory addresses and draws into them
//! by `FBP`/`FBW`. [`Targets`] keeps one `Rgba16Float` image per frame
//! buffer and one `D32Float` image per depth buffer, plus the decoded GS
//! textures keyed by their content hash. It owns uploads and the format
//! conversion the old wgpu path did through `wgpu::Texture`.
//!
//! This module is the first half of the native frame: `sor-native-rhi`'s
//! `GsBatchVk` consumes the views made here. It compiles with the wgpu path
//! still present; the app does not use it yet.

use std::collections::HashMap;
use std::sync::Arc;

use rhi_vk::ash::vk;
use rhi_vk::cmd::{self, Use};
use rhi_vk::resource::{Buffer, Image};
use sor_gs::regs::psm;

/// The colour format the GS passes write (`Rgba16Float` in wgpu).
pub const COLOR_FORMAT: vk::Format = vk::Format::R16G16B16A16_SFLOAT;
/// The depth format the GS passes use (`Depth32Float` in wgpu).
pub const DEPTH_FORMAT: vk::Format = vk::Format::D32_SFLOAT;
/// The format decoded GS textures are uploaded as.
pub const TEXTURE_FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;

/// How `sor-render` names a frame buffer: base page and width in 64-pixel
/// units, the same key the wgpu renderer uses.
pub fn tkey(fbp: u32, fbw: u32) -> u32 {
    fbp | (fbw.max(1) << 16)
}

/// A colour target.
pub struct Target {
    pub image: Image,
    /// GS pixels.
    pub width: u32,
    pub height: u32,
    /// The last draw wrote a 16-bit format (see `convert_draw`).
    pub wrote16: bool,
}

/// A depth buffer.
pub struct Depth {
    pub image: Image,
    /// `ZBUF.PSM`.
    pub psm: u8,
    pub width: u32,
    pub height: u32,
}

/// A decoded GS texture, ready to sample.
pub struct Texture {
    pub image: Image,
    pub width: u32,
    pub height: u32,
}

/// Frame buffers, depth buffers and textures for one renderer.
pub struct Targets {
    ctx: Arc<rhi_vk::Context>,
    /// How many rendered pixels per GS pixel.
    pub scale: [f32; 2],
    targets: HashMap<u32, Target>,
    depths: HashMap<u32, Depth>,
    textures: HashMap<u64, Texture>,
}

impl Targets {
    pub fn new(ctx: Arc<rhi_vk::Context>, scale: [f32; 2]) -> Self {
        Targets {
            ctx,
            scale: [scale[0].clamp(1.0, 16.0), scale[1].clamp(1.0, 16.0)],
            targets: HashMap::new(),
            depths: HashMap::new(),
            textures: HashMap::new(),
        }
    }

    pub fn ctx(&self) -> &Arc<rhi_vk::Context> {
        &self.ctx
    }

    /// Rendered size of a GS rectangle.
    pub fn px(&self, w: u32, h: u32) -> (u32, u32) {
        let max = self.ctx.info.max_texture_2d;
        (
            ((w as f32 * self.scale[0]).round() as u32).clamp(1, max),
            ((h as f32 * self.scale[1]).round() as u32).clamp(1, max),
        )
    }

    /// A frame buffer's target, made (or grown) as the game needs it. The
    /// height must cover `lines` GS lines; like the wgpu renderer it keeps
    /// at least 512 lines and powers of two, so a depth buffer and its
    /// colour buffer stay the same size as the game grows them.
    pub fn ensure_target(&mut self, fbp: u32, fbw: u32, psm: u8, lines: u32) -> u32 {
        let fbw = fbw.max(1);
        let key = tkey(fbp, fbw);
        let width = fbw * 64;
        let height = lines.clamp(1, 2048).next_power_of_two().max(512).min(2048);
        if let Some(t) = self.targets.get(&key) {
            if t.height >= height {
                return key;
            }
        }
        let (pw, ph) = self.px(width, height);
        let image = Image::new(
            &self.ctx,
            pw,
            ph,
            COLOR_FORMAT,
            vk::ImageUsageFlags::COLOR_ATTACHMENT
                | vk::ImageUsageFlags::SAMPLED
                | vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST,
            1,
            "gs target",
        )
        .expect("native vk: colour target");
        let wrote16 = matches!(psm, psm::CT16 | psm::CT16S);
        self.targets.insert(key, Target { image, width, height, wrote16 });
        key
    }

    pub fn target(&self, key: u32) -> &Target {
        &self.targets[&key]
    }

    pub fn target_mut(&mut self, key: u32) -> &mut Target {
        self.targets.get_mut(&key).expect("native vk: target")
    }

    /// A depth buffer for `zbp`, at the colour target's size.
    pub fn ensure_depth(&mut self, zbp: u32, zpsm: u8, width: u32, height: u32) -> u32 {
        let key = zbp | (width << 16) | ((height.next_power_of_two().trailing_zeros() & 7) << 29);
        let ok = self.depths.get(&key).is_some_and(|d| d.width == width && d.height == height);
        if !ok {
            let (pw, ph) = self.px(width, height);
            let image = Image::new(
                &self.ctx,
                pw,
                ph,
                DEPTH_FORMAT,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT | vk::ImageUsageFlags::SAMPLED,
                1,
                "gs depth",
            )
            .expect("native vk: depth target");
            self.depths.insert(key, Depth { image, psm: zpsm, width, height });
        } else if let Some(d) = self.depths.get_mut(&key) {
            d.psm = zpsm;
        }
        key
    }

    pub fn depth(&self, key: u32) -> &Depth {
        &self.depths[&key]
    }

    /// A decoded GS texture (RGBA8), uploaded once by content hash.
    pub fn texture(&mut self, id: u64, width: u32, height: u32, texels: &[u32]) -> bool {
        if self.textures.contains_key(&id) {
            return false;
        }
        let mut bytes = Vec::with_capacity(texels.len() * 4);
        for t in texels {
            bytes.extend_from_slice(&t.to_le_bytes());
        }
        let image = Image::new(
            &self.ctx,
            width.max(1),
            height.max(1),
            TEXTURE_FORMAT,
            vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST,
            1,
            "gs texture",
        )
        .expect("native vk: texture");
        let src = Buffer::with_data(&self.ctx, &bytes, vk::BufferUsageFlags::TRANSFER_SRC, "gs texture upload")
            .expect("native vk: texture staging");
        let ctx = self.ctx.clone();
        ctx.submit_now(|cb| {
            cmd::transition(&ctx, cb, &image, Use::UNDEFINED, Use::COPY_DST);
            cmd::copy_buffer_to_image(&ctx, cb, &src, &image);
            cmd::transition(&ctx, cb, &image, Use::COPY_DST, Use::SAMPLED);
        })
        .expect("native vk: texture upload");
        self.textures.insert(id, Texture { image, width: width.max(1), height: height.max(1) });
        true
    }

    pub fn sampled(&self, id: u64) -> Option<&Texture> {
        self.textures.get(&id)
    }

    /// Drops every target and texture; they are rebuilt from the game.
    pub fn clear(&mut self) {
        self.targets.clear();
        self.depths.clear();
        self.textures.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_keep_fbp_and_width() {
        assert_eq!(tkey(0x1234, 10), 0x1234 | (10 << 16));
        assert_eq!(tkey(0x1234, 0), 0x1234 | (1 << 16));
    }
}
