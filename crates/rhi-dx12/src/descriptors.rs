//! Descriptor heaps: CPU-only heaps for render target, depth and staging
//! views (one slot each, free list), and the two shader-visible heaps that
//! every command list of this crate binds (views: ranges handed to
//! descriptor pools; samplers: one global slot per sampler, which naga's
//! HLSL indexes directly).

use crate::{DxCtx, Error, Result};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use windows::Win32::Graphics::Direct3D12::*;

/// A heap of single slots.
pub(crate) struct SlotHeap {
    pub heap: ID3D12DescriptorHeap,
    pub cpu_start: usize,
    pub gpu_start: u64,
    pub inc: u32,
    cap: u32,
    state: Mutex<(u32, Vec<u32>)>,
    name: &'static str,
}

impl SlotHeap {
    pub fn new(device: &ID3D12Device, kind: D3D12_DESCRIPTOR_HEAP_TYPE, cap: u32, shader_visible: bool, name: &'static str) -> Result<Self> {
        let desc = D3D12_DESCRIPTOR_HEAP_DESC {
            Type: kind,
            NumDescriptors: cap,
            Flags: if shader_visible { D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE } else { D3D12_DESCRIPTOR_HEAP_FLAG_NONE },
            NodeMask: 0,
        };
        // SAFETY: valid device and description.
        let heap: ID3D12DescriptorHeap = unsafe { device.CreateDescriptorHeap(&desc) }.ctx("CreateDescriptorHeap")?;
        // SAFETY: plain queries on live objects.
        let (cpu_start, gpu_start, inc) = unsafe {
            (
                heap.GetCPUDescriptorHandleForHeapStart().ptr,
                if shader_visible { heap.GetGPUDescriptorHandleForHeapStart().ptr } else { 0 },
                device.GetDescriptorHandleIncrementSize(kind),
            )
        };
        Ok(SlotHeap { heap, cpu_start, gpu_start, inc, cap, state: Mutex::new((0, Vec::new())), name })
    }

    pub fn alloc(&self) -> Result<u32> {
        let mut s = self.state.lock().unwrap();
        if let Some(i) = s.1.pop() {
            return Ok(i);
        }
        if s.0 >= self.cap {
            return Err(Error::Descriptors(self.name));
        }
        s.0 += 1;
        Ok(s.0 - 1)
    }

    pub fn free(&self, i: u32) {
        self.state.lock().unwrap().1.push(i);
    }

    pub fn cpu(&self, i: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.cpu_start + (i * self.inc) as usize }
    }

    pub fn gpu(&self, i: u32) -> D3D12_GPU_DESCRIPTOR_HANDLE {
        D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.gpu_start + (i * self.inc) as u64 }
    }
}

/// A shader-visible heap handed out in contiguous ranges (first fit).
pub(crate) struct RangeHeap {
    pub heap: ID3D12DescriptorHeap,
    pub cpu_start: usize,
    pub gpu_start: u64,
    pub inc: u32,
    /// Free ranges (start, len), sorted by start.
    free: Mutex<Vec<(u32, u32)>>,
}

impl RangeHeap {
    pub fn new(device: &ID3D12Device, cap: u32) -> Result<Self> {
        let s = SlotHeap::new(device, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, cap, true, "shader-visible view")?;
        Ok(RangeHeap { heap: s.heap, cpu_start: s.cpu_start, gpu_start: s.gpu_start, inc: s.inc, free: Mutex::new(vec![(0, cap)]) })
    }

    pub fn alloc(&self, n: u32) -> Result<u32> {
        let mut f = self.free.lock().unwrap();
        let i = f.iter().position(|r| r.1 >= n).ok_or(Error::Descriptors("shader-visible view"))?;
        let start = f[i].0;
        f[i].0 += n;
        f[i].1 -= n;
        if f[i].1 == 0 {
            f.remove(i);
        }
        Ok(start)
    }

