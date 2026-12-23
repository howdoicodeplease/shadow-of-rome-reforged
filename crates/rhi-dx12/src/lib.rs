//! Direct3D 12 backend for the native renderer, on the `windows` crate.
//!
//! The twin of `rhi-vk`: the same modules, type names and conventions, so a
//! pass is written the same way for both (`docs/native/PLAN.md`, "Backend
//! choice"). It owns the device and queue, so the vendor SDKs (DLSS /
//! Streamline, FSR, XeSS, frame generation, DirectStorage) get the raw
//! handles they need, and DXR ray tracing has a home.
//!
//! Conventions shared with `rhi-vk` and the wgpu backend:
//! - Shaders are WGSL, translated by naga ([`shader`]); registers follow
//!   naga's defaults (see [`shader`]).
//! - Clip space is wgpu's (y up, depth 0..1), which is D3D's own, so no
//!   viewport flip is needed here. `front_ccw` means counter-clockwise in
//!   that clip space, as in wgpu.
//! - Image rows go top to bottom, like wgpu.
//!
//! Only the shader translation builds on other platforms; everything that
//! touches D3D12 is `cfg(windows)`.
//!
//! Safety: every `unsafe` block is a D3D12/DXGI call or a COM pointer
//! handover. The rules this crate keeps: objects are released after the GPU
//! is done with them ([`Context::wait_idle`], or a frame fence), descriptors
//! are written only while no command list that reads them is in flight, and
//! all descriptor structs outlive the call that reads them.

pub mod shader;
pub mod pso_cache;
pub mod rt;

/// Process scheduling for the game (power throttling, timer): Windows
/// calls that need `unsafe`, kept here with the crate's other OS calls.
#[cfg(windows)]
pub mod sched;
#[cfg(windows)]
pub mod cmd;
#[cfg(windows)]
pub mod gpu;
#[cfg(windows)]
mod descriptors;
#[cfg(windows)]
pub mod pipeline;
#[cfg(windows)]
pub mod resource;
#[cfg(windows)]
pub mod swapchain;

#[cfg(windows)]
mod context;
#[cfg(windows)]
pub use context::*;

#[cfg(windows)]
pub use windows;

/// Errors from this crate.
#[derive(Debug)]
pub enum Error {
    /// A D3D12 or DXGI call failed.
    Dx(&'static str, String),
    /// No adapter has what the renderer needs.
    NoDevice(String),
    /// Memory allocation failed.
    Alloc(String),
    /// A shader did not translate or compile.
    Shader(String),
    /// Ran out of descriptors.
    Descriptors(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Dx(what, e) => write!(f, "{what}: {e}"),
            Error::NoDevice(e) => write!(f, "no suitable D3D12 adapter: {e}"),
            Error::Alloc(e) => write!(f, "allocation: {e}"),
            Error::Shader(e) => write!(f, "shader: {e}"),
            Error::Descriptors(h) => write!(f, "out of {h} descriptors"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(windows)]
pub(crate) trait DxCtx<T> {
    fn ctx(self, what: &'static str) -> Result<T>;
}

#[cfg(windows)]
impl<T> DxCtx<T> for windows::core::Result<T> {
    fn ctx(self, what: &'static str) -> Result<T> {
        self.map_err(|e| Error::Dx(what, e.to_string()))
    }
}

/// How to open the device.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Turn on the D3D12 debug layer (needs the Graphics Tools optional
    /// Windows feature).
    pub validation: bool,
    /// Prefer this adapter by name (substring, any case), e.g. "5080".
    pub prefer: Option<String>,
}

/// What the chosen device is.
#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub name: String,
    pub vendor_id: u32,
    /// Dedicated video memory in bytes.
    pub video_memory: u64,
    /// Highest shader model 6 minor version the device runs (6.x), 0 if
    /// only 5.1.
    pub shader_model_minor: u8,
    /// DXR tier: 0 none, 10 = 1.0, 11 = 1.1 (inline ray queries).
    pub raytracing_tier: u32,
    /// The device can trace rays from any shader (DXR 1.1 ray queries).
    pub ray_query: bool,
    /// Mesh shader tier: 0 none, 10 = 1.0.
    pub mesh_shader_tier: u32,
    /// Enhanced barriers are supported (D3D12 options 12).
    pub enhanced_barriers: bool,
}
