//! The ray tracing path (`RtScene`, `RtView`, `GameRt`) on the Vulkan
//! backend (`RtVk`, validation on), against the CPU reference in
//! `sor_native::rt::reference`. Skipped when there is no Vulkan device;
//! software Vulkan (Mesa's lavapipe) has ray queries.

use rhi_vk::Options;
use sor_native::pbr::{flags, PbrId, PbrMaterial};
use sor_native::rt::gpu::{Format, Image, ImageDesc, ImageUsage, RtGpu};
use sor_native::rt::reference::{f16_to_f32, shapes, CpuScene, PinholeCamera, Prepass};
use sor_native::rt::*;
use sor_native_rhi::rt_vk::RtVk;

fn gpu() -> Option<RtVk> {
    match RtVk::standalone_with(&Options { validation: true, ..Default::default() }) {
        Ok(g) if g.ray_tracing() => Some(g),
        Ok(_) => {
            eprintln!("skipped: the Vulkan device has no ray queries");
            None
        }
        Err(e) => {
            eprintln!("skipped: no Vulkan device ({e})");
            None
        }
    }
}

const W: u32 = 96;
const H: u32 = 64;

/// A scene on both sides: the GPU's and the CPU reference's.
struct World {
    gpu: RtVk,
    scene: RtScene,
    cpu: CpuScene,
    next_key: u64,
    materials: Vec<PbrMaterial>,
    /// Prepass images made so far (freed with the world).
    images: Vec<Image>,
}

impl World {
    fn new() -> Option<World> {
        let gpu = gpu()?;
        Some(World { gpu, scene: RtScene::new(), cpu: CpuScene::default(), next_key: 1, materials: vec![PbrMaterial::default()], images: Vec::new() })
    }

    fn material(&mut self, m: PbrMaterial, albedo: Option<AlbedoImage>) -> PbrId {
        let id = PbrId(self.materials.len() as u32);
        self.scene.set_material(id, &m, albedo);
        self.materials.push(m);
        id
    }

    /// Adds a static mesh and places it every frame from now on.
    fn add(&mut self, mesh: (Vec<RtVertex>, Vec<u32>), material: PbrId, opaque: bool) -> u64 {
        let key = self.next_key;
        self.next_key += 1;
        self.scene.add_static(key, &RtMesh { vertices: &mesh.0, indices: &mesh.1, opaque, micromap: None });
        self.cpu.add(&mesh.0, &mesh.1, &RtInstance::IDENTITY, material.0, true);
        key
    }

    fn prepass(&mut self, cam: &PinholeCamera) -> (Prepass, Image, Image) {
        let mats = &self.materials;
        let pre = cam.prepass(&self.cpu, &|m| (mats[m as usize].roughness, mats[m as usize].metallic));
        let (depth, normal) = sor_native::rt::reference::upload_prepass(&mut self.gpu, &pre);
        self.images.extend([depth, normal]);
        (pre, depth, normal)
    }

    fn view(&mut self, settings: RtSettings) -> RtView {
        RtView::new(&mut self.gpu, [W, H], settings)
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.scene.destroy(&mut self.gpu);
        for i in self.images.drain(..) {
            self.gpu.destroy_image(i);
        }
        if !std::thread::panicking() {
            assert_eq!(self.gpu.validation_errors(), 0, "Vulkan validation errors");
        }
    }
}

/// Reads a whole image back as RGBA f32 (`Rgba8Unorm` or `Rgba16Float`).
fn read(gpu: &mut RtVk, image: Image) -> Vec<[f32; 4]> {
    let data = gpu.read_image(image).expect("standalone read-back");
    let bpp = data.len() / (W * H) as usize;
    data.chunks_exact(bpp)
        .map(|p| {
            if bpp == 4 {
                [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, p[3] as f32 / 255.0]
            } else {
                std::array::from_fn(|c| f16_to_f32(u16::from_le_bytes([p[c * 2], p[c * 2 + 1]])))
            }
        })
        .collect()
}

struct Shot {
    vis: Vec<[f32; 4]>,
    irr: Vec<[f32; 4]>,
    refl: Vec<[f32; 4]>,
}

/// Renders `frames` frames of a still scene and reads the outputs back.
/// `per_frame` re-adds the frame's instances (and dynamic meshes).
#[allow(clippy::too_many_arguments)]
fn render(world: &mut World, view: &mut RtView, cam: &PinholeCamera, depth: Image, normal: Image, lights: &[RtLight], ambient: [f32; 3], frames: u32, per_frame: &mut dyn FnMut(&mut RtScene)) -> Shot {
    for _ in 0..frames {
        per_frame(&mut world.scene);
        world.scene.build(&mut world.gpu);
        view.render(
            &mut world.gpu,
            &world.scene,
            &RtFrameInput {
                depth,
                normal_rough: normal,
                motion: None,
                world_from_pixel: cam.world_from_pixel(),
                prev_pixel_from_world: cam.pixel_from_world(),
                camera_position: cam.position,
                depth_clear: 1.0,
                motion_scale: 1.0,
                lights,
                ambient,
                room: None,
                reset_history: false,
            },
        );
        world.gpu.flush();
    }
    let out = view.outputs();
    Shot { vis: read(&mut world.gpu, out.visibility), irr: read(&mut world.gpu, out.irradiance), refl: read(&mut world.gpu, out.reflection) }
}

