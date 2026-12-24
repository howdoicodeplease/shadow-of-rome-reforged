//! Ray tracing helpers: acceleration structures (VK_KHR_acceleration_structure)
//! for inline ray queries (VK_KHR_ray_query), and layered images.
//!
//! Low level on purpose: [`Rt`] sizes, makes and builds acceleration
//! structures; the caller owns scheduling (which command buffer, barriers,
//! when scratch and instance memory may be reused). The device must have
//! been opened with ray query on ([`crate::DeviceInfo::ray_query`]), which
//! also turns buffer device addresses on.

use crate::resource::{Buffer, MemoryLocation};
use crate::{Context, Error, Result, VkCtx};
use ash::vk;
use gpu_allocator::vulkan::{Allocation, AllocationCreateDesc, AllocationScheme};
use std::sync::Arc;

/// Usage of buffers that acceleration structures are built from (vertices,
/// indices, instances).
pub const BUILD_INPUT: vk::BufferUsageFlags = vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR;

/// The device address of a buffer made with `SHADER_DEVICE_ADDRESS` (every
/// [`Buffer`] is, on a device with buffer device addresses).
pub fn buffer_address(ctx: &Context, buffer: vk::Buffer) -> vk::DeviceAddress {
    let i = vk::BufferDeviceAddressInfo::default().buffer(buffer);
    // SAFETY: the buffer is live and was made with SHADER_DEVICE_ADDRESS on a
    // device with the feature on (checked by `Rt::new`).
    unsafe { ctx.device.get_buffer_device_address(&i) }
}

/// Rounds `v` up to a multiple of `align` (a power of two, or 0/1).
pub fn align_up(v: u64, align: u64) -> u64 {
    if align <= 1 {
        v
    } else {
        v.div_ceil(align) * align
    }
}

/// The acceleration structure functions and limits of a device.
pub struct Rt {
    ctx: Arc<Context>,
    pub loader: ash::khr::acceleration_structure::Device,
    /// `minAccelerationStructureScratchOffsetAlignment`.
    pub scratch_align: u64,
    /// `maxInstanceCount`.
    pub max_instances: u64,
    /// `maxPrimitiveCount`.
    pub max_primitives: u64,
}

/// One triangle geometry of a BLAS, by device address.
#[derive(Clone, Copy, Debug)]
pub struct Triangles {
    /// Address of the first vertex (three f32 at the start of each vertex).
    pub vertex_address: vk::DeviceAddress,
    pub vertex_stride: u64,
    /// Highest vertex index the indices use.
    pub max_vertex: u32,
    /// Address of the first u32 index (relative to the first vertex).
    pub index_address: vk::DeviceAddress,
    pub triangles: u32,
    pub opaque: bool,
}

impl Triangles {
    pub fn geometry(&self) -> vk::AccelerationStructureGeometryKHR<'static> {
        let tri = vk::AccelerationStructureGeometryTrianglesDataKHR::default()
            .vertex_format(vk::Format::R32G32B32_SFLOAT)
            .vertex_data(vk::DeviceOrHostAddressConstKHR { device_address: self.vertex_address })
            .vertex_stride(self.vertex_stride)
            .max_vertex(self.max_vertex)
            .index_type(vk::IndexType::UINT32)
            .index_data(vk::DeviceOrHostAddressConstKHR { device_address: self.index_address });
        vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
            .geometry(vk::AccelerationStructureGeometryDataKHR { triangles: tri })
            .flags(if self.opaque { vk::GeometryFlagsKHR::OPAQUE } else { vk::GeometryFlagsKHR::empty() })
    }
}

/// The instance geometry of a TLAS: `VkAccelerationStructureInstanceKHR`s at
/// `address` (16-byte aligned).
pub fn instances_geometry(address: vk::DeviceAddress) -> vk::AccelerationStructureGeometryKHR<'static> {
    let inst = vk::AccelerationStructureGeometryInstancesDataKHR::default()
        .array_of_pointers(false)
        .data(vk::DeviceOrHostAddressConstKHR { device_address: address });
    vk::AccelerationStructureGeometryKHR::default()
        .geometry_type(vk::GeometryTypeKHR::INSTANCES)
        .geometry(vk::AccelerationStructureGeometryDataKHR { instances: inst })
}

