//! One Vulkan device shared with wgpu.
//!
//! While systems move off the GS path, the GS-path renderer (`sor-render`,
//! wgpu) and the native Vulkan backend draw into the same frame. Opening
//! the device here gives both the same `VkDevice` and queue: wgpu opens it
//! (with the extensions and features this crate needs added), and
//! [`Context`] wraps the raw handles without owning them.
//!
//! Rules for callers:
//! - Submit from one thread at a time: wgpu's queue and ours are the same
//!   `VkQueue` (render thread only).
//! - A wgpu texture is handed over in the layout wgpu last left it in. Make
//!   that known by ending wgpu's use of it with a render pass (it is then
//!   in `COLOR_ATTACHMENT_OPTIMAL`), submit, record ours starting from
//!   [`crate::cmd::Use::COLOR_TARGET`], and leave it in the same layout.

use crate::{Context, Error, Result, VkCtx};
use ash::vk;
use std::sync::{Arc, Mutex};
use wgpu::hal::api::Vulkan;

/// wgpu's device and queue, and our context on the same `VkDevice`.
pub struct Shared {
    /// First, so it is dropped before wgpu's device (fields drop in order).
    pub ctx: Arc<Context>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// Whether a `pNext` chain already holds a struct of type `ty`.
///
/// SAFETY: `chain` must be a valid Vulkan `pNext` chain.
unsafe fn chain_has(mut chain: *const vk::BaseInStructure<'_>, ty: vk::StructureType) -> bool {
    while !chain.is_null() {
        if (*chain).s_type == ty {
            return true;
        }
        chain = (*chain).p_next;
    }
    false
}

/// Opens `adapter` (a Vulkan one) for wgpu with `desc`, adding what this
/// crate needs (dynamic rendering, synchronization2) and `extra_extensions`
/// (an SDK's list), and wraps the same device as a [`Context`].
pub fn open_shared(adapter: &wgpu::Adapter, desc: &wgpu::DeviceDescriptor, extra_extensions: &[&'static std::ffi::CStr]) -> Result<Shared> {
    // SAFETY: we only read from the hal adapter and open a device with it;
    // wgpu keeps the adapter alive for the device's lifetime.
    let hal_adapter = unsafe { adapter.as_hal::<Vulkan>() }.ok_or_else(|| Error::NoDevice("not a Vulkan adapter".into()))?;
    let props = hal_adapter.physical_device_capabilities().properties();
    if props.api_version < vk::API_VERSION_1_3 {
        return Err(Error::NoDevice(format!("Vulkan {}.{} (1.3 needed)", vk::api_version_major(props.api_version), vk::api_version_minor(props.api_version))));
    }
    let extra: Vec<&'static std::ffi::CStr> = extra_extensions.to_vec();
    let enabled_out: Arc<Mutex<Vec<&'static std::ffi::CStr>>> = Arc::new(Mutex::new(Vec::new()));
    let enabled_cb = enabled_out.clone();
    let sync2 = Box::new(vk::PhysicalDeviceSynchronization2Features::default().synchronization2(true));
    let dynamic = Box::new(vk::PhysicalDeviceDynamicRenderingFeatures::default().dynamic_rendering(true));
    let sync2 = Box::leak(sync2);
    let dynamic = Box::leak(dynamic);
    let callback = Box::new(move |args: wgpu::hal::vulkan::CreateDeviceCallbackArgs<'_, '_, '_>| {
        for e in &extra {
            if !args.extensions.contains(e) {
                args.extensions.push(e);
            }
        }
        let head = args.create_info.p_next as *const vk::BaseInStructure;
        // SAFETY: wgpu-hal built this chain; we only read it and append
        // structs that are not in it yet (both are 'static, leaked above).
        unsafe {
            let has13 = chain_has(head, vk::StructureType::PHYSICAL_DEVICE_VULKAN_1_3_FEATURES);
            if !has13 && !chain_has(head, vk::StructureType::PHYSICAL_DEVICE_SYNCHRONIZATION_2_FEATURES) {
                sync2.p_next = args.create_info.p_next as *mut _;
                args.create_info.p_next = sync2 as *mut _ as *const _;
            }
            let head = args.create_info.p_next as *const vk::BaseInStructure;
            if !has13 && !chain_has(head, vk::StructureType::PHYSICAL_DEVICE_DYNAMIC_RENDERING_FEATURES) {
                dynamic.p_next = args.create_info.p_next as *mut _;
                args.create_info.p_next = dynamic as *mut _ as *const _;
            }
        }
        *enabled_cb.lock().unwrap() = args.extensions.clone();
    });
    // SAFETY: the callback adds extensions and features only, as the hal
    // contract asks; the device it opens is handed straight to wgpu below.
    let open = unsafe { hal_adapter.open_with_callback(desc.required_features, &desc.required_limits, &desc.memory_hints, Some(callback)) }
        .map_err(|e| Error::NoDevice(format!("open: {e}")))?;
    let instance_raw = hal_adapter.shared_instance().raw_instance().clone();
    let entry = hal_adapter.shared_instance().entry().clone();
    let instance_extensions = hal_adapter.shared_instance().extensions().to_vec();
    let physical = hal_adapter.raw_physical_device();
    drop(hal_adapter);
    // SAFETY: `open` came from this adapter.
    let (device, queue) = unsafe { adapter.create_device_from_hal(open, desc) }.map_err(|e| Error::NoDevice(e.to_string()))?;

    let (raw_device, raw_queue, family) = {
        // SAFETY: read-only access to the hal device and queue handles.
        let hal_device = unsafe { device.as_hal::<Vulkan>() }.ok_or_else(|| Error::NoDevice("no hal device".into()))?;
        (hal_device.raw_device().clone(), hal_device.raw_queue(), hal_device.queue_family_index())
    };
    let bda = desc.required_features.contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY);
    let allocator = gpu_allocator::vulkan::Allocator::new(&gpu_allocator::vulkan::AllocatorCreateDesc {
        instance: instance_raw.clone(),
        device: raw_device.clone(),
        physical_device: physical,
        debug_settings: Default::default(),
        buffer_device_address: bda,
        allocation_sizes: Default::default(),
    })
    .map_err(|e| Error::Alloc(e.to_string()))?;
    let pci = vk::CommandPoolCreateInfo::default()
        .queue_family_index(family)
        .flags(vk::CommandPoolCreateFlags::TRANSIENT | vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
    // SAFETY: valid device and create info.
    let oneshot_pool = unsafe { raw_device.create_command_pool(&pci, None) }.ctx("vkCreateCommandPool")?;
    let info = adapter.get_info();
    let ctx = Context {
        entry,
        instance: instance_raw,
        physical,
        device: raw_device,
        queue: raw_queue,
        queue_family: family,
        info: crate::DeviceInfo {
            name: info.name.clone(),
            vendor_id: info.vendor,
            device_type: vk::PhysicalDeviceType::from_raw(match info.device_type {
                wgpu::DeviceType::DiscreteGpu => 2,
                wgpu::DeviceType::IntegratedGpu => 1,
                wgpu::DeviceType::VirtualGpu => 3,
                wgpu::DeviceType::Cpu => 4,
                wgpu::DeviceType::Other => 0,
            }),
            api_version: props.api_version,
            driver_version: props.driver_version,
            max_texture_2d: props.limits.max_image_dimension2_d,
            ray_query: desc.required_features.contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY),
        },
        instance_extensions,
        device_extensions: enabled_out.lock().unwrap().clone(),
        allocator: Mutex::new(Some(allocator)),
        oneshot_pool: Mutex::new(oneshot_pool),
        queue_lock: Mutex::new(()),
        owns_device: false,
        buffer_device_address: bda,
        robust_image_access: false,
        multi_draw_indirect: false,
    };
    Ok(Shared {
        ctx: Arc::new(ctx),
        device,
        queue,
    })
}

