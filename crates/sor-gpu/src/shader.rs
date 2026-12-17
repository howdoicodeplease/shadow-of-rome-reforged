//! WGSL front end: parse and validate once, write SPIR-V per entry point
//! with the same naga options wgpu used (so shaders compute the same
//! values), and derive bind group layouts for `layout: None` pipelines.

use crate::types::*;
use naga::valid::{Capabilities, ValidationFlags, Validator};

/// A parsed, validated WGSL module.
pub struct Parsed {
    pub module: naga::Module,
    pub info: naga::valid::ModuleInfo,
}

pub fn parse(src: &str, label: Option<&str>) -> Result<Parsed, String> {
    let module = naga::front::wgsl::parse_str(src).map_err(|e| format!("{}: {}", label.unwrap_or("shader"), e.emit_to_string(src)))?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .map_err(|e| format!("{}: {}", label.unwrap_or("shader"), e.emit_to_string(src)))?;
    Ok(Parsed { module, info })
}

fn stage_of(s: ShaderStages) -> naga::ShaderStage {
    if s.contains(ShaderStages::VERTEX) {
        naga::ShaderStage::Vertex
    } else if s.contains(ShaderStages::FRAGMENT) {
        naga::ShaderStage::Fragment
    } else {
        naga::ShaderStage::Compute
    }
}

/// The entry point's name: `entry`, or the module's only one for `stage`.
pub fn entry_name(p: &Parsed, stage: ShaderStages, entry: Option<&str>) -> Result<String, String> {
    if let Some(e) = entry {
        return Ok(e.to_string());
    }
    let st = stage_of(stage);
    let mut it = p.module.entry_points.iter().filter(|e| e.stage == st);
    match (it.next(), it.next()) {
        (Some(e), None) => Ok(e.name.clone()),
        _ => Err(format!("no single {st:?} entry point; name one")),
    }
}

/// SPIR-V for one entry point, written like wgpu-hal's Vulkan backend.
pub fn spirv(p: &Parsed, stage: ShaderStages, entry: &str, robust_image: bool) -> Result<Vec<u32>, String> {
    use naga::back::spv;
    use naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy};
    let mut flags = spv::WriterFlags::empty();
    flags.set(spv::WriterFlags::LABEL_VARYINGS, true);
    flags.set(spv::WriterFlags::FORCE_POINT_SIZE, true);
    let options = spv::Options {
        lang_version: (1, 3),
        flags,
        bounds_check_policies: BoundsCheckPolicies {
            index: BoundsCheckPolicy::Restrict,
            buffer: BoundsCheckPolicy::Restrict,
            image_load: if robust_image { BoundsCheckPolicy::Unchecked } else { BoundsCheckPolicy::Restrict },
            binding_array: BoundsCheckPolicy::Unchecked,
        },
        zero_initialize_workgroup_memory: spv::ZeroInitializeWorkgroupMemoryMode::Polyfill,
        force_loop_bounding: true,
        ..Default::default()
    };
    let pipeline = spv::PipelineOptions { shader_stage: stage_of(stage), entry_point: entry.to_string() };
    spv::write_vec(&p.module, &p.info, &options, Some(&pipeline)).map_err(|e| e.to_string())
}

/// Bind group layout entries the given entry points use, per group, for
/// pipelines made with `layout: None` (as wgpu derives them).
pub fn derive_layouts(stages: &[(&Parsed, ShaderStages, &str)]) -> Vec<Vec<BindGroupLayoutEntry>> {
    let mut groups: Vec<Vec<BindGroupLayoutEntry>> = Vec::new();
    for &(p, stage, entry) in stages {
        let Some(ep_index) = p.module.entry_points.iter().position(|e| e.name == entry && e.stage == stage_of(stage)) else { continue };
        let fi = p.info.get_entry_point(ep_index);
        for (handle, var) in p.module.global_variables.iter() {
            let Some(rb) = var.binding.as_ref() else { continue };
            if fi[handle].is_empty() {
                continue;
            }
            let ty = match (&var.space, &p.module.types[var.ty].inner) {
                (naga::AddressSpace::Uniform, _) => {
                    BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }
                }
                (naga::AddressSpace::Storage { access }, _) => BindingType::Buffer {
                    ty: BufferBindingType::Storage { read_only: !access.contains(naga::StorageAccess::STORE) },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                (_, naga::TypeInner::Sampler { comparison }) => {
                    BindingType::Sampler(if *comparison { SamplerBindingType::Comparison } else { SamplerBindingType::Filtering })
                }
                (_, naga::TypeInner::Image { class, arrayed, .. }) => {
                    let view_dimension = if *arrayed { TextureViewDimension::D2Array } else { TextureViewDimension::D2 };
                    match class {
                        naga::ImageClass::Depth { .. } => {
                            BindingType::Texture { sample_type: TextureSampleType::Depth, view_dimension, multisampled: false }
                        }
                        naga::ImageClass::Storage { format, access } => BindingType::StorageTexture {
                            access: if access.contains(naga::StorageAccess::LOAD) {
                                StorageTextureAccess::ReadWrite
                            } else {
                                StorageTextureAccess::WriteOnly
                            },
                            format: match format {
                                naga::StorageFormat::Rgba16Float => TextureFormat::Rgba16Float,
                                naga::StorageFormat::Rgba32Float => TextureFormat::Rgba32Float,
                                naga::StorageFormat::R32Float => TextureFormat::R32Float,
                                _ => TextureFormat::Rgba8Unorm,
                            },
                            view_dimension,
                        },
                        naga::ImageClass::Sampled { kind, multi } => BindingType::Texture {
                            sample_type: match kind {
                                naga::ScalarKind::Uint => TextureSampleType::Uint,
                                naga::ScalarKind::Sint => TextureSampleType::Sint,
                                _ => TextureSampleType::Float { filterable: true },
                            },
                            view_dimension,
                            multisampled: *multi,
                        },
                        _ => continue,
                    }
                }
                _ => continue,
            };
            let g = rb.group as usize;
            if groups.len() <= g {
                groups.resize(g + 1, Vec::new());
            }
            if let Some(e) = groups[g].iter_mut().find(|e| e.binding == rb.binding) {
                e.visibility |= stage;
            } else {
                groups[g].push(BindGroupLayoutEntry { binding: rb.binding, visibility: stage, ty, count: None });
            }
        }
    }
    for g in &mut groups {
        g.sort_by_key(|e| e.binding);
    }
    groups
}