/// Bytes of one `VkAccelerationStructureInstanceKHR`.
pub const INSTANCE_SIZE: u64 = std::mem::size_of::<vk::AccelerationStructureInstanceKHR>() as u64;

/// One TLAS instance: `transform` is object to world, row-major 3x4.
pub fn instance(transform: [f32; 12], custom_index: u32, mask: u8, flags: vk::GeometryInstanceFlagsKHR, blas_address: vk::DeviceAddress) -> vk::AccelerationStructureInstanceKHR {
    vk::AccelerationStructureInstanceKHR {
        transform: vk::TransformMatrixKHR { matrix: transform },
        instance_custom_index_and_mask: vk::Packed24_8::new(custom_index, mask),
        instance_shader_binding_table_record_offset_and_flags: vk::Packed24_8::new(0, flags.as_raw() as u8),
        acceleration_structure_reference: vk::AccelerationStructureReferenceKHR { device_handle: blas_address },
    }
}

/// The bytes of instances, as the TLAS build reads them.
pub fn instance_bytes(instances: &[vk::AccelerationStructureInstanceKHR]) -> &[u8] {
    // SAFETY: `VkAccelerationStructureInstanceKHR` is repr(C), 64 bytes with
    // no padding (48 + 4 + 4 + 8), and every bit pattern of it is plain data;
    // the slice covers exactly the instances' memory.
    unsafe { std::slice::from_raw_parts(instances.as_ptr().cast::<u8>(), std::mem::size_of_val(instances)) }
}

/// An acceleration structure and the buffer it lives in.
pub struct AccelStruct {
    loader: ash::khr::acceleration_structure::Device,
    pub raw: vk::AccelerationStructureKHR,
    pub buffer: Buffer,
    /// Device address (for TLAS instances that point at this BLAS).
    pub address: vk::DeviceAddress,
    pub ty: vk::AccelerationStructureTypeKHR,
}

impl Drop for AccelStruct {
    fn drop(&mut self) {
        // SAFETY: the owner keeps it alive until the GPU is done with it; the
        // buffer it lives in is dropped after (field order).
        unsafe { self.loader.destroy_acceleration_structure(self.raw, None) };
    }
}

/// A scratch buffer and its first address aligned for builds.
pub struct Scratch {
    pub buffer: Buffer,
    /// First usable address (aligned to `scratch_align`).
    pub address: vk::DeviceAddress,
    /// Usable bytes from `address`.
    pub size: u64,
}

/// One acceleration structure build, for [`Rt::cmd_build`].
pub struct Build {
    pub ty: vk::AccelerationStructureTypeKHR,
    pub flags: vk::BuildAccelerationStructureFlagsKHR,
    pub dst: vk::AccelerationStructureKHR,
    /// Update `dst` in place (built before with `ALLOW_UPDATE` from the same
    /// triangles) instead of building it from scratch.
    pub update: bool,
    pub geometries: Vec<vk::AccelerationStructureGeometryKHR<'static>>,
    /// Of each geometry.
    pub primitives: Vec<u32>,
    /// Scratch address (aligned to `scratch_align`, with the build's
    /// `build_scratch_size` bytes free).
    pub scratch: vk::DeviceAddress,
}

impl Rt {
    /// Fails when the device cannot trace rays.
    pub fn new(ctx: &Arc<Context>) -> Result<Self> {
        if !ctx.info.ray_query || !ctx.buffer_device_address {
            return Err(Error::NoDevice(format!("{} has no ray query", ctx.info.name)));
        }
        let loader = ash::khr::acceleration_structure::Device::new(&ctx.instance, &ctx.device);
        let mut asp = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
        let mut p2 = vk::PhysicalDeviceProperties2::default().push_next(&mut asp);
        // SAFETY: query on the context's physical device; the chain lives
        // through the call.
        unsafe { ctx.instance.get_physical_device_properties2(ctx.physical, &mut p2) };
        Ok(Rt {
            ctx: ctx.clone(),
            loader,
            scratch_align: (asp.min_acceleration_structure_scratch_offset_alignment as u64).max(1),
            max_instances: asp.max_instance_count,
            max_primitives: asp.max_primitive_count,
        })
    }

