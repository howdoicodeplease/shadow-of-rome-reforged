//! Vendor upscalers for the native renderer, behind Cargo features.
//!
//! - `dlss`: NVIDIA DLSS through NGX on our Vulkan backend (sor-gpu) (`dlss.rs`,
//!   declarations in `ngx.rs`). First version: DLAA (DLSS at the screen's
//!   own resolution) or Super Resolution (render below the output).
//!
//! - `dlss` also: DLSS Ray Reconstruction (denoise + upscale of ray-traced
//!   frames) on raw Vulkan / D3D12 handles (`rr.rs`, declarations in
//!   `ngx_rr.rs`), re-exported at the crate root.
//!
//! - Always: AMD FSR 4 / 3.1 (`ffx.rs`) and Intel XeSS (`xess.rs`) on our
//!   Vulkan device, through their prebuilt libraries loaded at run time
//!   (no SDK needed to build; `vendor.rs` holds what they share).
//!
//! Without the `dlss` feature DLSS reports "not built", so the renderer
//! falls back to its own TAA (the Ray Reconstruction stubs keep the real
//! `unsafe fn` signatures).

#[cfg(feature = "dlss")]
mod ngx;
// Compiled in tests without the feature too: layout and header checks.
#[cfg(any(feature = "dlss", test))]
mod ngx_rr;
pub mod rr;
#[cfg(feature = "dlss")]
mod dlss;

#[cfg(feature = "dlss")]
pub use dlss::{device_extensions, instance_extensions, Dlss, Inputs, Sdk};

pub use rr::*;

/// Whether DLSS and Ray Reconstruction give a feature's video memory back when
/// it is released. NGX's own default keeps it for the next feature, so
/// every size left behind (a menu, a window, another preset) stayed
/// allocated until the game closed. `SOR_DLSS_KEEP_MEMORY=1`: NGX's default.
#[cfg(feature = "dlss")]
pub(crate) fn free_on_release() -> bool {
    !std::env::var("SOR_DLSS_KEEP_MEMORY").is_ok_and(|v| v.trim() == "1")
}

mod vendor;
pub mod ffx;
pub mod xess;
pub use vendor::Frame;

/// Instance extensions every built-in upscaler needs (DLSS when built,
/// XeSS when its library is there), for making the Vulkan instance.
pub fn upscaler_instance_extensions() -> Vec<&'static std::ffi::CStr> {
    let mut out = if DLSS_BUILT { instance_extensions() } else { Vec::new() };
    for e in xess::instance_extensions() {
        if !out.contains(&e) {
            out.push(e);
        }
    }
    out
}

/// Device extensions every built-in upscaler needs on `pd` (for
/// `rhi_vk::Options::extra_device_extensions`; missing ones are skipped).
pub fn upscaler_device_extensions(instance: &rhi_vk::ash::Instance, pd: rhi_vk::ash::vk::PhysicalDevice) -> Vec<&'static std::ffi::CStr> {
    let mut out = if DLSS_BUILT { device_extensions(instance, pd) } else { Vec::new() };
    for e in xess::device_extensions(instance, pd) {
        if !out.contains(&e) {
            out.push(e);
        }
    }
    out
}

/// Device features the upscalers need (`rhi_vk::Options::extra_device_features`).
///
/// # Safety
/// As [`xess::device_features`].
pub unsafe fn upscaler_device_features(instance: &rhi_vk::ash::Instance, pd: rhi_vk::ash::vk::PhysicalDevice, features: *mut std::ffi::c_void) {
    // SAFETY: the caller's contract.
    unsafe { xess::device_features(instance, pd, features) }
}

/// Whether this build has DLSS.
pub const DLSS_BUILT: bool = cfg!(feature = "dlss");

#[cfg(not(feature = "dlss"))]
mod stub {
    use std::ffi::CStr;
    use std::sync::{Arc, Mutex};

    const NOT_BUILT: &str = "this build has no DLSS (Cargo feature dlss)";

    pub fn instance_extensions() -> Vec<&'static CStr> {
        Vec::new()
    }
    pub fn device_extensions(_instance: &rhi_vk::ash::Instance, _pd: rhi_vk::ash::vk::PhysicalDevice) -> Vec<&'static CStr> {
        Vec::new()
    }

    pub struct Sdk;
    impl Sdk {
        pub fn new(_device: &gpu::Device) -> Result<Arc<Mutex<Sdk>>, String> {
            Err(NOT_BUILT.into())
        }
    }

    pub struct Inputs<'a> {
        pub color: &'a gpu::TextureView,
        pub depth: &'a gpu::TextureView,
        pub motion: &'a gpu::TextureView,
        pub output: &'a gpu::TextureView,
        pub jitter: [f32; 2],
        pub mv_scale: [f32; 2],
        pub base: [u32; 2],
        pub render: [u32; 2],
        pub reset: bool,
    }

    pub struct Dlss;
    impl Dlss {
        pub fn new(_sdk: &Arc<Mutex<Sdk>>, _queue: &gpu::Queue, _render: [u32; 2], _out: [u32; 2], _quality: i32, _hdr: bool) -> Result<Self, String> {
            Err(NOT_BUILT.into())
        }
        pub fn size(&self) -> ([u32; 2], [u32; 2], i32) {
            ([0, 0], [0, 0], 0)
        }
        pub fn evaluate(&mut self, _enc: &mut gpu::CommandEncoder, _i: &Inputs) -> Result<gpu::CommandBuffer, String> {
            Err(NOT_BUILT.into())
        }
    }
}

#[cfg(not(feature = "dlss"))]
pub use stub::*;
