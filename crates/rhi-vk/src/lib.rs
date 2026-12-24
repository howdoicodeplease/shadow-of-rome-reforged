//! Vulkan backend for the native renderer, on `ash`.
//!
//! The native renderer draws through wgpu today. This crate is the
//! dedicated Vulkan path the plan (`docs/native/PLAN.md`, "Backend
//! choice") moves to: it owns the instance and device, so the vendor SDKs
//! (DLSS / Streamline, FSR, XeSS, frame generation) get the raw handles and
//! extensions they need, and per-frame cost is ours to control.
//!
//! Shaders stay in WGSL, shared with the wgpu backend, and are compiled to
//! SPIR-V with naga ([`shader`]). Rendering uses dynamic rendering and
//! synchronization2 (Vulkan 1.3), so there are no render-pass objects.
//!
//! Safety: every `unsafe` block is a Vulkan call. The rules this crate keeps
//! are the usual ones: handles are destroyed once, after the GPU is done
//! with them (`Context::wait_idle` before drop, or a fence), objects are
//! created and destroyed from the device that made them, and all create-info
//! structs outlive the call that reads them.

pub mod cmd;
pub mod gpu;
mod pipe_cache;
pub mod pipeline;
pub mod resource;
pub mod rt;
pub mod shader;
pub mod swapchain;
pub mod track;

use ash::vk;
use std::ffi::{c_char, CStr};
use std::sync::Mutex;

/// `VK_EXT_shader_float8` (newer than ash 0.38), from vulkan_core.h.
const EXT_SHADER_FLOAT8: &CStr = c"VK_EXT_shader_float8";
const KHR_COMPUTE_SHADER_DERIVATIVES: &CStr = c"VK_KHR_compute_shader_derivatives";
const STRUCTURE_TYPE_SHADER_FLOAT8_FEATURES: vk::StructureType = vk::StructureType::from_raw(1_000_567_000);

/// `VkPhysicalDeviceShaderFloat8FeaturesEXT`.
#[repr(C)]
struct ShaderFloat8Features {
    s_type: vk::StructureType,
    p_next: *mut std::ffi::c_void,
    shader_float8: vk::Bool32,
    shader_float8_cooperative_matrix: vk::Bool32,
}

pub use ash;