/// The `VkImage` behind a wgpu texture made on a shared device.
pub fn raw_image(texture: &wgpu::Texture) -> Option<vk::Image> {
    // SAFETY: read-only access to the handle; the texture outlives its use
    // by the caller's command buffers (the caller keeps it alive).
    unsafe { texture.as_hal::<Vulkan>().map(|t| t.raw_handle()) }
}

/// The `VkImageView` behind a wgpu texture view made on a shared device.
pub fn raw_view(view: &wgpu::TextureView) -> Option<vk::ImageView> {
    // SAFETY: read-only access to the handle; the caller keeps the view (and
    // its texture) alive while its command buffers use it.
    unsafe { view.as_hal::<Vulkan>().map(|v| v.raw_handle()) }
}

/// Records Vulkan commands as a wgpu command buffer: `f` gets a command
/// buffer in the recording state (wgpu's own, opened for raw use). The
/// result is submitted with `queue.submit` among wgpu's, so it runs in
/// order with them in one submission, and wgpu keeps it until done.
///
/// wgpu does not track what `f` touches: the caller keeps every resource
/// alive until the submission completes, synchronizes with barriers, and
/// leaves wgpu textures in the layouts wgpu last left them in.
/// `None` when the device is not Vulkan.
pub fn record(device: &wgpu::Device, f: impl FnOnce(vk::CommandBuffer)) -> Option<wgpu::CommandBuffer> {
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("rhi-vk raw") });
    // SAFETY: a fresh encoder never used through the wgpu API (as_hal_mut
    // would panic otherwise); the hal encoder is open (`as_hal_mut` opens it)
    // and `raw_handle` is its active command buffer, which we only record
    // into and never end or free.
    let ok = unsafe {
        enc.as_hal_mut::<Vulkan, _, _>(|e| match e {
            Some(e) => {
                f(e.raw_handle());
                true
            }
            None => false,
        })
    };
    ok.then(|| enc.finish())
}
