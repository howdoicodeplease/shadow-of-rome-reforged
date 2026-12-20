//! Buffers and images, with memory from gpu-allocator (placed resources),
//! and samplers (one slot of the global sampler heap each).

use crate::{Context, DxCtx, Error, Result};
use gpu_allocator::d3d12::{ResourceCategory, ResourceCreateDesc, ResourceStateOrBarrierLayout, ResourceType};
pub use gpu_allocator::MemoryLocation;
use std::sync::Arc;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

/// How a buffer is used (only `STORAGE` changes how it is made: it needs
/// unordered access).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BufferUsage(pub u32);

impl BufferUsage {
    pub const VERTEX: Self = Self(1);
    pub const INDEX: Self = Self(2);
    pub const UNIFORM: Self = Self(4);
    pub const STORAGE: Self = Self(8);
    pub const COPY_SRC: Self = Self(16);
    pub const COPY_DST: Self = Self(32);
    pub fn contains(self, o: Self) -> bool {
        self.0 & o.0 == o.0
    }
}

impl std::ops::BitOr for BufferUsage {
    type Output = Self;
    fn bitor(self, o: Self) -> Self {
        Self(self.0 | o.0)
    }
}

/// A buffer and its memory. Host-visible buffers stay mapped.
pub struct Buffer {
    ctx: Arc<Context>,
    pub raw: ID3D12Resource,
    /// Size asked for (the resource is rounded up to 256 bytes, so it can
    /// back a constant buffer view).
    pub size: u64,
    pub location: MemoryLocation,
    resource: Option<gpu_allocator::d3d12::Resource>,
    ptr: *mut u8,
}

// SAFETY: the mapped pointer is only reached through &self / &mut self, and
// D3D12 resources are free-threaded.
unsafe impl Send for Buffer {}
unsafe impl Sync for Buffer {}

pub(crate) fn buffer_desc(size: u64, flags: D3D12_RESOURCE_FLAGS) -> D3D12_RESOURCE_DESC {
    D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Alignment: 0,
        Width: size,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: DXGI_FORMAT_UNKNOWN,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: flags,
    }
}

impl Buffer {
    /// `GpuOnly` for vertex/index/storage data written by copies,
    /// `CpuToGpu` for per-frame uploads, `GpuToCpu` for read-back.
    pub fn new(ctx: &Arc<Context>, size: u64, usage: BufferUsage, location: MemoryLocation, name: &str) -> Result<Self> {
        let alloc_size = size.max(4).div_ceil(256) * 256;
        let flags = if usage.contains(BufferUsage::STORAGE) && location == MemoryLocation::GpuOnly {
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS
        } else {
            D3D12_RESOURCE_FLAG_NONE
        };
        let state = match location {
            MemoryLocation::CpuToGpu => D3D12_RESOURCE_STATE_GENERIC_READ,
            MemoryLocation::GpuToCpu => D3D12_RESOURCE_STATE_COPY_DEST,
            _ => D3D12_RESOURCE_STATE_COMMON,
        };
        let desc = buffer_desc(alloc_size, flags);
        let committed = ctx.wants_committed(&desc, location);
        let props = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let kind = if committed { ResourceType::Committed { heap_properties: &props, heap_flags: D3D12_HEAP_FLAG_NONE } } else { ResourceType::Placed };
        let res = ctx
            .allocator
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .create_resource(&ResourceCreateDesc {
                name,
                memory_location: location,
                resource_category: ResourceCategory::Buffer,
                resource_desc: &desc,
                castable_formats: &[],
                clear_value: None,
                initial_state_or_layout: ResourceStateOrBarrierLayout::ResourceState(state),
                resource_type: &kind,
            })
            .map_err(|e| Error::Alloc(e.to_string()))?;
        let raw = res.resource().clone();
        if committed {
            ctx.raise_priority(&raw);
        }
        let mut ptr = std::ptr::null_mut();
        if location != MemoryLocation::GpuOnly {
            let mut p = std::ptr::null_mut();
            // SAFETY: upload/readback resources can stay mapped for life.
            unsafe { raw.Map(0, None, Some(&mut p)) }.ctx("Map")?;
            ptr = p as *mut u8;
        }
        Ok(Buffer { ctx: ctx.clone(), raw, size, location, resource: Some(res), ptr })
    }

    /// A host-visible buffer filled with `data`.
    pub fn with_data(ctx: &Arc<Context>, data: &[u8], usage: BufferUsage, name: &str) -> Result<Self> {
        let mut b = Self::new(ctx, data.len() as u64, usage, MemoryLocation::CpuToGpu, name)?;
        b.write(0, data);
        Ok(b)
    }

