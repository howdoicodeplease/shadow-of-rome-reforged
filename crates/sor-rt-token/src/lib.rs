//! wgpu 31 keeps acceleration structures and ray queries behind
//! `Features::EXPERIMENTAL_RAY_QUERY`, and a device only accepts an
//! experimental feature together with an [`wgpu::ExperimentalFeatures`]
//! token whose constructor is `unsafe` (the caller acknowledges that the API
//! may still have bugs). Everything else in the ray tracing path is safe
//! Rust; this crate holds that single call so `sor-native` and `sor-render`
//! keep `#![forbid(unsafe_code)]`.

/// The features a device needs for the ray tracing path.
pub const FEATURES: wgpu::Features = wgpu::Features::EXPERIMENTAL_RAY_QUERY;

/// Whether an adapter can run the ray tracing path at all.
pub fn supported(adapter: &wgpu::Adapter) -> bool {
    adapter.features().contains(FEATURES)
}

/// Raises the ray tracing limits in `base` to what the adapter offers (they
/// are zero by default, which forbids creating any acceleration structure).
pub fn limits(adapter: &wgpu::Adapter, mut base: wgpu::Limits) -> wgpu::Limits {
    let have = adapter.limits();
    base.max_blas_primitive_count = have.max_blas_primitive_count;
    base.max_blas_geometry_count = have.max_blas_geometry_count;
    base.max_tlas_instance_count = have.max_tlas_instance_count;
    base.max_acceleration_structures_per_shader_stage = have.max_acceleration_structures_per_shader_stage;
    base
}

/// The opt-in token for `DeviceDescriptor::experimental_features`. Pass it
/// only when [`supported`] is true and ray tracing is switched on; a device
/// made without it behaves exactly as before.
pub fn experimental() -> wgpu::ExperimentalFeatures {
    // SAFETY: the contract is an acknowledgement, not a memory invariant:
    // wgpu's experimental APIs may contain bugs. The ray tracing path is
    // optional, off in the Original preset, and covered by GPU tests.
    unsafe { wgpu::ExperimentalFeatures::enabled() }
}

/// The Vulkan extensions behind NVIDIA's RTX Mega Geometry.
pub const MEGA_GEOMETRY_EXTENSIONS: [&str; 2] = ["VK_NV_cluster_acceleration_structure", "VK_NV_partitioned_acceleration_structure"];

/// What the driver says about RTX Mega Geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MegaGeometry {
    /// Cluster acceleration structures (many small clusters under one BLAS).
    pub clusters: bool,
    /// Partitioned top level (cheap updates of huge instance counts).
    pub partitioned_tlas: bool,
}

/// Asks the adapter's driver whether it offers the Mega Geometry
/// extensions. False on anything but Vulkan on a recent NVIDIA driver.
///
/// This only reports. wgpu 31 cannot build or bind cluster acceleration
/// structures, so using them needs the raw Vulkan backend (rhi-vk); until
/// then `sor_native::rt::ClusterLod` gives the same detail selection through
/// ordinary acceleration structures on every GPU.
pub fn mega_geometry(adapter: &wgpu::Adapter) -> MegaGeometry {
    // SAFETY: the hal adapter is only read (its instance and physical device
    // handles), nothing is created or destroyed, and the guard is dropped
    // before returning.
    let names: Vec<String> = unsafe {
        let Some(hal) = adapter.as_hal::<wgpu::hal::api::Vulkan>() else { return MegaGeometry::default() };
        let instance = hal.shared_instance().raw_instance();
        match instance.enumerate_device_extension_properties(hal.raw_physical_device()) {
            Ok(list) => list.iter().filter_map(|e| e.extension_name_as_c_str().ok()).map(|n| n.to_string_lossy().into_owned()).collect(),
            Err(_) => Vec::new(),
        }
    };
    let has = |name: &str| names.iter().any(|n| n == name);
    MegaGeometry { clusters: has(MEGA_GEOMETRY_EXTENSIONS[0]), partitioned_tlas: has(MEGA_GEOMETRY_EXTENSIONS[1]) }
}
