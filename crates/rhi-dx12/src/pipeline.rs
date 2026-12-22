//! Graphics and compute pipelines, root signatures built from descriptor
//! set layouts, and descriptor pools.
//!
//! A pipeline's root signature, in order: the push constants (root
//! constants at `b0, space254`), the global sampler heap (one table, read by
//! naga's `nagaSamplerHeap` arrays), then one descriptor table per set,
//! whose ranges put `@binding(b)` of set `g` at register `b`, space `g`
//! (see [`crate::shader`]).

use crate::resource::{Buffer, Image, Sampler};
use crate::shader::{Shader, IMMEDIATES_SPACE, SAMPLER_HEAP_SIZE, SAMPLER_INDEX_SPACE};
use crate::{Context, DxCtx, Error, Result};
use gpu_allocator::MemoryLocation;
use std::sync::{Arc, Mutex};
use windows::core::PCSTR;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

/// What a binding is, as the WGSL declares it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `var<uniform>` (constant buffer view).
    Uniform,
    /// `var<storage, read>` (raw buffer, shader resource view).
    StorageRead,
    /// `var<storage, read_write>` (raw buffer, unordered access view).
    Storage,
    /// `texture_2d` and friends.
    Texture,
    /// `texture_storage_2d`.
    StorageTexture,
    /// `sampler`.
    Sampler,
    /// `sampler_comparison`.
    ComparisonSampler,
    /// `var<uniform>` bound as a root constant buffer view: no table
    /// entry, its GPU address set per draw (`Pipeline::bind_root`), as
    /// Vulkan's dynamic uniform buffers. The address must be a multiple of
    /// 256.
    UniformRoot,
    /// `var<storage, read>` bound as a root shader resource view (raw
    /// buffer, address set per draw). The shader must not take its
    /// `arrayLength`: a root view has no size.
    StorageReadRoot,
}

impl Kind {
    fn is_sampler(self) -> bool {
        matches!(self, Kind::Sampler | Kind::ComparisonSampler)
    }

    /// Bound in the root signature itself, not in the set's table.
    pub fn is_root(self) -> bool {
        matches!(self, Kind::UniformRoot | Kind::StorageReadRoot)
    }

    fn range(self) -> D3D12_DESCRIPTOR_RANGE_TYPE {
        match self {
            Kind::Uniform => D3D12_DESCRIPTOR_RANGE_TYPE_CBV,
            Kind::StorageRead | Kind::Texture => D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            Kind::Storage | Kind::StorageTexture => D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
            Kind::Sampler | Kind::ComparisonSampler => D3D12_DESCRIPTOR_RANGE_TYPE_SAMPLER,
            Kind::UniformRoot | Kind::StorageReadRoot => unreachable!("root views have no table range"),
        }
    }
}

/// One binding of a descriptor set.
#[derive(Clone, Copy, Debug)]
pub struct Binding {
    pub binding: u32,
    pub kind: Kind,
    pub count: u32,
}

/// A descriptor set layout: where each binding sits in the set's table.
pub struct SetLayout {
    pub bindings: Vec<Binding>,
    /// (binding, offset in the table) of each non-sampler binding.
    offsets: Vec<(u32, u32)>,
    /// Descriptors in the table (views, plus the sampler index buffer).
    pub table_len: u32,
    /// Entries of the sampler index buffer (highest sampler binding + 1), 0
    /// if the set has no samplers.
    pub sampler_slots: u32,
}

impl SetLayout {
    pub fn new(_ctx: &Arc<Context>, bindings: &[Binding]) -> Result<Self> {
        let mut offsets = Vec::new();
        let mut n = 0;
        let mut sampler_slots = 0;
        for b in bindings {
            if b.kind.is_root() {
                continue;
            }
            if b.kind.is_sampler() {
                sampler_slots = sampler_slots.max(b.binding + b.count.max(1));
            } else {
                offsets.push((b.binding, n));
                n += b.count.max(1);
            }
        }
        if sampler_slots > 0 {
            n += 1;
        }
        Ok(SetLayout { bindings: bindings.to_vec(), offsets, table_len: n, sampler_slots })
    }

    fn offset_of(&self, binding: u32) -> u32 {
        self.offsets
            .iter()
            .find(|o| o.0 == binding)
            .unwrap_or_else(|| panic!("rhi-dx12: no view binding {binding} in this layout"))
            .1
    }

