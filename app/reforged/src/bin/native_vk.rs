//! Native Vulkan test runner: boots the installed game and draws it with
//! `sor_render::native_vk::NativeRenderer`, without wgpu.
//!
//! This is the first windowed path off wgpu. It draws the game's GS command
//! list only (no native scene items, no modern post chain, no F1 menu);
//! keyboard input is mapped to pad 1 so it can be played. `SOR_VK_NATIVE=1`
//! is implied; the normal `reforged.exe` is untouched.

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
        let ctx = Arc::new(
            rhi_vk::Context::new(&rhi_vk::Options {
                instance_extensions: vec![rhi_vk::ash::khr::surface::NAME, rhi_vk::ash::khr::win32_surface::NAME],
                device_extensions: vec![rhi_vk::ash::khr::swapchain::NAME],
                ..Default::default()
            })
            .map_err(|e| e.to_string())?,
        );
        let swap = rhi_vk::swapchain::Swapchain::new(&ctx, hinstance, hwnd, self.size.0, self.size.1, true)
            .map_err(|e| e.to_string())?;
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

    fn tick(&mut self) -> Result<(), String> {
        if let Some(m) = self.boot.machine() {
            let input = PadInput { buttons: self.buttons, ..Default::default() };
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
            let Some(swap) = self.swap.as_mut() else { break };
            if !native.present(swap, &fr.priv_regs) {
                let (w, h) = self.size;
                swap.recreate(w.max(1), h.max(1), true).map_err(|e| e.to_string())?;
                let _ = native.present(swap, &fr.priv_regs);
            }
        }
        Ok(())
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
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes().with_title("Shadow of Rome: native Vulkan test");
        match el.create_window(attrs) {
            Ok(w) => {
                let w = Arc::new(w);
                self.window = Some(w);
                self.last = Instant::now();
                if let Err(e) = self.gpu() {
                    self.error = Some(e);
                    el.exit();
                }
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
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let step = self.clock.advance(now - self.last);
                self.last = now;
                for _ in 0..step.ticks {
                    if let Err(e) = self.tick() {
                        self.error = Some(e);
                        el.exit();
                        return;
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("event loop");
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
            sor_machine::BootOptions { pc_boot: None, audio: None, ..Default::default() },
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
