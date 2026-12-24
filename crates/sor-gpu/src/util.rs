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

/// One upload chunk made ahead on a thread of its own. Making 16 MB of
/// upload memory and touching it for the first time took the thread that
/// ran out of it 4-8 ms, in the middle of a fight. `SOR_UPLOAD_SPARE=0`:
/// made when needed, the way before.
pub(crate) struct Spare<B> {
    made: std::sync::Arc<std::sync::Mutex<Option<B>>>,
    asked: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl<B> Default for Spare<B> {
    fn default() -> Self {
        Spare { made: Default::default(), asked: Default::default() }
    }
}

impl<B: Send + 'static> Spare<B> {
    /// Has `make` run on a thread, unless a chunk is waiting or being made.
    pub(crate) fn want(&self, make: impl FnOnce() -> Option<B> + Send + 'static) {
        use std::sync::atomic::Ordering;
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*ON.get_or_init(|| std::env::var("SOR_UPLOAD_SPARE").as_deref() != Ok("0")) {
            return;
        }
        // Stays set until the chunk is taken.
        if self.asked.swap(true, Ordering::AcqRel) {
            return;
        }
        let (made, asked) = (self.made.clone(), self.asked.clone());
        let run = move || match make() {
            Some(b) => *made.lock().unwrap_or_else(|e| e.into_inner()) = Some(b),
            None => asked.store(false, Ordering::Release),
        };
        if std::thread::Builder::new().name("upload spare".into()).spawn(run).is_err() {
            self.asked.store(false, Ordering::Release);
        }
    }

    /// The chunk made ahead, if it is ready.
    pub(crate) fn take(&self) -> Option<B> {
        let b = self.made.lock().unwrap_or_else(|e| e.into_inner()).take()?;
        self.asked.store(false, std::sync::atomic::Ordering::Release);
        Some(b)
    }
}

/// An upload chunk to go on with after `cur`: one only the ring holds, so
/// the GPU has read its uploads. `cur` itself is passed over, not taken as
/// the answer: on DX12 a finished `cur` in front of the other free chunks
/// once hid them, so the ring grew by a chunk every other turn, for good.
pub(crate) fn free_chunk<B>(chunks: &[std::sync::Arc<B>], cur: Option<usize>) -> Option<usize> {
    (0..chunks.len()).find(|&i| Some(i) != cur && std::sync::Arc::strong_count(&chunks[i]) == 1)
}

/// `SOR_DX12_STATS=1`: names a new upload chunk's cost where it was needed.
pub(crate) fn note_chunk(ahead: bool, t0: std::time::Instant) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var("SOR_DX12_STATS").as_deref() == Ok("1")) {
        let how = if ahead { "ready ahead" } else { "made on the spot" };
        eprintln!("upload chunk: {how}, {:.2} ms", t0.elapsed().as_secs_f64() * 1e3);
    }
}

/// Offsets of one byte in each page of `size` bytes: writing them gets a
/// new chunk's memory in place before anyone waits for it.
pub(crate) fn pages(size: u64) -> impl Iterator<Item = u64> {
    (0..size).step_by(4096)
}

#[cfg(test)]
mod spare_tests {
    use super::Spare;

    #[test]
    fn one_at_a_time_and_again_after_it_is_taken() {
        let s: Spare<u32> = Spare::default();
        assert_eq!(s.take(), None);
        for n in [1, 2] {
            s.want(move || Some(n));
            // Already asked for: this one is not made.
            s.want(|| Some(99));
            let got = loop {
                if let Some(b) = s.take() {
                    break b;
                }
                std::thread::yield_now();
            };
            assert_eq!(got, n);
            assert_eq!(s.take(), None);
        }
    }

    #[test]
    fn a_failed_one_can_be_asked_for_again() {
        let s: Spare<u32> = Spare::default();
        s.want(|| None);
        while s.asked.load(std::sync::atomic::Ordering::Acquire) {
            std::thread::yield_now();
        }
        s.want(|| Some(5));
        let got = loop {
            if let Some(b) = s.take() {
                break b;
            }
            std::thread::yield_now();
        };
        assert_eq!(got, 5);
    }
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