/// Errors from this crate.
#[derive(Debug)]
pub enum Error {
    /// The Vulkan loader could not be found.
    Loader(String),
    /// A Vulkan call failed.
    Vk(&'static str, vk::Result),
    /// No device has what the renderer needs.
    NoDevice(String),
    /// Memory allocation failed.
    Alloc(String),
    /// A shader did not compile.
    Shader(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Loader(e) => write!(f, "Vulkan loader: {e}"),
            Error::Vk(what, r) => write!(f, "{what}: {r:?}"),
            Error::NoDevice(e) => write!(f, "no suitable Vulkan device: {e}"),
            Error::Alloc(e) => write!(f, "allocation: {e}"),
            Error::Shader(e) => write!(f, "shader: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl Error {
    /// The window's swapchain no longer fits the window: make it again.
    pub fn out_of_date(&self) -> bool {
        matches!(self, Error::Vk(_, vk::Result::ERROR_OUT_OF_DATE_KHR))
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) trait VkCtx<T> {
    fn ctx(self, what: &'static str) -> Result<T>;
}

impl<T> VkCtx<T> for std::result::Result<T, vk::Result> {
    fn ctx(self, what: &'static str) -> Result<T> {
        self.map_err(|r| Error::Vk(what, r))
    }
}

/// How to open the device.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Turn on the Khronos validation layer when it is installed.
    pub validation: bool,
    /// Prefer this adapter by name (substring, any case), e.g. "5080".
    pub prefer: Option<String>,
    /// Instance extensions the caller needs (e.g. surface extensions for a
    /// window, or what an SDK asks for).
    pub instance_extensions: Vec<&'static CStr>,
    /// Device extensions the caller needs beyond the core set (an SDK's
    /// list, `VK_KHR_swapchain` for a window).
    pub device_extensions: Vec<&'static CStr>,
    /// Load Vulkan from this library instead of the system loader (e.g.
    /// Streamline's `sl.interposer.dll` for frame generation).
    pub loader: Option<std::path::PathBuf>,
    /// Asked once the GPU is chosen, before the device is made: device
    /// extensions an SDK needs on it (e.g. DLSS). Missing ones are skipped.
    pub extra_device_extensions: Option<fn(&ash::Instance, vk::PhysicalDevice) -> Vec<&'static CStr>>,
    /// Picks the GPU once the instance exists (an OpenXR runtime names the
    /// one its headset is driven by). `None` from it, or no picker: the
    /// usual choice.
    pub pick_device: Option<PickDevice>,
    /// Device extensions turned on when the GPU has them (missing ones are
    /// logged and skipped; e.g. what an OpenXR runtime lists).
    pub optional_device_extensions: Vec<&'static CStr>,
    /// Turn on, where the GPU has them, the features and extensions the
    /// vendor upscalers use (FSR 4/3.1, XeSS: 16-bit and 8-bit shader
    /// maths, subgroup size control, integer dot products, cooperative
    /// matrices, 8-bit floats, mutable descriptors, format-less storage
    /// image writes). Nothing else uses them.
    pub upscaler_features: bool,
    /// Called with the device's `VkPhysicalDeviceFeatures2` chain just
    /// before the device is made, to add what an SDK needs (XeSS).
    pub extra_device_features: Option<unsafe fn(&ash::Instance, vk::PhysicalDevice, *mut std::ffi::c_void)>,
}

/// A GPU picker for [`Options::pick_device`].
#[derive(Clone)]
pub struct PickDevice(pub std::sync::Arc<dyn Fn(&ash::Instance) -> Option<vk::PhysicalDevice> + Send + Sync>);

impl std::fmt::Debug for PickDevice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PickDevice")
    }
}

/// What the chosen device is.
#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub name: String,
    pub vendor_id: u32,
    pub device_type: vk::PhysicalDeviceType,
    pub api_version: u32,
    pub driver_version: u32,
    /// The largest 2D image the device can make.
    pub max_texture_2d: u32,
    /// The device can trace rays (acceleration structures and ray query).
    pub ray_query: bool,
}

/// The instance, the device and its one graphics+compute queue.
pub struct Context {
    pub entry: ash::Entry,
    pub instance: ash::Instance,
    pub physical: vk::PhysicalDevice,
    pub device: ash::Device,
    pub queue: vk::Queue,
    pub queue_family: u32,
    pub info: DeviceInfo,
    /// Extensions turned on, for handing the device to wgpu or an SDK.
    pub instance_extensions: Vec<&'static CStr>,
    pub device_extensions: Vec<&'static CStr>,
    pub(crate) allocator: Mutex<Option<gpu_allocator::vulkan::Allocator>>,
    /// Pool for one-shot command buffers ([`Context::submit_now`]).
    pub(crate) oneshot_pool: Mutex<vk::CommandPool>,
    /// Held for every `vkQueueSubmit2` and `vkQueuePresentKHR` on `queue`:
    /// Vulkan requires the queue to be externally synchronised, and it is
    /// used from more than one thread (main thread presents, render thread
    /// submits). Take it only around the call itself.
    pub queue_lock: Mutex<()>,
    /// False when the device and instance belong to wgpu ([`shared`]).
    pub(crate) owns_device: bool,
    /// The device was made with buffer device addresses on.
    pub buffer_device_address: bool,
    /// `robustImageAccess` is on (out-of-range image loads read zero).
    pub robust_image_access: bool,
    /// `multiDrawIndirect` is on (many draws from one indirect buffer;
    /// meshlet culling needs it).
    pub multi_draw_indirect: bool,
    /// `VK_EXT_opacity_micromap` is on (micromaps for cut-out BLAS
    /// geometry: the traversal skips any-hit work on known texels).
    pub opacity_micromap: bool,
    /// `textureCompressionBC` is on (BC1-BC7 sampled images: compressed
    /// texture packs, `sor-texcomp`).
    pub texture_compression_bc: bool,
    /// Every pipeline is made through it (kept on disk, see the module).
    pub(crate) pipe_cache: pipe_cache::PipeCache,
}

const VALIDATION: &CStr = c"VK_LAYER_KHRONOS_validation";

fn name_of(raw: &[c_char]) -> String {
    // SAFETY: Vulkan property names are NUL-terminated inside their array.
    unsafe { CStr::from_ptr(raw.as_ptr()) }.to_string_lossy().into_owned()
}

impl Context {
    /// Opens the best device: discrete first, then the `prefer` name, and
    /// it must have Vulkan 1.3 (dynamic rendering, synchronization2,
    /// timeline semaphores) and a graphics+compute queue.
    pub fn new(opts: &Options) -> Result<Self> {
        let entry = match &opts.loader {
            // SAFETY: loads a Vulkan loader library the caller names (the
            // system one or an SDK's interposer); nothing else runs during it.
            Some(path) => unsafe { ash::Entry::load_from(path) },
            // SAFETY: as above, the system Vulkan loader.
            None => unsafe { ash::Entry::load() },
        }
        .map_err(|e| Error::Loader(e.to_string()))?;

        // SAFETY: plain enumeration calls on a valid entry.
        let layers = unsafe { entry.enumerate_instance_layer_properties() }.ctx("enumerate layers")?;
        let has_validation = layers.iter().any(|l| name_of(&l.layer_name) == "VK_LAYER_KHRONOS_validation");
        let layer_ptrs: Vec<*const c_char> = if opts.validation && has_validation {
            vec![VALIDATION.as_ptr()]
        } else {
            if opts.validation {
                log::warn!("rhi-vk: validation asked for but the layer is not installed");
            }
            Vec::new()
        };
        let mut instance_extensions = opts.instance_extensions.clone();
        // SAFETY: as above.
        let available = unsafe { entry.enumerate_instance_extension_properties(None) }.ctx("enumerate instance extensions")?;
        let has_ext = |n: &CStr| available.iter().any(|e| name_of(&e.extension_name) == n.to_string_lossy());
        if has_ext(ash::ext::debug_utils::NAME) && !instance_extensions.contains(&ash::ext::debug_utils::NAME) {
            instance_extensions.push(ash::ext::debug_utils::NAME);
        }
        let ext_ptrs: Vec<*const c_char> = instance_extensions.iter().map(|e| e.as_ptr()).collect();

        let app = vk::ApplicationInfo::default()
            .application_name(c"Shadow of Rome Reforged")
            .engine_name(c"sor-native")
            .api_version(vk::API_VERSION_1_3);
        let ci = vk::InstanceCreateInfo::default()
            .application_info(&app)
            .enabled_layer_names(&layer_ptrs)
            .enabled_extension_names(&ext_ptrs);
        // SAFETY: `ci` and everything it points at live through the call.
        let instance = unsafe { entry.create_instance(&ci, None) }.ctx("vkCreateInstance")?;

        match Self::open_device(&entry, &instance, opts, instance_extensions) {
            Ok(c) => Ok(c),
            Err(e) => {
                // SAFETY: nothing was made from the instance on this path.
                unsafe { instance.destroy_instance(None) };
                Err(e)
            }
        }
    }

