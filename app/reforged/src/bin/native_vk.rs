//! Native Vulkan test runner: boots the installed game and draws it with
//! `sor_render::native_vk::NativeRenderer`, without wgpu.
//!
//! This is the first windowed path off wgpu. It draws the game's GS command
//! list only (no native scene items, no modern post chain, no F1 menu);
//! keyboard input is mapped to pad 1 so it can be played. `SOR_VK_NATIVE=1`
//! is implied; the normal `reforged.exe` is untouched.

use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use sor_machine::Boot;
use sor_platform::pad::PadInput;
use sor_render::native_vk::NativeRenderer;
use sor_runtime::FixedStep;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Window, WindowId};

struct App {
    window: Option<Arc<Window>>,
    ctx: Option<Arc<rhi_vk::Context>>,
    swap: Option<rhi_vk::swapchain::Swapchain>,
    native: Option<NativeRenderer>,
    boot: Boot,
    fe: sor_gfx::Pipeline,
    clock: FixedStep,
    last: Instant,
    buttons: u16,
    size: (u32, u32),
    error: Option<String>,
    /// Hidden smoke test: stop after this many rendered frames and write
    /// the last picture to `png`.
    frame_limit: Option<u64>,
    frames: u64,
    png: Option<PathBuf>,
    /// Present this target instead of the display circuit (debug).
    present_key: Option<u32>,
    done: bool,
    /// The window is made in `resumed`; the Vulkan surface waits one event
    /// loop pass so the HWND is mapped.
    pending_gpu: bool,
}