    /// Build sizes of one geometry with up to `max_primitives` primitives
    /// (triangles or instances).
    pub fn sizes(
        &self,
        ty: vk::AccelerationStructureTypeKHR,
        flags: vk::BuildAccelerationStructureFlagsKHR,
        geometry: &vk::AccelerationStructureGeometryKHR,
        max_primitives: u32,
    ) -> vk::AccelerationStructureBuildSizesInfoKHR<'static> {
        self.sizes_of(ty, flags, std::slice::from_ref(geometry), &[max_primitives])
    }

    /// [`Rt::sizes`] of several geometries in one structure, with each
    /// one's most primitives.
    pub fn sizes_of(
        &self,
        ty: vk::AccelerationStructureTypeKHR,
        flags: vk::BuildAccelerationStructureFlagsKHR,
        geoms: &[vk::AccelerationStructureGeometryKHR],
        max_primitives: &[u32],
    ) -> vk::AccelerationStructureBuildSizesInfoKHR<'static> {
        assert_eq!(geoms.len(), max_primitives.len());
        let info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
            .ty(ty)
            .flags(flags)
            .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
            .geometries(geoms);
        let mut out = vk::AccelerationStructureBuildSizesInfoKHR::default();
        // SAFETY: the info and its geometries live through the call; one
        // primitive count for each geometry (checked above).
        unsafe {
            self.loader.get_acceleration_structure_build_sizes(
                vk::AccelerationStructureBuildTypeKHR::DEVICE,
                &info,
                max_primitives,
                &mut out,
            )
        };
        out
    }

    /// An acceleration structure of `size` bytes (from [`Rt::sizes`]).
    pub fn create(&self, ty: vk::AccelerationStructureTypeKHR, size: u64, name: &str) -> Result<AccelStruct> {
        let buffer = Buffer::new(
            &self.ctx,
            size,
            vk::BufferUsageFlags::ACCELERATION_STRUCTURE_STORAGE_KHR | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS,
            MemoryLocation::GpuOnly,
            name,
        )?;
        let ci = vk::AccelerationStructureCreateInfoKHR::default().buffer(buffer.raw).offset(0).size(size).ty(ty);
        // SAFETY: the buffer is live, made for AS storage and at least `size`
        // bytes; the create info lives through the call.
        let raw = unsafe { self.loader.create_acceleration_structure(&ci, None) }.ctx("vkCreateAccelerationStructureKHR")?;
        let ai = vk::AccelerationStructureDeviceAddressInfoKHR::default().acceleration_structure(raw);
        // SAFETY: `raw` was just made from this device.
        let address = unsafe { self.loader.get_acceleration_structure_device_address(&ai) };
        Ok(AccelStruct {
            loader: self.loader.clone(),
            raw,
            buffer,
            address,
            ty,
        })
    }

    /// A scratch buffer with at least `size` bytes from an aligned address.
    pub fn scratch(&self, size: u64, name: &str) -> Result<Scratch> {
        let buffer = Buffer::new(
            &self.ctx,
            size + self.scratch_align,
            vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS,
            MemoryLocation::GpuOnly,
            name,
        )?;
        let base = buffer_address(&self.ctx, buffer.raw);
        let address = align_up(base, self.scratch_align);
        Ok(Scratch {
            buffer,
            address,
            size: size + self.scratch_align - (address - base),
        })
    }

    /// Records the build of one bottom-level structure over several
    /// geometries, from scratch; `primitives` has each one's triangles.
    pub fn cmd_build_geometries(
        &self,
        cb: vk::CommandBuffer,
        flags: vk::BuildAccelerationStructureFlagsKHR,
        dst: vk::AccelerationStructureKHR,
        geometries: &[vk::AccelerationStructureGeometryKHR],
        primitives: &[u32],
        scratch: vk::DeviceAddress,
    ) {
        assert_eq!(geometries.len(), primitives.len());
        let info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
            .ty(vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL)
            .flags(flags)
            .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
            .dst_acceleration_structure(dst)
            .geometries(geometries)
            .scratch_data(vk::DeviceOrHostAddressKHR { device_address: scratch });
        let ranges: Vec<vk::AccelerationStructureBuildRangeInfoKHR> =
            primitives.iter().map(|&n| vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(n)).collect();
        // SAFETY: as for `cmd_build`; one range for each geometry (checked
        // above).
        unsafe { self.loader.cmd_build_acceleration_structures(cb, &[info], &[&ranges]) };
    }

    /// Records the builds (all in one command; they must not
    /// share scratch memory or depend on each other).
    pub fn cmd_build(&self, cb: vk::CommandBuffer, builds: &[Build]) {
        if builds.is_empty() {
            return;
        }
        let infos: Vec<vk::AccelerationStructureBuildGeometryInfoKHR> = builds
            .iter()
            .map(|b| {
                vk::AccelerationStructureBuildGeometryInfoKHR::default()
                    .ty(b.ty)
                    .flags(b.flags)
                    .mode(if b.update { vk::BuildAccelerationStructureModeKHR::UPDATE } else { vk::BuildAccelerationStructureModeKHR::BUILD })
                    .src_acceleration_structure(if b.update { b.dst } else { vk::AccelerationStructureKHR::null() })
                    .dst_acceleration_structure(b.dst)
                    .geometries(&b.geometries)
                    .scratch_data(vk::DeviceOrHostAddressKHR { device_address: b.scratch })
            })
            .collect();
        let ranges: Vec<Vec<vk::AccelerationStructureBuildRangeInfoKHR>> = builds
            .iter()
            .map(|b| {
                assert_eq!(b.geometries.len(), b.primitives.len());
                b.primitives.iter().map(|&n| vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(n)).collect()
            })
            .collect();
        let range_refs: Vec<&[vk::AccelerationStructureBuildRangeInfoKHR]> = ranges.iter().map(|r| &r[..]).collect();
        // SAFETY: `cb` is recording outside a render pass; every structure,
        // input address and scratch range named is live (the caller keeps them
        // until the GPU is done) and the arrays live through the call.
        unsafe { self.loader.cmd_build_acceleration_structures(cb, &infos, &range_refs) };
    }
}

