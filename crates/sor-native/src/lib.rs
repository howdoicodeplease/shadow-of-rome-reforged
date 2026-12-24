//! Native renderer groundwork.
//!
//! Today every frame reaches the screen as PS2 packets: the game's draw code
//! builds VIF/GIF data, `sor-vu1` runs the VU1 programs' maths, `sor-gs`
//! assembles GS primitives and `sor-render` draws them with wgpu. This crate
//! is the other road: the game's rendering systems are caught at their draw
//! functions ([`hooks`]), hand over draw items in their own terms
//! ([`items`]), and [`backend`] draws those with wgpu (D3D12 or Vulkan)
//! straight into the render targets `sor-render` already keeps, so a frame
//! can be part native and part GS while systems move over one at a time
//! ([`System`], [`Mode`]).
//!
//! - [`ownership`] finds a native item's packets in the DMA stream so the
//!   item takes their place in draw order.
//! - [`frame`] holds a frame's items and records them (`SORNAT1`) for
//!   offline replay next to a `SORGFX1` recording of the same run.
//! - [`reference`] is the CPU specification of the native maths, checked
//!   against the VU1 ports and against the GPU.
//!
//! The plan (phases, system map, verification) is `docs/PLAN.md` next to
//! this crate.

#![forbid(unsafe_code)]

pub mod mean4;
pub mod areafx;
#[cfg(feature = "gpu")]
pub mod backend;
pub mod env;
pub mod frame;
pub mod fx;
pub mod hair;
pub mod hdmesh;
pub mod hooks;
pub mod interp;
pub mod items;
pub mod lights;
pub mod live_fx;
pub mod live_hud;
pub mod ownership;
pub mod cloth;
pub mod crowd;
pub mod street;
pub mod foliage;
pub mod candles;
pub mod cluster;
pub mod decal;
pub mod smoke;
pub mod declared;
pub mod parallax;
pub mod relief;
pub mod sky;
pub mod sky_bake;
pub mod seams;
pub mod pbr;
pub mod pool;
pub mod reference;
#[cfg(feature = "rt")]
pub mod rt;
pub mod post;
pub mod system;
pub mod tangent;
pub mod textab;
pub mod upscale;
pub mod warm;
pub mod water;
pub mod weld;

/// Whether the slow-frame lines (`SOR_PERF_SLOW_MS`) are only kept for a bug
/// report, not printed: the app sets `SOR_SLOW_KEEP=1` when the player did
/// not ask for them.
pub fn slow_quiet() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_SLOW_KEEP").is_ok_and(|v| v == "1"))
}

pub use frame::{Anchor, NativeFrame};
pub use items::Item;
pub use system::{Mode, Switches, System};
