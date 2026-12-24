//! Buffers and images, with memory from gpu-allocator.

use crate::{Context, Error, Result, VkCtx};
use ash::vk;
use gpu_allocator::vulkan::{Allocation, AllocationCreateDesc};
pub use gpu_allocator::MemoryLocation;

/// Where data waits to be copied into a mesh or texture: main memory, as on
/// Direct3D 12. (`CpuToGpu` is video memory the processor writes to straight
/// away, meant for what the graphics card reads every frame.)
/// `SOR_VK_UPLOAD_VRAM=1`: there, as before.
pub fn upload_memory() -> MemoryLocation {
    static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *OLD.get_or_init(|| std::env::var("SOR_VK_UPLOAD_VRAM").is_ok_and(|v| v.trim() == "1")) {
        MemoryLocation::CpuToGpu
    } else {
        MemoryLocation::GpuToCpu
    }
}
use std::sync::Arc;

/// A buffer and its memory.
pub struct Buffer {
    ctx: Arc<Context>,
    pub raw: vk::Buffer,
    pub size: u64,
    alloc: Option<Allocation>,
}

impl Buffer {
    /// `GpuOnly` for vertex/index/storage data written by copies,
    /// `CpuToGpu` for per-frame uploads, `GpuToCpu` for read-back.
    pub fn new(ctx: &Arc<Context>, size: u64, usage: vk::BufferUsageFlags, location: MemoryLocation, name: &str) -> Result<Self> {
        let ci = vk::BufferCreateInfo::default()
            .size(size.max(4))
            .usage(if ctx.buffer_device_address { usage | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS } else { usage })
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: valid device and create info.
        let raw = unsafe { ctx.device.create_buffer(&ci, None) }.ctx("vkCreateBuffer")?;
        crate::track::created(raw, name);
        // SAFETY: `raw` was just made from this device.
        let requirements = unsafe { ctx.device.get_buffer_memory_requirements(raw) };
        let alloc = ctx
            .allocator
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .allocate(&AllocationCreateDesc {
                name,
                requirements,
                location,
                linear: true,
                allocation_scheme: crate::buffer_scheme(raw, requirements.size),
            })
            .map_err(|e| Error::Alloc(e.to_string()));
        let alloc = match alloc {
            Ok(a) => a,
            Err(e) => {
                // SAFETY: unused buffer from this device.
                unsafe { ctx.device.destroy_buffer(raw, None) };
                return Err(e);
            }
        };
        // SAFETY: memory from the allocator for this buffer's requirements.
        unsafe { ctx.device.bind_buffer_memory(raw, alloc.memory(), alloc.offset()) }.ctx("vkBindBufferMemory")?;
        Ok(Buffer {
            ctx: ctx.clone(),
            raw,
            size,
            alloc: Some(alloc),
        })
    }

    /// A host-visible buffer filled with `data`.
    pub fn with_data(ctx: &Arc<Context>, data: &[u8], usage: vk::BufferUsageFlags, name: &str) -> Result<Self> {
        let location = if usage == vk::BufferUsageFlags::TRANSFER_SRC { upload_memory() } else { MemoryLocation::CpuToGpu };
        let mut b = Self::new(ctx, data.len() as u64, usage, location, name)?;
        b.write(0, data);
        Ok(b)
    }

    /// The mapped bytes (host-visible buffers only).
    pub fn mapped(&mut self) -> Option<&mut [u8]> {
        let size = self.size as usize;
        self.alloc.as_mut()?.mapped_slice_mut().map(|s| &mut s[..size])
    }

    /// Writes into a host-visible buffer. Panics if it is not mapped.
    pub fn write(&mut self, offset: usize, data: &[u8]) {
        let m = self.mapped().expect("rhi-vk: write to a buffer that is not host-visible");
        m[offset..offset + data.len()].copy_from_slice(data);
    }

    /// Reads a host-visible buffer.
    pub fn read(&self) -> Option<&[u8]> {
        self.alloc.as_ref()?.mapped_slice().map(|s| &s[..self.size as usize])
    }

    /// GPU address, for bindless access.
    pub fn address(&self) -> vk::DeviceAddress {
        let i = vk::BufferDeviceAddressInfo::default().buffer(self.raw);
        // SAFETY: buffer made with SHADER_DEVICE_ADDRESS on a device with the feature on.
        unsafe { self.ctx.device.get_buffer_device_address(&i) }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: the owner keeps buffers alive until the GPU is done with them.
        crate::track::destroyed(self.raw);
        unsafe { self.ctx.device.destroy_buffer(self.raw, None) };
        if let Some(a) = self.alloc.take() {
            if let Some(al) = self.ctx.allocator.lock().unwrap().as_mut() {
                let _ = al.free(a);
            }
        }
    }
}

