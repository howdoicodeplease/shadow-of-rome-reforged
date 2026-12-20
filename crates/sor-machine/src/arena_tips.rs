//! The first arena's tutorial boxes, kept closed in the arena modes
//! (Endless Arena, Survive Together, the Trial...).
//!
//! The wave modes start in area 071 ("First Battle"), whose own script
//! opens the story's how-to-play boxes (`classMESSAGE::set` 0x218760 from
//! `area071_mess_check` / `area071_main` / `area071_init`: "press Square
//! to attack", "pick up weapons"...), and its message triggers on the
//! ground open one more (`classAREA::trigger_mess` 0x1e6760, the same in
//! every area: kept closed only while the area is 071). The game's "Tutorial messages"
//! option does not stop them: the script calls them itself. While the host
//! turns [`Handle`] on, those calls are answered without opening a box
//! (the answer word cleared as `set` would, as the quiet save messages
//! do). Every other message still shows. Off (the default) = untouched.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::hooks::{Call, CallHook, HookCx};
use sor_ps2::Ps2F32;

/// `classMESSAGE::set(this, no, ...)`.
pub const MESSAGE_SET: u32 = 0x0021_8760;
/// `classMESSAGE` answer word (`set` writes -1 there).
const ANSWER: u32 = 0x4f0e;
/// The area 071 script functions that open the tutorial boxes.
pub const AREA071_SCRIPT: [u32; 3] = [
    0x0033_22d0, // area071_mess_check
    0x0033_27f0, // area071_main
    0x0033_2d40, // area071_init
];

/// On: the first arena's tutorial boxes stay closed.
#[derive(Clone, Default)]
pub struct Handle(Arc<AtomicBool>);

impl Handle {
    pub fn set(&self, on: bool) {
        self.0.store(on, Ordering::Relaxed);
    }
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// `classAREA::trigger_mess`: a box opened by stepping on a message
/// trigger (any area).
pub const TRIGGER_MESS: u32 = 0x001e_6760;
/// The first arena.
pub const ARENA_AREA: u16 = 0x071;
/// `Global.Area_no`.
const AREA_NO: u32 = 0x004b_e2e8;

/// Whether a `classMESSAGE::set` call from `caller`, in area `area`, is
/// one of the first arena's tutorial boxes.
pub fn is_arena_tip(caller: u32, area: u16) -> bool {
    AREA071_SCRIPT.contains(&caller) || (caller == TRIGGER_MESS && area == ARENA_AREA)
}

struct Tips {
    on: Handle,
    /// Boxes kept closed (for logs and tests).
    skipped: Arc<std::sync::atomic::AtomicU32>,
}

impl CallHook for Tips {
    fn name(&self) -> &str {
        "arena tutorial boxes"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![MESSAGE_SET]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if std::env::var_os("SOR_ARENA_TIPS_TRACE").is_some() {
            // Test aid: which function opens each box.
            eprintln!("[arena-tips] set no={} from {:#x}", call.int.get(1).copied().unwrap_or(0) as i64, call.caller);
        }
        if !self.on.get() {
            return;
        }
        let area = cx.guest().read_u16(AREA_NO);
        if !is_arena_tip(call.caller, area) {
            return;
        }
        let this = call.int.first().copied().unwrap_or(0) as u32;
        if this != 0 {
            cx.guest().write_u16(this.wrapping_add(ANSWER), 0xffff);
        }
        self.skipped.fetch_add(1, Ordering::Relaxed);
        call.ret = Some((0, Ps2F32::ZERO));
    }
}

/// Installs the hook (off until the host turns the handle on). Returns
/// the switch and the count of boxes kept closed.
pub fn install(m: &mut crate::Machine) -> (Handle, Arc<std::sync::atomic::AtomicU32>) {
    let on = Handle::default();
    let skipped = Arc::new(std::sync::atomic::AtomicU32::new(0));
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(Tips { on: on.clone(), skipped: skipped.clone() }));
    (on, skipped)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_first_arena_script() {
        use super::{is_arena_tip, ARENA_AREA, TRIGGER_MESS};
        assert!(is_arena_tip(0x3322d0, ARENA_AREA));
        assert!(is_arena_tip(0x3327f0, ARENA_AREA));
        assert!(is_arena_tip(TRIGGER_MESS, ARENA_AREA));
        assert!(!is_arena_tip(TRIGGER_MESS, 0x070), "message triggers elsewhere still show");
        assert!(!is_arena_tip(0x13e950, ARENA_AREA), "the title's boxes still show");
        assert!(!is_arena_tip(0, ARENA_AREA));
    }
}
