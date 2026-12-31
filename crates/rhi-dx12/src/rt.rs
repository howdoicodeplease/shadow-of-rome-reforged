//! Ray tracing support: DXR 1.1 acceleration structures, and the shader
//! reflection and root signatures of pipelines whose layout comes from the
//! WGSL itself (wgpu's `layout: None`), as `sor-native-rhi`'s `rt_dx12`
//! (the `RtGpu` backend of the ray tracing passes) needs them.
//!
//! What builds everywhere (so it is tested on Linux too):
//! - [`reflect`]: the bindings an entry point (or a vertex + fragment pair)
//!   really uses, from naga's module info.
//! - [`group_layouts`]: where each binding sits in its group's descriptor
//!   table.
//! - [`entry_hlsl`]: HLSL for one entry point of a module *pruned to that
//!   entry point* (other entry points and the globals only they use are
//!   dropped first), so two entry points of one source may declare
//!   different resources at the same `@group @binding` (as `rt_game.wgsl`
//!   does) without HLSL register clashes. Ray-query shaders need shader
//!   model 6.5+.
//!
//! On Windows (re-exported from a private `win` module): root signatures for those layouts,
//! compiling with DXC (ray queries) or FXC, raw buffers and textures with
//! any flags and initial state (acceleration structures, scratch, 2D
//! arrays, typeless depth), descriptor ranges of the shader-visible heap,
//! and the DXR calls (prebuild info, BLAS/TLAS builds, instance records,
//! TLAS views).
//!
//! Register convention: [`crate::shader`]'s (naga's defaults):
//! `@group(g) @binding(b)` at register `b`, space `g`; samplers through the
//! global sampler heap and a per-group index buffer at `t{g}, space255`. A
//! TLAS is an SRV (`RaytracingAccelerationStructure`) in its group's table.

use crate::shader::{Hlsl, Model, Stage, IMMEDIATES_SPACE};

/// What a reflected binding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindKind {
    /// `var<uniform>`: constant buffer view (`b#`).
    Uniform,
    /// `var<storage, read>`: raw buffer SRV (`t#`, `ByteAddressBuffer`).
    StorageRead,
    /// `var<storage, read_write>`: raw buffer UAV (`u#`).
    StorageReadWrite,
    /// `texture_2d`, `texture_2d_array`, `texture_depth_2d`: SRV (`t#`).
    Texture { array: bool, depth: bool },
    /// `texture_storage_2d`: UAV (`u#`).
    StorageTexture { array: bool },
    /// `sampler` / `sampler_comparison`: an entry of the group's sampler
    /// index buffer.
    Sampler { comparison: bool },
    /// `acceleration_structure`: TLAS SRV (`t#`).
    AccelerationStructure,
}

impl BindKind {
    pub fn is_sampler(self) -> bool {
        matches!(self, BindKind::Sampler { .. })
    }

    /// Writes the resource (UAV).
    pub fn writes(self) -> bool {
        matches!(self, BindKind::StorageReadWrite | BindKind::StorageTexture { .. })
    }
}

/// One binding a pipeline uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reflected {
    pub group: u32,
    pub binding: u32,
    pub kind: BindKind,
}

/// Parses and validates WGSL (all capabilities: ray queries included).
pub fn parse(src: &str) -> Result<(naga::Module, naga::valid::ModuleInfo), String> {
    let module = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
    let info = validate(&module).map_err(|e| e.emit_to_string(src))?;
    Ok((module, info))
}

fn validate(module: &naga::Module) -> Result<naga::valid::ModuleInfo, Box<naga::WithSpan<naga::valid::ValidationError>>> {
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(module)
}

fn naga_stage(stage: Stage) -> naga::ShaderStage {
    match stage {
        Stage::Vertex => naga::ShaderStage::Vertex,
        Stage::Fragment => naga::ShaderStage::Fragment,
        Stage::Compute => naga::ShaderStage::Compute,
    }
}

fn naga_model(model: Model) -> naga::back::hlsl::ShaderModel {
    use naga::back::hlsl::ShaderModel as M;
    match model {
        Model::Sm51 => M::V5_1,
        Model::Sm6(0) => M::V6_0,
        Model::Sm6(1) => M::V6_1,
        Model::Sm6(2) => M::V6_2,
        Model::Sm6(3) => M::V6_3,
        Model::Sm6(4) => M::V6_4,
        Model::Sm6(5) => M::V6_5,
        Model::Sm6(6) => M::V6_6,
        Model::Sm6(_) => M::V6_7,
    }
}

fn entry_index(module: &naga::Module, stage: Stage, entry: &str) -> Result<usize, String> {
    module
        .entry_points
        .iter()
        .position(|ep| ep.name == entry && ep.stage == naga_stage(stage))
        .ok_or_else(|| format!("no {stage:?} entry point {entry}"))
}

fn kind_of(module: &naga::Module, var: &naga::GlobalVariable) -> Result<BindKind, String> {
    use naga::{AddressSpace, ImageClass, ImageDimension, TypeInner};
    let name = var.name.as_deref().unwrap_or("?");
    Ok(match var.space {
        AddressSpace::Uniform => BindKind::Uniform,
        AddressSpace::Storage { access } => {
            if access.contains(naga::StorageAccess::STORE) {
                BindKind::StorageReadWrite
            } else {
                BindKind::StorageRead
            }
        }
        AddressSpace::Handle => match module.types[var.ty].inner {
            TypeInner::Image { dim, arrayed, class } => {
                if dim != ImageDimension::D2 {
                    return Err(format!("{name}: only 2D images are supported"));
                }
                match class {
                    ImageClass::Sampled { multi: false, .. } => BindKind::Texture { array: arrayed, depth: false },
                    ImageClass::Depth { multi: false } => BindKind::Texture { array: arrayed, depth: true },
                    ImageClass::Storage { .. } => BindKind::StorageTexture { array: arrayed },
                    _ => return Err(format!("{name}: unsupported image class {class:?}")),
                }
            }
            TypeInner::Sampler { comparison } => BindKind::Sampler { comparison },
            TypeInner::AccelerationStructure { .. } => BindKind::AccelerationStructure,
            ref t => return Err(format!("{name}: unsupported handle type {t:?}")),
        },
        s => return Err(format!("{name}: unsupported address space {s:?}")),
    })
}

