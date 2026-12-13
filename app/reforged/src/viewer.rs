//! Windowed viewer: plays a PCSX2 GS dump through the PC renderer at the
//! monitor's resolution. It exercises the whole present path the game will
//! use (window, swap chain, internal resolution picked for the screen,
//! 60 Hz ticks with uncapped presentation) before the live hookup exists.
//!
//! Keys: Esc quits, F11 toggles borderless fullscreen.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use sor_gs::dump::{GsDump, Packet};
use sor_gs::Gs;
use sor_render::{Blit, Renderer, Settings};
use sor_runtime::FixedStep;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

pub struct ViewerArgs {
    pub dump: PathBuf,
    pub windowed: bool,
}

struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    blit: Blit,
}

struct Viewer {
    args: ViewerArgs,
    dump: GsDump,
    gs: Gs,
    /// Next packet to run.
    pos: usize,
    clock: FixedStep,
    last: Instant,
    /// Last presented picture (kept so frames between ticks redraw it).
    picture: Option<wgpu::Texture>,
    gpu: Option<Gpu>,
    frames: u64,
    ticks: u64,
    started: Instant,
}

pub fn run(args: ViewerArgs) -> Result<(), String> {
    let dump = GsDump::open(&args.dump).map_err(|e| e.to_string())?;
    let gs = dump.initial_gs().map_err(|e| e.to_string())?;
    let mut v = Viewer {
        args,
        dump,
        gs,
        pos: 0,
        clock: FixedStep::original(),
        last: Instant::now(),
        picture: None,
        gpu: None,
        frames: 0,
        ticks: 0,
        started: Instant::now(),
    };
    let el = EventLoop::new().map_err(|e| e.to_string())?;
    el.run_app(&mut v).map_err(|e| e.to_string())?;
    let secs = v.started.elapsed().as_secs_f64();
    println!(
        "viewer: {} frames in {secs:.1} s ({:.0} fps), {} ticks ({:.1} Hz)",
        v.frames,
        v.frames as f64 / secs,
        v.ticks,
        v.ticks as f64 / secs
    );
    Ok(())
}

impl Viewer {
    fn init_gpu(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let mut attrs = Window::default_attributes().with_title("Shadow of Rome: Reforged");
        if !self.args.windowed {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(el.create_window(attrs).map_err(|e| e.to_string())?);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(|e| e.to_string())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
            apply_limit_buckets: false,
        }))
        .map_err(|e| e.to_string())?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("reforged"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("surface not supported by the adapter")?;
        // The PS2 picture is already gamma encoded: write it as is.
        config.format = config.format.remove_srgb_suffix();
        config.present_mode = wgpu::PresentMode::AutoNoVsync;
        surface.configure(&device, &config);
        // Internal resolution from the screen the window is on.
        let monitor = window.current_monitor().map(|m| m.size()).unwrap_or(size);
        let mut settings = Settings::for_display(monitor.width.max(1), monitor.height.max(1));
        settings.output = Some((config.width, config.height));
        println!(
            "viewer: {} on {:?}, screen {}x{}, internal {:.2}x{:.2}, output {}x{}",
            adapter.get_info().name,
            adapter.get_info().backend,
            monitor.width,
            monitor.height,
            settings.scale[0],
            settings.scale[1],
            config.width,
            config.height
        );
        let blit = Blit::new(&device, config.format);
        let renderer = Renderer::with_device(device, queue, settings);
        self.gpu = Some(Gpu {
            window,
            surface,
            config,
            renderer,
            blit,
        });
        Ok(())
    }

    /// Runs dump packets up to and including the next VSync (one original
    /// 60 Hz frame), looping at the end.
    fn tick(&mut self) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        loop {
            if self.pos >= self.dump.packets.len() {
                self.pos = 0;
                if let Ok(gs) = self.dump.initial_gs() {
                    self.gs = gs;
                }
            }
            let p = &self.dump.packets[self.pos];
            self.pos += 1;
            let vsync = match p {
                Packet::Transfer { path, data } => {
                    self.gs.feed_path(*path as usize, data);
                    false
                }
                Packet::Registers(r) => {
                    self.gs.priv_regs = **r;
                    false
                }
                Packet::ReadFifo { .. } => false,
                Packet::VSync { field } => {
                    self.gs.vsync(*field);
                    true
                }
            };
            let cmds = self.gs.take_commands();
            gpu.renderer.execute(&cmds, &self.gs.mem);
            if vsync {
                if let Some(t) = gpu.renderer.present(&self.gs.priv_regs, &self.gs.mem) {
                    self.picture = Some(t);
                }
                self.ticks += 1;
                return;
            }
        }
    }

    fn redraw(&mut self) {
        let now = Instant::now();
        let step = self.clock.advance(now - self.last);
        self.last = now;
        for _ in 0..step.ticks {
            self.tick();
        }
        let Some(gpu) = self.gpu.as_mut() else { return };
        let frame = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                gpu.surface.configure(&gpu.renderer.device, &gpu.config);
                return;
            }
            _ => return,
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(gpu.config.format),
            ..Default::default()
        });
        let mut enc = gpu
            .renderer
            .device
            .create_command_encoder(&Default::default());
        if let Some(pic) = &self.picture {
            if pic.width() == gpu.config.width && pic.height() == gpu.config.height {
                gpu.blit.draw(&gpu.renderer.device, &mut enc, pic, &view);
            }
        }
        gpu.renderer.queue.submit([enc.finish()]);
        gpu.renderer.queue.present(frame);
        self.frames += 1;
    }
}

impl ApplicationHandler for Viewer {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gpu.is_none() {
            if let Err(e) = self.init_gpu(el) {
                eprintln!("viewer: {e}");
                el.exit();
            }
            self.last = Instant::now();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.config.width = size.width.max(1);
                    gpu.config.height = size.height.max(1);
                    gpu.surface.configure(&gpu.renderer.device, &gpu.config);
                    gpu.renderer
                        .set_output(Some((gpu.config.width, gpu.config.height)));
                    self.picture = None;
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => match logical_key {
                Key::Named(NamedKey::Escape) => el.exit(),
                Key::Named(NamedKey::F11) => {
                    if let Some(gpu) = &self.gpu {
                        let fs = gpu.window.fullscreen().is_some();
                        gpu.window
                            .set_fullscreen((!fs).then_some(Fullscreen::Borderless(None)));
                    }
                }
                _ => {}
            },
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(gpu) = &self.gpu {
            gpu.window.request_redraw();
        }
    }
}