    /// The ranges of this set's table when it is set `space` of a pipeline.
    fn ranges(&self, space: u32) -> Vec<D3D12_DESCRIPTOR_RANGE> {
        let mut r: Vec<D3D12_DESCRIPTOR_RANGE> = self
            .bindings
            .iter()
            .filter(|b| !b.kind.is_sampler() && !b.kind.is_root())
            .map(|b| D3D12_DESCRIPTOR_RANGE {
                RangeType: b.kind.range(),
                NumDescriptors: b.count.max(1),
                BaseShaderRegister: b.binding,
                RegisterSpace: space,
                OffsetInDescriptorsFromTableStart: self.offset_of(b.binding),
            })
            .collect();
        if self.sampler_slots > 0 {
            r.push(D3D12_DESCRIPTOR_RANGE {
                RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
                NumDescriptors: 1,
                BaseShaderRegister: space,
                RegisterSpace: SAMPLER_INDEX_SPACE as u32,
                OffsetInDescriptorsFromTableStart: self.table_len - 1,
            });
        }
        r
    }
}

/// Blending of one colour target.
#[derive(Clone, Copy, Debug)]
pub struct Blend {
    pub src: D3D12_BLEND,
    pub dst: D3D12_BLEND,
    pub op: D3D12_BLEND_OP,
    pub src_alpha: D3D12_BLEND,
    pub dst_alpha: D3D12_BLEND,
    pub op_alpha: D3D12_BLEND_OP,
}

impl Blend {
    /// Straight alpha over.
    pub const ALPHA: Blend = Blend {
        src: D3D12_BLEND_SRC_ALPHA,
        dst: D3D12_BLEND_INV_SRC_ALPHA,
        op: D3D12_BLEND_OP_ADD,
        src_alpha: D3D12_BLEND_ONE,
        dst_alpha: D3D12_BLEND_INV_SRC_ALPHA,
        op_alpha: D3D12_BLEND_OP_ADD,
    };
}

/// Write mask with every channel on.
pub const WRITE_ALL: u8 = D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8;

/// One colour target of a pipeline.
#[derive(Clone, Copy, Debug)]
pub struct ColorTarget {
    pub format: DXGI_FORMAT,
    pub blend: Option<Blend>,
    pub write: u8,
}

/// Depth testing.
#[derive(Clone, Copy, Debug)]
pub struct Depth {
    pub format: DXGI_FORMAT,
    pub test: bool,
    pub write: bool,
    pub compare: D3D12_COMPARISON_FUNC,
}

/// One vertex buffer's layout.
#[derive(Clone, Debug)]
pub struct VertexBuffer {
    pub stride: u32,
    pub per_instance: bool,
    /// (location, format, offset)
    pub attributes: Vec<(u32, DXGI_FORMAT, u32)>,
}

/// Primitive topology.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topology {
    TriangleList,
    TriangleStrip,
    LineList,
    LineStrip,
    PointList,
}

impl Topology {
    fn d3d(self) -> (D3D12_PRIMITIVE_TOPOLOGY_TYPE, D3D_PRIMITIVE_TOPOLOGY) {
        match self {
            Topology::TriangleList => (D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST),
            Topology::TriangleStrip => (D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE, D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP),
            Topology::LineList => (D3D12_PRIMITIVE_TOPOLOGY_TYPE_LINE, D3D_PRIMITIVE_TOPOLOGY_LINELIST),
            Topology::LineStrip => (D3D12_PRIMITIVE_TOPOLOGY_TYPE_LINE, D3D_PRIMITIVE_TOPOLOGY_LINESTRIP),
            Topology::PointList => (D3D12_PRIMITIVE_TOPOLOGY_TYPE_POINT, D3D_PRIMITIVE_TOPOLOGY_POINTLIST),
        }
    }
}

/// Face culling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cull {
    None,
    Front,
    Back,
}

/// Everything a graphics pipeline needs.
pub struct GraphicsDesc<'a> {
    pub vertex: &'a Shader,
    pub fragment: Option<&'a Shader>,
    pub buffers: &'a [VertexBuffer],
    pub topology: Topology,
    pub cull: Cull,
    pub front_ccw: bool,
    pub color: &'a [ColorTarget],
    pub depth: Option<Depth>,
    pub sets: &'a [&'a SetLayout],
    /// Push-constant bytes (a multiple of 4), visible to every stage.
    pub push: u32,
}