    fn open_device(
        entry: &ash::Entry,
        instance: &ash::Instance,
        opts: &Options,
        instance_extensions: Vec<&'static CStr>,
    ) -> Result<Self> {
        // SAFETY: enumeration on a valid instance.
        let physicals = unsafe { instance.enumerate_physical_devices() }.ctx("enumerate devices")?;
        let picked = opts.pick_device.as_ref().and_then(|p| (p.0)(instance));
        if let Some(p) = picked {
            log::info!("rhi-vk: GPU picked by the caller ({:?})", p);
        }
        let mut best: Option<(i32, vk::PhysicalDevice, u32, vk::PhysicalDeviceProperties)> = None;
        let mut why = Vec::new();
        for pd in physicals {
            // SAFETY: queries on a physical device from this instance.
            let props = unsafe { instance.get_physical_device_properties(pd) };
            let name = name_of(&props.device_name);
            if picked.is_some_and(|p| p != pd) {
                why.push(format!("{name}: not the GPU asked for"));
                continue;
            }
            if vk::api_version_major(props.api_version) < 1
                || (vk::api_version_major(props.api_version) == 1 && vk::api_version_minor(props.api_version) < 3)
            {
                why.push(format!("{name}: Vulkan {}.{}", vk::api_version_major(props.api_version), vk::api_version_minor(props.api_version)));
                continue;
            }
            // SAFETY: as above.
            let families = unsafe { instance.get_physical_device_queue_family_properties(pd) };
            let Some(family) = families
                .iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE))
            else {
                why.push(format!("{name}: no graphics+compute queue"));
                continue;
            };
            let mut score = match props.device_type {
                vk::PhysicalDeviceType::DISCRETE_GPU => 300,
                vk::PhysicalDeviceType::INTEGRATED_GPU => 200,
                vk::PhysicalDeviceType::VIRTUAL_GPU => 100,
                _ => 0,
            };
            if let Some(p) = &opts.prefer {
                if name.to_lowercase().contains(&p.to_lowercase()) {
                    score += 1000;
                }
            }
            if best.as_ref().map_or(true, |b| score > b.0) {
                best = Some((score, pd, family as u32, props));
            }
        }
        let (_, physical, queue_family, props) = best.ok_or_else(|| Error::NoDevice(why.join("; ")))?;