/// A 2D image with one mip and its full view.
pub struct Image {
    ctx: Arc<Context>,
    pub raw: vk::Image,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    pub mips: u32,
    alloc: Option<Allocation>,
}

/// Whether a format is a depth format.
pub fn is_depth(f: vk::Format) -> bool {
    matches!(
        f,
        vk::Format::D16_UNORM | vk::Format::D32_SFLOAT | vk::Format::D24_UNORM_S8_UINT | vk::Format::D32_SFLOAT_S8_UINT
    )
}

impl Image {
    pub fn new(ctx: &Arc<Context>, width: u32, height: u32, format: vk::Format, usage: vk::ImageUsageFlags, mips: u32, name: &str) -> Result<Self> {
        let mips = mips.max(1);
        let ci = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D { width, height, depth: 1 })
            .mip_levels(mips)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        // SAFETY: valid device and create info.
        let raw = unsafe { ctx.device.create_image(&ci, None) }.ctx("vkCreateImage")?;
        crate::track::name(raw, name);
        // SAFETY: `raw` was just made from this device.
        let requirements = unsafe { ctx.device.get_image_memory_requirements(raw) };
        let alloc = ctx
            .allocator
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .allocate(&AllocationCreateDesc {
                name,
                requirements,
                location: MemoryLocation::GpuOnly,
                linear: false,
                allocation_scheme: crate::image_scheme(raw, requirements.size),
            })
            .map_err(|e| Error::Alloc(e.to_string()));
        let alloc = match alloc {
            Ok(a) => a,
            Err(e) => {
                // SAFETY: unused image from this device.
                unsafe { ctx.device.destroy_image(raw, None) };
                return Err(e);
            }
        };
        // SAFETY: memory from the allocator for this image's requirements.
        unsafe { ctx.device.bind_image_memory(raw, alloc.memory(), alloc.offset()) }.ctx("vkBindImageMemory")?;
        let aspect = if is_depth(format) { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR };
        let vci = vk::ImageViewCreateInfo::default()
            .image(raw)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(format)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: aspect,
                base_mip_level: 0,
                level_count: mips,
                base_array_layer: 0,
                layer_count: 1,
            });
        // SAFETY: view of the image just made.
        let view = unsafe { ctx.device.create_image_view(&vci, None) }.ctx("vkCreateImageView")?;
        crate::track::name(view, name);
        Ok(Image {
            ctx: ctx.clone(),
            raw,
            view,
            format,
            extent: vk::Extent2D { width, height },
            mips,
            alloc: Some(alloc),
        })
    }

    pub fn aspect(&self) -> vk::ImageAspectFlags {
        if is_depth(self.format) {
            vk::ImageAspectFlags::DEPTH
        } else {
            vk::ImageAspectFlags::COLOR
        }
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        // SAFETY: the owner keeps images alive until the GPU is done with them.
        unsafe {
            self.ctx.device.destroy_image_view(self.view, None);
            self.ctx.device.destroy_image(self.raw, None);
        }
        if let Some(a) = self.alloc.take() {
            if let Some(al) = self.ctx.allocator.lock().unwrap().as_mut() {
                let _ = al.free(a);
            }
        }
    }
}

/// A sampler.
pub struct Sampler {
    ctx: Arc<Context>,
    pub raw: vk::Sampler,
}

impl Sampler {
    /// Linear (with mips and up to 16x anisotropy) or nearest.
    pub fn new(ctx: &Arc<Context>, linear: bool, repeat: bool) -> Result<Self> {
        let (f, m) = if linear {
            (vk::Filter::LINEAR, vk::SamplerMipmapMode::LINEAR)
        } else {
            (vk::Filter::NEAREST, vk::SamplerMipmapMode::NEAREST)
        };
        let a = if repeat { vk::SamplerAddressMode::REPEAT } else { vk::SamplerAddressMode::CLAMP_TO_EDGE };
        let ci = vk::SamplerCreateInfo::default()
            .mag_filter(f)
            .min_filter(f)
            .mipmap_mode(m)
            .address_mode_u(a)
            .address_mode_v(a)
            .address_mode_w(a)
            .anisotropy_enable(linear)
            .max_anisotropy(16.0)
            .max_lod(vk::LOD_CLAMP_NONE);
        // SAFETY: valid device and create info.
        let raw = unsafe { ctx.device.create_sampler(&ci, None) }.ctx("vkCreateSampler")?;
        Ok(Sampler { ctx: ctx.clone(), raw })
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        // SAFETY: owner keeps it alive while in use.
        unsafe { self.ctx.device.destroy_sampler(self.raw, None) };
    }
}