fn sun(to_light: [f32; 3]) -> RtLight {
    RtLight { kind: RtLightKind::Directional { to_light: sor_native::pbr::normalize(to_light), angular_radius: 0.0 }, color: [3.0, 3.0, 3.0] }
}

fn floor(size: f32, color: [u8; 4]) -> (Vec<RtVertex>, Vec<u32>) {
    shapes::quad([[-size, 0.0, size], [size, 0.0, size], [size, 0.0, -size], [-size, 0.0, -size]], [0.0, 1.0, 0.0], 4.0, color)
}

fn raw(settings: RtSettings) -> RtSettings {
    RtSettings { denoise: false, half_res: false, ao_radius: 2.0, max_distance: 200.0, bias: 0.002, ..settings }
}

fn pixel(cam: &PinholeCamera, pre: &Prepass, world: [f32; 3]) -> usize {
    // The pixel whose primary hit is closest to a world point.
    let mut best = (f32::MAX, 0);
    for (i, h) in pre.hits.iter().enumerate() {
        if let Some(h) = h {
            let d = (0..3).map(|k| (h.position[k] - world[k]).powi(2)).sum::<f32>();
            if d < best.0 {
                best = (d, i);
            }
        }
    }
    assert!(best.0 < 0.3, "no pixel near {world:?} (camera at {:?})", cam.position);
    best.1
}

#[test]
fn shadows_match_the_cpu_reference() {
    let Some(mut w) = World::new() else { return };
    let grey = w.material(PbrMaterial::default(), None);
    let ground = w.add(floor(12.0, [255; 4]), grey, true);
    let block = w.add(shapes::cuboid([-2.0, 0.5, -2.0], [2.0, 3.5, 2.0], [255; 4]), grey, true);
    let pillar = w.add(shapes::column([4.0, 0.0, -2.0], 0.6, 4.0, 16, [255; 4]), grey, true);
    let cam = PinholeCamera::look_at([7.0, 6.0, 11.0], [0.5, 1.0, 0.0], 50.0, [W, H]);
    let (pre, depth, normal) = w.prepass(&cam);
    let light = sun([-0.7, 0.6, 0.35]);
    let RtLightKind::Directional { to_light, .. } = light.kind else { unreachable!() };
    let mut view = w.view(raw(RtSettings::preset(RtQuality::Shadows)));
    let shot = render(&mut w, &mut view, &cam, depth, normal, &[light], [0.1; 3], 1, &mut |s| {
        for key in [ground, block, pillar] {
            s.add_instance(RtInstance::new(key, PbrId(1)));
        }
    });
    let (mut same, mut total, mut shadowed) = (0, 0, 0);
    for (i, hit) in pre.hits.iter().enumerate() {
        let Some(hit) = hit else {
            assert_eq!(shot.vis[i][0], 1.0, "empty pixel {i} must read as lit");
            continue;
        };
        let facing = sor_native::pbr::dot(hit.normal, to_light) > 0.0;
        let origin: [f32; 3] = std::array::from_fn(|k| hit.position[k] + hit.normal[k] * 0.02);
        let lit = facing && !w.cpu.occluded(origin, to_light, 200.0);
        total += 1;
        shadowed += !lit as u32;
        same += ((shot.vis[i][0] > 0.5) == lit) as u32;
    }
    assert!(shadowed * 12 > total, "the scene should have real shadow ({shadowed} of {total})");
    assert!(same as f32 >= total as f32 * 0.99, "GPU shadows agree with the CPU on only {same} of {total} pixels");
    eprintln!("shadows: {same}/{total} pixels match the CPU reference ({shadowed} in shadow)");
}

