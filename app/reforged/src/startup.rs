//! Which renderer, graphics API and tools a run uses, chosen at start from
//! one exe.
//!
//! Three places can choose, each winning over the one before:
//! 1. `display.ini` (`renderer`, `graphics_api`, `native_systems`,
//!    `debug_tools`, `render_stats`), which the settings menu edits;
//! 2. the `SOR_*` environment variables (`SOR_NATIVE`, `SOR_VK`, `SOR_DX12`,
//!    `SOR_DEBUG`, `SOR_RENDER_STATS`), so test tools and older .bat files
//!    keep working;
//! 3. the command line (`--renderer`, `--native`, `--native-systems`, `--api`, `--vulkan`,
//!    `--dx12`, `--debug`, `--no-debug`, `--render-stats`).
//!
//! The result is written back into those same environment variables once,
//! at the top of `main` before any thread starts, so the renderer crates
//! (which read them) need no change.

use crate::display::Display;

/// Every system the native renderer draws, as the native .bat used it.
pub const NATIVE_ALL: &str =
    "model:native,stage:native,movie:native,post:native,hud:native,shadows:native,effects:native,particles:native,water:native";

/// What draws the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Renderer {
    /// The PS2 graphics translation (GS emulation on the GPU).
    Ps2,
    /// The new native PC renderer for the systems in `native_systems`
    /// (the default: the modern choice; PS2 path is under F1 > Advanced).
    #[default]
    Native,
}

impl Renderer {
    pub const ALL: [Renderer; 2] = [Renderer::Ps2, Renderer::Native];

    pub fn parse(s: &str) -> Option<Renderer> {
        match s.trim().to_ascii_lowercase().as_str() {
            "ps2" | "gs" | "original" | "off" => Some(Renderer::Ps2),
            "native" | "on" => Some(Renderer::Native),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Renderer::Ps2 => "ps2",
            Renderer::Native => "native",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Renderer::Ps2 => "PS2 path",
            Renderer::Native => "Native",
        }
    }
}

/// The graphics API the window's device is made on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Api {
    /// Whatever wgpu picks (normally DX12 on Windows, Vulkan elsewhere),
    /// without the shared native backends.
    #[default]
    Auto,
    /// Vulkan, one device shared with the native Vulkan backend (`SOR_VK`).
    Vulkan,
    /// Direct3D 12 (Windows), shared with the native D3D12 backend (`SOR_DX12`).
    Dx12,
}

/// Direct3D 12 runs on the engine's own GPU layer (sor-gpu) with the
/// native D3D12 renderer, so `graphics_api = dx12` is offered. Set it to
/// false to grey out the F1 Graphics API row and run Vulkan instead.
pub const DX12_READY: bool = true;

impl Api {
    pub const ALL: [Api; 3] = [Api::Auto, Api::Vulkan, Api::Dx12];

    pub fn parse(s: &str) -> Option<Api> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "default" => Some(Api::Auto),
            "vulkan" | "vk" => Some(Api::Vulkan),
            "dx12" | "d3d12" | "directx12" | "directx 12" => Some(Api::Dx12),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Api::Auto => "auto",
            Api::Vulkan => "vulkan",
            Api::Dx12 => "dx12",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Api::Auto => "Automatic",
            Api::Vulkan => "Vulkan",
            Api::Dx12 => "DirectX 12",
        }
    }
}

/// What the command line asked for; `None` leaves the choice to the
/// environment and `display.ini`.
#[derive(Debug, Clone, Default)]
pub struct Cli {
    pub renderer: Option<Renderer>,
    pub native: Option<String>,
    pub api: Option<Api>,
    pub debug: Option<bool>,
    pub render_stats: Option<bool>,
}

impl Cli {
    /// Takes `arg` (and its value from `rest`) when it is one of ours.
    pub fn take(&mut self, arg: &str, rest: &mut impl Iterator<Item = String>) -> bool {
        match arg {
            "--renderer" => {
                let v = rest.next().unwrap_or_default();
                match Renderer::parse(&v) {
                    Some(r) => self.renderer = Some(r),
                    None => eprintln!("unknown renderer {v}: ps2 or native"),
                }
            }
            "--ps2" => self.renderer = Some(Renderer::Ps2),
            "--native" => self.renderer = Some(Renderer::Native),
            // Which systems draw natively, as SOR_NATIVE takes them.
            "--native-systems" => {
                self.renderer = Some(Renderer::Native);
                self.native = rest.next();
            }
            "--api" => {
                let v = rest.next().unwrap_or_default();
                match Api::parse(&v) {
                    Some(a) => self.api = Some(a),
                    None => eprintln!("unknown graphics api {v}: auto, vulkan or dx12"),
                }
            }
            "--vulkan" => self.api = Some(Api::Vulkan),
            "--dx12" => self.api = Some(Api::Dx12),
            "--debug" => self.debug = Some(true),
            "--no-debug" => self.debug = Some(false),
            "--render-stats" => self.render_stats = Some(true),
            _ => return false,
        }
        true
    }
}