/// A pipeline state and its root signature.
pub struct Pipeline {
    ctx: Arc<Context>,
    pub raw: ID3D12PipelineState,
    pub root: ID3D12RootSignature,
    pub compute: bool,
    topology: D3D_PRIMITIVE_TOPOLOGY,
    push_param: Option<u32>,
    sampler_param: Option<u32>,
    /// Root parameter of each set (None for a set with no table).
    set_params: Vec<Option<u32>>,
    /// Root views: (set, binding, root parameter, constant buffer).
    root_params: Vec<(u32, u32, u32, bool)>,
}

// SAFETY: pipeline states and root signatures are immutable, free-threaded.
unsafe impl Send for Pipeline {}
unsafe impl Sync for Pipeline {}

fn bytecode(s: &Shader) -> D3D12_SHADER_BYTECODE {
    D3D12_SHADER_BYTECODE { pShaderBytecode: s.bytecode.as_ptr() as *const _, BytecodeLength: s.bytecode.len() }
}

struct RootLayout {
    root: ID3D12RootSignature,
    push_param: Option<u32>,
    sampler_param: Option<u32>,
    set_params: Vec<Option<u32>>,
    root_params: Vec<(u32, u32, u32, bool)>,
}

fn make_root(ctx: &Context, sets: &[&SetLayout], push: u32, graphics: bool) -> Result<RootLayout> {
    let set_ranges: Vec<Vec<D3D12_DESCRIPTOR_RANGE>> = sets.iter().enumerate().map(|(i, s)| s.ranges(i as u32)).collect();
    let sampler_ranges = [0u32, 1].map(|space| D3D12_DESCRIPTOR_RANGE {
        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SAMPLER,
        NumDescriptors: SAMPLER_HEAP_SIZE,
        BaseShaderRegister: 0,
        RegisterSpace: space,
        OffsetInDescriptorsFromTableStart: 0,
    });
    let mut params = Vec::new();
    let mut push_param = None;
    if push > 0 {
        push_param = Some(params.len() as u32);
        params.push(D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: IMMEDIATES_SPACE as u32, Num32BitValues: push.div_ceil(4) },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        });
    }
    let mut sampler_param = None;
    if sets.iter().any(|s| s.sampler_slots > 0) {
        sampler_param = Some(params.len() as u32);
        params.push(D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 2, pDescriptorRanges: sampler_ranges.as_ptr() },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        });
    }
    let mut set_params = Vec::new();
    for r in &set_ranges {
        if r.is_empty() {
            set_params.push(None);
            continue;
        }
        set_params.push(Some(params.len() as u32));
        params.push(D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: r.len() as u32, pDescriptorRanges: r.as_ptr() },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        });
    }
    let mut root_params = Vec::new();
    for (i, s) in sets.iter().enumerate() {
        for b in s.bindings.iter().filter(|b| b.kind.is_root()) {
            let cbv = b.kind == Kind::UniformRoot;
            root_params.push((i as u32, b.binding, params.len() as u32, cbv));
            params.push(D3D12_ROOT_PARAMETER {
                ParameterType: if cbv { D3D12_ROOT_PARAMETER_TYPE_CBV } else { D3D12_ROOT_PARAMETER_TYPE_SRV },
                Anonymous: D3D12_ROOT_PARAMETER_0 { Descriptor: D3D12_ROOT_DESCRIPTOR { ShaderRegister: b.binding, RegisterSpace: i as u32 } },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            });
        }
    }
    let desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: params.len() as u32,
        pParameters: if params.is_empty() { std::ptr::null() } else { params.as_ptr() },
        NumStaticSamplers: 0,
        pStaticSamplers: std::ptr::null(),
        Flags: if graphics { D3D12_ROOT_SIGNATURE_FLAG_ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT } else { D3D12_ROOT_SIGNATURE_FLAG_NONE },
    };
    let mut blob = None;
    let mut err = None;
    // SAFETY: `desc` and every range array it points at live through the call.
    let r = unsafe { D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, Some(&mut err)) };
    if let Err(e) = r {
        let text = err
            // SAFETY: the error blob holds text.
            .map(|b: ID3DBlob| unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())).into_owned() })
            .unwrap_or_default();
        return Err(Error::Dx("D3D12SerializeRootSignature", format!("{e}: {text}")));
    }
    let blob: ID3DBlob = blob.ok_or_else(|| Error::Dx("D3D12SerializeRootSignature", "no blob".into()))?;
    // SAFETY: the blob is a serialized root signature of that size.
    let root: ID3D12RootSignature = unsafe {
        ctx.device
            .CreateRootSignature(0, std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()))
    }
    .ctx("CreateRootSignature")?;
    Ok(RootLayout { root, push_param, sampler_param, set_params, root_params })
}

