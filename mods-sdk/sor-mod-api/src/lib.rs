//! Safe bindings for Shadow of Rome: Reforged script mods.
//!
//! Build your mod for `wasm32-unknown-unknown` as a `cdylib`, export your
//! hook functions with `#[no_mangle] pub extern "C" fn name()`, and name
//! them in your `mod.toml`. See `mods-sdk/README.md`.
//!
//! Guest addresses are the game's own (PS2) addresses, as `u32`. Calls made
//! outside a hook (from `init`) read zeros and write nothing.

#![no_std]

mod raw {
    #[link(wasm_import_module = "sor")]
    extern "C" {
        pub fn log(ptr: *const u8, len: usize);
        pub fn read_u8(addr: u32) -> i32;
        pub fn read_u16(addr: u32) -> i32;
        pub fn read_u32(addr: u32) -> i32;
        pub fn read_f32(addr: u32) -> f32;
        pub fn write_u8(addr: u32, v: i32);
        pub fn write_u16(addr: u32, v: i32);
        pub fn write_u32(addr: u32, v: i32);
        pub fn write_f32(addr: u32, v: f32);
        pub fn read(addr: u32, ptr: *mut u8, len: usize);
        pub fn write(addr: u32, ptr: *const u8, len: usize);
        pub fn func() -> i32;
        pub fn caller() -> i32;
        pub fn arg(i: i32) -> i64;
        pub fn set_arg(i: i32, v: i64);
        pub fn farg(i: i32) -> f32;
        pub fn set_farg(i: i32, v: f32);
        pub fn ret() -> i64;
        pub fn set_ret(v: i64);
        pub fn fret() -> f32;
        pub fn set_fret(v: f32);
        pub fn config_int(k: *const u8, kl: usize, d: i64) -> i64;
        pub fn config_float(k: *const u8, kl: usize, d: f32) -> f32;
        pub fn config_bool(k: *const u8, kl: usize, d: i32) -> i32;
        pub fn hook(addr: u32, after: i32, name: *const u8, len: usize) -> i32;
    }
}

// Every import is a plain call into the host with values or a pointer
// and length into this module's own memory; none can fail unsafely.
macro_rules! host {
    ($e:expr) => {{
        unsafe { $e }
    }};
}

/// Writes a line to the game log, prefixed with your mod's id.
pub fn log(s: &str) {
    host!(raw::log(s.as_ptr(), s.len()))
}

/// Guest memory.
pub mod mem {
    use super::raw;
    pub fn u8(addr: u32) -> u8 {
        host!(raw::read_u8(addr)) as u8
    }
    pub fn u16(addr: u32) -> u16 {
        host!(raw::read_u16(addr)) as u16
    }
    pub fn i16(addr: u32) -> i16 {
        host!(raw::read_u16(addr)) as u16 as i16
    }
    pub fn u32(addr: u32) -> u32 {
        host!(raw::read_u32(addr)) as u32
    }
    pub fn f32(addr: u32) -> f32 {
        host!(raw::read_f32(addr))
    }
    pub fn set_u8(addr: u32, v: u8) {
        host!(raw::write_u8(addr, v as i32))
    }
    pub fn set_u16(addr: u32, v: u16) {
        host!(raw::write_u16(addr, v as i32))
    }
    pub fn set_i16(addr: u32, v: i16) {
        host!(raw::write_u16(addr, v as u16 as i32))
    }
    pub fn set_u32(addr: u32, v: u32) {
        host!(raw::write_u32(addr, v as i32))
    }
    pub fn set_f32(addr: u32, v: f32) {
        host!(raw::write_f32(addr, v))
    }
    pub fn read(addr: u32, out: &mut [u8]) {
        host!(raw::read(addr, out.as_mut_ptr(), out.len()))
    }
    pub fn write(addr: u32, data: &[u8]) {
        host!(raw::write(addr, data.as_ptr(), data.len()))
    }
}

/// The hooked call.
pub mod call {
    use super::raw;
    /// Address of the hooked function.
    pub fn func() -> u32 {
        host!(raw::func()) as u32
    }
    /// The function that called it.
    pub fn caller() -> u32 {
        host!(raw::caller()) as u32
    }
    /// Integer argument `i` (a0 is 0; `this` for member functions).
    pub fn arg(i: u32) -> u64 {
        host!(raw::arg(i as i32)) as u64
    }
    pub fn set_arg(i: u32, v: u64) {
        host!(raw::set_arg(i as i32, v as i64))
    }
    /// Float argument `i` (f12 is 0).
    pub fn farg(i: u32) -> f32 {
        host!(raw::farg(i as i32))
    }
    pub fn set_farg(i: u32, v: f32) {
        host!(raw::set_farg(i as i32, v))
    }
    /// Integer result (in an `after` hook).
    pub fn ret() -> u64 {
        host!(raw::ret()) as u64
    }
    /// Sets the integer result. In a `before` hook this answers the call
    /// and the original function does not run.
    pub fn set_ret(v: u64) {
        host!(raw::set_ret(v as i64))
    }
    pub fn fret() -> f32 {
        host!(raw::fret())
    }
    pub fn set_fret(v: f32) {
        host!(raw::set_fret(v))
    }
}

/// Your mod's settings (`[config]` in mod.toml, changed by players in
/// `mods/mods.ini`).
pub mod config {
    use super::raw;
    pub fn int(key: &str, default: i64) -> i64 {
        host!(raw::config_int(key.as_ptr(), key.len(), default))
    }
    pub fn float(key: &str, default: f32) -> f32 {
        host!(raw::config_float(key.as_ptr(), key.len(), default))
    }
    pub fn bool(key: &str, default: bool) -> bool {
        host!(raw::config_bool(key.as_ptr(), key.len(), default as i32)) != 0
    }
}

/// Asks for `export` to run before (`after` false) or after the game
/// function at `addr`. Only from `init`.
pub fn hook(addr: u32, after: bool, export: &str) -> bool {
    host!(raw::hook(addr, after as i32, export.as_ptr(), export.len())) != 0
}

/// Known game addresses and layouts (SLES_529.50 v1.00).
pub mod game {
    /// `classTASK::manager`: runs once per game tick.
    pub const TASK_MANAGER: u32 = 0x0012_e230;
    /// `classWORK_MAN` holding the player list (`mpPl_top` at +0).
    pub const WORK_MAN: u32 = 0x004e_69e0;
    /// `classPLAYER` / `classCHARACTER` fields.
    pub const PL_ACTIVE: u32 = 0x0;
    pub const PL_NO: u32 = 0xc;
    pub const PL_POS: u32 = 0x90;
    pub const CH_LIFE_MAX: u32 = 0x380;
    pub const CH_LIFE: u32 = 0x382;
    pub const CH_VITAL_MAX: u32 = 0x384;
    pub const CH_VITAL: u32 = 0x388;

    /// Player `no` (0 = the one you control), as
    /// `classWORK_MAN::get_pl_work_adr` finds it; 0 when not in play.
    pub fn player(no: u8) -> u32 {
        use super::mem;
        let mut link = mem::u32(WORK_MAN);
        let mut guard = 0;
        while link != 0 && guard < 64 {
            let pl = mem::u32(link + 4);
            if pl != 0 && mem::u8(pl + PL_ACTIVE) != 0 && mem::u8(pl + PL_NO) == no {
                return pl;
            }
            link = mem::u32(link);
            guard += 1;
        }
        0
    }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}
