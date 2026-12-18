//! DLSS frame generation (NVIDIA Streamline DLSS-G) for the native renderer.
//!
//! Streamline has to own presentation: with frame generation on, it sits
//! between the game and DXGI, and every `Present` shows the real frame plus
//! 1-5 generated ones (or as many as the display needs, in dynamic mode).
//! The game hands it, each real frame: depth, motion vectors, the picture
//! without the HUD, the HUD with its alpha, the camera (common constants)
//! and the Reflex/PCL latency markers.
//!
//! - D3D12: everything (fixed 2x-6x, dynamic, VSync). The swap chain is
//!   `rhi_dx12::swapchain`, made from a factory this crate upgrades to
//!   Streamline's proxy (manual hooking).
//! - Vulkan: fixed 2x-4x only (NVIDIA's limit); needs the instance and
//!   device made through `sl.interposer.dll`'s `vkGetInstanceProcAddr`.
//!
//! Without the `dlssg` feature every entry point says "not built".

// The ABI declarations also build in tests on any 64-bit host, so the
// layout checks run in the cloud.
#[cfg(any(test, all(windows, feature = "dlssg")))]
mod sl;
#[cfg(all(windows, feature = "dlssg"))]
mod streamline;
#[cfg(all(windows, feature = "dlssg"))]
pub use streamline::*;

/// Whether this build has frame generation.
pub const BUILT: bool = cfg!(all(windows, feature = "dlssg"));

/// The frame generation choice (F1 > Display > Frame generation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Off,
    /// Real frame + `n - 1` generated ones (2..=6).
    Times(u8),
    /// As many as the display's refresh rate (or the fps cap) needs (D3D12).
    Dynamic,
}

impl Mode {
    pub const ALL: [Mode; 7] = [
        Mode::Off,
        Mode::Times(2),
        Mode::Times(3),
        Mode::Times(4),
        Mode::Times(5),
        Mode::Times(6),
        Mode::Dynamic,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Times(2) => "2x",
            Mode::Times(3) => "3x",
            Mode::Times(4) => "4x",
            Mode::Times(5) => "5x",
            Mode::Times(_) => "6x",
            Mode::Dynamic => "dynamic",
        }
    }

    pub fn parse(s: &str) -> Option<Mode> {
        let s = s.trim().to_ascii_lowercase();
        Mode::ALL.into_iter().find(|m| m.name() == s)
    }

    /// Generated frames per real one (0 when off or dynamic).
    pub fn generated(self) -> u32 {
        match self {
            Mode::Times(n) => n.clamp(2, 6) as u32 - 1,
            _ => 0,
        }
    }

    pub fn on(self) -> bool {
        self != Mode::Off
    }
}

#[cfg(not(all(windows, feature = "dlssg")))]
mod stub {
    /// Placeholder: this build has no Streamline.
    pub struct Streamline;
    impl Streamline {
        pub fn load(_dir: &std::path::Path) -> Result<Streamline, String> {
            Err("this build has no frame generation (Cargo feature dlssg, Windows)".into())
        }
    }
}
#[cfg(not(all(windows, feature = "dlssg")))]
pub use stub::Streamline;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_parse() {
        for m in Mode::ALL {
            assert_eq!(Mode::parse(m.name()), Some(m));
        }
        assert_eq!(Mode::parse("DYNAMIC"), Some(Mode::Dynamic));
        assert_eq!(Mode::Times(4).generated(), 3);
        assert_eq!(Mode::Dynamic.generated(), 0);
    }
}