    /// (slots free, slots of the largest free range), for diagnostics.
    pub fn room(&self) -> (u32, u32) {
        let f = self.free.lock().unwrap();
        (f.iter().map(|r| r.1).sum(), f.iter().map(|r| r.1).max().unwrap_or(0))
    }

    pub fn free(&self, start: u32, n: u32) {
        let mut f = self.free.lock().unwrap();
        let at = f.partition_point(|r| r.0 < start);
        f.insert(at, (start, n));
        // Merge with neighbours.
        if at + 1 < f.len() && f[at].0 + f[at].1 == f[at + 1].0 {
            f[at].1 += f[at + 1].1;
            f.remove(at + 1);
        }
        if at > 0 && f[at - 1].0 + f[at - 1].1 == f[at].0 {
            f[at - 1].1 += f[at].1;
            f.remove(at);
        }
    }

    pub fn cpu(&self, i: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.cpu_start + (i * self.inc) as usize }
    }

    pub fn gpu(&self, i: u32) -> D3D12_GPU_DESCRIPTOR_HANDLE {
        D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.gpu_start + (i * self.inc) as u64 }
    }
}

/// Slots of the shader-visible view heap: every table of every renderer on
/// the device (sor-gpu's bind groups, the native renderer, ray tracing)
/// comes out of these. Every Direct3D 12 device takes 1,000,000 (resource
/// binding tier 1); a slot is 32 bytes on NVIDIA and AMD.
pub(crate) const VIEWS: u32 = 1_000_000;

/// What the view heap's ranges were handed out for ([`Heaps::views_by`]).
#[derive(Clone, Copy)]
pub(crate) enum ViewUse {
    /// `pipeline::DescriptorPool`.
    Pool,
    /// `gpu::Table` (sor-gpu's bind groups).
    Table,
    /// `rt::ViewRange` (ray tracing).
    Range,
}

/// All heaps of a context.
pub(crate) struct Heaps {
    pub rtv: SlotHeap,
    pub dsv: SlotHeap,
    /// CPU-only SRV/UAV/CBV slots: resources keep their views here, and
    /// descriptor sets copy them into `views`.
    pub staging: SlotHeap,
    pub views: RangeHeap,
    /// Slots held, by [`ViewUse`] (diagnostics).
    views_by: [AtomicU32; 3],
    pub samplers: SlotHeap,
}

impl Heaps {
    pub fn new(device: &ID3D12Device) -> Result<Self> {
        Ok(Heaps {
            rtv: SlotHeap::new(device, D3D12_DESCRIPTOR_HEAP_TYPE_RTV, 8192, false, "render target")?,
            dsv: SlotHeap::new(device, D3D12_DESCRIPTOR_HEAP_TYPE_DSV, 2048, false, "depth")?,
            staging: SlotHeap::new(device, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, 1 << 17, false, "staging view")?,
            views: RangeHeap::new(device, VIEWS)?,
            views_by: Default::default(),
            samplers: SlotHeap::new(device, D3D12_DESCRIPTOR_HEAP_TYPE_SAMPLER, crate::shader::SAMPLER_HEAP_SIZE, true, "sampler")?,
        })
    }

    /// `n` slots of the view heap in a row, for `of`.
    pub fn take_views(&self, n: u32, of: ViewUse) -> Result<u32> {
        let start = self.views.alloc(n)?;
        self.views_by[of as usize].fetch_add(n, Ordering::Relaxed);
        Ok(start)
    }

    pub fn give_views(&self, start: u32, n: u32, of: ViewUse) {
        self.views.free(start, n);
        self.views_by[of as usize].fetch_sub(n, Ordering::Relaxed);
    }

    /// Slots held as (pools, tables, ranges).
    pub fn views_held(&self) -> [u32; 3] {
        [0, 1, 2].map(|i| self.views_by[i].load(Ordering::Relaxed))
    }
}
