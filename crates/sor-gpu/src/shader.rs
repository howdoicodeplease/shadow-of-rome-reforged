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

/// Register space of `var<immediate>` (b0) and naga's first-vertex /
/// first-instance constants (b1) on Direct3D 12.
pub const ROOT_CONSTANTS_SPACE: u8 = 254;

/// HLSL for one entry point (Direct3D 12), written like wgpu-hal's D3D12
/// backend: `@group(g) @binding(b)` at register b, space g; samplers through
/// naga's sampler heap + per-group index buffer (t{g}, space255);
/// `var<immediate>` at b0 and vertex/instance base constants at b1 in space
/// 254. `sm6_minor`: shader model 6.x, or None for 5.1 (FXC). Returns the
/// source and the entry point's name in it.
pub fn hlsl(p: &Parsed, stage: ShaderStages, entry: &str, sm6_minor: Option<u8>) -> Result<(String, String), String> {
    use naga::back::hlsl;
    let shader_model = match sm6_minor {
        None => hlsl::ShaderModel::V5_1,
        Some(0) => hlsl::ShaderModel::V6_0,
        Some(1) => hlsl::ShaderModel::V6_1,
        Some(2) => hlsl::ShaderModel::V6_2,
        Some(3) => hlsl::ShaderModel::V6_3,
        Some(4) => hlsl::ShaderModel::V6_4,
        Some(5) => hlsl::ShaderModel::V6_5,
        Some(6) => hlsl::ShaderModel::V6_6,
        Some(_) => hlsl::ShaderModel::V6_7,
    };
    let target = |register| hlsl::BindTarget { space: ROOT_CONSTANTS_SPACE, register, ..Default::default() };
    let options = hlsl::Options {
        shader_model,
        fake_missing_bindings: true,
        special_constants_binding: Some(target(1)),
        immediates_target: Some(target(0)),
        zero_initialize_workgroup_memory: true,
        restrict_indexing: true,
        force_loop_bounding: true,
        ..Default::default()
    };
    let st = stage_of(stage);
    let pipeline = hlsl::PipelineOptions { entry_point: Some((st, entry.to_string())), multisampled: false };
    let mut source = String::new();
    let mut w = hlsl::Writer::new(&mut source, &options, &pipeline);
    let reflection = w.write(&p.module, &p.info, None).map_err(|e| e.to_string())?;
    let mut names = reflection.entry_point_names;
    let at = if names.len() == p.module.entry_points.len() {
        p.module.entry_points.iter().position(|e| e.name == entry && e.stage == st).ok_or_else(|| format!("no {st:?} entry point {entry}"))?
    } else {
        0
    };
    if at >= names.len() {
        return Err(format!("no {st:?} entry point {entry}"));
    }
    let name = names.swap_remove(at).map_err(|e| e.to_string())?;
    Ok((source, name))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every stand-alone WGSL file in the workspace that parses also turns
    /// into HLSL for each entry point (Direct3D 12), for shader model 6.7
    /// and 5.1. Files that are pieces of bigger shaders don't parse alone
    /// and are skipped.
    #[test]
    fn every_wgsl_file_translates_to_hlsl() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut stack = vec![root];
        let (mut files, mut entries, mut failed) = (0, 0, Vec::new());
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if !p.ends_with("target") {
                        stack.push(p);
                    }
                    continue;
                }
                if p.extension().is_none_or(|x| x != "wgsl") {
                    continue;
                }
                let Ok(src) = std::fs::read_to_string(&p) else { continue };
                let Ok(parsed) = parse(&src, None) else { continue };
                files += 1;
                for ep in &parsed.module.entry_points {
                    let stage = match ep.stage {
                        naga::ShaderStage::Vertex => ShaderStages::VERTEX,
                        naga::ShaderStage::Fragment => ShaderStages::FRAGMENT,
                        naga::ShaderStage::Compute => ShaderStages::COMPUTE,
                        _ => continue,
                    };
                    entries += 1;
                    for sm in [Some(7), None] {
                        if let Err(e) = hlsl(&parsed, stage, &ep.name, sm) {
                            failed.push(format!("{} {} ({sm:?}): {e}", p.display(), ep.name));
                        }
                    }
                }
            }
        }
        eprintln!("{files} WGSL files, {entries} entry points");
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }
}
