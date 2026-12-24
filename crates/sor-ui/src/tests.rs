use super::*;

#[test]
fn shader_validates() {
    let m = naga::front::wgsl::parse_str(SHADER).expect("ui.wgsl parses");
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
        .validate(&m)
        .expect("ui.wgsl validates");
}

/// The game's blend on one channel, without clamping: (A - B) * C / 128 + D.
fn gs(a: u32, b: u32, c: u32, d: u32, cs: f64, cd: f64, as_: f64, fix: f64) -> f64 {
    let v = |s: u32| match s {
        0 => cs,
        1 => cd,
        _ => 0.0,
    };
    let cc = match c {
        0 => as_,
        _ => fix,
    };
    (v(a) - v(b)) * cc / 128.0 + v(d)
}

/// Every blend the layer accepts gives the game's result as `part + k * Cd`.
#[test]
fn blend_is_affine_in_the_destination() {
    let mut held = 0;
    for a in 0..3 {
        for b in 0..3 {
            for c in 0..3 {
                for d in 0..3 {
                    let Some(bl) = blend(true, a, b, c, d) else { continue };
                    held += 1;
                    for &(cs, as_, fix) in &[(200.0, 64.0, 32.0), (10.0, 128.0, 128.0), (77.0, 0.0, 100.0)] {
                        let cv = if bl.src[2] == 0 { as_ / 128.0 } else { fix / 128.0 };
                        let mut part = cs * ((bl.src[0] as f64 - 1.0) * cv + bl.src[1] as f64).abs();
                        if bl.neg {
                            part = -part;
                        }
                        let k = match bl.keep {
                            Keep::Zero => 0.0,
                            Keep::One => 1.0,
                            Keep::Alpha => as_ / 128.0,
                            Keep::OneMinusAlpha => 1.0 - as_ / 128.0,
                            Keep::Fix => fix / 128.0,
                            Keep::OneMinusFix => 1.0 - fix / 128.0,
                        };
                        for &cd in &[0.0, 50.0, 255.0] {
                            let want = gs(a, b, c, d, cs, cd, as_, fix);
                            let got = part + k * cd;
                            assert!((want - got).abs() < 1e-9, "{a}{b}{c}{d} cs {cs} cd {cd}: {want} vs {got}");
                        }
                    }
                }
            }
        }
    }
    // Ordinary transparency, additive, opaque and constant mixes at least.
    assert!(held >= 10, "{held}");
    assert_eq!(blend(true, 0, 1, 0, 1).map(|b| b.keep), Some(Keep::OneMinusAlpha));
    assert_eq!(blend(true, 0, 2, 0, 1).map(|b| b.keep), Some(Keep::One));
    assert_eq!(blend(true, 0, 1, 1, 1), None, "C = Ad");
    assert_eq!(blend(true, 1, 0, 0, 1), None, "k = 1 + C");
    // Text halo: Cd - Cs * FIX.
    assert_eq!(blend(true, 2, 0, 2, 1), Some(Blend { keep: Keep::One, src: [0, 0, 2], neg: true }));
    assert_eq!(blend(false, 0, 0, 0, 0).map(|b| b.keep), Some(Keep::Zero));
}

fn half(v: u16) -> f32 {
    let s = if v & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e = ((v >> 10) & 0x1f) as i32;
    let m = (v & 0x3ff) as f32;
    s * match e {
        0 => m / 1024.0 * 2f32.powi(-14),
        31 => f32::INFINITY,
        _ => (1.0 + m / 1024.0) * 2f32.powi(e - 15),
    }
}