impl App {
    fn gpu(&mut self) -> Result<(), String> {
        if self.ctx.is_some() {
            return Ok(());
        }
        let window = self.window.as_ref().ok_or("no window")?;
        let size = window.inner_size();
        self.size = (size.width.max(1), size.height.max(1));
        let handle = window
            .window_handle()
            .map_err(|e| e.to_string())?
            .as_raw();
        let wh = match handle {
            winit::raw_window_handle::RawWindowHandle::Win32(h) => h,
            _ => return Err("the native Vulkan path is Windows-only".into()),
        };
        let hwnd = wh.hwnd.get();
        let hinstance = wh.hinstance.map(|i| i.get()).unwrap_or(0);
        println!("native vk: hwnd {hwnd:#x}, hinstance {hinstance:#x}");
        let ctx = Arc::new(
            rhi_vk::Context::new(&rhi_vk::Options {
                instance_extensions: vec![rhi_vk::ash::khr::surface::NAME, rhi_vk::ash::khr::win32_surface::NAME],
                device_extensions: vec![rhi_vk::ash::khr::swapchain::NAME],
                ..Default::default()
            })
            .map_err(|e| e.to_string())?,
        );
        let swap = {
            let mut last = None;
            let mut out = None;
            for _ in 0..20 {
                match rhi_vk::swapchain::Swapchain::new(&ctx, hinstance, hwnd, self.size.0, self.size.1, true) {
                    Ok(s) => {
                        out = Some(s);
                        break;
                    }
                    Err(e) => {
                        last = Some(e);
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                }
            }
            out.ok_or_else(|| last.map_or_else(|| "swapchain".to_string(), |e| e.to_string()))?
        };
        let settings = sor_render::Settings::for_display(self.size.0, self.size.1);
        self.fe.set_aspect(settings.aspect);
        self.fe.set_fov(settings.fov);
        let native = NativeRenderer::new(ctx.clone(), settings.scale)?;
        println!(
            "native vk: {} ({}x{}), render {:.2}x{:.2}",
            ctx.info.name, self.size.0, self.size.1, settings.scale[0], settings.scale[1]
        );
        self.ctx = Some(ctx);
        self.swap = Some(swap);
        self.native = Some(native);
        Ok(())
    }

    fn tick(&mut self) -> Result<bool, String> {
        if let Some(m) = self.boot.machine() {
            let mut buttons = self.buttons;
            if self.frame_limit.is_some() && self.frames < 1200 {
                // Smoke test: press Start and Cross through the boot screens.
                buttons |= 0x0008 | 0x4000;
            }
            let input = PadInput { buttons, ..Default::default() };
            m.plat.pads.set_input(0, input);
        }
        let field = self.boot.machine().map_or(0, |m| m.plat.hw.field() as u8);
        let out = self.boot.frame();
        for l in &out.log {
            print!("[game] {l}");
            if !l.ends_with('\n') {
                println!();
            }
        }
        self.fe.submit(out.writes, out.packets, field);
        let frames = self.fe.frames_keeping(2);
        for fr in frames {
            let Some(native) = self.native.as_mut() else { break };
            native.execute(&fr.commands, &fr.mem);
            if std::env::var_os("SOR_NATIVE_VK_TRACE").is_some() {
                let r = &fr.priv_regs;
                let c0 = r.circuit(0);
                let c1 = r.circuit(1);
                eprintln!(
                    "native vk: display en {}/{} c0 {:x}/{} c1 {:x}/{} targets {:x?}",
                    r.en(0),
                    r.en(1),
                    c0.fbp,
                    c0.fbw,
                    c1.fbp,
                    c1.fbw,
                    native.target_keys()
                );
            }
            if let Some(limit) = self.frame_limit {
                self.frames += 1;
                if self.frames >= limit {
                    if let Some(path) = &self.png {
                        let pic = match self.present_key {
                            Some(k) => native.read_target(k),
                            None => native.read_display(&fr.priv_regs),
                        };
                        if let Some((w, h, px)) = pic {
                            write_png(path, w, h, &px)?;
                            println!("native vk: wrote {} ({w}x{h})", path.display());
                        }
                    }
                    if std::env::var_os("SOR_NATIVE_VK_TRACE").is_some() {
                        for k in native.target_keys() {
                            if let Some((w, h, px)) = native.read_target(k) {
                                let max = px.iter().step_by(4).max().copied().unwrap_or(0);
                                let sum: u64 = px.iter().step_by(4).map(|&v| u64::from(v)).sum();
                                eprintln!("native vk: target {k:#x} {w}x{h} max {max} mean {}", sum / u64::from(w.max(1) * h.max(1)));
                            }
                        }
                    }
                    self.done = true;
                    return Ok(true);
                }
            }
            let Some(swap) = self.swap.as_mut() else { break };
            if !fr.priv_regs.en(0) && !fr.priv_regs.en(1) {
                // The game has not enabled a display circuit yet (boot).
                continue;
            }
            let r = sor_render::Settings::for_display(self.size.0, self.size.1).picture_rect(self.size.0, self.size.1);
            let dst = [r[0] as i32, r[1] as i32, (r[0] + r[2]) as i32, (r[1] + r[3]) as i32];
            let ok = match self.present_key {
                Some(k) => native.present_key(swap, k, Some(dst)),
                None => native.present_rect(swap, &fr.priv_regs, Some(dst)),
            };
            if !ok {
                let (w, h) = self.size;
                swap.recreate(w.max(1), h.max(1), true).map_err(|e| e.to_string())?;
                match self.present_key {
                    Some(k) => {
                        let _ = native.present_key(swap, k, Some(dst));
                    }
                    None => {
                        let _ = native.present_rect(swap, &fr.priv_regs, Some(dst));
                    }
                }
            }
        }
        Ok(false)
    }

    fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        self.size = (w, h);
        if let Some(swap) = self.swap.as_mut() {
            let _ = swap.recreate(w, h, true);
        }
        if let Some(native) = self.native.as_mut() {
            let settings = sor_render::Settings::for_display(w, h);
            native.set_scale(settings.scale);
        }
    }