#[test]
fn occlusion_and_bounce_light_behave() {
    let Some(mut w) = World::new() else { return };
    let white = w.material(PbrMaterial::default(), None);
    let red = w.material(PbrMaterial { base_color: [0.9, 0.05, 0.05, 1.0], ..Default::default() }, None);
    let ground = w.add(floor(12.0, [255; 4]), white, true);
    // A tall red wall along x = -3, facing +x, lit by the sun.
    let wall = w.add(shapes::quad([[-3.0, 0.0, 6.0], [-3.0, 0.0, -6.0], [-3.0, 6.0, -6.0], [-3.0, 6.0, 6.0]], [1.0, 0.0, 0.0], 1.0, [255; 4]), red, true);
    let cam = PinholeCamera::look_at([5.0, 7.0, 9.0], [-1.0, 0.0, 0.0], 50.0, [W, H]);
    let (pre, depth, normal) = w.prepass(&cam);
    let lights = [sun([1.0, 0.8, 0.2])];
    let settings = RtSettings { gi: true, ao: true, shadows: true, ..raw(RtSettings::preset(RtQuality::Off)) };
    let mut place = |s: &mut RtScene| {
        s.add_instance(RtInstance::new(ground, white));
        s.add_instance(RtInstance::new(wall, red));
    };

    // One raw frame: noisy.
    let mut view = w.view(settings);
    let noisy = render(&mut w, &mut view, &cam, depth, normal, &lights, [0.0; 3], 1, &mut place);
    // Forty denoised frames: converged.
    let mut view = w.view(RtSettings { denoise: true, ..settings });
    let clean = render(&mut w, &mut view, &cam, depth, normal, &lights, [0.0; 3], 40, &mut place);

    let near = pixel(&cam, &pre, [-2.6, 0.0, 0.0]);
    let far = pixel(&cam, &pre, [4.0, 0.0, 0.0]);
    // Bounce light: the floor by the wall picks up red, far away it does not.
    let (n, f) = (clean.irr[near], clean.irr[far]);
    assert!(n[0] > 0.15, "floor by the red wall gets bounce light: {n:?}");
    assert!(n[0] > 4.0 * n[1], "and it is red: {n:?}");
    assert!(n[0] > 3.0 * f[0], "far floor gets much less: near {n:?} far {f:?}");
    // Occlusion: the corner is darker than the open floor.
    assert!(clean.vis[near][3] < 0.8, "corner occlusion {}", clean.vis[near][3]);
    assert!(clean.vis[far][3] > 0.97, "open floor occlusion {}", clean.vis[far][3]);

    // The denoiser removes noise without changing the level: compare a
    // patch of floor next to the wall.
    let patch: Vec<usize> = pre
        .hits
        .iter()
        .enumerate()
        .filter(|(_, h)| h.is_some_and(|h| h.normal[1] > 0.9 && (-2.2..-1.4).contains(&h.position[0]) && h.position[2].abs() < 1.5))
        .map(|(i, _)| i)
        .collect();
    assert!(patch.len() > 20, "patch has {} pixels", patch.len());
    let stats = |img: &[[f32; 4]]| {
        let mean = patch.iter().map(|&i| img[i][0]).sum::<f32>() / patch.len() as f32;
        let var = patch.iter().map(|&i| (img[i][0] - mean).powi(2)).sum::<f32>() / patch.len() as f32;
        (mean, var.sqrt())
    };
    let (noisy_mean, noisy_dev) = stats(&noisy.irr);
    let (clean_mean, clean_dev) = stats(&clean.irr);
    assert!(clean_dev * 4.0 < noisy_dev, "denoised deviation {clean_dev} vs raw {noisy_dev}");
    assert!((clean_mean - noisy_mean).abs() < 0.35 * noisy_mean.max(0.05), "denoising kept the level: {clean_mean} vs raw {noisy_mean}");
    eprintln!("bounce light near wall {n:?}, far {f:?}; patch mean raw {noisy_mean:.3} dev {noisy_dev:.3}, denoised {clean_mean:.3} dev {clean_dev:.3}");
}

#[test]
fn reflections_show_what_is_above() {
    let Some(mut w) = World::new() else { return };
    let mirror = w.material(PbrMaterial { roughness: 0.02, metallic: 1.0, ..Default::default() }, None);
    let lamp = w.material(PbrMaterial { base_color: [0.0, 0.0, 0.0, 1.0], emissive: [0.2, 2.0, 0.3], flags: flags::EMISSIVE, ..Default::default() }, None);
    let ground = w.add(floor(12.0, [255; 4]), mirror, true);
    let block = w.add(shapes::cuboid([-1.0, 2.0, -1.0], [1.0, 3.0, 1.0], [255; 4]), lamp, true);
    let cam = PinholeCamera::look_at([0.0, 4.0, 10.0], [0.0, 0.0, 0.0], 50.0, [W, H]);
    let (pre, depth, normal) = w.prepass(&cam);
    let settings = RtSettings { reflections: true, ..raw(RtSettings::preset(RtQuality::Off)) };
    let mut view = w.view(settings);
    let shot = render(&mut w, &mut view, &cam, depth, normal, &[], [0.05, 0.05, 0.3], 1, &mut |s| {
        s.add_instance(RtInstance::new(ground, mirror));
        s.add_instance(RtInstance::new(block, lamp));
    });
    // The mirror point of the lamp, seen from the camera: where the ray
    // from the eye to the lamp's mirror image (y -> -y) crosses the floor.
    // Eye (0,4,10), image centre (0,-2.5,0): crosses y = 0 at z = 10 - 10*4/6.5.
    let under = pixel(&cam, &pre, [0.0, 0.0, 10.0 - 10.0 * 4.0 / 6.5]);
    let r = shot.refl[under];
    assert!((r[1] - 2.0).abs() < 0.1 && (r[0] - 0.2).abs() < 0.05, "mirror shows the lamp: {r:?}");
    assert!(r[3] > 1.0, "with a hit distance: {r:?}");
    // Away from it the mirror shows the sky colour.
    let side = pixel(&cam, &pre, [3.5, 0.0, 3.0]);
    let s = shot.refl[side];
    assert!((s[2] - 0.3).abs() < 0.02 && s[1] < 0.1, "mirror shows the sky: {s:?}");
    // A rough floor gets no reflection ray: alpha says fallback.
    let rough = w.material(PbrMaterial { roughness: 0.9, ..Default::default() }, None);
    let _ = rough;
    w.materials[mirror.0 as usize].roughness = 0.9;
    let (_, depth, normal) = w.prepass(&cam);
    let shot = render(&mut w, &mut view, &cam, depth, normal, &[], [0.05, 0.05, 0.3], 1, &mut |s| {
        s.add_instance(RtInstance::new(ground, mirror));
        s.add_instance(RtInstance::new(block, lamp));
    });
    assert_eq!(shot.refl[under][3], -1.0);
}