/// A 2D image with array layers and mips, and its views: `view_2d` (layer
/// 0) and `view_array` (every layer).
pub struct LayeredImage {
    ctx: Arc<Context>,
    pub raw: vk::Image,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    pub layers: u32,
    pub mips: u32,
    pub aspect: vk::ImageAspectFlags,
    pub view_2d: vk::ImageView,
    pub view_array: vk::ImageView,
    alloc: Option<Allocation>,
}

impl LayeredImage {
    pub fn new(ctx: &Arc<Context>, width: u32, height: u32, layers: u32, mips: u32, format: vk::Format, usage: vk::ImageUsageFlags, name: &str) -> Result<Self> {
        let layers = layers.max(1);
        let mips = mips.max(1);
        let ci = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D { width, height, depth: 1 })
            .mip_levels(mips)
            .array_layers(layers)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        // SAFETY: valid device and create info.
        let raw = unsafe { ctx.device.create_image(&ci, None) }.ctx("vkCreateImage")?;
        let mut img = LayeredImage {
            ctx: ctx.clone(),
            raw,
            format,
            extent: vk::Extent2D { width, height },
            layers,
            mips,
            aspect: if crate::resource::is_depth(format) { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR },
            view_2d: vk::ImageView::null(),
            view_array: vk::ImageView::null(),
            alloc: None,
        };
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
                allocation_scheme: AllocationScheme::GpuAllocatorManaged,
            })
            .map_err(|e| Error::Alloc(e.to_string()))?;
        // SAFETY: memory from the allocator for this image's requirements.
        let bound = unsafe { ctx.device.bind_image_memory(raw, alloc.memory(), alloc.offset()) }.ctx("vkBindImageMemory");
        img.alloc = Some(alloc);
        bound?;
        img.view_2d = img.make_view(vk::ImageViewType::TYPE_2D, 1)?;
        img.view_array = img.make_view(vk::ImageViewType::TYPE_2D_ARRAY, layers)?;
        Ok(img)
    }

    fn make_view(&self, ty: vk::ImageViewType, layers: u32) -> Result<vk::ImageView> {
        let vci = vk::ImageViewCreateInfo::default()
            .image(self.raw)
            .view_type(ty)
            .format(self.format)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: self.aspect,
                base_mip_level: 0,
                level_count: self.mips,
                base_array_layer: 0,
                layer_count: layers,
            });
        // SAFETY: view of a live image with memory bound.
        unsafe { self.ctx.device.create_image_view(&vci, None) }.ctx("vkCreateImageView")
    }
}