/// The bindings the given entry points use (their union, sorted by group
/// and binding). Globals no entry point touches are left out, like wgpu's
/// derived layouts.
pub fn reflect(module: &naga::Module, info: &naga::valid::ModuleInfo, entries: &[(Stage, &str)]) -> Result<Vec<Reflected>, String> {
    let mut out: Vec<Reflected> = Vec::new();
    for &(stage, entry) in entries {
        let ep = info.get_entry_point(entry_index(module, stage, entry)?);
        for (h, var) in module.global_variables.iter() {
            let Some(rb) = var.binding else { continue };
            if ep[h].is_empty() {
                continue;
            }
            let kind = kind_of(module, var)?;
            match out.iter().find(|r| r.group == rb.group && r.binding == rb.binding) {
                Some(r) if r.kind != kind => {
                    return Err(format!("@group({}) @binding({}) is {:?} in one stage and {kind:?} in another", rb.group, rb.binding, r.kind));
                }
                Some(_) => {}
                None => out.push(Reflected { group: rb.group, binding: rb.binding, kind }),
            }
        }
    }
    out.sort_by_key(|r| (r.group, r.binding));
    Ok(out)
}

/// The module uses ray queries (needs shader model 6.5 and DXC).
pub fn uses_ray_query(module: &naga::Module) -> bool {
    module
        .types
        .iter()
        .any(|(_, t)| matches!(t.inner, naga::TypeInner::RayQuery { .. } | naga::TypeInner::AccelerationStructure { .. }))
}

/// `SOR_RT_SHADER_GUARDS=1`: naga's own checks around every ray and loop of
/// the ray tracing shaders, as before (for comparing).
pub fn shader_guards() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_RT_SHADER_GUARDS").as_deref() == Ok("1"))
}

/// HLSL for one entry point, from `module` pruned to that entry point.
/// Same options as [`crate::shader::wgsl_to_hlsl`] (so the same registers).
pub fn entry_hlsl(module: &naga::Module, stage: Stage, entry: &str, model: Model) -> Result<Hlsl, String> {
    let at = entry_index(module, stage, entry)?;
    let mut m = module.clone();
    let ep = m.entry_points.swap_remove(at);
    m.entry_points = vec![ep];
    naga::compact::compact(&mut m, naga::compact::KeepUnused::No);
    let info = validate(&m).map_err(|e| format!("{e:?}"))?;
    // Written for shaders nobody has read: every ray checked, every call on
    // a ray query and every turn of a loop counted. `trace` in
    // `rt_trace.wgsl` makes sure of its rays itself, and its query is always
    // begun before it is used.
    let guards = shader_guards() || !uses_ray_query(&m);
    let options = naga::back::hlsl::Options {
        shader_model: naga_model(model),
        fake_missing_bindings: true,
        immediates_target: Some(naga::back::hlsl::BindTarget { space: IMMEDIATES_SPACE, register: 0, ..Default::default() }),
        ray_query_initialization_tracking: guards,
        force_loop_bounding: guards,
        ..Default::default()
    };
    let pipeline = naga::back::hlsl::PipelineOptions { entry_point: Some((naga_stage(stage), entry.to_string())), multisampled: false };
    let mut source = String::new();
    let mut w = naga::back::hlsl::Writer::new(&mut source, &options, &pipeline);
    let reflection = w.write(&m, &info, None).map_err(|e| e.to_string())?;
    let entry = reflection
        .entry_point_names
        .into_iter()
        .next()
        .ok_or_else(|| format!("no {stage:?} entry point {entry}"))?
        .map_err(|e| e.to_string())?;
    if !guards {
        // Everything traced is triangles: the driver may leave its box
        // shapes' code out of the shader.
        source = source.replace("RayQuery<RAY_FLAG_NONE>", "RayQuery<RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES>");
    }
    Ok(Hlsl { source, entry })
}

/// Where one binding sits in its group's descriptor table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableEntry {
    pub binding: u32,
    pub kind: BindKind,
    /// Descriptor offset in the table (unused for samplers).
    pub offset: u32,
}

/// One `@group`'s descriptor table: one descriptor per non-sampler binding
/// (in binding order), then, if the group has samplers, the SRV of its
/// sampler index buffer (`t{group}, space255`, entry `b` = heap index of
/// the sampler at `@binding(b)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupLayout {
    pub group: u32,
    pub entries: Vec<TableEntry>,
    /// Entries of the sampler index buffer (highest sampler binding + 1),
    /// 0 without samplers.
    pub sampler_slots: u32,
    /// Descriptors in the table.
    pub table_len: u32,
}

impl GroupLayout {
    pub fn entry(&self, binding: u32) -> Option<&TableEntry> {
        self.entries.iter().find(|e| e.binding == binding)
    }
}