        // SAFETY: enumeration on a valid physical device.
        let available = unsafe { instance.enumerate_device_extension_properties(physical) }.ctx("enumerate device extensions")?;
        let has = |n: &CStr| available.iter().any(|e| name_of(&e.extension_name) == n.to_string_lossy());
        let mut device_extensions: Vec<&'static CStr> = opts.device_extensions.clone();
        for missing in device_extensions.iter().filter(|e| !has(e)) {
            return Err(Error::NoDevice(format!("{} lacks {}", name_of(&props.device_name), missing.to_string_lossy())));
        }
        for e in &opts.optional_device_extensions {
            if !has(e) {
                log::warn!("rhi-vk: {} lacks optional {}", name_of(&props.device_name), e.to_string_lossy());
            } else if !device_extensions.contains(e) {
                device_extensions.push(e);
            }
        }
        if let Some(f) = opts.extra_device_extensions {
            for e in f(instance, physical) {
                if has(e) && !device_extensions.contains(&e) {
                    device_extensions.push(e);
                }
            }
        }
        let ray_query = has(ash::khr::acceleration_structure::NAME)
            && has(ash::khr::ray_query::NAME)
            && has(ash::khr::deferred_host_operations::NAME);
        if ray_query {
            for e in [
                ash::khr::acceleration_structure::NAME,
                ash::khr::ray_query::NAME,
                ash::khr::deferred_host_operations::NAME,
            ] {
                if !device_extensions.contains(&e) {
                    device_extensions.push(e);
                }
            }
        }
        // Opacity micromaps (NVIDIA Ada+, some AMD/Intel): only with ray
        // query; never needed, so a device without them just traces as before.
        let omm_ext = ray_query && has(ash::ext::opacity_micromap::NAME) && sor_fast::env::var("SOR_VK_OMM").as_deref() != Ok("0");
        let mut omm_have = vk::PhysicalDeviceOpacityMicromapFeaturesEXT::default();
        if omm_ext {
            let mut f = vk::PhysicalDeviceFeatures2::default().push_next(&mut omm_have);
            // SAFETY: query with a one-struct chain living through the call.
            unsafe { instance.get_physical_device_features2(physical, &mut f) };
        }
        let omm = omm_ext && omm_have.micromap == vk::TRUE;
        if omm && !device_extensions.contains(&ash::ext::opacity_micromap::NAME) {
            device_extensions.push(ash::ext::opacity_micromap::NAME);
        }
        // Upscaler extras (FSR 4 on RDNA 3/4: cooperative matrices and 8-bit
        // floats; XeSS: mutable descriptors), when present.
        let coop = opts.upscaler_features && has(ash::khr::cooperative_matrix::NAME);
        let float8 = opts.upscaler_features && has(EXT_SHADER_FLOAT8);
        let mutable = opts.upscaler_features && has(ash::ext::mutable_descriptor_type::NAME);
        // FSR 3.1/4 shaders declare SPV_KHR_compute_shader_derivatives +
        // ComputeDerivativeGroupLinear (VUID pCode-08740/08742 without).
        // The KHR feature struct has the NV one's type and layout.
        let derivs_ext = opts.upscaler_features && has(KHR_COMPUTE_SHADER_DERIVATIVES);
        let mut dv_have = vk::PhysicalDeviceComputeShaderDerivativesFeaturesNV::default();
        if derivs_ext {
            let mut f = vk::PhysicalDeviceFeatures2::default().push_next(&mut dv_have);
            // SAFETY: query with a one-struct chain living through the call.
            unsafe { instance.get_physical_device_features2(physical, &mut f) };
        }
        let derivs = derivs_ext && dv_have.compute_derivative_group_linear == vk::TRUE;
        for (on, e) in [(coop, ash::khr::cooperative_matrix::NAME), (float8, EXT_SHADER_FLOAT8), (mutable, ash::ext::mutable_descriptor_type::NAME), (derivs, KHR_COMPUTE_SHADER_DERIVATIVES)] {
            if on && !device_extensions.contains(&e) {
                device_extensions.push(e);
            }
        }
        // Video memory shared with other programs (alt-tab to a game or a
        // browser): with pageable device-local memory the driver moves our
        // memory out and back in by priority instead of leaving it in
        // system memory after another program took VRAM (slow until a
        // restart). `SOR_VK_PAGEABLE=0` turns it off.
        let pageable_ext = has(ash::ext::pageable_device_local_memory::NAME)
            && has(ash::ext::memory_priority::NAME)
            && sor_fast::env::var("SOR_VK_PAGEABLE").as_deref() != Ok("0");
        let mut pg_have = vk::PhysicalDevicePageableDeviceLocalMemoryFeaturesEXT::default();
        let mut mp_have = vk::PhysicalDeviceMemoryPriorityFeaturesEXT::default();
        if pageable_ext {
            let mut f = vk::PhysicalDeviceFeatures2::default().push_next(&mut pg_have).push_next(&mut mp_have);
            // SAFETY: query with a two-struct chain living through the call.
            unsafe { instance.get_physical_device_features2(physical, &mut f) };
        }
        let pageable = pageable_ext && pg_have.pageable_device_local_memory == vk::TRUE && mp_have.memory_priority == vk::TRUE;
        if pageable {
            for e in [ash::ext::memory_priority::NAME, ash::ext::pageable_device_local_memory::NAME] {
                if !device_extensions.contains(&e) {
                    device_extensions.push(e);
                }
            }
        }
        let ext_ptrs: Vec<*const c_char> = device_extensions.iter().map(|e| e.as_ptr()).collect();

