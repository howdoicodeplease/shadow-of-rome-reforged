//! What AMD FSR (`ffx.rs`) and Intel XeSS (`xess.rs`) share: the frame
//! they are given, finding their libraries next to the game, and handing
//! sor-gpu textures to them as raw Vulkan images.
//!
//! Both SDKs ship as prebuilt Windows libraries that the game loads at run
//! time (`libloading`), so building needs no SDK and a missing library just
//! means "not available" (the renderer then uses its own FSR 1 / TAA).
//! Under Proton (Steam Deck) the Windows libraries run on the Linux Vulkan
//! driver like the rest of the game.

use std::path::{Path, PathBuf};

use ash::vk;

/// The textures and numbers of one upscale.
pub struct Frame<'a> {
    pub color: &'a gpu::TextureView,
    /// Depth, larger = nearer (the GS convention).
    pub depth: &'a gpu::TextureView,
    /// Last frame minus this one; `mv_scale` turns them into render pixels.
    pub motion: &'a gpu::TextureView,
    /// Output (made with `STORAGE_BINDING`).
    pub output: &'a gpu::TextureView,
    /// This frame's sub-pixel jitter, in render pixels.
    pub jitter: [f32; 2],
    pub mv_scale: [f32; 2],
    /// The rendered rectangle in `color`, `depth` and `motion`.
    pub base: [u32; 2],
    pub render: [u32; 2],
    pub reset: bool,
    /// Time since the last upscaled frame, milliseconds.
    pub frame_ms: f32,
    /// Vertical field of view, radians.
    pub fov_y: f32,
}

/// Folders searched for an SDK's libraries: `SOR_<NAME>_DLLS`, the exe's
/// folder, then `<sdk>` folders in it and up to four folders above it
/// (the game folder's `fsr-sdk\`, `xess-sdk\` when run from `target\`).
pub(crate) fn search_dirs(env: &str, sdk: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(d) = std::env::var_os(env) {
        out.push(PathBuf::from(d));
    }
    if let Some(exe) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        out.push(exe.clone());
        let mut dir = Some(exe.as_path());
        for _ in 0..5 {
            let Some(d) = dir else { break };
            out.push(d.join(sdk));
            out.push(d.join(sdk).join("bin"));
            dir = d.parent();
        }
    }
    out
}

/// The first `name` in `dirs` that exists.
pub(crate) fn find(dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    dirs.iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// A sor-gpu texture as Vulkan sees it.
#[derive(Clone, Copy)]
pub(crate) struct VkImage {
    pub image: vk::Image,
    pub view: vk::ImageView,
    pub format: vk::Format,
    pub width: u32,
    pub height: u32,
    pub depth: bool,
    pub storage: bool,
}

impl VkImage {
    pub fn of(view: &gpu::TextureView) -> Self {
        let tex = view.texture();
        VkImage {
            image: tex.raw_vk(),
            view: view.raw_vk(),
            format: tex.raw_vk_format(),
            width: tex.width(),
            height: tex.height(),
            depth: tex.format().is_depth_stencil_format(),
            storage: tex.usage().contains(gpu::TextureUsages::STORAGE_BINDING),
        }
    }

    pub fn aspect(&self) -> vk::ImageAspectFlags {
        if self.depth { vk::ImageAspectFlags::DEPTH } else { vk::ImageAspectFlags::COLOR }
    }

    pub fn range(&self) -> vk::ImageSubresourceRange {
        vk::ImageSubresourceRange { aspect_mask: self.aspect(), base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 }
    }
}

/// Moves `images` between layouts, waiting for all earlier work (sor-gpu
/// keeps every image in `GENERAL`; the SDKs want their inputs in
/// `SHADER_READ_ONLY_OPTIMAL`).
pub(crate) fn layouts(ctx: &rhi_vk::Context, cb: vk::CommandBuffer, images: &[VkImage], from: vk::ImageLayout, to: vk::ImageLayout) {
    let barriers: Vec<vk::ImageMemoryBarrier> = images
        .iter()
        .map(|i| {
            vk::ImageMemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
                .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
                .old_layout(from)
                .new_layout(to)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(i.image)
                .subresource_range(i.range())
        })
        .collect();
    // SAFETY: `cb` is recording (sor-gpu's `record_vk`), the images are
    // alive (the caller keeps them until the work has run).
    unsafe {
        ctx.device.cmd_pipeline_barrier(
            cb,
            vk::PipelineStageFlags::ALL_COMMANDS,
            vk::PipelineStageFlags::ALL_COMMANDS,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &barriers,
        );
    }
}

/// A full memory barrier inside a `record_vk` block.
pub(crate) fn full_barrier(ctx: &rhi_vk::Context, cb: vk::CommandBuffer) {
    let mb = vk::MemoryBarrier::default()
        .src_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
        .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE);
    // SAFETY: as `layouts`.
    unsafe {
        ctx.device.cmd_pipeline_barrier(cb, vk::PipelineStageFlags::ALL_COMMANDS, vk::PipelineStageFlags::ALL_COMMANDS, vk::DependencyFlags::empty(), &[mb], &[], &[]);
    }
}