fn read_layer(device: &gpu::Device, queue: &gpu::Queue, tex: &gpu::Texture) -> Vec<[f32; 4]> {
    let (w, h) = (tex.width(), tex.height());
    let row = (w * 8).div_ceil(256) * 256;
    let buf = device.create_buffer(&gpu::BufferDescriptor {
        label: None,
        size: (row * h) as u64,
        usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        gpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
        },
        gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(gpu::MapMode::Read, |_| {});
    let _ = device.poll(gpu::PollType::wait_indefinitely());
    let data = buf.get_mapped_range(..).expect("mapped");
    let mut out = Vec::new();
    for y in 0..h as usize {
        for x in 0..w as usize {
            let o = y * row as usize + x * 8;
            let c = |i: usize| half(u16::from_le_bytes([data[o + i * 2], data[o + i * 2 + 1]]));
            out.push([c(0), c(1), c(2), c(3)]);
        }
    }
    out
}

fn layer(device: &gpu::Device, queue: &gpu::Queue, w: u32, h: u32) -> gpu::Texture {
    let t = device.create_texture(&gpu::TextureDescriptor {
        label: None,
        size: gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: gpu::TextureDimension::D2,
        format: LAYER_FORMAT,
        usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    // An empty layer: c = 0, k = 1.
    let mut enc = device.create_command_encoder(&Default::default());
    let v = t.create_view(&Default::default());
    {
        let _ = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: &v,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations {
                    load: gpu::LoadOp::Clear(gpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }),
                    store: gpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    queue.submit([enc.finish()]);
    t
}

fn sprite(x0: f32, y0: f32, x1: f32, y1: f32, s0: f32, t0: f32, s1: f32, t1: f32, rgba: [u8; 4]) -> Vec<UiVertex> {
    let v = |x, y, s, t| UiVertex { pos: [x, y, 0.0], color: rgba, stq: [s, t, 1.0], fog: 1.0 };
    let (a, b, c, d) = (v(x0, y0, s0, t0), v(x1, y0, s1, t0), v(x0, y1, s0, t1), v(x1, y1, s1, t1));
    vec![a, b, c, b, d, c]
}

fn params(w: u32, h: u32, textured: bool, tw: u32, th: u32, bl: Blend) -> UiParams {
    UiParams {
        rt: [w as f32, h as f32, 0.0, 0.0],
        tex: [tw as f32, th as f32, 1.0, 0.0],
        f0: [textured as u32, 1, 0, 1],
        f1: [0, 0, 1, 0],
        f2: [0, 0, 1, 1],
        clampv: [0; 4],
        f3: [0, bl.src[0], bl.src[1], bl.src[2]],
        fog: [0.0, 0.0, 0.0, 64.0],
        opt: [0; 4],
        sc: [1.0, 1.0, 0.0, 0.0],
    }
}

/// Draws the layer the way the HUD does on a software Vulkan device (when
/// one is installed) and checks it against the arithmetic.
#[test]
fn draws_into_a_layer() {
    let Ok((device, queue)) = gpu::open(&gpu::Options::default()) else {
        eprintln!("no Vulkan device; skipped");
        return;
    };
    let (w, h) = (16u32, 8u32);
    let lt = layer(&device, &queue, w, h);
    let lv = lt.create_view(&Default::default());
    // A 2x1 texture: red half-transparent, green opaque (alpha 0x80 = 1).
    let tex = device.create_texture(&gpu::TextureDescriptor {
        label: None,
        size: gpu::Extent3d { width: 2, height: 1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: gpu::TextureDimension::D2,
        format: gpu::TextureFormat::Rgba8Unorm,
        usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        tex.as_image_copy(),
        &[200, 0, 0, 64, 0, 255, 0, 128],
        gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(8), rows_per_image: None },
        gpu::Extent3d { width: 2, height: 1, depth_or_array_layers: 1 },
    );
    let mut r = UiRenderer::new(&device, &queue);
    // 1: a textured sprite with ordinary transparency over x 0..8, y 0..4;
    // each texel stretched to 4 pixels. Vertex colour 0x80 = 1.0.
    let tr = blend(true, 0, 1, 0, 1).unwrap();
    let v1 = sprite(0.0, 0.0, 8.0, 4.0, 0.0, 0.0, 2.0, 1.0, [128, 128, 128, 128]);
    r.push(&device, &lv, [w, h], &UiDraw {
        params: params(w, h, true, 2, 1, tr),
        vertices: &v1,
        texture: Some(&tex),
        keep: tr.keep,
        neg: false,
        fix: 0.0,
        scissor: [0, 0, w, h],
        depth: None,
        color: true,
    });
    // 2: an untextured additive box over x 4..12, y 2..6 (blue 100).
    let add = blend(true, 0, 2, 0, 1).unwrap();
    let v2 = sprite(4.0, 2.0, 12.0, 6.0, 0.0, 0.0, 0.0, 0.0, [0, 0, 100, 128]);
    r.push(&device, &lv, [w, h], &UiDraw {
        params: params(w, h, false, 1, 1, add),
        vertices: &v2,
        texture: None,
        keep: add.keep,
        neg: false,
        fix: 0.0,
        scissor: [0, 0, w, h],
        depth: None,
        color: true,
    });
    // 3: an opaque untextured box clipped by the scissor to x 14..16.
    let op = blend(false, 0, 0, 0, 0).unwrap();
    let v3 = sprite(12.0, 0.0, 16.0, 8.0, 0.0, 0.0, 0.0, 0.0, [10, 20, 30, 128]);
    r.push(&device, &lv, [w, h], &UiDraw {
        params: params(w, h, false, 1, 1, op),
        vertices: &v3,
        texture: None,
        keep: op.keep,
        neg: false,
        fix: 0.0,
        scissor: [14, 0, 2, h],
        depth: None,
        color: true,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    r.flush(&device, &queue, &mut enc);
    queue.submit([enc.finish()]);
    let px = read_layer(&device, &queue, &lt);
    let at = |x: usize, y: usize| px[y * w as usize + x];
    let close = |a: [f32; 4], b: [f32; 4]| a.iter().zip(&b).all(|(p, q)| (p - q).abs() < 2e-3);
    // Red texel, As = 64 (0.5): c = 200 * 0.5 / 255, k = 0.5.
    let red = [100.0 / 255.0, 0.0, 0.0, 0.5];
    assert!(close(at(1, 1), red), "{:?}", at(1, 1));
    // Green texel, opaque: c = 255, k = 0.
    assert!(close(at(5, 1), [0.0, 1.0, 0.0, 0.0]), "{:?}", at(5, 1));
    // Green then blue added: c = (0, 1, 100/255), k = 0.
    assert!(close(at(6, 3), [0.0, 1.0, 100.0 / 255.0, 0.0]), "{:?}", at(6, 3));
    // Blue added alone over the empty layer: c = blue, k = 1.
    assert!(close(at(10, 3), [0.0, 0.0, 100.0 / 255.0, 1.0]), "{:?}", at(10, 3));
    // Outside everything: empty.
    assert!(close(at(10, 7), [0.0, 0.0, 0.0, 1.0]), "{:?}", at(10, 7));
    // The opaque box only inside its scissor.
    assert!(close(at(15, 0), [10.0 / 255.0, 20.0 / 255.0, 30.0 / 255.0, 0.0]), "{:?}", at(15, 0));
    assert!(close(at(13, 0), [0.0, 0.0, 0.0, 1.0]), "{:?}", at(13, 0));
    assert_eq!(r.stats.passes, 1);
    assert_eq!(r.stats.draws, 3);
}

/// The floor and ceiling follow the GS clamping: two additive boxes go
/// past white, and a later FIX 0.5 blend works on the clamped value.
#[test]
fn clamps_like_the_gs() {
    let Ok((device, queue)) = gpu::open(&gpu::Options::default()) else {
        eprintln!("no Vulkan device; skipped");
        return;
    };
    let (w, h) = (4u32, 4u32);
    let lt = layer(&device, &queue, w, h);
    let lv = lt.create_view(&Default::default());
    let mut r = UiRenderer::new(&device, &queue);
    let mut enc = device.create_command_encoder(&Default::default());
    r.start_layer(&device, &mut enc, &lv, [w, h]);
    queue.submit([enc.finish()]);
    let add = blend(true, 0, 2, 0, 1).unwrap();
    let half_fix = blend(true, 2, 1, 2, 1).unwrap(); // (0 - Cd) * FIX + Cd = Cd * (1 - FIX)
    let v = sprite(0.0, 0.0, 4.0, 4.0, 0.0, 0.0, 0.0, 0.0, [200, 200, 200, 128]);
    let draw = |r: &mut UiRenderer, bl: Blend, fix: f32| {
        r.push(&device, &lv, [w, h], &UiDraw {
            params: params(w, h, false, 1, 1, bl),
            vertices: &v,
            texture: None,
            keep: bl.keep,
            neg: bl.neg,
            fix,
            scissor: [0, 0, w, h],
            depth: None,
            color: true,
        });
    };
    draw(&mut r, add, 0.0);
    draw(&mut r, add, 0.0);
    draw(&mut r, half_fix, 0.5);
    let mut enc = device.create_command_encoder(&Default::default());
    r.flush(&device, &queue, &mut enc);
    queue.submit([enc.finish()]);
    let a = r.aux[&key(&lv)].bounds.as_ref().expect("an additive draw needs them");
    let c = read_layer(&device, &queue, &lt)[5];
    let m = read_unorm(&device, &queue, &a._floor)[5];
    let mm = read_unorm(&device, &queue, &a._ceiling)[5];
    let lay = |s: f32| (s * c[3] + c[0]).clamp(m, mm);
    // GS: s + 200 -> 255, + 200 -> 255, * 0.5 -> 0.5, whatever the scene.
    for s in [0.0, 0.3, 1.0] {
        assert!((lay(s) - 0.5).abs() < 2e-3, "scene {s}: {} (c {c:?} m {m} M {mm})", lay(s));
    }
}

fn read_unorm(device: &gpu::Device, queue: &gpu::Queue, tex: &gpu::Texture) -> Vec<f32> {
    let (w, h) = (tex.width(), tex.height());
    let row = (w * 8).div_ceil(256) * 256;
    let buf = device.create_buffer(&gpu::BufferDescriptor {
        label: None,
        size: (row * h) as u64,
        usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        gpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
        },
        gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(gpu::MapMode::Read, |_| {});
    let _ = device.poll(gpu::PollType::wait_indefinitely());
    let data = buf.get_mapped_range(..).expect("mapped");
    let mut out = Vec::new();
    for y in 0..h as usize {
        for x in 0..w as usize {
            let o = y * row as usize + x * 8;
            out.push(u16::from_le_bytes([data[o], data[o + 1]]) as f32 / 65535.0);
        }
    }
    out
}

/// The floor and ceiling made at the first draw that needs them are what
/// they would have been from the start, and they go again after a while.
#[test]
fn bounds_come_when_needed_and_go() {
    let Ok((device, queue)) = gpu::open(&gpu::Options::default()) else {
        eprintln!("no Vulkan device; skipped");
        return;
    };
    let (w, h) = (4u32, 4u32);
    let over = blend(true, 0, 1, 0, 1).unwrap(); // ordinary transparency
    let add = blend(true, 0, 2, 0, 1).unwrap();
    assert_eq!((over.keep, add.keep), (Keep::OneMinusAlpha, Keep::One));
    let mut seen = Vec::new();
    for always in [true, false] {
        let lt = layer(&device, &queue, w, h);
        let lv = lt.create_view(&Default::default());
        let mut r = UiRenderer::new(&device, &queue);
        r.always_bounds = always;
        let start = |r: &mut UiRenderer| {
            let mut enc = device.create_command_encoder(&Default::default());
            r.start_layer(&device, &mut enc, &lv, [w, h]);
            queue.submit([enc.finish()]);
        };
        let draw = |r: &mut UiRenderer, bl: Blend, rgba: [u8; 4]| {
            let v = sprite(0.0, 0.0, 4.0, 4.0, 0.0, 0.0, 0.0, 0.0, rgba);
            r.push(&device, &lv, [w, h], &UiDraw {
                params: params(w, h, false, 1, 1, bl),
                vertices: &v,
                texture: None,
                keep: bl.keep,
                neg: bl.neg,
                fix: 0.0,
                scissor: [0, 0, w, h],
                depth: None,
                color: true,
            });
        };
        let flush = |r: &mut UiRenderer| {
            let mut enc = device.create_command_encoder(&Default::default());
            r.flush(&device, &queue, &mut enc);
            queue.submit([enc.finish()]);
        };
        start(&mut r);
        draw(&mut r, over, [40, 90, 200, 50]);
        draw(&mut r, over, [220, 10, 70, 30]);
        flush(&mut r);
        assert!(r.bounds(&lv).is_none());
        assert_eq!(r.aux[&key(&lv)].bounds.is_some(), always);
        draw(&mut r, add, [200, 200, 200, 128]);
        draw(&mut r, over, [10, 20, 30, 64]);
        flush(&mut r);
        assert!(r.bounds(&lv).is_some());
        let b = r.aux[&key(&lv)].bounds.as_ref().unwrap();
        seen.push([read_unorm(&device, &queue, &b._floor)[5], read_unorm(&device, &queue, &b._ceiling)[5], read_layer(&device, &queue, &lt)[5][0]]);
        // The next frame starts them afresh; unused, they go after a while.
        for _ in 0..=BOUNDS_KEEP {
            start(&mut r);
            assert!(r.aux[&key(&lv)].bounds.is_some());
        }
        start(&mut r);
        assert_eq!(r.aux[&key(&lv)].bounds.is_some(), always);
    }
    assert!(seen[0].iter().zip(&seen[1]).all(|(a, b)| (a - b).abs() < 1.0 / 1024.0), "{seen:?}");
    eprintln!("floor, ceiling, layer: always {:?}, when needed {:?}", seen[0], seen[1]);
}