static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static MADE_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// (ns, count) the driver has spent making [`Pipeline::graphics`] states.
pub fn made() -> (u64, u64) {
    (MADE_NS.load(std::sync::atomic::Ordering::Relaxed), MADE.load(std::sync::atomic::Ordering::Relaxed))
}

impl Pipeline {
    pub fn graphics(ctx: &Arc<Context>, d: &GraphicsDesc) -> Result<Self> {
        let rl = make_root(ctx, d.sets, d.push, true)?;
        let elements: Vec<D3D12_INPUT_ELEMENT_DESC> = d
            .buffers
            .iter()
            .enumerate()
            .flat_map(|(i, b)| {
                b.attributes.iter().map(move |&(loc, fmt, off)| D3D12_INPUT_ELEMENT_DESC {
                    // naga names vertex inputs LOC<location>.
                    SemanticName: PCSTR(c"LOC".as_ptr() as *const u8),
                    SemanticIndex: loc,
                    Format: fmt,
                    InputSlot: i as u32,
                    AlignedByteOffset: off,
                    InputSlotClass: if b.per_instance {
                        D3D12_INPUT_CLASSIFICATION_PER_INSTANCE_DATA
                    } else {
                        D3D12_INPUT_CLASSIFICATION_PER_VERTEX_DATA
                    },
                    InstanceDataStepRate: if b.per_instance { 1 } else { 0 },
                })
            })
            .collect();
        let mut blend = D3D12_BLEND_DESC::default();
        blend.IndependentBlendEnable = true.into();
        for (i, c) in d.color.iter().enumerate().take(8) {
            let rt = &mut blend.RenderTarget[i];
            rt.RenderTargetWriteMask = c.write;
            rt.LogicOp = D3D12_LOGIC_OP_NOOP;
            match c.blend {
                Some(b) => {
                    rt.BlendEnable = true.into();
                    rt.SrcBlend = b.src;
                    rt.DestBlend = b.dst;
                    rt.BlendOp = b.op;
                    rt.SrcBlendAlpha = b.src_alpha;
                    rt.DestBlendAlpha = b.dst_alpha;
                    rt.BlendOpAlpha = b.op_alpha;
                }
                None => {
                    rt.SrcBlend = D3D12_BLEND_ONE;
                    rt.DestBlend = D3D12_BLEND_ZERO;
                    rt.BlendOp = D3D12_BLEND_OP_ADD;
                    rt.SrcBlendAlpha = D3D12_BLEND_ONE;
                    rt.DestBlendAlpha = D3D12_BLEND_ZERO;
                    rt.BlendOpAlpha = D3D12_BLEND_OP_ADD;
                }
            }
        }
        let raster = D3D12_RASTERIZER_DESC {
            FillMode: D3D12_FILL_MODE_SOLID,
            CullMode: match d.cull {
                Cull::None => D3D12_CULL_MODE_NONE,
                Cull::Front => D3D12_CULL_MODE_FRONT,
                Cull::Back => D3D12_CULL_MODE_BACK,
            },
            // D3D's clip space is wgpu's (y up), so the winding is the same.
            FrontCounterClockwise: d.front_ccw.into(),
            DepthBias: 0,
            DepthBiasClamp: 0.0,
            SlopeScaledDepthBias: 0.0,
            DepthClipEnable: true.into(),
            MultisampleEnable: false.into(),
            AntialiasedLineEnable: false.into(),
            ForcedSampleCount: 0,
            ConservativeRaster: D3D12_CONSERVATIVE_RASTERIZATION_MODE_OFF,
        };
        let depth = match d.depth {
            Some(z) => D3D12_DEPTH_STENCIL_DESC {
                DepthEnable: (z.test || z.write).into(),
                DepthWriteMask: if z.write { D3D12_DEPTH_WRITE_MASK_ALL } else { D3D12_DEPTH_WRITE_MASK_ZERO },
                DepthFunc: if z.test { z.compare } else { D3D12_COMPARISON_FUNC_ALWAYS },
                ..Default::default()
            },
            None => D3D12_DEPTH_STENCIL_DESC::default(),
        };
        let mut rtv_formats = [DXGI_FORMAT_UNKNOWN; 8];
        for (i, c) in d.color.iter().enumerate().take(8) {
            rtv_formats[i] = c.format;
        }
        let (topo_type, topology) = d.topology.d3d();
        let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            // A borrowed pointer: the struct never releases it (ManuallyDrop).
            // SAFETY: same size and layout (one COM pointer); `rl.root` lives
            // past the call.
            pRootSignature: unsafe { std::mem::transmute_copy(&rl.root) },
            VS: bytecode(d.vertex),
            PS: d.fragment.map(bytecode).unwrap_or_default(),
            BlendState: blend,
            SampleMask: u32::MAX,
            RasterizerState: raster,
            DepthStencilState: depth,
            InputLayout: D3D12_INPUT_LAYOUT_DESC {
                pInputElementDescs: if elements.is_empty() { std::ptr::null() } else { elements.as_ptr() },
                NumElements: elements.len() as u32,
            },
            PrimitiveTopologyType: topo_type,
            NumRenderTargets: d.color.len().min(8) as u32,
            RTVFormats: rtv_formats,
            DSVFormat: d.depth.map(|z| z.format).unwrap_or(DXGI_FORMAT_UNKNOWN),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        let t0 = std::time::Instant::now();
        // SAFETY: every struct and array above lives through the call.
        let raw: ID3D12PipelineState = unsafe { ctx.device.CreateGraphicsPipelineState(&desc) }.ctx("CreateGraphicsPipelineState")?;
        let took = t0.elapsed();
        MADE_NS.fetch_add(took.as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let ms = took.as_secs_f64() * 1000.0;
        if ms > 20.0 {
            eprintln!("rhi-dx12: the driver took {ms:.0} ms to make a pipeline");
        }
        Ok(Pipeline {
            ctx: ctx.clone(),
            raw,
            root: rl.root,
            compute: false,
            topology,
            push_param: rl.push_param,
            sampler_param: rl.sampler_param,
            set_params: rl.set_params,
            root_params: rl.root_params,
        })
    }

    pub fn compute(ctx: &Arc<Context>, shader: &Shader, sets: &[&SetLayout], push: u32) -> Result<Self> {
        let rl = make_root(ctx, sets, push, false)?;
        let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            // SAFETY: as in `graphics`.
            pRootSignature: unsafe { std::mem::transmute_copy(&rl.root) },
            CS: bytecode(shader),
            ..Default::default()
        };
        // SAFETY: as above.
        let raw: ID3D12PipelineState = unsafe { ctx.device.CreateComputePipelineState(&desc) }.ctx("CreateComputePipelineState")?;
        Ok(Pipeline {
            ctx: ctx.clone(),
            raw,
            root: rl.root,
            compute: true,
            topology: D3D_PRIMITIVE_TOPOLOGY_UNDEFINED,
            push_param: rl.push_param,
            sampler_param: rl.sampler_param,
            set_params: rl.set_params,
            root_params: rl.root_params,
        })
    }