#[test]
fn skinned_meshes_move_their_shadows() {
    let Some(mut w) = World::new() else { return };
    let grey = w.material(PbrMaterial::default(), None);
    let ground = w.add(floor(12.0, [255; 4]), grey, true);
    let cam = PinholeCamera::look_at([0.0, 9.0, 9.0], [0.0, 0.0, 0.0], 50.0, [W, H]);
    let (pre, depth, normal) = w.prepass(&cam);
    let mut view = w.view(raw(RtSettings::preset(RtQuality::Shadows)));
    let lights = [sun([0.0, 1.0, 0.0])];
    let left = pixel(&cam, &pre, [-3.0, 0.0, 0.0]);
    let right = pixel(&cam, &pre, [3.0, 0.0, 0.0]);
    // The same key, a new shape each frame: first above the left spot, then
    // above the right one.
    for (x, lit_left, lit_right) in [(-3.0f32, false, true), (3.0, true, false)] {
        let (v, i) = shapes::cuboid([x - 1.0, 2.0, -1.0], [x + 1.0, 3.0, 1.0], [255; 4]);
        let shot = render(&mut w, &mut view, &cam, depth, normal, &lights, [0.0; 3], 1, &mut |s| {
            s.set_dynamic(77, &RtMesh { vertices: &v, indices: &i, opaque: true, micromap: None });
            s.add_instance(RtInstance::new(ground, grey));
            s.add_instance(RtInstance::new(77, grey));
        });
        assert_eq!(shot.vis[left][0] > 0.5, lit_left, "box at x = {x}: left spot");
        assert_eq!(shot.vis[right][0] > 0.5, lit_right, "box at x = {x}: right spot");
        assert_eq!(w.scene.stats().dynamic_meshes, 1);
    }
    // Not submitted again: the mesh and its shadow are gone.
    let shot = render(&mut w, &mut view, &cam, depth, normal, &lights, [0.0; 3], 1, &mut |s| {
        s.add_instance(RtInstance::new(ground, grey));
        s.add_instance(RtInstance::new(77, grey));
    });
    assert!(shot.vis[left][0] > 0.5 && shot.vis[right][0] > 0.5);
    assert_eq!(w.scene.stats().dynamic_meshes, 0);
    assert_eq!(w.scene.stats().instances, 1);
}

#[test]
fn cut_out_textures_cast_cut_out_shadows() {
    cut_out_shadows(Omm::None);
}

/// Opacity micromaps (devices that have them): the same shadows, and a
/// micromap that says "all opaque" really is used.
#[test]
fn opacity_micromaps_keep_cut_out_shadows() {
    if !World::new().is_some_and(|w| w.gpu.micromaps()) {
        eprintln!("skipped: no opacity micromaps on this device");
        return;
    }
    cut_out_shadows(Omm::Baked);
    cut_out_shadows(Omm::AllOpaque);
}

/// A level group built opaque but drawn with an alpha test: the instance
/// forces it non-opaque, so its clear texels let light through.
#[test]
fn opaque_built_cut_out_instances_cast_cut_out_shadows() {
    cut_out_shadows(Omm::ForcedByInstance);
}

#[derive(Clone, Copy, PartialEq)]
enum Omm {
    ForcedByInstance,
    None,
    Baked,
    AllOpaque,
}

