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
        let q = Queue { be: self.be.clone() };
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

/// An upload chunk to go on with after `cur`: one only the ring holds, so
/// the GPU has read its uploads. `cur` itself is passed over, not taken as
/// the answer: on DX12 a finished `cur` in front of the other free chunks
/// once hid them, so the ring grew by a chunk every other turn, for good.
pub(crate) fn free_chunk<B>(chunks: &[std::sync::Arc<B>], cur: Option<usize>) -> Option<usize> {
    (0..chunks.len()).find(|&i| Some(i) != cur && std::sync::Arc::strong_count(&chunks[i]) == 1)
}

#[cfg(test)]
mod tests {
    use super::free_chunk;
    use std::collections::VecDeque;
    use std::sync::Arc;

    /// Turns the ring as `reserve` does, with the uploads of the last
    /// `busy` turns not read yet. Returns how many chunks it needed.
    fn turns(busy: usize) -> usize {
        let (mut chunks, mut cur, mut held) = (Vec::new(), None, VecDeque::new());
        for _ in 0..1000 {
            let i = free_chunk(&chunks, cur).unwrap_or_else(|| {
                chunks.push(Arc::new(()));
                chunks.len() - 1
            });
            assert_ne!(cur, Some(i));
            cur = Some(i);
            held.push_back(chunks[i].clone());
            while held.len() > busy {
                held.pop_front();
            }
        }
        chunks.len()
    }

    #[test]
    fn upload_ring_stays_small() {
        assert_eq!(turns(0), 2);
        assert_eq!(turns(1), 2);
        assert_eq!(turns(5), 6);
    }
}