/// Table layouts of reflected bindings, by group (sorted).
pub fn group_layouts(bindings: &[Reflected]) -> Vec<GroupLayout> {
    let mut out: Vec<GroupLayout> = Vec::new();
    for r in bindings {
        if out.last().is_none_or(|g| g.group != r.group) {
            out.push(GroupLayout { group: r.group, entries: Vec::new(), sampler_slots: 0, table_len: 0 });
        }
        let g = out.last_mut().unwrap();
        if r.kind.is_sampler() {
            g.sampler_slots = g.sampler_slots.max(r.binding + 1);
            g.entries.push(TableEntry { binding: r.binding, kind: r.kind, offset: u32::MAX });
        } else {
            g.entries.push(TableEntry { binding: r.binding, kind: r.kind, offset: g.table_len });
            g.table_len += 1;
        }
    }
    for g in &mut out {
        if g.sampler_slots > 0 {
            g.table_len += 1;
        }
    }
    out
}

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
mod win {
    use super::*;
    use crate::shader::{dxc, fxc_compile, SAMPLER_HEAP_SIZE, SAMPLER_INDEX_SPACE};
    use crate::{Context, DxCtx, Error, Result};
    use gpu_allocator::d3d12::{ResourceCategory, ResourceCreateDesc, ResourceStateOrBarrierLayout, ResourceType};
    use gpu_allocator::MemoryLocation;
    use std::mem::ManuallyDrop;
    use std::sync::Arc;
    use windows::Win32::Graphics::Direct3D::ID3DBlob;
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::*;

    // ---------------------------------------------------------------- shaders

    /// Compiles one entry point of `module` (pruned, see [`entry_hlsl`]):
    /// DXC at the device's shader model (at least 6.5 for ray queries), or
    /// FXC 5.1 without DXC (not for ray queries).
    pub fn compile_entry(ctx: &Context, module: &naga::Module, stage: Stage, entry: &str) -> Result<Vec<u8>> {
        let rq = uses_ray_query(module);
        match dxc() {
            Some(d) => {
                let minor = if rq { ctx.info.shader_model_minor.max(5) } else { ctx.info.shader_model_minor };
                let model = Model::Sm6(minor.min(7));
                let h = entry_hlsl(module, stage, entry, model).map_err(Error::Shader)?;
                if rq {
                    // naga's ray-query helpers check the ray with vector `&&`
                    // (`!any((isnan) && (..))`), which HLSL 2021 rejects
                    // ("operands for short-circuiting logical binary operator
                    // must be scalar"). naga writes HLSL 2018 for these, as
                    // wgpu compiles it: use wgpu's arguments.
                    d.compile_like_wgpu(&h.source, &h.entry, &model.target(stage))
                } else {
                    d.compile(&h.source, &h.entry, &model.target(stage))
                }
            }
            None if rq => Err(Error::Shader(format!(
                "{entry}: ray queries need DXC (dxcompiler.dll + dxil.dll from the Windows SDK, or RHI_DX12_DXC), shader model 6.5"
            ))),
            None => {
                let h = entry_hlsl(module, stage, entry, Model::Sm51).map_err(Error::Shader)?;
                fxc_compile(&h.source, &h.entry, &Model::Sm51.target(stage))
            }
        }
    }

    /// A root signature for [`GroupLayout`]s: the global sampler heap table
    /// (if any group has samplers), then one table per group.
    pub struct RootLayout {
        pub root: ID3D12RootSignature,
        pub sampler_param: Option<u32>,
        /// (group, root parameter index) of each group's table.
        pub group_params: Vec<(u32, u32)>,
    }

    fn range_type(k: BindKind) -> D3D12_DESCRIPTOR_RANGE_TYPE {
        match k {
            BindKind::Uniform => D3D12_DESCRIPTOR_RANGE_TYPE_CBV,
            BindKind::StorageRead | BindKind::Texture { .. } | BindKind::AccelerationStructure => D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            BindKind::StorageReadWrite | BindKind::StorageTexture { .. } => D3D12_DESCRIPTOR_RANGE_TYPE_UAV,
            BindKind::Sampler { .. } => D3D12_DESCRIPTOR_RANGE_TYPE_SAMPLER,
        }
    }

