//! Helpers with wgpu's `util` names: buffers and textures made with data.

use crate::*;

pub struct BufferInitDescriptor<'a> {
    pub label: Label<'a>,
    pub contents: &'a [u8],
    pub usage: BufferUsages,
}

pub use crate::TextureDataOrder;

/// `create_buffer_init` / `create_texture_with_data`.
pub trait DeviceExt {
    fn create_buffer_init(&self, desc: &BufferInitDescriptor) -> Buffer;
    fn create_texture_with_data(&self, queue: &Queue, desc: &TextureDescriptor, order: TextureDataOrder, data: &[u8]) -> Texture;
}

impl DeviceExt for Device {
    fn create_buffer_init(&self, desc: &BufferInitDescriptor) -> Buffer {
        let size = (desc.contents.len() as u64).div_ceil(COPY_BUFFER_ALIGNMENT) * COPY_BUFFER_ALIGNMENT;
        let buf = self.create_buffer(&BufferDescriptor { label: desc.label, size: size.max(4), usage: desc.usage | BufferUsages::COPY_DST, mapped_at_creation: false });
        let q = Queue { shared: self.shared.clone() };
        q.write_buffer(&buf, 0, desc.contents);
        buf
    }

    fn create_texture_with_data(&self, queue: &Queue, desc: &TextureDescriptor, order: TextureDataOrder, data: &[u8]) -> Texture {
        let tex = self.create_texture(desc);
        let bpp = desc.format.block_copy_size(None).unwrap_or(4) as usize;
        let layers = desc.size.depth_or_array_layers.max(1);
        let mips = desc.mip_level_count.max(1);
        let mut at = 0usize;
        let put = |layer: u32, mip: u32, at: &mut usize| {
            let e = desc.size.mip_level_size(mip, desc.dimension);
            let n = e.width as usize * e.height as usize * bpp;
            if *at + n > data.len() {
                return;
            }
            queue.write_texture(
                TexelCopyTextureInfo { texture: &tex, mip_level: mip, origin: Origin3d { x: 0, y: 0, z: layer }, aspect: TextureAspect::All },
                &data[*at..*at + n],
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(e.width * bpp as u32), rows_per_image: Some(e.height) },
                Extent3d { width: e.width, height: e.height, depth_or_array_layers: 1 },
            );
            *at += n;
        };
        match order {
            TextureDataOrder::LayerMajor => {
                for l in 0..layers {
                    for m in 0..mips {
                        put(l, m, &mut at);
                    }
                }
            }
            TextureDataOrder::MipMajor => {
                for m in 0..mips {
                    for l in 0..layers {
                        put(l, m, &mut at);
                    }
                }
            }
        }
        tex
    }
}