/// Keeps `views`' textures alive until `enc`'s commands have run.
pub(crate) fn keep(enc: &mut gpu::CommandEncoder, views: &[&gpu::TextureView]) {
    for v in views {
        enc.keep_alive(v.keep_alive());
    }
}

/// Direct3D 12 side: sor-gpu textures rest in `DIRECT_QUEUE_COMMON`
/// (enhanced barriers); the vendor SDKs use legacy resource states. Around
/// a vendor call: Rest -> COMMON (enhanced), legacy COMMON ->
/// NON_PIXEL_SHADER_RESOURCE (inputs) / UNORDERED_ACCESS (output), and back;
/// then sor-gpu's descriptor heaps again.
#[cfg(windows)]
pub(crate) mod dx {
    use std::mem::ManuallyDrop;

    use rhi_dx12::gpu::Layout;
    use rhi_dx12::windows::Win32::Graphics::Direct3D12::*;

    pub fn raw(v: &gpu::TextureView) -> Result<ID3D12Resource, String> {
        v.texture().raw_dx12().ok_or_else(|| "not a Direct3D 12 texture".to_string())
    }

    fn transition(r: &ID3D12Resource, from: D3D12_RESOURCE_STATES, to: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
        D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                    // SAFETY: a borrowed COM pointer that is never released
                    // (ManuallyDrop); the caller keeps `r` alive.
                    pResource: unsafe { std::mem::transmute_copy(r) },
                    Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    StateBefore: from,
                    StateAfter: to,
                }),
            },
        }
    }

    /// Records `f` (given the raw command list) with `ins` readable and
    /// `out` writable in legacy states.
    pub fn around(enc: &mut gpu::CommandEncoder, ins: &[ID3D12Resource], out: &ID3D12Resource, f: impl FnOnce(*mut std::ffi::c_void)) {
        use rhi_dx12::windows::core::Interface;
        enc.record_dx12(|ctx, cmd| {
            let all: Vec<&ID3D12Resource> = ins.iter().chain(std::iter::once(out)).collect();
            let to: Vec<_> = all.iter().map(|r| (*r, None, Layout::Rest, Layout::Common)).collect();
            rhi_dx12::gpu::layouts_on(&cmd.list, &to);
            let state = |i: usize| if i < ins.len() { D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE } else { D3D12_RESOURCE_STATE_UNORDERED_ACCESS };
            let go: Vec<_> = all.iter().enumerate().map(|(i, r)| transition(r, D3D12_RESOURCE_STATE_COMMON, state(i))).collect();
            // SAFETY: the list is recording; the resources are alive (the
            // caller keeps them until the list has run).
            unsafe { cmd.list.ResourceBarrier(&go) };
            f(cmd.list.as_raw());
            let back: Vec<_> = all.iter().enumerate().map(|(i, r)| transition(r, state(i), D3D12_RESOURCE_STATE_COMMON)).collect();
            // SAFETY: as above.
            unsafe { cmd.list.ResourceBarrier(&back) };
            let rest: Vec<_> = all.iter().map(|r| (*r, None, Layout::Common, Layout::Rest)).collect();
            rhi_dx12::gpu::layouts_on(&cmd.list, &rest);
            rhi_dx12::gpu::Rec { ctx, list: &cmd.list }.heaps();
        });
    }
}