    pub fn root_signature(ctx: &Context, groups: &[GroupLayout], graphics: bool) -> Result<RootLayout> {
        let ranges: Vec<Vec<D3D12_DESCRIPTOR_RANGE>> = groups
            .iter()
            .map(|g| {
                let mut r: Vec<D3D12_DESCRIPTOR_RANGE> = g
                    .entries
                    .iter()
                    .filter(|e| !e.kind.is_sampler())
                    .map(|e| D3D12_DESCRIPTOR_RANGE {
                        RangeType: range_type(e.kind),
                        NumDescriptors: 1,
                        BaseShaderRegister: e.binding,
                        RegisterSpace: g.group,
                        OffsetInDescriptorsFromTableStart: e.offset,
                    })
                    .collect();
                if g.sampler_slots > 0 {
                    r.push(D3D12_DESCRIPTOR_RANGE {
                        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
                        NumDescriptors: 1,
                        BaseShaderRegister: g.group,
                        RegisterSpace: SAMPLER_INDEX_SPACE as u32,
                        OffsetInDescriptorsFromTableStart: g.table_len - 1,
                    });
                }
                r
            })
            .collect();
        let sampler_ranges = [0u32, 1].map(|space| D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SAMPLER,
            NumDescriptors: SAMPLER_HEAP_SIZE,
            BaseShaderRegister: 0,
            RegisterSpace: space,
            OffsetInDescriptorsFromTableStart: 0,
        });
        let table = |r: &[D3D12_DESCRIPTOR_RANGE]| D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: r.len() as u32, pDescriptorRanges: r.as_ptr() },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        };
        let mut params = Vec::new();
        let mut sampler_param = None;
        if groups.iter().any(|g| g.sampler_slots > 0) {
            sampler_param = Some(params.len() as u32);
            params.push(table(&sampler_ranges));
        }
        let mut group_params = Vec::new();
        for (g, r) in groups.iter().zip(&ranges) {
            if r.is_empty() {
                continue;
            }
            group_params.push((g.group, params.len() as u32));
            params.push(table(r));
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
        // SAFETY: `desc`, `params` and every range array they point at live
        // through the call.
        let r = unsafe { D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, Some(&mut err)) };
        if let Err(e) = r {
            let text = err
                // SAFETY: the error blob holds text of its size.
                .map(|b: ID3DBlob| unsafe { String::from_utf8_lossy(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())).into_owned() })
                .unwrap_or_default();
            return Err(Error::Dx("D3D12SerializeRootSignature", format!("{e}: {text}")));
        }
        let blob: ID3DBlob = blob.ok_or_else(|| Error::Dx("D3D12SerializeRootSignature", "no blob".into()))?;
        // SAFETY: the blob is a serialized root signature of that size.
        let bytes = unsafe { std::slice::from_raw_parts(blob.GetBufferPointer() as *const u8, blob.GetBufferSize()) };
        // SAFETY: as above.
        let root: ID3D12RootSignature = unsafe { ctx.device.CreateRootSignature(0, bytes) }.ctx("CreateRootSignature")?;
        crate::pso_cache::note_root(&root, bytes);
        Ok(RootLayout { root, sampler_param, group_params })
    }

    // -------------------------------------------------------------- resources

    /// A placed resource from the context's allocator with any description,
    /// flags and initial state (acceleration structures, scratch, texture
    /// arrays, typeless depth). Host-visible buffers stay mapped.
    pub struct RawResource {
        ctx: Arc<Context>,
        pub raw: ID3D12Resource,
        alloc: Option<gpu_allocator::d3d12::Resource>,
        ptr: *mut u8,
        /// Bytes (buffers).
        pub size: u64,
    }

    // SAFETY: D3D12 resources are free-threaded; the mapped pointer is only
    // reached through &self / &mut self.
    unsafe impl Send for RawResource {}
    unsafe impl Sync for RawResource {}

    impl RawResource {
        pub fn buffer(ctx: &Arc<Context>, size: u64, location: MemoryLocation, flags: D3D12_RESOURCE_FLAGS, state: D3D12_RESOURCE_STATES, name: &str) -> Result<Self> {
            let size = size.max(4).next_multiple_of(256);
            let desc = crate::resource::buffer_desc(size, flags);
            Self::create(ctx, &desc, location, ResourceCategory::Buffer, state, name, size)
        }

        /// A texture in `state`.
        pub fn texture(ctx: &Arc<Context>, desc: &D3D12_RESOURCE_DESC, state: D3D12_RESOURCE_STATES, name: &str) -> Result<Self> {
            let category = if (desc.Flags & (D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL)).0 != 0 {
                ResourceCategory::RtvDsvTexture
            } else {
                ResourceCategory::OtherTexture
            };
            Self::create(ctx, desc, MemoryLocation::GpuOnly, category, state, name, 0)
        }

        fn create(
            ctx: &Arc<Context>,
            desc: &D3D12_RESOURCE_DESC,
            location: MemoryLocation,
            category: ResourceCategory,
            state: D3D12_RESOURCE_STATES,
            name: &str,
            size: u64,
        ) -> Result<Self> {
            // Big ones get their own heap and high residency (see
            // `Context::wants_committed` / `raise_priority`).
            let committed = ctx.wants_committed(desc, location);
            let props = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
            let kind = if committed { ResourceType::Committed { heap_properties: &props, heap_flags: D3D12_HEAP_FLAG_NONE } } else { ResourceType::Placed };
            let res = ctx
                .allocator
                .lock()
                .unwrap()
                .as_mut()
                .ok_or_else(|| Error::Alloc("allocator gone".into()))?
                .create_resource(&ResourceCreateDesc {
                    name,
                    memory_location: location,
                    resource_category: category,
                    resource_desc: desc,
                    castable_formats: &[],
                    clear_value: None,
                    initial_state_or_layout: ResourceStateOrBarrierLayout::ResourceState(state),
                    resource_type: &kind,
                })
                .map_err(|e| Error::Alloc(format!("{name}: {e}")))?;
            let raw = res.resource().clone();
            if committed {
                ctx.raise_priority(&raw);
            }
            let mut ptr = std::ptr::null_mut();
            if location != MemoryLocation::GpuOnly {
                let mut p = std::ptr::null_mut();
                // SAFETY: upload/readback buffers can stay mapped for life.
                unsafe { raw.Map(0, None, Some(&mut p)) }.ctx("Map")?;
                ptr = p as *mut u8;
            }
            Ok(RawResource { ctx: ctx.clone(), raw, alloc: Some(res), ptr, size })
        }

        /// GPU virtual address (buffers).
        pub fn address(&self) -> u64 {
            // SAFETY: plain query on a live resource.
            unsafe { self.raw.GetGPUVirtualAddress() }
        }

        /// The mapped bytes of a host-visible buffer.
        pub fn mapped(&mut self) -> Option<&mut [u8]> {
            if self.ptr.is_null() {
                return None;
            }
            // SAFETY: mapped for `size` bytes (the resource is that big).
            Some(unsafe { std::slice::from_raw_parts_mut(self.ptr, self.size as usize) })
        }

        pub fn read(&self) -> Option<&[u8]> {
            if self.ptr.is_null() {
                return None;
            }
            // SAFETY: as in `mapped`.
            Some(unsafe { std::slice::from_raw_parts(self.ptr, self.size as usize) })
        }
    }

    impl Drop for RawResource {
        fn drop(&mut self) {
            if let Some(r) = self.alloc.take() {
                self.ctx.free_resource(r);
            }
        }
    }

    /// A contiguous range of the context's shader-visible view heap (the
    /// one [`Context::shader_heaps`] binds), freed on drop. The caller
    /// keeps it until the GPU is done with every list that reads it.
    pub struct ViewRange {
        ctx: Arc<Context>,
        pub start: u32,
        pub len: u32,
    }

    impl ViewRange {
        pub fn new(ctx: &Arc<Context>, len: u32) -> Result<Self> {
            let start = ctx.heaps.take_views(len, crate::descriptors::ViewUse::Range)?;
            Ok(ViewRange { ctx: ctx.clone(), start, len })
        }

        pub fn cpu(&self, i: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
            debug_assert!(i < self.len);
            self.ctx.heaps.views.cpu(self.start + i)
        }

        pub fn gpu(&self, i: u32) -> D3D12_GPU_DESCRIPTOR_HANDLE {
            debug_assert!(i < self.len);
            self.ctx.heaps.views.gpu(self.start + i)
        }
    }

    impl Drop for ViewRange {
        fn drop(&mut self) {
            self.ctx.heaps.give_views(self.start, self.len, crate::descriptors::ViewUse::Range);
        }
    }

    /// The start of the global sampler heap (the sampler table of a
    /// [`RootLayout`]).
    pub fn sampler_heap_start(ctx: &Context) -> D3D12_GPU_DESCRIPTOR_HANDLE {
        ctx.heaps.samplers.gpu(0)
    }

    // -------------------------------------------------------------------- DXR

    /// `ID3D12Device5` when the device runs DXR 1.1 (inline ray queries).
    pub fn dxr_device(ctx: &Context) -> Option<ID3D12Device5> {
        if !ctx.info.ray_query {
            return None;
        }
        ctx.device5()
    }

    /// One triangle geometry: f32x3 positions (`stride` bytes apart) at
    /// `vertices`, u32 indices at `indices` (0 for prebuild queries).
    pub fn triangles(vertices: u64, stride: u64, vertex_count: u32, indices: u64, index_count: u32, opaque: bool) -> D3D12_RAYTRACING_GEOMETRY_DESC {
        D3D12_RAYTRACING_GEOMETRY_DESC {
            Type: D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES,
            Flags: if opaque { D3D12_RAYTRACING_GEOMETRY_FLAG_OPAQUE } else { D3D12_RAYTRACING_GEOMETRY_FLAG_NONE },
            Anonymous: D3D12_RAYTRACING_GEOMETRY_DESC_0 {
                Triangles: D3D12_RAYTRACING_GEOMETRY_TRIANGLES_DESC {
                    Transform3x4: 0,
                    IndexFormat: DXGI_FORMAT_R32_UINT,
                    VertexFormat: DXGI_FORMAT_R32G32B32_FLOAT,
                    IndexCount: index_count,
                    VertexCount: vertex_count,
                    IndexBuffer: indices,
                    VertexBuffer: D3D12_GPU_VIRTUAL_ADDRESS_AND_STRIDE { StartAddress: vertices, StrideInBytes: stride },
                },
            },
        }
    }

    pub fn build_flags(fast_build: bool) -> D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS {
        if fast_build {
            D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_BUILD
        } else {
            D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE
        }
    }

    /// [`build_flags`] of a structure that is updated between builds.
    pub fn refit_flags() -> D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS {
        D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PREFER_FAST_TRACE | D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_ALLOW_UPDATE
    }

    /// Records an update in place: `inputs` as at the last build (with
    /// [`refit_flags`]) but for the vertices.
    pub fn update(list: &ID3D12GraphicsCommandList4, inputs: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS, at: u64, scratch: u64) {
        let mut inputs = *inputs;
        inputs.Flags |= D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAG_PERFORM_UPDATE;
        let desc = D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC {
            DestAccelerationStructureData: at,
            Inputs: inputs,
            SourceAccelerationStructureData: at,
            ScratchAccelerationStructureData: scratch,
        };
        // SAFETY: as for `build`; source and destination may be the same.
        unsafe { list.BuildRaytracingAccelerationStructure(&desc, None) };
    }

    /// Inputs of a one-geometry BLAS build. `geometry` must outlive every
    /// use of the result.
    pub fn blas_inputs(geometry: &D3D12_RAYTRACING_GEOMETRY_DESC, flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS) -> D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
        D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
            Type: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL,
            Flags: flags,
            NumDescs: 1,
            DescsLayout: D3D12_ELEMENTS_LAYOUT_ARRAY,
            Anonymous: D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS_0 { pGeometryDescs: geometry },
        }
    }

    /// [`blas_inputs`] over several geometries. `geometries` must outlive
    /// every use of the result.
    pub fn blas_inputs_of(geometries: &[D3D12_RAYTRACING_GEOMETRY_DESC], flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS) -> D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
        D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
            Type: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL,
            Flags: flags,
            NumDescs: geometries.len() as u32,
            DescsLayout: D3D12_ELEMENTS_LAYOUT_ARRAY,
            Anonymous: D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS_0 { pGeometryDescs: geometries.as_ptr() },
        }
    }

    /// Inputs of a TLAS build over `count` [`InstanceDesc`]s at `instances`.
    pub fn tlas_inputs(instances: u64, count: u32, flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS) -> D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
        D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
            Type: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_TOP_LEVEL,
            Flags: flags,
            NumDescs: count,
            DescsLayout: D3D12_ELEMENTS_LAYOUT_ARRAY,
            Anonymous: D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS_0 { InstanceDescs: instances },
        }
    }

    /// Sizes of the result and scratch buffers for `inputs`.
    pub fn prebuild(device: &ID3D12Device5, inputs: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS) -> D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO {
        let mut info = D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO::default();
        // SAFETY: `inputs` (and the geometry it points at) and `info` live
        // through the call.
        unsafe { device.GetRaytracingAccelerationStructurePrebuildInfo(inputs, &mut info) };
        info
    }

    /// A buffer for an acceleration structure: default heap, unordered
    /// access, in `RAYTRACING_ACCELERATION_STRUCTURE` for its whole life.
    pub fn as_buffer(ctx: &Arc<Context>, size: u64, name: &str) -> Result<RawResource> {
        let size = size.next_multiple_of(D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BYTE_ALIGNMENT as u64);
        RawResource::buffer(
            ctx,
            size,
            MemoryLocation::GpuOnly,
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_RAYTRACING_ACCELERATION_STRUCTURE,
            name,
        )
    }

    /// A build scratch buffer: default heap, unordered access, in
    /// `UNORDERED_ACCESS` for its whole life.
    pub fn scratch_buffer(ctx: &Arc<Context>, size: u64, name: &str) -> Result<RawResource> {
        let size = size.next_multiple_of(D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BYTE_ALIGNMENT as u64);
        RawResource::buffer(ctx, size, MemoryLocation::GpuOnly, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, name)
    }

    /// Records one build. `dest` and `scratch` are GPU addresses
    /// (256-byte aligned) of buffers made by [`as_buffer`] and
    /// [`scratch_buffer`], big enough per [`prebuild`] for these inputs.
    pub fn build(list: &ID3D12GraphicsCommandList4, inputs: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS, dest: u64, scratch: u64) {
        let desc = D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC {
            DestAccelerationStructureData: dest,
            Inputs: *inputs,
            SourceAccelerationStructureData: 0,
            ScratchAccelerationStructureData: scratch,
        };
        // SAFETY: recording list; `desc` (and what its inputs point at)
        // lives through the call; the inputs are in the states DXR wants
        // (the caller's job: vertex/index data in NON_PIXEL_SHADER_RESOURCE).
        unsafe { list.BuildRaytracingAccelerationStructure(&desc, None) };
    }

    /// A UAV barrier on `resource`, or on every UAV access (None): orders
    /// acceleration structure builds against each other and against the
    /// ray queries that read them.
    pub fn uav_barrier(list: &ID3D12GraphicsCommandList, resource: Option<&ID3D12Resource>) {
        let barrier = D3D12_RESOURCE_BARRIER {
            Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
            Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
            Anonymous: D3D12_RESOURCE_BARRIER_0 {
                UAV: ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: resource.map_or(ManuallyDrop::new(None), borrowed) }),
            },
        };
        // SAFETY: recording list, valid barrier.
        unsafe { list.ResourceBarrier(&[barrier]) };
    }

    /// A COM pointer for a D3D12 struct field without a reference of its
    /// own (no AddRef; the field is ManuallyDrop, so no Release either).
    /// The caller keeps `r` alive while the struct is used.
    pub fn borrowed(r: &ID3D12Resource) -> ManuallyDrop<Option<ID3D12Resource>> {
        // SAFETY: `Option<ID3D12Resource>` and `ID3D12Resource` are the same
        // non-null COM pointer; the copy is never released (ManuallyDrop).
        unsafe { std::mem::transmute_copy(r) }
    }

    /// `D3D12_RAYTRACING_INSTANCE_DESC` with its bitfields spelled out.
    #[repr(C)]
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct InstanceDesc {
        /// Object to world, row-major 3x4.
        pub transform: [f32; 12],
        /// InstanceID (24 bits) | InstanceMask << 24.
        pub id_mask: u32,
        /// InstanceContributionToHitGroupIndex (24 bits) | Flags << 24.
        pub hit_group_flags: u32,
        pub blas: u64,
    }

    const _: () = assert!(std::mem::size_of::<InstanceDesc>() == std::mem::size_of::<D3D12_RAYTRACING_INSTANCE_DESC>());
    const _: () = assert!(std::mem::size_of::<InstanceDesc>() == 64);

    impl InstanceDesc {
        /// `custom_index` is `CommittedInstanceID()` / WGSL
        /// `instance_custom_data` (24 bits). No instance flags: culling as
        /// the ray asks, opacity from the geometry.
        pub fn new(transform: [f32; 12], custom_index: u32, mask: u8, blas: u64) -> Self {
            InstanceDesc { transform, id_mask: (custom_index & 0xff_ffff) | (mask as u32) << 24, hit_group_flags: 0, blas }
        }

        pub fn bytes(instances: &[InstanceDesc]) -> &[u8] {
            // SAFETY: plain-old-data, repr(C) with no padding (64 bytes).
            unsafe { std::slice::from_raw_parts(instances.as_ptr() as *const u8, std::mem::size_of_val(instances)) }
        }
    }

    /// Writes an SRV of the TLAS at `location` (its buffer's GPU address)
    /// into `dst`.
    pub fn tlas_srv(device: &ID3D12Device, location: u64, dst: D3D12_CPU_DESCRIPTOR_HANDLE) {
        let d = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_UNKNOWN,
            ViewDimension: D3D12_SRV_DIMENSION_RAYTRACING_ACCELERATION_STRUCTURE,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                RaytracingAccelerationStructure: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_SRV { Location: location },
            },
        };
        // SAFETY: an acceleration structure view takes no resource (its
        // address is in the description); `dst` is a CBV/SRV/UAV slot.
        unsafe { device.CreateShaderResourceView(None, Some(&d), dst) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PBR: &str = include_str!("../../sor-native/src/backend/pbr.wgsl");
    const COMMON: &str = include_str!("../../sor-native/src/backend/rt_common.wgsl");

    fn view_source(pass: &str, rq: bool) -> String {
        format!("{}{PBR}\n{COMMON}\n{pass}", if rq { "enable wgpu_ray_query;\n" } else { "" })
    }

    fn check(src: &str, entries: &[(Stage, &str)], expect: &[(u32, u32, BindKind)]) -> Vec<Reflected> {
        let (module, info) = parse(src).unwrap_or_else(|e| panic!("{e}"));
        let r = reflect(&module, &info, entries).unwrap();
        let got: Vec<(u32, u32, BindKind)> = r.iter().map(|r| (r.group, r.binding, r.kind)).collect();
        assert_eq!(got, expect);
        for &(stage, entry) in entries {
            for model in [Model::Sm6(5), Model::Sm6(7)] {
                let h = entry_hlsl(&module, stage, entry, model).unwrap_or_else(|e| panic!("{entry}: {e}"));
                assert!(!h.source.is_empty());
            }
        }
        r
    }

    const T: BindKind = BindKind::Texture { array: false, depth: false };
    const TD: BindKind = BindKind::Texture { array: false, depth: true };
    const TA: BindKind = BindKind::Texture { array: true, depth: false };
    const S: BindKind = BindKind::StorageTexture { array: false };
    const U: BindKind = BindKind::Uniform;
    const SR: BindKind = BindKind::StorageRead;

    #[test]
    fn trace_shader() {
        let src = view_source(include_str!("../../sor-native/src/backend/rt_trace.wgsl"), true);
        let r = check(
            &src,
            &[(Stage::Compute, "main")],
            &[
                (0, 0, U),
                (0, 1, TD),
                (0, 2, T),
                (0, 3, S),
                (0, 4, S),
                (0, 5, S),
                (0, 6, S),
                (0, 7, T),
                (0, 8, T),
                (1, 0, BindKind::AccelerationStructure),
                (1, 1, SR),
                (1, 2, SR),
                (1, 3, SR),
                (1, 4, SR),
                (1, 5, SR),
                (1, 6, SR),
                (1, 7, TA),
                (1, 8, BindKind::Sampler { comparison: false }),
            ],
        );
        let (module, _) = parse(&src).unwrap();
        assert!(uses_ray_query(&module));
        let h = entry_hlsl(&module, Stage::Compute, "main", Model::Sm6(5)).unwrap();
        let s = &h.source;
        assert!(s.contains("RaytracingAccelerationStructure"), "{s}");
        assert!(s.contains("register(t0, space1)"), "TLAS at t0 space1: {s}");
        assert!(s.contains("register(t1, space255)"), "sampler index buffer of group 1: {s}");
        assert!(s.contains("register(u3)") || s.contains("register(u3, space0)"), "{s}");
        let g = group_layouts(&r);
        assert_eq!(g.len(), 2);
        assert_eq!((g[0].table_len, g[0].sampler_slots), (9, 0));
        // Eight views, the sampler's index buffer last.
        assert_eq!((g[1].table_len, g[1].sampler_slots), (9, 9));
        assert_eq!(g[1].entry(7).unwrap().offset, 7);
        assert_eq!(g[1].entry(8).unwrap().offset, u32::MAX);
    }

    #[test]
    fn denoise_shaders() {
        let temporal = view_source(include_str!("../../sor-native/src/backend/rt_temporal.wgsl"), false);
        let mut e = vec![(0, 0, U)];
        e.extend((1..=10).map(|b| (0, b, T)));
        e.push((0, 11, TD));
        e.extend((12..=15).map(|b| (0, b, S)));
        check(&temporal, &[(Stage::Compute, "main")], &e);

        let atrous = view_source(include_str!("../../sor-native/src/backend/rt_atrous.wgsl"), false);
        let mut e = vec![(0, 0, U)];
        e.extend((1..=5).map(|b| (0, b, T)));
        e.extend((6..=8).map(|b| (0, b, S)));
        e.push((0, 9, U));
        check(&atrous, &[(Stage::Compute, "main")], &e);

        let resolve = view_source(include_str!("../../sor-native/src/backend/rt_resolve.wgsl"), false);
        let mut e = vec![(0, 0, U), (0, 1, TD)];
        e.extend((2..=6).map(|b| (0, b, T)));
        e.extend((7..=9).map(|b| (0, b, S)));
        check(&resolve, &[(Stage::Compute, "main")], &e);
    }

    /// The path tracer's shaders (`sor_native::rt::pt::sources`, assembled
    /// the same way here) parse, validate and translate to HLSL SM 6.5 and
    /// 6.7 entry by entry.
    #[test]
    fn path_tracing_shaders() {
        let b = |f: &str| -> String { std::fs::read_to_string(format!("{}/../sor-native/src/backend/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap() };
        let traced = |pass: &str| format!("enable wgpu_ray_query;\n{PBR}\n{COMMON}\n{}\n{}\n{}\n{}", b("rt_trace.wgsl"), b("pt_common.wgsl"), b("pt_light.wgsl"), b(pass));
        let sets: Vec<(String, Vec<(Stage, &str)>, bool)> = vec![
            (traced("pt_di.wgsl"), vec![(Stage::Compute, "di_main"), (Stage::Compute, "di_initial"), (Stage::Compute, "di_spatial")], true),
            (traced("pt_gi.wgsl"), vec![(Stage::Compute, "gi_initial"), (Stage::Compute, "gi_spatial")], true),
            (traced("pt_spec.wgsl"), vec![(Stage::Compute, "spec_main")], true),
            (
                format!("enable wgpu_ray_query;\n{PBR}\n{COMMON}\n{}\n{}", b("rt_trace.wgsl"), b("rt_volume.wgsl")),
                vec![(Stage::Compute, "volume")],
                true,
            ),
            (
                // Dynamic and real lights' shadows (`rt::game::dynlights`).
                format!("enable wgpu_ray_query;\n{PBR}\n{COMMON}\n{}\n{}", b("rt_trace.wgsl"), b("rt_dyn.wgsl")),
                vec![(Stage::Compute, "dyn_lights"), (Stage::Compute, "dyn_half"), (Stage::Compute, "dyn_resolve")],
                true,
            ),
            (
                format!("{PBR}\n{COMMON}\n{}\n{}", b("pt_common.wgsl"), b("pt_denoise.wgsl")),
                vec![(Stage::Compute, "dn_temporal"), (Stage::Compute, "dn_atrous"), (Stage::Compute, "dn_remod")],
                false,
            ),
            (
                format!("{}\n{}", b("pt_match.wgsl"), b("rr_up.wgsl")),
                vec![(Stage::Vertex, "vs_rr"), (Stage::Fragment, "fs_guides"), (Stage::Fragment, "fs_colour"), (Stage::Fragment, "fs_show"), (Stage::Fragment, "fs_back"), (Stage::Compute, "cs_stand_in")],
                false,
            ),
            (
                format!("{PBR}\n{}\n{}", b("pt_match.wgsl"), b("pt_game.wgsl")),
                vec![(Stage::Vertex, "vs_pt"), (Stage::Fragment, "fs_pt"), (Stage::Fragment, "fs_pt_depth"), (Stage::Fragment, "fs_pt_solid"), (Stage::Fragment, "fs_pt_blend"), (Stage::Vertex, "vs_pt_full"), (Stage::Fragment, "fs_pt_comp")],
                false,
            ),
        ];
        for (src, entries, rq) in sets {
            let (module, info) = parse(&src).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(uses_ray_query(&module), rq);
            for &(stage, entry) in &entries {
                let r = reflect(&module, &info, &[(stage, entry)]).unwrap_or_else(|e| panic!("{entry}: {e}"));
                group_layouts(&r);
                for model in [Model::Sm6(5), Model::Sm6(7)] {
                    let h = entry_hlsl(&module, stage, entry, model).unwrap_or_else(|e| panic!("{entry}: {e}"));
                    assert!(!h.source.is_empty());
                }
            }
        }
    }

    /// The skinning pass of the ray tracing scene (`sor_native::rt::skin`).
    #[test]
    fn skin_shader() {
        const RW: BindKind = BindKind::StorageReadWrite;
        let r = check(
            include_str!("../../sor-native/src/backend/rt_skin.wgsl"),
            &[(Stage::Compute, "main")],
            &[(0, 0, SR), (0, 1, SR), (0, 2, SR), (0, 3, SR), (0, 4, RW), (0, 5, RW), (0, 6, SR)],
        );
        let g = group_layouts(&r);
        assert_eq!(g.iter().map(|g| (g.group, g.table_len, g.sampler_slots)).collect::<Vec<_>>(), vec![(0, 7, 0)]);
    }

    #[test]
    fn game_shaders() {
        let src = format!("{PBR}\n{}", include_str!("../../sor-native/src/backend/rt_game.wgsl"));
        let r = check(
            &src,
            &[(Stage::Vertex, "vs_pre"), (Stage::Fragment, "fs_pre")],
            &[(0, 0, U), (1, 0, U), (2, 0, TA), (2, 1, BindKind::Sampler { comparison: false }), (2, 2, TA)],
        );
        let g = group_layouts(&r);
        assert_eq!(g.iter().map(|g| (g.group, g.table_len, g.sampler_slots)).collect::<Vec<_>>(), vec![(0, 1, 0), (1, 1, 0), (2, 3, 2)]);
        let mut e = vec![(0, 0, U), (0, 1, T), (0, 2, TD), (0, 3, TD)];
        e.extend((4..=9).map(|b| (0, b, T)));
        e.push((0, 10, U));
        // pre_light (the prepass's real lights, real-lights-cell-v1).
        e.push((0, 11, T));
        check(&src, &[(Stage::Vertex, "vs_full"), (Stage::Fragment, "fs_comp")], &e);
        // Pruned: the prepass's HLSL does not declare the composite's
        // uniform at the same register (and the other way round).
        let (module, _) = parse(&src).unwrap();
        let pre = entry_hlsl(&module, Stage::Fragment, "fs_pre", Model::Sm6(5)).unwrap().source;
        assert!(!pre.contains("scene_color"), "{pre}");
        let comp = entry_hlsl(&module, Stage::Fragment, "fs_comp", Model::Sm6(5)).unwrap().source;
        assert!(!comp.contains("pack_maps"), "{comp}");
        assert!(!uses_ray_query(&module));
    }
}