        // Robust image reads (out-of-range loads return zero), as wgpu turns
        // on, so shared shaders read the same values on every path.
        let mut have11 = vk::PhysicalDeviceVulkan11Features::default();
        let mut have12 = vk::PhysicalDeviceVulkan12Features::default();
        let mut have13 = vk::PhysicalDeviceVulkan13Features::default();
        let mut have = vk::PhysicalDeviceFeatures2::default().push_next(&mut have11).push_next(&mut have12).push_next(&mut have13);
        // SAFETY: query on a physical device from this instance; `have` and
        // its chain live through the call.
        unsafe { instance.get_physical_device_features2(physical, &mut have) };
        let have_base = have.features;
        let up = opts.upscaler_features;
        let on = |b: vk::Bool32| up && b == vk::TRUE;
        let robust_buffer = have_base.robust_buffer_access == vk::TRUE;
        let dual_src = have_base.dual_src_blend == vk::TRUE;
        let multi_draw = have_base.multi_draw_indirect == vk::TRUE;
        let robust_image = have13.robust_image_access == vk::TRUE;
        let mut v13 = vk::PhysicalDeviceVulkan13Features::default()
            .dynamic_rendering(true)
            .synchronization2(true)
            .robust_image_access(robust_image)
            .subgroup_size_control(on(have13.subgroup_size_control))
            .compute_full_subgroups(on(have13.compute_full_subgroups))
            .shader_integer_dot_product(on(have13.shader_integer_dot_product));
        let mut v11 = vk::PhysicalDeviceVulkan11Features::default()
            .storage_buffer16_bit_access(on(have11.storage_buffer16_bit_access))
            .uniform_and_storage_buffer16_bit_access(on(have11.uniform_and_storage_buffer16_bit_access));
        let mut v12 = vk::PhysicalDeviceVulkan12Features::default()
            .shader_float16(on(have12.shader_float16))
            .shader_int8(on(have12.shader_int8))
            .shader_subgroup_extended_types(on(have12.shader_subgroup_extended_types))
            .storage_buffer8_bit_access(on(have12.storage_buffer8_bit_access))
            .vulkan_memory_model(on(have12.vulkan_memory_model))
            // naga emits Device-scope barriers/atomics (workgroupBarrier with
            // storage, atomics): VUID-RuntimeSpirv-vulkanMemoryModel-06265
            // without this.
            .vulkan_memory_model_device_scope(on(have12.vulkan_memory_model) && on(have12.vulkan_memory_model_device_scope))
            .timeline_semaphore(true)
            .buffer_device_address(true)
            .descriptor_indexing(true)
            .runtime_descriptor_array(true)
            .descriptor_binding_partially_bound(true)
            .descriptor_binding_sampled_image_update_after_bind(true)
            .shader_sampled_image_array_non_uniform_indexing(true);
        let mut as_feat = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default().acceleration_structure(true);
        let mut rq_feat = vk::PhysicalDeviceRayQueryFeaturesKHR::default().ray_query(true);
        let base = vk::PhysicalDeviceFeatures::default()
            .sampler_anisotropy(true)
            .texture_compression_bc(have_base.texture_compression_bc == vk::TRUE)
            .independent_blend(true)
            .fill_mode_non_solid(true)
            .robust_buffer_access(robust_buffer)
            .dual_src_blend(dual_src)
            .multi_draw_indirect(multi_draw)
            .shader_int16(on(have_base.shader_int16))
            .shader_storage_image_write_without_format(on(have_base.shader_storage_image_write_without_format))
            .shader_storage_image_read_without_format(on(have_base.shader_storage_image_read_without_format));
        let mut coop_feat = vk::PhysicalDeviceCooperativeMatrixFeaturesKHR::default().cooperative_matrix(true);
        let mut float8_feat = ShaderFloat8Features { s_type: STRUCTURE_TYPE_SHADER_FLOAT8_FEATURES, p_next: std::ptr::null_mut(), shader_float8: 0, shader_float8_cooperative_matrix: 0 };
        let mut mutable_feat = vk::PhysicalDeviceMutableDescriptorTypeFeaturesEXT::default().mutable_descriptor_type(true);
        if float8 {
            let mut q = ShaderFloat8Features { s_type: STRUCTURE_TYPE_SHADER_FLOAT8_FEATURES, p_next: std::ptr::null_mut(), shader_float8: 0, shader_float8_cooperative_matrix: 0 };
            let mut f = vk::PhysicalDeviceFeatures2 { p_next: (&mut q as *mut ShaderFloat8Features).cast(), ..Default::default() };
            // SAFETY: query with a one-struct chain living through the call.
            unsafe { instance.get_physical_device_features2(physical, &mut f) };
            float8_feat.shader_float8 = q.shader_float8;
            float8_feat.shader_float8_cooperative_matrix = q.shader_float8_cooperative_matrix & (coop as u32);
        }
        let mut f2 = vk::PhysicalDeviceFeatures2::default().features(base).push_next(&mut v11).push_next(&mut v12).push_next(&mut v13);
        if ray_query {
            f2 = f2.push_next(&mut as_feat).push_next(&mut rq_feat);
        }
        let mut omm_feat = vk::PhysicalDeviceOpacityMicromapFeaturesEXT::default().micromap(true);
        if omm {
            f2 = f2.push_next(&mut omm_feat);
        }
        if coop {
            f2 = f2.push_next(&mut coop_feat);
        }
        if mutable {
            f2 = f2.push_next(&mut mutable_feat);
        }
        let mut dv_feat = vk::PhysicalDeviceComputeShaderDerivativesFeaturesNV::default()
            .compute_derivative_group_linear(true)
            .compute_derivative_group_quads(dv_have.compute_derivative_group_quads == vk::TRUE);
        if derivs {
            f2 = f2.push_next(&mut dv_feat);
        }
        let mut pg_feat = vk::PhysicalDevicePageableDeviceLocalMemoryFeaturesEXT::default().pageable_device_local_memory(true);
        let mut mp_feat = vk::PhysicalDeviceMemoryPriorityFeaturesEXT::default().memory_priority(true);
        if pageable {
            f2 = f2.push_next(&mut pg_feat).push_next(&mut mp_feat);
        }
        if float8 {
            // Not in ash 0.38: linked by hand at the head of the chain.
            float8_feat.p_next = f2.p_next;
            f2.p_next = (&mut float8_feat as *mut ShaderFloat8Features).cast();
        }
        if let Some(edit) = opts.extra_device_features {
            // SAFETY: `f2` and its chain live until vkCreateDevice below;
            // the hook only sets fields and appends structures it owns.
            unsafe { edit(instance, physical, (&mut f2 as *mut vk::PhysicalDeviceFeatures2).cast()) };
        }
        let prio = [1.0f32];
        let qci = [vk::DeviceQueueCreateInfo::default().queue_family_index(queue_family).queue_priorities(&prio)];
        let dci = vk::DeviceCreateInfo::default()
            .queue_create_infos(&qci)
            .enabled_extension_names(&ext_ptrs)
            .push_next(&mut f2);
        // SAFETY: `dci` and its chain live through the call.
        let device = unsafe { instance.create_device(physical, &dci, None) }.ctx("vkCreateDevice")?;
        // SAFETY: family and index 0 were requested above.
        let queue = unsafe { device.get_device_queue(queue_family, 0) };