/// The settings `display.ini` keeps for this (see `Display`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Saved {
    pub renderer: Renderer,
    pub api: Api,
    /// Empty: [`NATIVE_ALL`].
    pub native_systems: String,
    pub debug_tools: bool,
    /// `None`: on with the debug tools. (They were on with the native
    /// renderer, so for every player: gathering and printing them made one
    /// picture a second late.)
    pub render_stats: Option<bool>,
}

/// The settled choice for this run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// `SOR_NATIVE`; `None` = PS2 path only.
    pub native: Option<String>,
    pub api: Api,
    pub debug: bool,
    pub render_stats: bool,
}

fn truthy(v: &str) -> bool {
    !v.is_empty() && v != "0"
}

/// Settles the choice: command line, then environment, then `display.ini`.
pub fn resolve(saved: &Saved, env: impl Fn(&str) -> Option<String>, cli: &Cli) -> Choice {
    let saved_list = || {
        if saved.native_systems.trim().is_empty() {
            NATIVE_ALL.to_string()
        } else {
            saved.native_systems.trim().to_string()
        }
    };
    let native = match (cli.renderer, &cli.native) {
        (_, Some(list)) => Some(list.clone()),
        (Some(Renderer::Native), None) => Some(saved_list()),
        (Some(Renderer::Ps2), None) => None,
        (None, _) => match env("SOR_NATIVE") {
            Some(v) => Some(v),
            None => (saved.renderer == Renderer::Native).then(saved_list),
        },
    };
    let native = native.filter(|s| !s.trim().is_empty());
    let env_api = if env("SOR_DX12").is_some_and(|v| v == "1") {
        Some(Api::Dx12)
    } else if env("SOR_VK").is_some_and(|v| v == "1") {
        Some(Api::Vulkan)
    } else {
        None
    };
    let api = cli.api.or(env_api).unwrap_or(saved.api);
    let debug = cli.debug.or_else(|| env("SOR_DEBUG").map(|v| truthy(&v))).unwrap_or(saved.debug_tools);
    let render_stats = cli
        .render_stats
        .or_else(|| env("SOR_RENDER_STATS").map(|_| true))
        .or(saved.render_stats)
        .unwrap_or(debug);
    Choice { native, api, debug, render_stats }
}

impl Choice {
    /// Writes the choice into the `SOR_*` variables the renderer, the game
    /// window and the debug tools read. Call before any thread starts.
    pub fn apply(&self) {
        match &self.native {
            Some(list) => std::env::set_var("SOR_NATIVE", list),
            None => std::env::remove_var("SOR_NATIVE"),
        }
        let (vk, dx12) = match self.api {
            Api::Auto => (false, false),
            Api::Vulkan => (true, false),
            Api::Dx12 => (false, true),
        };
        set_flag("SOR_VK", vk);
        set_flag("SOR_DX12", dx12);
        set_flag("SOR_DEBUG", self.debug);
        set_flag("SOR_RENDER_STATS", self.render_stats);
    }

    /// One line for the log and bug reports.
    pub fn describe(&self) -> String {
        format!(
            "renderer {}, graphics api {}, debug tools {}, render stats {}",
            match &self.native {
                Some(l) => format!("native ({l})"),
                None => "ps2".into(),
            },
            self.api.name(),
            if self.debug { "on" } else { "off" },
            if self.render_stats { "on" } else { "off" },
        )
    }
}

/// On a crash (panic), appends the message, where it happened and a
/// backtrace to `path`, then does what Rust normally does (print it).
/// Started from the exe there is no .bat log, so this is where a crash
/// leaves its trace.
fn install_crash_log(path: std::path::PathBuf) {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let when = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        let trace = std::backtrace::Backtrace::force_capture();
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = writeln!(
                f,
                "=== crash (unix time {when}, {} build, thread {thread})\n{info}\nsettings: {}\n{trace}\n",
                if cfg!(debug_assertions) { "debug" } else { "release" },
                ["SOR_NATIVE", "SOR_VK", "SOR_DX12", "SOR_DEBUG"]
                    .iter()
                    .map(|k| format!("{k}={}", std::env::var(k).unwrap_or_default()))
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
        default(info);
    }));
}