fn cut_out_shadows(omm: Omm) {
    let Some(mut w) = World::new() else { return };
    let grey = w.material(PbrMaterial::default(), None);
    // A grate: opaque and clear stripes, 8 texels each on a 16-texel image.
    let rgba: Vec<u8> = (0..16 * 16).flat_map(|i| if (i % 16) < 8 { [200, 200, 200, 255] } else { [0, 0, 0, 0] }).collect();
    let grate = w.material(PbrMaterial { flags: flags::ALPHA_TEST, ..Default::default() }, Some(AlbedoImage { width: 16, height: 16, rgba: &rgba }));
    let ground = w.add(floor(12.0, [255; 4]), grey, true);
    // A horizontal sheet 6 x 6 at y = 2, one texture tile across.
    let sheet_mesh = shapes::quad([[-3.0, 2.0, 3.0], [3.0, 2.0, 3.0], [3.0, 2.0, -3.0], [-3.0, 2.0, -3.0]], [0.0, 1.0, 0.0], 1.0, [255; 4]);
    let key = w.next_key;
    w.next_key += 1;
    let micromap = match omm {
        Omm::None | Omm::ForcedByInstance => None,
        Omm::Baked => {
            let b = sor_native::rt::omm::bake_texture(&AlbedoImage { width: 16, height: 16, rgba: &rgba }, &sheet_mesh.0, &sheet_mesh.1, false).expect("stripes are known");
            assert!(b.index.iter().any(|&i| i != -4));
            w.gpu.create_micromap(&b.as_data())
        }
        Omm::AllOpaque => {
            let index = vec![-2i32; sheet_mesh.1.len() / 3];
            w.gpu.create_micromap(&sor_native::rt::gpu::MicromapData { level: 3, data: &[], triangles: &[], index: &index })
        }
    };
    assert_eq!(micromap.is_some(), !matches!(omm, Omm::None | Omm::ForcedByInstance));
    let forced = omm == Omm::ForcedByInstance;
    w.scene.add_static(key, &RtMesh { vertices: &sheet_mesh.0, indices: &sheet_mesh.1, opaque: forced, micromap });
    let cam = PinholeCamera::look_at([0.0, 1.6, 9.0], [0.0, 0.0, 0.0], 50.0, [W, H]);
    // The prepass sees only the floor (the sheet is not in the CPU scene).
    let (pre, depth, normal) = w.prepass(&cam);
    let mut view = w.view(raw(RtSettings::preset(RtQuality::Shadows)));
    let shot = render(&mut w, &mut view, &cam, depth, normal, &[sun([0.0, 1.0, 0.0])], [0.0; 3], 1, &mut |s| {
        s.add_instance(RtInstance::new(ground, grey));
        s.add_instance(RtInstance { cutout: forced, ..RtInstance::new(key, grate) });
    });
    // Under the opaque half (u < 0.5, x from -3 to 0) the floor is dark;
    // under the clear half it is lit.
    let (mut dark, mut lit, mut n_dark, mut n_lit) = (0, 0, 0, 0);
    for (i, h) in pre.hits.iter().enumerate() {
        let Some(h) = h else { continue };
        if h.position[2].abs() > 2.5 {
            continue;
        }
        if (-2.7..-0.3).contains(&h.position[0]) {
            n_dark += 1;
            dark += (shot.vis[i][0] < 0.5) as u32;
        } else if (0.3..2.7).contains(&h.position[0]) {
            n_lit += 1;
            lit += (shot.vis[i][0] > 0.5) as u32;
        }
    }
    assert!(n_dark > 20 && n_lit > 20);
    assert!(dark as f32 > 0.97 * n_dark as f32, "opaque half shadows: {dark}/{n_dark}");
    if omm == Omm::AllOpaque {
        assert!(lit as f32 <= 0.03 * n_lit as f32, "an all-opaque micromap blocks the clear half too: {lit}/{n_lit}");
        return;
    }
    assert!(lit as f32 > 0.97 * n_lit as f32, "clear half lets light through: {lit}/{n_lit}");
}

#[test]
fn baked_level_light_bounces() {
    let Some(mut w) = World::new() else { return };
    let grey = w.material(PbrMaterial::default(), None);
    let baked = w.material(PbrMaterial { flags: flags::PRELIT, ..Default::default() }, None);
    let ground = w.add(floor(12.0, [255; 4]), grey, true);
    // A wall whose baked vertex light is warm and bright. No lights at all.
    let wall = w.add(shapes::quad([[-3.0, 0.0, 6.0], [-3.0, 0.0, -6.0], [-3.0, 6.0, -6.0], [-3.0, 6.0, 6.0]], [1.0, 0.0, 0.0], 1.0, [255, 160, 60, 255]), baked, true);
    let cam = PinholeCamera::look_at([5.0, 7.0, 9.0], [-1.0, 0.0, 0.0], 50.0, [W, H]);
    let (pre, depth, normal) = w.prepass(&cam);
    let settings = RtSettings { gi: true, denoise: true, multi_bounce: false, ..raw(RtSettings::preset(RtQuality::Off)) };
    let mut view = w.view(settings);
    let shot = render(&mut w, &mut view, &cam, depth, normal, &[], [0.0; 3], 32, &mut |s| {
        s.add_instance(RtInstance::new(ground, grey));
        s.add_instance(RtInstance::new(wall, baked));
    });
    let near = shot.irr[pixel(&cam, &pre, [-2.6, 0.0, 0.0])];
    assert!(near[0] > 0.2 && near[0] > near[1] && near[1] > near[2] && near[2] > 0.02, "warm baked light reaches the floor: {near:?}");
}

#[test]
fn half_resolution_agrees_with_full() {
    let Some(mut w) = World::new() else { return };
    let grey = w.material(PbrMaterial::default(), None);
    let ground = w.add(floor(12.0, [255; 4]), grey, true);
    let block = w.add(shapes::cuboid([-1.5, 0.0, -1.5], [1.5, 3.0, 1.5], [255; 4]), grey, true);
    let cam = PinholeCamera::look_at([7.0, 6.0, 11.0], [0.5, 1.0, 0.0], 50.0, [W, H]);
    let (pre, depth, normal) = w.prepass(&cam);
    let lights = [sun([0.45, 1.0, 0.3])];
    let mut place = |s: &mut RtScene| {
        s.add_instance(RtInstance::new(ground, grey));
        s.add_instance(RtInstance::new(block, grey));
    };
    let full_settings = RtSettings { denoise: true, ..raw(RtSettings::preset(RtQuality::Shadows)) };
    let mut full = w.view(full_settings);
    let a = render(&mut w, &mut full, &cam, depth, normal, &lights, [0.0; 3], 12, &mut place);
    let mut half = w.view(RtSettings { half_res: true, ..full_settings });
    let b = render(&mut w, &mut half, &cam, depth, normal, &lights, [0.0; 3], 12, &mut place);
    let (mut same, mut total) = (0, 0);
    for (i, h) in pre.hits.iter().enumerate() {
        if h.is_some() {
            total += 1;
            same += ((a.vis[i][0] - b.vis[i][0]).abs() < 0.35) as u32;
        }
    }
    assert!(same as f32 > 0.96 * total as f32, "half-resolution shadows agree on {same} of {total} pixels");
    eprintln!("half resolution: {same}/{total} pixels within tolerance of full resolution");
}