        let allocator = gpu_allocator::vulkan::Allocator::new(&gpu_allocator::vulkan::AllocatorCreateDesc {
            instance: instance.clone(),
            device: device.clone(),
            physical_device: physical,
            debug_settings: Default::default(),
            buffer_device_address: true,
            // 32 MB shared blocks (default 256): with 4 MB+ allocations
            // dedicated, the rest are small; a block is only freed when it
            // is empty, so what stays of an area keeps the blocks it is
            // spread over. With 64 MB blocks and 8 MB+ dedicated, 1.8 GB
            // stood empty after four areas (6.1 GB held for 4.3 used).
            // `SOR_VK_BLOCK_MB` and `SOR_VK_DEDICATED_MB` set them.
            allocation_sizes: {
                let mb = sor_fast::env::var("SOR_VK_BLOCK_MB").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(32);
                gpu_allocator::AllocationSizes::new(mb << 20, mb.min(64) << 20)
            },
        })
        .map_err(|e| Error::Alloc(e.to_string()))?;

        let pci = vk::CommandPoolCreateInfo::default()
            .queue_family_index(queue_family)
            .flags(vk::CommandPoolCreateFlags::TRANSIENT | vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
        // SAFETY: valid device and create info.
        let oneshot_pool = unsafe { device.create_command_pool(&pci, None) }.ctx("vkCreateCommandPool")?;

        let info = DeviceInfo {
            name: name_of(&props.device_name),
            vendor_id: props.vendor_id,
            device_type: props.device_type,
            api_version: props.api_version,
            driver_version: props.driver_version,
            max_texture_2d: props.limits.max_image_dimension2_d,
            ray_query,
        };
        log::info!("rhi-vk: {} (Vulkan {}.{}), ray query {}, opacity micromaps {}", info.name, vk::api_version_major(info.api_version), vk::api_version_minor(info.api_version), ray_query, omm);
        crate::track::init(entry, instance, &device);
        let pipe_cache = pipe_cache::PipeCache::open(&device, &props);
        Ok(Context {
            entry: entry.clone(),
            instance: instance.clone(),
            physical,
            device,
            queue,
            queue_family,
            info,
            instance_extensions,
            device_extensions,
            allocator: Mutex::new(Some(allocator)),
            oneshot_pool: Mutex::new(oneshot_pool),
            queue_lock: Mutex::new(()),
            owns_device: true,
            buffer_device_address: true,
            robust_image_access: robust_image,
            multi_draw_indirect: multi_draw,
            opacity_micromap: omm,
            texture_compression_bc: have_base.texture_compression_bc == vk::TRUE,
            pipe_cache,
        })
    }