fn set_flag(name: &str, on: bool) {
    if on {
        std::env::set_var(name, "1");
    } else {
        std::env::remove_var(name);
    }
}

/// Reads `display.ini` in `dir`, settles the choice and applies it. Also
/// sets up `crash-log.txt` in `dir`.
///
/// The debug build (`--profile debugging`, debug assertions on) turns the
/// debug tools on unless `--no-debug` is given, and full backtraces on, so
/// "Shadow of Rome (debug).exe" needs no options or .bat.
pub fn apply_from(dir: &std::path::Path, cli: &Cli) -> Choice {
    let saved = Display::load(dir).startup.clone();
    let mut cli = cli.clone();
    if cfg!(debug_assertions) {
        cli.debug.get_or_insert(true);
        if std::env::var_os("RUST_BACKTRACE").is_none() {
            std::env::set_var("RUST_BACKTRACE", "full");
        }
    }
    install_crash_log(dir.join("crash-log.txt"));
    let choice = resolve(&saved, |k| std::env::var(k).ok(), &cli);
    choice.apply();
    println!("reforged: {}", choice.describe());
    choice
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn run(saved: &Saved, env: &[(&str, &str)], args: &[&str]) -> Choice {
        let env: HashMap<String, String> = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let mut cli = Cli::default();
        let mut it = args.iter().map(|s| s.to_string());
        while let Some(a) = it.next() {
            assert!(cli.take(&a, &mut it), "{a}");
        }
        resolve(saved, |k| env.get(k).cloned(), &cli)
    }

    #[test]
    fn defaults_are_the_native_renderer() {
        let c = run(&Saved::default(), &[], &[]);
        assert_eq!(c, Choice { native: Some(NATIVE_ALL.to_string()), api: Api::Auto, debug: false, render_stats: false });
        let ps2 = Saved { renderer: Renderer::Ps2, ..Saved::default() };
        assert_eq!(run(&ps2, &[], &[]).native, None);
    }

    #[test]
    fn ini_then_env_then_cli() {
        let saved = Saved { renderer: Renderer::Native, api: Api::Vulkan, ..Saved::default() };
        let c = run(&saved, &[], &[]);
        assert_eq!(c.native.as_deref(), Some(NATIVE_ALL));
        assert_eq!(c.api, Api::Vulkan);
        assert!(!c.render_stats, "players don't pay for the timing lines");
        assert!(run(&saved, &[("SOR_DEBUG", "1")], &[]).render_stats);
        // An older .bat's environment wins over the ini.
        let c = run(&saved, &[("SOR_NATIVE", "model:native"), ("SOR_DX12", "1")], &[]);
        assert_eq!(c.native.as_deref(), Some("model:native"));
        assert_eq!(c.api, Api::Dx12);
        // The command line wins over both.
        let c = run(&saved, &[("SOR_NATIVE", "model:native"), ("SOR_DX12", "1")], &["--ps2", "--api", "auto"]);
        assert_eq!(c.native, None);
        assert_eq!(c.api, Api::Auto);
        let c = run(&Saved::default(), &[], &["--native-systems", "hud:native", "--vulkan", "--debug"]);
        assert_eq!(c.native.as_deref(), Some("hud:native"));
        assert_eq!(c.api, Api::Vulkan);
        assert!(c.debug);
        let c = run(&Saved { debug_tools: true, ..Saved::default() }, &[("SOR_DEBUG", "1")], &["--no-debug"]);
        assert!(!c.debug);
    }

    #[test]
    fn saved_systems_and_stats() {
        let saved = Saved { renderer: Renderer::Native, native_systems: "model:native,stage:native".into(), render_stats: Some(false), ..Saved::default() };
        let c = run(&saved, &[], &[]);
        assert_eq!(c.native.as_deref(), Some("model:native,stage:native"));
        assert!(!c.render_stats);
        let c = run(&saved, &[], &["--render-stats"]);
        assert!(c.render_stats);
    }

    #[test]
    fn names_round_trip() {
        for r in Renderer::ALL {
            assert_eq!(Renderer::parse(r.name()), Some(r));
        }
        for a in Api::ALL {
            assert_eq!(Api::parse(a.name()), Some(a));
        }
    }
}