    fn set_key(&mut self, code: KeyCode, down: bool) {
        let bit = match code {
            KeyCode::Enter => 0x0008,
            KeyCode::Space => 0x4000,
            KeyCode::KeyJ => 0x2000,
            KeyCode::KeyK => 0x8000,
            KeyCode::KeyU => 0x1000,
            KeyCode::KeyL => 0x0400,
            KeyCode::KeyO => 0x0800,
            KeyCode::KeyI => 0x0100,
            KeyCode::KeyP => 0x0200,
            KeyCode::ArrowUp => 0x0010,
            KeyCode::ArrowRight => 0x0020,
            KeyCode::ArrowDown => 0x0040,
            KeyCode::ArrowLeft => 0x0080,
            _ => return,
        };
        if down {
            self.buttons |= bit;
        } else {
            self.buttons &= !bit;
        }
    }
    fn advance(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        let step = self.clock.advance(now - self.last);
        self.last = now;
        for _ in 0..step.ticks {
            match self.tick() {
                Ok(true) => {
                    el.exit();
                    return;
                }
                Ok(false) => {}
                Err(e) => {
                    self.error = Some(e);
                    el.exit();
                    return;
                }
            }
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        el.set_control_flow(winit::event_loop::ControlFlow::Poll);
        if self.window.is_some() {
            return;
        }
        let attrs = if self.frame_limit.is_some() {
            // Smoke test: keep the window off the owner's screen.
            Window::default_attributes()
                .with_title("Shadow of Rome: native Vulkan test")
                .with_position(winit::dpi::PhysicalPosition::new(-10000, -10000))
        } else {
            Window::default_attributes()
                .with_title("Shadow of Rome: native Vulkan test")
                .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 720.0))
        };
        match el.create_window(attrs) {
            Ok(w) => {
                let w = Arc::new(w);
                self.window = Some(w);
                self.last = Instant::now();
                self.pending_gpu = true;
            }
            Err(e) => {
                self.error = Some(e.to_string());
                el.exit();
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => self.resize(s.width, s.height),
            WindowEvent::KeyboardInput {
                event: KeyEvent { physical_key: PhysicalKey::Code(code), state, .. },
                ..
            } => {
                if code == KeyCode::Escape && state == ElementState::Pressed {
                    el.exit();
                }
                self.set_key(code, state == ElementState::Pressed);
            }
            WindowEvent::RedrawRequested => {}
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.pending_gpu {
            self.pending_gpu = false;
            if let Err(e) = self.gpu() {
                self.error = Some(e);
                el.exit();
                return;
            }
        }
        self.advance(el);
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

fn write_png(path: &std::path::Path, w: u32, h: u32, px: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(px).map_err(|e| e.to_string())
}

fn main() {    let event_loop = EventLoop::new().expect("event loop");
    let result = (|| -> Result<(), String> {
        let dir = std::env::current_dir().unwrap_or_default().join("game");
        if sor_install::installed(&dir).is_err() {
            return Err(format!("{} has no installed game data", dir.display()));
        }
        // Boot once to read the VU1 program table; the event loop owns it.
        let disc = Box::new(sor_install::ExtractedDisc::open(&dir)?);
        let mut boot = Boot::new(
            disc,
            None,
            sor_machine::BootOptions {
                // The same PC boot as the normal game: skip the PS2 language
                // and memory-card screens and use a save folder.
                pc_boot: Some(Default::default()),
                save_dir: Some(std::env::current_dir().unwrap_or_default().join("saves")),
                audio: None,
                ..Default::default()
            },
        )?;
        let table = sor_vu1::ProgramTable::from_ram(&boot.machine().ok_or("no machine")?.ram.main);
        let fe = sor_gfx::Pipeline::new(table, true);
        let mut app = App {
            window: None,
            ctx: None,
            swap: None,
            native: None,
            boot,
            fe,
            clock: FixedStep::original(),
            last: Instant::now(),
            buttons: 0,
            size: (1, 1),
            error: None,
            frame_limit: std::env::var("SOR_NATIVE_VK_FRAMES").ok().and_then(|v| v.parse().ok()),
            frames: 0,
            png: std::env::var_os("SOR_NATIVE_VK_PNG").map(PathBuf::from).or_else(|| {
                std::env::var_os("SOR_NATIVE_VK_FRAMES").map(|_| PathBuf::from("_to_delete/native-vk.png"))
            }),
            present_key: std::env::var("SOR_NATIVE_VK_PRESENT_KEY")
                .ok()
                .and_then(|v| u32::from_str_radix(v.trim_start_matches("0x"), 16).ok()),
            done: false,
            pending_gpu: false,
        };
        event_loop.run_app(&mut app).map_err(|e| e.to_string())?;
        if let Some(e) = app.error.take() {
            return Err(e);
        }
        Ok(())
    })();
    if let Err(e) = result {
        eprintln!("native vk: {e}");
        std::process::exit(1);
    }
}