    /// The mapped bytes (host-visible buffers only).
    pub fn mapped(&mut self) -> Option<&mut [u8]> {
        if self.ptr.is_null() {
            return None;
        }
        // SAFETY: mapped for `size` bytes (the resource is at least that big).
        Some(unsafe { std::slice::from_raw_parts_mut(self.ptr, self.size as usize) })
    }

    /// Writes into a host-visible buffer. Panics if it is not mapped.
    pub fn write(&mut self, offset: usize, data: &[u8]) {
        let m = self.mapped().expect("rhi-dx12: write to a buffer that is not host-visible");
        m[offset..offset + data.len()].copy_from_slice(data);
    }

    /// Reads a host-visible buffer.
    pub fn read(&self) -> Option<&[u8]> {
        if self.ptr.is_null() {
            return None;
        }
        // SAFETY: as in `mapped`.
        Some(unsafe { std::slice::from_raw_parts(self.ptr, self.size as usize) })
    }

    /// GPU virtual address (root views, vertex/index buffer views, DXR).
    pub fn address(&self) -> u64 {
        // SAFETY: plain query on a live buffer.
        unsafe { self.raw.GetGPUVirtualAddress() }
    }

    /// A vertex buffer view of the whole buffer.
    pub fn vertex_view(&self, stride: u32) -> D3D12_VERTEX_BUFFER_VIEW {
        D3D12_VERTEX_BUFFER_VIEW { BufferLocation: self.address(), SizeInBytes: self.size as u32, StrideInBytes: stride }
    }

    /// An index buffer view of the whole buffer (`u32` or `u16` indices).
    pub fn index_view(&self, u32_indices: bool) -> D3D12_INDEX_BUFFER_VIEW {
        D3D12_INDEX_BUFFER_VIEW {
            BufferLocation: self.address(),
            SizeInBytes: self.size as u32,
            Format: if u32_indices { DXGI_FORMAT_R32_UINT } else { DXGI_FORMAT_R16_UINT },
        }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        if let Some(r) = self.resource.take() {
            if let Some(al) = self.ctx.allocator.lock().unwrap().as_mut() {
                let _ = al.free_resource(r);
            }
        }
    }
}

/// How an image is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ImageUsage(pub u32);

impl ImageUsage {
    pub const SAMPLED: Self = Self(1);
    pub const STORAGE: Self = Self(2);
    pub const COLOR_TARGET: Self = Self(4);
    pub const DEPTH_TARGET: Self = Self(8);
    pub const COPY_SRC: Self = Self(16);
    pub const COPY_DST: Self = Self(32);
    pub fn contains(self, o: Self) -> bool {
        self.0 & o.0 == o.0
    }
}

impl std::ops::BitOr for ImageUsage {
    type Output = Self;
    fn bitor(self, o: Self) -> Self {
        Self(self.0 | o.0)
    }
}

/// Width and height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Extent {
    pub width: u32,
    pub height: u32,
}

/// Whether a format is a depth format.
pub fn is_depth(f: DXGI_FORMAT) -> bool {
    matches!(f, DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_D32_FLOAT | DXGI_FORMAT_D24_UNORM_S8_UINT | DXGI_FORMAT_D32_FLOAT_S8X24_UINT)
}

/// (resource format, shader view format) of a depth format, so depth can
/// be sampled.
fn depth_formats(f: DXGI_FORMAT) -> (DXGI_FORMAT, DXGI_FORMAT) {
    match f {
        DXGI_FORMAT_D16_UNORM => (DXGI_FORMAT_R16_TYPELESS, DXGI_FORMAT_R16_UNORM),
        DXGI_FORMAT_D32_FLOAT => (DXGI_FORMAT_R32_TYPELESS, DXGI_FORMAT_R32_FLOAT),
        DXGI_FORMAT_D24_UNORM_S8_UINT => (DXGI_FORMAT_R24G8_TYPELESS, DXGI_FORMAT_R24_UNORM_X8_TYPELESS),
        DXGI_FORMAT_D32_FLOAT_S8X24_UINT => (DXGI_FORMAT_R32G8X24_TYPELESS, DXGI_FORMAT_R32_FLOAT_X8X24_TYPELESS),
        f => (f, f),
    }
}