impl Drop for LayeredImage {
    fn drop(&mut self) {
        // SAFETY: the owner keeps it alive until the GPU is done with it; null
        // views (a failed `new`) are ignored by Vulkan.
        unsafe {
            self.ctx.device.destroy_image_view(self.view_2d, None);
            self.ctx.device.destroy_image_view(self.view_array, None);
            self.ctx.device.destroy_image(self.raw, None);
        }
        if let Some(a) = self.alloc.take() {
            if let Some(al) = self.ctx.allocator.lock().unwrap().as_mut() {
                let _ = al.free(a);
            }
        }
    }
}

// ---- opacity micromaps (VK_EXT_opacity_micromap) ----

/// Special per-triangle micromap indices (whole-triangle states, no
/// micromap data).
pub const OMM_FULLY_TRANSPARENT: i32 = -1;
pub const OMM_FULLY_OPAQUE: i32 = -2;
pub const OMM_UNKNOWN_TRANSPARENT: i32 = -3;
pub const OMM_UNKNOWN_OPAQUE: i32 = -4;

/// The data of one opacity micromap (4-state format: two bits per
/// micro-triangle, in the spec's bird-curve order).
pub struct MicromapInput<'a> {
    /// Subdivision level of every micromap triangle (4^level micro-triangles).
    pub level: u32,
    /// Packed states of all micromap triangles.
    pub data: &'a [u8],
    /// Byte offset into `data` of each micromap triangle.
    pub triangles: &'a [u32],
    /// One entry per BLAS triangle: a micromap triangle, or a special
    /// (negative) index.
    pub index: &'a [i32],
}

/// A built opacity micromap with the buffers a BLAS build reads.
pub struct Micromap {
    fp: ash::ext::opacity_micromap::DeviceFn,
    device: vk::Device,
    pub raw: vk::MicromapEXT,
    pub storage: Buffer,
    /// Per-triangle indices (i32), read by the BLAS builds that use it.
    pub index: Buffer,
    /// How the BLAS triangles use the micromap (for the BLAS build).
    pub usage: Vec<vk::MicromapUsageEXT>,
    pub triangles: u32,
}

impl Drop for Micromap {
    fn drop(&mut self) {
        // SAFETY: the owner keeps it alive until the GPU is done with every
        // BLAS build that read it; the storage buffer is dropped after.
        unsafe { (self.fp.destroy_micromap_ext)(self.device, self.raw, std::ptr::null()) };
    }
}

impl Micromap {
    /// The structure to chain to a BLAS's triangle data (`p_next`). It
    /// points into `self.usage`: keep `self` alive and unmoved meanwhile.
    pub fn attach(&self) -> vk::AccelerationStructureTrianglesOpacityMicromapEXT<'static> {
        let mut a = vk::AccelerationStructureTrianglesOpacityMicromapEXT {
            index_type: vk::IndexType::UINT32,
            index_buffer: vk::DeviceOrHostAddressConstKHR { device_address: self.index.address() },
            index_stride: 4,
            base_triangle: 0,
            usage_counts_count: self.usage.len() as u32,
            p_usage_counts: self.usage.as_ptr(),
            micromap: self.raw,
            ..Default::default()
        };
        a.pp_usage_counts = std::ptr::null();
        a
    }
}

impl Rt {
    /// The micromap functions, when the device has them.
    pub fn micromap_fn(&self) -> Option<ash::ext::opacity_micromap::DeviceFn> {
        self.ctx.opacity_micromap.then(|| ash::ext::opacity_micromap::Device::new(&self.ctx.instance, &self.ctx.device).fp().clone())
    }