    /// Starts writing the compiled pipelines to disk from a thread of its
    /// own, each time none has been made for a few seconds. The thread ends
    /// with the context. Without this call they are written on drop only.
    pub fn keep_pipelines(self: &std::sync::Arc<Self>) {
        pipe_cache::start_saver(self);
    }

    /// Video memory this program holds and may hold, as the driver counts it:
    /// everything, DLSS and the driver's own included.
    fn memory_in_use(&self) -> Option<(u64, u64)> {
        // SAFETY: the physical device belongs to the instance.
        let ext = unsafe { self.instance.enumerate_device_extension_properties(self.physical) }.ok()?;
        if !ext.iter().any(|e| e.extension_name_as_c_str() == Ok(ash::ext::memory_budget::NAME)) {
            return None;
        }
        let mut b = vk::PhysicalDeviceMemoryBudgetPropertiesEXT::default();
        let mut p = vk::PhysicalDeviceMemoryProperties2::default().push_next(&mut b);
        // SAFETY: the device knows the chained structure (checked above).
        unsafe { self.instance.get_physical_device_memory_properties2(self.physical, &mut p) };
        let heaps = p.memory_properties;
        let mut sum = (0, 0);
        for (i, h) in heaps.memory_heaps[..heaps.memory_heap_count as usize].iter().enumerate() {
            if h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL) {
                sum = (sum.0 + b.heap_usage[i], sum.1 + b.heap_budget[i]);
            }
        }
        Some(sum)
    }

    /// Video memory this context's allocator holds, by allocation name
    /// (largest first, `top` lines) with the totals. Memory that SDKs
    /// (DLSS, the driver's swap chain) allocate themselves is only in
    /// the driver's own count.
    pub fn memory_report(&self, top: usize) -> String {
        let Ok(guard) = self.allocator.lock() else { return String::new() };
        let Some(al) = guard.as_ref() else { return String::new() };
        let r = al.generate_report();
        let mut by: sor_fast::HashMap<&str, (u64, u32)> = sor_fast::HashMap::new();
        for a in &r.allocations {
            let e = by.entry(a.name.as_str()).or_default();
            e.0 += a.size;
            e.1 += 1;
        }
        let mut v: Vec<_> = by.into_iter().collect();
        v.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
        let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
        let mut out = format!(
            "video memory (allocator): {:.0} MB in {} allocations, {:.0} MB in {} blocks; so far {} buffers made, {} full barriers",
            mb(r.total_allocated_bytes),
            r.allocations.len(),
            mb(r.total_capacity_bytes),
            r.blocks.len(),
            BUFFERS_MADE.load(std::sync::atomic::Ordering::Relaxed),
            BARRIERS.load(std::sync::atomic::Ordering::Relaxed),
        );
        if let Some((used, budget)) = self.memory_in_use() {
            out.push_str(&format!("\n  {:8.1} MB of {:.0} MB in use as the driver counts it (all of this program)", mb(used), mb(budget)));
        }
        for (name, (bytes, n)) in v.into_iter().take(top) {
            out.push_str(&format!("\n  {:8.1} MB {n:5}x {name}", mb(bytes)));
        }
        out
    }

    /// Waits until the GPU has finished all submitted work.
    /// Holds the queue lock: vkDeviceWaitIdle uses every queue, and another
    /// thread submitting or presenting meanwhile is a threading error
    /// (UNASSIGNED-Threading-MultipleThreads-Write, seen with DLSS feature
    /// remakes on the render thread while the main thread presented).
    pub fn wait_idle(&self) -> Result<()> {
        let _q = self.queue_lock.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: valid device; the queue is locked.
        unsafe { self.device.device_wait_idle() }.ctx("vkDeviceWaitIdle")
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        // SAFETY: waits for the GPU, then destroys what this context made,
        // children before parents. Resources made from it must be dropped
        // first (they hold a reference to it, so they are).
        unsafe {
            let _ = self.device.device_wait_idle();
            self.pipe_cache.save(&self.device);
            self.device.destroy_pipeline_cache(self.pipe_cache.raw, None);
            self.device.destroy_command_pool(*self.oneshot_pool.get_mut().unwrap(), None);
            drop(self.allocator.get_mut().unwrap().take());
            if self.owns_device {
                self.device.destroy_device(None);
                self.instance.destroy_instance(None);
            }
        }
    }
}

