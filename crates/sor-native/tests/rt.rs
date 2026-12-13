//! The ray tracing path on a real device, against the CPU reference in
//! `sor_native::rt::reference`. Skipped when no adapter offers ray queries
//! (software Vulkan does: Mesa's lavapipe).

use sor_native::pbr::{flags, PbrId, PbrMaterial};
use sor_native::rt::reference::{shapes, CpuScene, PinholeCamera, Prepass};
use sor_native::rt::*;

fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: None,
        apply_limit_buckets: false,
    }))
    .ok()?;
    if !sor_rt_token::supported(&adapter) {
        eprintln!("adapter {:?} has no ray queries; skipped", adapter.get_info().name);
        return None;
    }
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("rt test"),
        required_features: sor_rt_token::FEATURES,
        required_limits: sor_rt_token::limits(&adapter, wgpu::Limits::default().using_resolution(adapter.limits())),
        experimental_features: sor_rt_token::experimental(),
        ..Default::default()
    }))
    .ok()
}

const W: u32 = 96;
const H: u32 = 64;

/// A scene on both sides: the GPU's and the CPU reference's.
struct World {
    dev: wgpu::Device,
    queue: wgpu::Queue,
    scene: RtScene,
    cpu: CpuScene,
    next_key: u64,
    materials: Vec<PbrMaterial>,
}

impl World {
    fn new() -> Option<World> {
        let (dev, queue) = gpu()?;
        let scene = RtScene::new(&dev, &queue);
        Some(World { dev, queue, scene, cpu: CpuScene::default(), next_key: 1, materials: vec![PbrMaterial::default()] })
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
        self.scene.add_static(key, &RtMesh { vertices: &mesh.0, indices: &mesh.1, opaque });
        self.cpu.add(&mesh.0, &mesh.1, &RtInstance::IDENTITY, material.0, true);
        key
    }

    fn prepass(&self, cam: &PinholeCamera) -> (Prepass, wgpu::TextureView, wgpu::TextureView) {
        let mats = &self.materials;
        let pre = cam.prepass(&self.cpu, &|m| (mats[m as usize].roughness, mats[m as usize].metallic));
        let (depth, normal) = sor_native::rt::reference::upload_prepass(&self.dev, &self.queue, &pre);
        let (depth, normal) = (depth.create_view(&Default::default()), normal.create_view(&Default::default()));
        (pre, depth, normal)
    }
}

use sor_native::rt::reference::f16_to_f32;

/// Reads a whole texture back as RGBA f32.
fn read(dev: &wgpu::Device, queue: &wgpu::Queue, tex: &wgpu::Texture) -> Vec<[f32; 4]> {
    let (w, h) = (tex.width(), tex.height());
    let bpp = if tex.format() == wgpu::TextureFormat::Rgba8Unorm { 4 } else { 8 };
    let row = (w * bpp).next_multiple_of(256);
    let buf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let mut enc = dev.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    let _ = dev.poll(wgpu::PollType::wait_indefinitely());
    let data = buf.get_mapped_range(..).expect("mapped");
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let line = &data[(y * row) as usize..];
        for x in 0..w as usize {
            if bpp == 4 {
                let p = &line[x * 4..x * 4 + 4];
                out.push([p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, p[3] as f32 / 255.0]);
            } else {
                let p: [u16; 4] = std::array::from_fn(|c| u16::from_le_bytes([line[x * 8 + c * 2], line[x * 8 + c * 2 + 1]]));
                out.push(p.map(f16_to_f32));
            }
        }
    }
    out
}

struct Shot {
    vis: Vec<[f32; 4]>,
    irr: Vec<[f32; 4]>,
    refl: Vec<[f32; 4]>,
}