/// Bytes per texel of the formats the renderer copies to and from buffers.
pub fn texel_size(f: DXGI_FORMAT) -> u32 {
    match f {
        DXGI_FORMAT_R8_UNORM | DXGI_FORMAT_R8_UINT => 1,
        DXGI_FORMAT_R16_FLOAT | DXGI_FORMAT_R16_UNORM | DXGI_FORMAT_D16_UNORM | DXGI_FORMAT_R8G8_UNORM => 2,
        DXGI_FORMAT_R16G16B16A16_FLOAT | DXGI_FORMAT_R32G32_FLOAT => 8,
        DXGI_FORMAT_R32G32B32A32_FLOAT => 16,
        _ => 4,
    }
}

/// A 2D image with its views (render target or depth, shader read, shader
/// write), as its usage allows.
pub struct Image {
    ctx: Arc<Context>,
    pub raw: ID3D12Resource,
    pub format: DXGI_FORMAT,
    pub extent: Extent,
    pub mips: u32,
    pub usage: ImageUsage,
    resource: Option<gpu_allocator::d3d12::Resource>,
    rtv: Option<u32>,
    dsv: Option<u32>,
    pub(crate) srv: Option<u32>,
    pub(crate) uav: Option<u32>,
}

// SAFETY: D3D12 resources are free-threaded; descriptor slots are plain ints.
unsafe impl Send for Image {}
unsafe impl Sync for Image {}

impl Image {
    pub fn new(ctx: &Arc<Context>, width: u32, height: u32, format: DXGI_FORMAT, usage: ImageUsage, mips: u32, name: &str) -> Result<Self> {
        let mips = mips.max(1);
        let depth = is_depth(format);
        let mut flags = D3D12_RESOURCE_FLAG_NONE;
        if usage.contains(ImageUsage::COLOR_TARGET) {
            flags |= D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
        }
        if usage.contains(ImageUsage::DEPTH_TARGET) {
            flags |= D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL;
            if !usage.contains(ImageUsage::SAMPLED) {
                flags |= D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE;
            }
        }
        if usage.contains(ImageUsage::STORAGE) {
            flags |= D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        }
        let res_format = if depth && usage.contains(ImageUsage::SAMPLED) { depth_formats(format).0 } else { format };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 0,
            Width: width as u64,
            Height: height,
            DepthOrArraySize: 1,
            MipLevels: mips as u16,
            Format: res_format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: flags,
        };
        let category = if usage.contains(ImageUsage::COLOR_TARGET) || usage.contains(ImageUsage::DEPTH_TARGET) {
            ResourceCategory::RtvDsvTexture
        } else {
            ResourceCategory::OtherTexture
        };
        let committed = ctx.wants_committed(&desc, MemoryLocation::GpuOnly);
        let props = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let kind = if committed { ResourceType::Committed { heap_properties: &props, heap_flags: D3D12_HEAP_FLAG_NONE } } else { ResourceType::Placed };
        let res = ctx
            .allocator
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .create_resource(&ResourceCreateDesc {
                name,
                memory_location: MemoryLocation::GpuOnly,
                resource_category: category,
                resource_desc: &desc,
                castable_formats: &[],
                clear_value: None,
                initial_state_or_layout: ResourceStateOrBarrierLayout::ResourceState(D3D12_RESOURCE_STATE_COMMON),
                resource_type: &kind,
            })
            .map_err(|e| Error::Alloc(e.to_string()))?;
        let raw = res.resource().clone();
        if committed {
            ctx.raise_priority(&raw);
        }
        let mut img = Self::from_raw(ctx, raw, format, width, height, mips, usage)?;
        img.resource = Some(res);
        Ok(img)
    }

    /// Wraps a texture made elsewhere (wgpu's, an SDK's) and makes the
    /// views its usage asks for. The caller keeps the texture alive.
    pub fn from_raw(ctx: &Arc<Context>, raw: ID3D12Resource, format: DXGI_FORMAT, width: u32, height: u32, mips: u32, usage: ImageUsage) -> Result<Self> {
        let h = &ctx.heaps;
        let depth = is_depth(format);
        let mut img = Image {
            ctx: ctx.clone(),
            raw,
            format,
            extent: Extent { width, height },
            mips,
            usage,
            resource: None,
            rtv: None,
            dsv: None,
            srv: None,
            uav: None,
        };
        // SAFETY (all view calls below): live resource, descriptors in our
        // heaps, descriptions that match the resource.
        if usage.contains(ImageUsage::COLOR_TARGET) {
            let s = h.rtv.alloc()?;
            let d = D3D12_RENDER_TARGET_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_RENDER_TARGET_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_RTV { MipSlice: 0, PlaneSlice: 0 } },
            };
            unsafe { ctx.device.CreateRenderTargetView(&img.raw, Some(&d), h.rtv.cpu(s)) };
            img.rtv = Some(s);
        }
        if usage.contains(ImageUsage::DEPTH_TARGET) {
            let s = h.dsv.alloc()?;
            let d = D3D12_DEPTH_STENCIL_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_DSV_DIMENSION_TEXTURE2D,
                Flags: D3D12_DSV_FLAG_NONE,
                Anonymous: D3D12_DEPTH_STENCIL_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_DSV { MipSlice: 0 } },
            };
            unsafe { ctx.device.CreateDepthStencilView(&img.raw, Some(&d), h.dsv.cpu(s)) };
            img.dsv = Some(s);
        }
        if usage.contains(ImageUsage::SAMPLED) {
            let s = h.staging.alloc()?;
            let d = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: if depth { depth_formats(format).1 } else { format },
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: mips, PlaneSlice: 0, ResourceMinLODClamp: 0.0 },
                },
            };
            unsafe { ctx.device.CreateShaderResourceView(&img.raw, Some(&d), h.staging.cpu(s)) };
            img.srv = Some(s);
        }
        if usage.contains(ImageUsage::STORAGE) {
            let s = h.staging.alloc()?;
            let d = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV { MipSlice: 0, PlaneSlice: 0 } },
            };
            unsafe { ctx.device.CreateUnorderedAccessView(&img.raw, None, Some(&d), h.staging.cpu(s)) };
            img.uav = Some(s);
        }
        Ok(img)
    }

    /// The render target view (images made with `COLOR_TARGET`).
    pub fn rtv(&self) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        self.ctx.heaps.rtv.cpu(self.rtv.expect("rhi-dx12: image is not a colour target"))
    }

    /// The depth view (images made with `DEPTH_TARGET`).
    pub fn dsv(&self) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        self.ctx.heaps.dsv.cpu(self.dsv.expect("rhi-dx12: image is not a depth target"))
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        let h = &self.ctx.heaps;
        if let Some(s) = self.rtv {
            h.rtv.free(s);
        }
        if let Some(s) = self.dsv {
            h.dsv.free(s);
        }
        for s in [self.srv, self.uav].into_iter().flatten() {
            h.staging.free(s);
        }
        if let Some(r) = self.resource.take() {
            if let Some(al) = self.ctx.allocator.lock().unwrap().as_mut() {
                let _ = al.free_resource(r);
            }
        }
    }
}