/// Allocations of 4 MB and up (`SOR_VK_DEDICATED_MB`) get their own device memory (dedicated):
/// in the shared 256 MB blocks a 4K target of 100-200 MB left the rest of
/// its block to small things only, and the settings test saw 18.5 GB of
/// blocks for 10 GB of allocations (paging, 1 fps). `SOR_VK_DEDICATED=0`:
/// all from the shared blocks (old).
fn dedicated_from() -> u64 {
    static V: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_VK_DEDICATED_MB").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(4) << 20)
}

fn dedicated_on() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_VK_DEDICATED").as_deref() != Ok("0"))
}

pub(crate) fn image_scheme(raw: vk::Image, size: u64) -> gpu_allocator::vulkan::AllocationScheme {
    if size >= dedicated_from() && dedicated_on() {
        gpu_allocator::vulkan::AllocationScheme::DedicatedImage(raw)
    } else {
        gpu_allocator::vulkan::AllocationScheme::GpuAllocatorManaged
    }
}

/// Buffers made and full barriers recorded (`gpu::Rec::barrier`) since the
/// device opened, for [`Context::memory_report`].
pub(crate) static BUFFERS_MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub(crate) static BARRIERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn buffer_scheme(raw: vk::Buffer, size: u64) -> gpu_allocator::vulkan::AllocationScheme {
    BUFFERS_MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if size >= dedicated_from() && dedicated_on() {
        gpu_allocator::vulkan::AllocationScheme::DedicatedBuffer(raw)
    } else {
        gpu_allocator::vulkan::AllocationScheme::GpuAllocatorManaged
    }
}