    /// Binds the pipeline, its root signature and the shader-visible heaps
    /// (and the sampler heap table) on a recording command list.
    pub fn bind(&self, cl: &ID3D12GraphicsCommandList) {
        // SAFETY: `cl` is recording; everything bound is live.
        unsafe {
            cl.SetDescriptorHeaps(&self.ctx.shader_heaps());
            cl.SetPipelineState(&self.raw);
            if self.compute {
                cl.SetComputeRootSignature(&self.root);
                if let Some(p) = self.sampler_param {
                    cl.SetComputeRootDescriptorTable(p, self.ctx.heaps.samplers.gpu(0));
                }
            } else {
                cl.SetGraphicsRootSignature(&self.root);
                cl.IASetPrimitiveTopology(self.topology);
                if let Some(p) = self.sampler_param {
                    cl.SetGraphicsRootDescriptorTable(p, self.ctx.heaps.samplers.gpu(0));
                }
            }
        }
    }

    /// Binds descriptor set `index` (its WGSL `@group`).
    pub fn bind_set(&self, cl: &ID3D12GraphicsCommandList, index: usize, set: &DescriptorSet) {
        let Some(Some(p)) = self.set_params.get(index) else { return };
        let h = self.ctx.heaps.views.gpu(set.first);
        // SAFETY: recording, after `bind`; the table lives in the bound heap.
        unsafe {
            if self.compute {
                cl.SetComputeRootDescriptorTable(*p, h);
            } else {
                cl.SetGraphicsRootDescriptorTable(*p, h);
            }
        }
    }

