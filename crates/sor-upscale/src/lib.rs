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
//! Without features every entry point reports "not built", so the
//! renderer falls back to its own TAA, and this crate runs no unsafe code
//! (the Ray Reconstruction stubs keep the real `unsafe fn` signatures).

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
        pub fn new(_sdk: &Arc<Mutex<Sdk>>, _queue: &gpu::Queue, _render: [u32; 2], _out: [u32; 2], _quality: i32) -> Result<Self, String> {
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
