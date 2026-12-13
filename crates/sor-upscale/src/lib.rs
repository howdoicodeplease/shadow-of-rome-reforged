//! Vendor upscalers for the native renderer, behind Cargo features.
//!
//! - `dlss`: NVIDIA DLSS through NGX on wgpu's Vulkan backend (`dlss.rs`,
//!   declarations in `ngx.rs`). First version: DLAA (DLSS at the screen's
//!   own resolution) or Super Resolution (render below the output).
//!
//! Without features every entry point reports "not built", so the
//! renderer falls back to its own TAA, and this crate has no unsafe code.

#[cfg(feature = "dlss")]
mod ngx;
#[cfg(feature = "dlss")]
mod dlss;

#[cfg(feature = "dlss")]
pub use dlss::{create_instance, device_extensions, instance_extensions, Dlss, Inputs, Sdk};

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
    pub fn create_instance(_desc: &wgpu::InstanceDescriptor) -> Option<wgpu::Instance> {
        None
    }
    pub fn device_extensions(_adapter: &wgpu::Adapter) -> Vec<&'static CStr> {
        Vec::new()
    }

    pub struct Sdk;
    impl Sdk {
        pub fn new(_device: &wgpu::Device) -> Result<Arc<Mutex<Sdk>>, String> {
            Err(NOT_BUILT.into())
        }
    }

    pub struct Inputs<'a> {
        pub color: &'a wgpu::TextureView,
        pub depth: &'a wgpu::TextureView,
        pub motion: &'a wgpu::TextureView,
        pub output: &'a wgpu::TextureView,
        pub jitter: [f32; 2],
        pub mv_scale: [f32; 2],
        pub base: [u32; 2],
        pub render: [u32; 2],
        pub reset: bool,
    }

    pub struct Dlss;
    impl Dlss {
        pub fn new(_sdk: &Arc<Mutex<Sdk>>, _queue: &wgpu::Queue, _render: [u32; 2], _out: [u32; 2], _quality: i32) -> Result<Self, String> {
            Err(NOT_BUILT.into())
        }
        pub fn size(&self) -> ([u32; 2], [u32; 2], i32) {
            ([0, 0], [0, 0], 0)
        }
        pub fn evaluate(&mut self, _enc: &mut wgpu::CommandEncoder, _i: &Inputs) -> Result<wgpu::CommandBuffer, String> {
            Err(NOT_BUILT.into())
        }
    }
}

#[cfg(not(feature = "dlss"))]
pub use stub::*;