/// Renders `frames` frames of a still scene and reads the outputs back.
/// `per_frame` re-adds the frame's instances (and dynamic meshes).
#[allow(clippy::too_many_arguments)]
fn render(world: &mut World, view: &mut RtView, cam: &PinholeCamera, depth: &wgpu::TextureView, normal: &wgpu::TextureView, lights: &[RtLight], ambient: [f32; 3], frames: u32, per_frame: &mut dyn FnMut(&mut RtScene)) -> Shot {
    for _ in 0..frames {
        per_frame(&mut world.scene);
        let mut enc = world.dev.create_command_encoder(&Default::default());
        world.scene.build(&mut enc);
        view.render(
            &mut enc,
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
                reset_history: false,
            },
        );
        world.queue.submit([enc.finish()]);
    }
    let [v, i, r] = view.output_textures();
    Shot { vis: read(&world.dev, &world.queue, v), irr: read(&world.dev, &world.queue, i), refl: read(&world.dev, &world.queue, r) }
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
    let mut view = RtView::new(&w.dev, &w.queue, [W, H], raw(RtSettings::preset(RtQuality::Shadows)));
    let shot = render(&mut w, &mut view, &cam, &depth, &normal, &[light], [0.1; 3], 1, &mut |s| {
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
    let mut view = RtView::new(&w.dev, &w.queue, [W, H], settings);
    let noisy = render(&mut w, &mut view, &cam, &depth, &normal, &lights, [0.0; 3], 1, &mut place);
    // Forty denoised frames: converged.
    let mut view = RtView::new(&w.dev, &w.queue, [W, H], RtSettings { denoise: true, ..settings });
    let clean = render(&mut w, &mut view, &cam, &depth, &normal, &lights, [0.0; 3], 40, &mut place);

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
    let mut view = RtView::new(&w.dev, &w.queue, [W, H], settings);
    let shot = render(&mut w, &mut view, &cam, &depth, &normal, &[], [0.05, 0.05, 0.3], 1, &mut |s| {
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
    let shot = render(&mut w, &mut view, &cam, &depth, &normal, &[], [0.05, 0.05, 0.3], 1, &mut |s| {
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
    let mut view = RtView::new(&w.dev, &w.queue, [W, H], raw(RtSettings::preset(RtQuality::Shadows)));
    let lights = [sun([0.0, 1.0, 0.0])];
    let left = pixel(&cam, &pre, [-3.0, 0.0, 0.0]);
    let right = pixel(&cam, &pre, [3.0, 0.0, 0.0]);
    // The same key, a new shape each frame: first above the left spot, then
    // above the right one.
    for (x, lit_left, lit_right) in [(-3.0f32, false, true), (3.0, true, false)] {
        let (v, i) = shapes::cuboid([x - 1.0, 2.0, -1.0], [x + 1.0, 3.0, 1.0], [255; 4]);
        let shot = render(&mut w, &mut view, &cam, &depth, &normal, &lights, [0.0; 3], 1, &mut |s| {
            s.set_dynamic(77, &RtMesh { vertices: &v, indices: &i, opaque: true });
            s.add_instance(RtInstance::new(ground, grey));
            s.add_instance(RtInstance::new(77, grey));
        });
        assert_eq!(shot.vis[left][0] > 0.5, lit_left, "box at x = {x}: left spot");
        assert_eq!(shot.vis[right][0] > 0.5, lit_right, "box at x = {x}: right spot");
        assert_eq!(w.scene.stats().dynamic_meshes, 1);
    }
    // Not submitted again: the mesh and its shadow are gone.
    let shot = render(&mut w, &mut view, &cam, &depth, &normal, &lights, [0.0; 3], 1, &mut |s| {
        s.add_instance(RtInstance::new(ground, grey));
        s.add_instance(RtInstance::new(77, grey));
    });
    assert!(shot.vis[left][0] > 0.5 && shot.vis[right][0] > 0.5);
    assert_eq!(w.scene.stats().dynamic_meshes, 0);
    assert_eq!(w.scene.stats().instances, 1);
}

#[test]
fn cut_out_textures_cast_cut_out_shadows() {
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
    w.scene.add_static(key, &RtMesh { vertices: &sheet_mesh.0, indices: &sheet_mesh.1, opaque: false });
    let cam = PinholeCamera::look_at([0.0, 1.6, 9.0], [0.0, 0.0, 0.0], 50.0, [W, H]);
    // The prepass sees only the floor (the sheet is not in the CPU scene).
    let (pre, depth, normal) = w.prepass(&cam);
    let mut view = RtView::new(&w.dev, &w.queue, [W, H], raw(RtSettings::preset(RtQuality::Shadows)));
    let shot = render(&mut w, &mut view, &cam, &depth, &normal, &[sun([0.0, 1.0, 0.0])], [0.0; 3], 1, &mut |s| {
        s.add_instance(RtInstance::new(ground, grey));
        s.add_instance(RtInstance::new(key, grate));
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
    let mut view = RtView::new(&w.dev, &w.queue, [W, H], settings);
    let shot = render(&mut w, &mut view, &cam, &depth, &normal, &[], [0.0; 3], 32, &mut |s| {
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
    let mut full = RtView::new(&w.dev, &w.queue, [W, H], full_settings);
    let a = render(&mut w, &mut full, &cam, &depth, &normal, &lights, [0.0; 3], 12, &mut place);
    let mut half = RtView::new(&w.dev, &w.queue, [W, H], RtSettings { half_res: true, ..full_settings });
    let b = render(&mut w, &mut half, &cam, &depth, &normal, &lights, [0.0; 3], 12, &mut place);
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
        let mut view = RtView::new(&w.dev, &w.queue, [W, H], raw(RtSettings::preset(RtQuality::Shadows)));
        let mut triangles = 0;
        let shot = render(w, &mut view, &cam, &depth, &normal, &lights, [0.0; 3], 1, &mut |s| {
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