    /// Sets root view `binding` of set `set` (`Kind::UniformRoot` /
    /// `Kind::StorageReadRoot`) to a GPU address.
    pub fn bind_root(&self, cl: &ID3D12GraphicsCommandList, set: u32, binding: u32, address: u64) {
        let Some(&(_, _, p, cbv)) = self.root_params.iter().find(|r| r.0 == set && r.1 == binding) else { return };
        // SAFETY: recording, after `bind`; the address is a live buffer's.
        unsafe {
            match (self.compute, cbv) {
                (false, true) => cl.SetGraphicsRootConstantBufferView(p, address),
                (false, false) => cl.SetGraphicsRootShaderResourceView(p, address),
                (true, true) => cl.SetComputeRootConstantBufferView(p, address),
                (true, false) => cl.SetComputeRootShaderResourceView(p, address),
            }
        }
    }

    /// Pushes constants (all stages).
    pub fn push(&self, cl: &ID3D12GraphicsCommandList, bytes: &[u8]) {
        let Some(p) = self.push_param else { return };
        let words: Vec<u32> = bytes.chunks(4).map(|c| {
            let mut w = [0u8; 4];
            w[..c.len()].copy_from_slice(c);
            u32::from_le_bytes(w)
        }).collect();
        // SAFETY: recording, after `bind`; `words` outlives the call.
        unsafe {
            if self.compute {
                cl.SetComputeRoot32BitConstants(p, words.len() as u32, words.as_ptr() as *const _, 0);
            } else {
                cl.SetGraphicsRoot32BitConstants(p, words.len() as u32, words.as_ptr() as *const _, 0);
            }
        }
    }
}

/// A descriptor set: a table in the shader-visible heap, and (if the
/// layout has samplers) a slice of the pool's sampler index buffer.
#[derive(Clone)]
pub struct DescriptorSet {
    pub(crate) first: u32,
    sampler_first: u32,
    offsets: Vec<(u32, u32)>,
}

impl DescriptorSet {
    /// Where its tables start in the heaps: equal keys bind the same
    /// tables (callers skip binding a set again).
    pub fn key(&self) -> (u32, u32) {
        (self.first, self.sampler_first)
    }
}

/// Descriptor tables handed out from one range of the shader-visible heap,
/// and reset as a whole (one pool per frame in flight).
pub struct DescriptorPool {
    ctx: Arc<Context>,
    start: u32,
    cap: u32,
    used: Mutex<(u32, u32)>,
    /// Sampler heap indices, read by naga's `nagaGroup*SamplerIndexArray`.
    indices: Mutex<Buffer>,
    index_cap: u32,
}

impl DescriptorPool {
    /// Room for `max_sets` sets of up to 16 views and 16 sampler slots.
    pub fn new(ctx: &Arc<Context>, max_sets: u32) -> Result<Self> {
        Self::with_capacity(ctx, max_sets * 16, max_sets * 16)
    }

    pub fn with_capacity(ctx: &Arc<Context>, views: u32, sampler_slots: u32) -> Result<Self> {
        let start = ctx.heaps.views.alloc(views)?;
        let indices = Buffer::new(ctx, sampler_slots.max(1) as u64 * 4, crate::resource::BufferUsage::STORAGE, MemoryLocation::CpuToGpu, "sampler indices")?;
        Ok(DescriptorPool {
            ctx: ctx.clone(),
            start,
            cap: views,
            used: Mutex::new((0, 0)),
            indices: Mutex::new(indices),
            index_cap: sampler_slots.max(1),
        })
    }