#[test]
fn a_high_poly_model_casts_the_same_shadow_at_reduced_detail() {
    use sor_native::cluster::ClusterLimits;
    let Some(mut w) = World::new() else { return };
    let grey = w.material(PbrMaterial::default(), None);
    let ground = w.add(floor(12.0, [255; 4]), grey, true);
    // A bumpy ring of about 33,000 triangles hanging over the floor.
    let (nu, nv) = (192u32, 86u32);
    let mut vertices = Vec::new();
    for i in 0..=nu {
        for j in 0..=nv {
            let (u, v) = ((i % nu) as f32 / nu as f32 * std::f32::consts::TAU, (j % nv) as f32 / nv as f32 * std::f32::consts::TAU);
            let r = 0.8 + 0.05 * (u * 9.0).sin() * (v * 5.0).cos();
            let p = [(2.5 + r * v.cos()) * u.cos(), 3.0 + r * v.sin(), (2.5 + r * v.cos()) * u.sin()];
            vertices.push(RtVertex::new(p, [v.cos() * u.cos(), v.sin(), v.cos() * u.sin()], [0.0; 2], [255; 4]));
        }
    }
    let mut indices = Vec::new();
    for i in 0..nu {
        for j in 0..nv {
            let a = i * (nv + 1) + j;
            let b = a + nv + 1;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    let full = indices.len() / 3;
    let mut lod = ClusterLod::new(vertices, &indices, true, ClusterLimits::default());
    let cam = PinholeCamera::look_at([0.0, 14.0, 14.0], [0.0, 0.0, 0.0], 50.0, [W, H]);
    let (pre, depth, normal) = w.prepass(&cam);
    let lights = [sun([0.2, 1.0, 0.1])];
    let shoot = |w: &mut World, lod: &mut ClusterLod, tolerance: f32| {
        let mut view = w.view(raw(RtSettings::preset(RtQuality::Shadows)));
        let mut triangles = 0;
        let shot = render(w, &mut view, &cam, depth, normal, &lights, [0.0; 3], 1, &mut |s| {
            triangles = lod.submit(s, 500, cam.position, tolerance);
            s.add_instance(RtInstance::new(ground, grey));
            s.add_instance(RtInstance::new(500, grey));
        });
        (shot, triangles)
    };
    let (exact, n_exact) = shoot(&mut w, &mut lod, 0.0);
    assert_eq!(n_exact, full);
    // Two pixels of error on a 1080-line screen.
    let (coarse, n_coarse) = shoot(&mut w, &mut lod, ClusterLod::tolerance(2.0, 50f32.to_radians(), 1080.0));
    assert!(lod.changed());
    assert!(n_coarse * 3 < full, "only reduced {full} to {n_coarse} triangles");
    let (mut same, mut total, mut shadowed) = (0, 0, 0);
    for (i, hit) in pre.hits.iter().enumerate() {
        if hit.is_some() {
            total += 1;
            shadowed += (exact.vis[i][0] < 0.5) as u32;
            same += ((exact.vis[i][0] > 0.5) == (coarse.vis[i][0] > 0.5)) as u32;
        }
    }
    assert!(shadowed * 40 > total, "the ring should cast a real shadow ({shadowed} of {total})");
    assert!(same as f32 >= total as f32 * 0.995, "reduced detail changed {} of {total} shadow pixels", total - same);
    eprintln!("cluster detail: {full} -> {n_coarse} triangles, {same}/{total} shadow pixels unchanged ({shadowed} in shadow)");
}

/// `GameRt` end to end on a synthetic frame: a floor and an overhang drawn
/// by one stage part, a wall drawn as a (world-space) model lit from behind
/// by the model's key light, traced at High and composited into a flat
/// colour target. The picture changes where the prepass drew (the wall's
/// shadow and the occluded floor under the overhang darken) and stays
/// exactly the game's elsewhere (and the game's alpha everywhere).
#[test]
fn game_rt_composites_a_stage_frame() {
    use sor_native::items::{
        Blend, Camera, Material, MeshKey, ModelDraw, ModelLights, ModelMesh, ModelProgram, ModelSet, ModelVertex, PartKey, StageDraw, StageLights, StageMesh,
        StageProgram, StageSet, StageVertex, TargetKey, TexRef,
    };
    use sor_native::rt::game::{GameRt, RtTarget};

    let Some(mut gpu) = gpu() else { return };
    let (w, h) = (64u32, 48u32);
    // Camera at (0, 30, -100) looking down +z, y up; GS pixels around
    // 2048 with XYOFFSET taking them to the 64 x 48 frame; GS Z = 10 * 2^24
    // (Z24), so the depth value is 10 / distance.
    let f = 55.0f32;
    let b = 10.0 * 16_777_216.0f32;
    let ws = [[f, 0.0, 0.0, 0.0], [0.0, -f, 0.0, 0.0], [2048.0, 2048.0, 0.0, 1.0], [2048.0 * 100.0, 30.0 * f + 2048.0 * 100.0, b, 100.0]];
    let camera = Camera { ws, offset: [2048.0 - 32.0, 2048.0 - 24.0], ..Default::default() };

    // Two groups: the floor (y = 0), then an overhang (y = 15); each a
    // two-triangle strip. The overhang's first two vertices restart the
    // strip (f bit 1).
    let v = |p: [f32; 3], uv: [u16; 2], restart: bool| StageVertex { pos: p, uv, rgbf: [128, 128, 128, if restart { 2 } else { 0 }] };
    let mesh = StageMesh {
        vertices: vec![
            v([-60.0, 0.0, -20.0], [0, 0], true),
            v([60.0, 0.0, -20.0], [4096, 0], true),
            v([-60.0, 0.0, 200.0], [0, 4096], false),
            v([60.0, 0.0, 200.0], [4096, 4096], false),
            v([25.0, 15.0, 40.0], [0, 0], true),
            v([50.0, 15.0, 40.0], [4096, 0], true),
            v([25.0, 15.0, 80.0], [0, 4096], false),
            v([50.0, 15.0, 80.0], [4096, 4096], false),
        ],
        groups: vec![4, 4],
    };
    let key = MeshKey { addr: 0x1234_0000, generation: 1 };
    let tex = 0xabcd_u64;
    let material = Material { texture: Some(TexRef::Native(tex)), blend: Blend::Opaque, ..Default::default() };
    let set = StageSet {
        instance: 1,
        draws: vec![StageDraw {
            part: PartKey { instance: 1, part: 0 },
            mesh: key,
            program: StageProgram::Prelit,
            camera,
            lights: StageLights::default(),
            alpha: 0x80,
            groups: vec![material, material],
            target: TargetKey { fbp: 0, fbw: 1, psm: 0, zbuf: Some((0x100, 0x31)) },
            clip: false,
        }],
    };

    // A wall 20 wide and 25 high at z = 30, facing the camera, as a model
    // already in world space (two joints: it casts shadow rays). The key
    // light comes from behind and above, so its shadow falls on the floor
    // towards the camera (z 5..30).
    let mv = |p: [f32; 3], uv: [u16; 2], restart: bool| ModelVertex { pos: p, mat_a: 0, normal: [0.0, 0.0, -1.0], mat_b: 0, uv, h: if restart { 1 << 11 } else { 0 } };
    let wall = ModelMesh {
        vertices: vec![
            mv([-10.0, 0.0, 30.0], [0, 4096], true),
            mv([10.0, 0.0, 30.0], [4096, 4096], true),
            mv([-10.0, 25.0, 30.0], [0, 0], false),
            mv([10.0, 25.0, 30.0], [4096, 0], false),
        ],
        batches: vec![4],
    };
    let wall_key = MeshKey { addr: 0x2000_0000, generation: 1 };
    let identity = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let mut lv = [[0.0f32; 4]; 4];
    (lv[0][0], lv[1][0], lv[2][0], lv[3][3]) = (0.0, s, s, 1.0);
    let mut lc = [[0.0f32; 4]; 4];
    lc[0] = [128.0, 128.0, 128.0, 0.0];
    lc[3] = [64.0, 64.0, 64.0, 0.0];
    let models = ModelSet {
        instance: 2,
        draws: vec![ModelDraw {
            part: PartKey { instance: 2, part: 0 },
            mesh: wall_key,
            program: ModelProgram::World,
            joints: vec![identity; 2].into(),
            camera,
            lights: ModelLights { lv, lc },
            alpha: 0x80,
            material,
            target: TargetKey { fbp: 0, fbw: 1, psm: 0, zbuf: Some((0x100, 0x31)) },
        }],
    };

    // The game's frame: flat colour, alpha 200; depth cleared to 0 (far:
    // the GS keeps the larger Z), so every prepass pixel matches.
    let input: Vec<u8> = (0..w * h).flat_map(|i| [120 + (i % 7) as u8, 110, 90, 200]).collect();
    let usage = ImageUsage { sampled: true, storage: false, target: true };
    let color = gpu.create_image(&ImageDesc { label: "game colour", width: w, height: h, layers: 1, format: Format::Rgba8Unorm, usage });
    gpu.write_image(color, 0, &input);
    let depth = gpu.create_image(&ImageDesc { label: "game depth", width: w, height: h, layers: 1, format: Format::Depth32Float, usage });
    gpu.write_image(depth, 0, &vec![0u8; (w * h * 4) as usize]);

    let mut rt = GameRt::new(&mut gpu, Format::Rgba8Unorm);
    assert!(GameRt::supported(&gpu));
    rt.set_quality(RtQuality::High);
    let texels: Vec<u8> = (0..16).flat_map(|_| [180, 170, 150, 0x80]).collect();
    rt.add_texture(tex, 4, 4, &texels);
    rt.add_stage_mesh(key, &mesh);
    rt.add_model_mesh(wall_key, &wall);
    // A texture pack's roughness map (exercises the pack-map array upload).
    assert!(rt.wants_maps(tex));
    let rough = vec![200u32; 8 * 8];
    rt.add_texture_maps(tex, &[sor_native::rt::game::PackMap { kind: "roughness", width: 8, height: 8, texels: &rough }]);
    assert!(!rt.wants_maps(tex));
    let target = RtTarget { color, depth, gs_size: [w as f32, h as f32], zpsm: 0x31, rows: 0 };
    // A few frames (the colour target is put back each frame, as the game
    // redraws it).
    for frame in 0..4 {
        gpu.write_image(color, 0, &input);
        rt.add_stage(&set);
        rt.add_models(&models);
        assert!(rt.render(&mut gpu, &target), "frame {frame} traced nothing");
        gpu.flush();
    }
    let st = rt.stats;
    assert_eq!((st.stage_draws, st.model_draws, st.lights), (1, 1, 1));
    assert_eq!(st.triangles, 6);
    assert_eq!(st.instances, 3);

    let out = gpu.read_image(color).expect("read-back");
    let px = |x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [out[i], out[i + 1], out[i + 2], out[i + 3]]
    };
    let inp = |x: u32, y: u32| -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [input[i], input[i + 1], input[i + 2], input[i + 3]]
    };
    // Above the horizon (rows < 24) nothing was drawn: untouched.
    for y in 0..23 {
        for x in 0..w {
            assert_eq!(px(x, y), inp(x, y), "empty pixel {x},{y} changed");
        }
    }
    // The game's alpha stays everywhere.
    assert!(out.chunks_exact(4).all(|p| p[3] == 200), "alpha changed");
    let sum = |p: [u8; 4]| p[0] as u32 + p[1] as u32 + p[2] as u32;
    // Pixels of a region darker than the game drew them, of how many, and
    // the region's brightness relative to the game's.
    let darker = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| {
        let (mut n, mut total, mut a, mut b) = (0, 0, 0, 0);
        for y in ys {
            for x in xs.clone() {
                total += 1;
                n += (sum(px(x, y)) < sum(inp(x, y))) as u32;
                a += sum(px(x, y));
                b += sum(inp(x, y));
            }
        }
        (n, total, a as f32 / b as f32)
    };
    if std::env::var_os("SOR_TEST_DUMP").is_some() {
        for y in 24..h {
            let row: String = (0..w).map(|x| if px(x, y) == inp(x, y) { '.' } else if sum(px(x, y)) < sum(inp(x, y)) { '-' } else { '+' }).collect();
            eprintln!("{y:2} {row}");
        }
    }
    // The wall's shadow on the floor (about columns 29..35, rows 38..40)
    // and the occluded floor under the overhang (about columns 43..48,
    // rows 32..35) are darker than the game drew them; the open floor gets
    // the key light's highlight (brighter).
    let (shadow, shadow_n, shadow_k) = darker(29..36, 38..41);
    let (under, under_n, under_k) = darker(43..49, 32..36);
    let changed = out.chunks_exact(4).zip(input.chunks_exact(4)).filter(|(a, b)| a != b).count();
    eprintln!("game rt: shadow {shadow}/{shadow_n} darker (x{shadow_k:.2}), under the overhang {under}/{under_n} (x{under_k:.2}), {changed} pixels changed; stats {st:?}");
    assert!(shadow == shadow_n && shadow_k < 0.95, "the wall's shadow: {shadow} of {shadow_n} pixels darker, brightness x{shadow_k}");
    assert!(under * 10 >= under_n * 9 && under_k < 0.95, "under the overhang: {under} of {under_n} pixels darker, brightness x{under_k}");

    // Sun visibility along the view rays (volumetric fog), at half size:
    // rays ending on the wall's shaded face (lit from behind) cross the air
    // the wall shades, so see the light less than rays into the empty sky.
    let (vw, vh) = (w / 2, h / 2);
    let vol = gpu.create_image(&ImageDesc { label: "volume", width: vw, height: vh, layers: 1, format: Format::R32Float, usage: ImageUsage { sampled: true, storage: true, target: false } });
    assert!(rt.volume_shadow(&mut gpu, vol, 16, 0), "volume pass did not run");
    gpu.flush();
    let data = gpu.read_image(vol).expect("read-back");
    let lit: Vec<f32> = data.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    assert!(lit.iter().all(|v| (0.0..=1.0).contains(v)), "lit fractions out of range");
    let mean = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>| {
        let (mut a, mut n) = (0.0, 0.0);
        for y in ys {
            for x in xs.clone() {
                a += lit[(y * vw + x) as usize];
                n += 1.0;
            }
        }
        a / n
    };
    let sky = mean(0..vw, 0..10);
    let shade = mean(13..18, 14..19);
    eprintln!("volume: sky {sky:.2}, wall face {shade:.2}");
    if std::env::var_os("SOR_TEST_DUMP").is_some() {
        for y in 0..vh {
            let row: String = (0..vw).map(|x| char::from(b'0' + (lit[(y * vw + x) as usize] * 9.0).round() as u8)).collect();
            eprintln!("{y:2} {row}");
        }
    }
    assert!(sky > 0.9, "rays into the sky should be lit ({sky})");
    assert!(shade < sky - 0.04, "rays onto the wall's shaded face should see less light ({shade} vs {sky})");
    gpu.destroy_image(vol);

    rt.destroy(&mut gpu);
    gpu.destroy_image(color);
    gpu.destroy_image(depth);
    gpu.flush();
    assert_eq!(gpu.validation_errors(), 0, "Vulkan validation errors");
}