    /// Makes a micromap and records its build into `cb`. Returns it with
    /// the buffers the build reads (input, scratch): keep those until the
    /// GPU is done. A BLAS build that uses it must come after a barrier.
    pub fn create_micromap(&self, fp: &ash::ext::opacity_micromap::DeviceFn, cb: vk::CommandBuffer, input: &MicromapInput) -> Result<(Micromap, Vec<Buffer>)> {
        const FORMAT: u16 = vk::OpacityMicromapFormatEXT::TYPE_4_STATE.as_raw() as u16;
        // A micromap needs at least one triangle, even when every BLAS
        // triangle uses a special index: one of all "unknown".
        let dummy_data = vec![0xffu8; (1usize << (2 * input.level)).div_ceil(4).max(1)];
        let dummy_tris = [0u32];
        let (data, triangles) = if input.triangles.is_empty() { (&dummy_data[..], &dummy_tris[..]) } else { (input.data, input.triangles) };
        let input = &MicromapInput { level: input.level, data, triangles, index: input.index };
        let level = input.level as u16;
        let tri_bytes: Vec<u8> = input
            .triangles
            .iter()
            .flat_map(|&off| {
                let mut b = [0u8; 8];
                b[..4].copy_from_slice(&off.to_le_bytes());
                b[4..6].copy_from_slice(&level.to_le_bytes());
                b[6..8].copy_from_slice(&FORMAT.to_le_bytes());
                b
            })
            .collect();
        let tri_at = align_up(input.data.len().max(1) as u64, 256);
        // Both addresses must be multiples of 256 (VUID-07515): the
        // buffer's own address need not be, so 256 bytes spare to start
        // the data on the next multiple.
        let mut src = Buffer::new(
            &self.ctx,
            256 + tri_at + tri_bytes.len().max(8) as u64,
            vk::BufferUsageFlags::MICROMAP_BUILD_INPUT_READ_ONLY_EXT,
            MemoryLocation::CpuToGpu,
            "rt omm input",
        )?;
        let base = align_up(src.address(), 256);
        let pad = (base - src.address()) as usize;
        src.write(pad, input.data);
        src.write(pad + tri_at as usize, &tri_bytes);
        let build_usage = [vk::MicromapUsageEXT { count: input.triangles.len() as u32, subdivision_level: input.level, format: FORMAT as u32 }];
        let mut info = vk::MicromapBuildInfoEXT {
            ty: vk::MicromapTypeEXT::OPACITY_MICROMAP,
            flags: vk::BuildMicromapFlagsEXT::PREFER_FAST_TRACE,
            mode: vk::BuildMicromapModeEXT::BUILD,
            usage_counts_count: 1,
            p_usage_counts: build_usage.as_ptr(),
            ..Default::default()
        };
        let mut sizes = vk::MicromapBuildSizesInfoEXT::default();
        // SAFETY: the info and its usage array live through the call.
        unsafe { (fp.get_micromap_build_sizes_ext)(self.ctx.device.handle(), vk::AccelerationStructureBuildTypeKHR::DEVICE, &info, &mut sizes) };
        let storage = Buffer::new(
            &self.ctx,
            sizes.micromap_size.max(256),
            vk::BufferUsageFlags::MICROMAP_STORAGE_EXT,
            MemoryLocation::GpuOnly,
            "rt omm",
        )?;
        let ci = vk::MicromapCreateInfoEXT {
            buffer: storage.raw,
            offset: 0,
            size: sizes.micromap_size,
            ty: vk::MicromapTypeEXT::OPACITY_MICROMAP,
            ..Default::default()
        };
        let mut raw = vk::MicromapEXT::null();
        // SAFETY: the buffer is live, made for micromap storage and big enough.
        unsafe { (fp.create_micromap_ext)(self.ctx.device.handle(), &ci, std::ptr::null(), &mut raw) }.result().ctx("vkCreateMicromapEXT")?;
        let scratch = self.scratch(sizes.build_scratch_size.max(256), "rt omm scratch")?;
        info.dst_micromap = raw;
        info.data = vk::DeviceOrHostAddressConstKHR { device_address: base };
        info.triangle_array = vk::DeviceOrHostAddressConstKHR { device_address: base + tri_at };
        info.triangle_array_stride = 8;
        info.scratch_data = vk::DeviceOrHostAddressKHR { device_address: scratch.address };
        // SAFETY: `cb` is recording outside a render pass; every buffer
        // named is live and the caller keeps them until the GPU is done.
        unsafe { (fp.cmd_build_micromaps_ext)(cb, 1, &info) };

        let index_bytes: Vec<u8> = input.index.iter().flat_map(|i| i.to_le_bytes()).collect();
        let mut index = Buffer::new(&self.ctx, index_bytes.len().max(4) as u64, BUILD_INPUT, MemoryLocation::CpuToGpu, "rt omm index")?;
        index.write(0, &index_bytes);
        let used = input.index.iter().filter(|&&i| i >= 0).count() as u32;
        let usage = if used > 0 { vec![vk::MicromapUsageEXT { count: used, subdivision_level: input.level, format: FORMAT as u32 }] } else { Vec::new() };
        let mm = Micromap {
            fp: fp.clone(),
            device: self.ctx.device.handle(),
            raw,
            storage,
            index,
            usage,
            triangles: input.index.len() as u32,
        };
        Ok((mm, vec![src, scratch.buffer]))
    }
}