    pub fn alloc(&self, layout: &SetLayout) -> Result<DescriptorSet> {
        let mut u = self.used.lock().unwrap();
        if u.0 + layout.table_len > self.cap || u.1 + layout.sampler_slots > self.index_cap {
            return Err(Error::Descriptors("descriptor pool"));
        }
        let set = DescriptorSet { first: self.start + u.0, sampler_first: u.1, offsets: layout.offsets.clone() };
        u.0 += layout.table_len;
        u.1 += layout.sampler_slots;
        if layout.sampler_slots > 0 {
            let idx = self.indices.lock().unwrap();
            let d = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_UNKNOWN,
                ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Buffer: D3D12_BUFFER_SRV {
                        FirstElement: set.sampler_first as u64,
                        NumElements: layout.sampler_slots,
                        StructureByteStride: 4,
                        Flags: D3D12_BUFFER_SRV_FLAG_NONE,
                    },
                },
            };
            // SAFETY: slot in this pool's range; live buffer.
            unsafe {
                self.ctx
                    .device
                    .CreateShaderResourceView(&idx.raw, Some(&d), self.ctx.heaps.views.cpu(set.first + layout.table_len - 1))
            };
        }
        Ok(set)
    }

    fn slot(&self, set: &DescriptorSet, binding: u32, element: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        let off = set
            .offsets
            .iter()
            .find(|o| o.0 == binding)
            .unwrap_or_else(|| panic!("rhi-dx12: no view binding {binding} in this set"))
            .1;
        self.ctx.heaps.views.cpu(set.first + off + element)
    }

    /// Writes a buffer binding: `kind` is the binding's kind (uniform,
    /// storage or read-only storage). `offset` must be a multiple of 256
    /// for uniforms and of 4 otherwise.
    pub fn write_buffer(&self, set: &DescriptorSet, binding: u32, kind: Kind, buffer: &Buffer, offset: u64, size: u64) {
        let dst = self.slot(set, binding, 0);
        let dev = &self.ctx.device;
        // SAFETY (all three): live buffer, slot in our range, matching desc.
        match kind {
            Kind::Uniform => unsafe {
                dev.CreateConstantBufferView(
                    Some(&D3D12_CONSTANT_BUFFER_VIEW_DESC { BufferLocation: buffer.address() + offset, SizeInBytes: size.div_ceil(256) as u32 * 256 }),
                    dst,
                )
            },
            Kind::StorageRead => unsafe {
                let d = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: DXGI_FORMAT_R32_TYPELESS,
                    ViewDimension: D3D12_SRV_DIMENSION_BUFFER,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                        Buffer: D3D12_BUFFER_SRV { FirstElement: offset / 4, NumElements: (size / 4) as u32, StructureByteStride: 0, Flags: D3D12_BUFFER_SRV_FLAG_RAW },
                    },
                };
                dev.CreateShaderResourceView(&buffer.raw, Some(&d), dst)
            },
            Kind::Storage => unsafe {
                let d = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                    Format: DXGI_FORMAT_R32_TYPELESS,
                    ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
                    Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                        Buffer: D3D12_BUFFER_UAV {
                            FirstElement: offset / 4,
                            NumElements: (size / 4) as u32,
                            StructureByteStride: 0,
                            CounterOffsetInBytes: 0,
                            Flags: D3D12_BUFFER_UAV_FLAG_RAW,
                        },
                    },
                };
                dev.CreateUnorderedAccessView(&buffer.raw, None, Some(&d), dst)
            },
            k => panic!("rhi-dx12: write_buffer with a {k:?} binding"),
        }
    }

    /// Writes a texture (`Texture`) or storage texture (`StorageTexture`)
    /// binding, element `element` of an array binding.
    pub fn write_image(&self, set: &DescriptorSet, binding: u32, element: u32, kind: Kind, image: &Image) {
        let src = match kind {
            Kind::Texture => image.srv.expect("rhi-dx12: image not made SAMPLED"),
            Kind::StorageTexture => image.uav.expect("rhi-dx12: image not made STORAGE"),
            k => panic!("rhi-dx12: write_image with a {k:?} binding"),
        };
        // SAFETY: staging slot of a live image into a slot of our range.
        unsafe {
            self.ctx.device.CopyDescriptorsSimple(
                1,
                self.slot(set, binding, element),
                self.ctx.heaps.staging.cpu(src),
                D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            )
        };
    }

    /// Writes a sampler binding.
    pub fn write_sampler(&self, set: &DescriptorSet, binding: u32, sampler: &Sampler) {
        let at = (set.sampler_first + binding) as usize * 4;
        self.indices.lock().unwrap().write(at, &sampler.index.to_le_bytes());
    }

    /// Frees every set (the GPU must be done with them).
    pub fn reset(&self) -> Result<()> {
        *self.used.lock().unwrap() = (0, 0);
        Ok(())
    }
}

impl Drop for DescriptorPool {
    fn drop(&mut self) {
        self.ctx.heaps.views.free(self.start, self.cap);
    }
}