/// A sampler: one slot in the global sampler heap.
pub struct Sampler {
    ctx: Arc<Context>,
    /// Index in the sampler heap (what descriptor sets record).
    pub index: u32,
}

impl Sampler {
    /// Linear (with mips and up to 16x anisotropy) or nearest.
    pub fn new(ctx: &Arc<Context>, linear: bool, repeat: bool) -> Result<Self> {
        Self::with_compare(ctx, linear, repeat, None)
    }

    /// A comparison sampler (shadow maps) when `compare` is set.
    pub fn with_compare(ctx: &Arc<Context>, linear: bool, repeat: bool, compare: Option<D3D12_COMPARISON_FUNC>) -> Result<Self> {
        let filter = match (linear, compare.is_some()) {
            (true, false) => D3D12_FILTER_ANISOTROPIC,
            (false, false) => D3D12_FILTER_MIN_MAG_MIP_POINT,
            (true, true) => D3D12_FILTER_COMPARISON_MIN_MAG_LINEAR_MIP_POINT,
            (false, true) => D3D12_FILTER_COMPARISON_MIN_MAG_MIP_POINT,
        };
        let a = if repeat { D3D12_TEXTURE_ADDRESS_MODE_WRAP } else { D3D12_TEXTURE_ADDRESS_MODE_CLAMP };
        let desc = D3D12_SAMPLER_DESC {
            Filter: filter,
            AddressU: a,
            AddressV: a,
            AddressW: a,
            MipLODBias: 0.0,
            MaxAnisotropy: if linear { 16 } else { 1 },
            ComparisonFunc: compare.unwrap_or(D3D12_COMPARISON_FUNC_NEVER),
            BorderColor: [0.0; 4],
            MinLOD: 0.0,
            MaxLOD: f32::MAX,
        };
        Self::from_desc(ctx, &desc)
    }

    /// A sampler with any settings (level clamps, anisotropy, filters).
    pub fn from_desc(ctx: &Arc<Context>, desc: &D3D12_SAMPLER_DESC) -> Result<Self> {
        let index = ctx.heaps.samplers.alloc()?;
        // SAFETY: slot in our sampler heap, valid description.
        unsafe { ctx.device.CreateSampler(desc, ctx.heaps.samplers.cpu(index)) };
        Ok(Sampler { ctx: ctx.clone(), index })
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        self.ctx.heaps.samplers.free(self.index);
    }
}
