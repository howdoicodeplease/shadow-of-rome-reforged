//! Debug switch `SOR_VK_BUFTRACK=1`: remembers the name of every buffer
//! made through this crate and which ones were destroyed, and reports a
//! copy that names a destroyed buffer (with both places, when the build has
//! symbols). Off: one cached env check per call.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use ash::vk;
use ash::vk::Handle;

#[derive(Default)]
struct Map {
    live: HashMap<u64, String>,
    dead: HashMap<u64, (String, String)>,
    unknown_said: u32,
    dead_said: u32,
}

static DU: OnceLock<ash::ext::debug_utils::Device> = OnceLock::new();

/// With the switch on: object names for the validation layer's messages.
pub fn init(instance: &ash::Instance, device: &ash::Device) {
    if on() {
        let _ = DU.set(ash::ext::debug_utils::Device::new(instance, device));
    }
}

/// The game-side callers of the current function (crate frames only),
/// shortest first: "sor_render::x < sor_render::y".
fn callers() -> String {
    let s = std::backtrace::Backtrace::force_capture().to_string();
    let mut out: Vec<String> = Vec::new();
    for l in s.lines() {
        let l = l.trim();
        let Some(name) = l.split_once(": ").map(|(_, n)| n) else { continue };
        if (name.starts_with("sor_") || name.starts_with("reforged") || name.starts_with("scene_test")) && !name.contains("track::") {
            // Without a trailing "::h<hash>" if the build prints one.
            let short = match name.rsplit_once("::h") {
                Some((a, h)) if h.len() == 16 && h.chars().all(|c| c.is_ascii_hexdigit()) => a.to_string(),
                _ => name.to_string(),
            };
            if out.last() != Some(&short) {
                out.push(short);
            }
            if out.len() >= 5 {
                break;
            }
        }
    }
    out.join(" < ")
}

/// Names `h` for the validation layer (`what` + where it was made).
pub fn name<H: Handle>(h: H, what: &str) {
    if !on() {
        return;
    }
    let Some(du) = DU.get() else { return };
    let text = format!("{what} @ {}", callers());
    let Ok(c) = std::ffi::CString::new(text.replace('\0', "")) else { return };
    let info = vk::DebugUtilsObjectNameInfoEXT::default().object_handle(h).object_name(&c);
    // SAFETY: `h` is a live object of this device; `info` outlives the call.
    let _ = unsafe { du.set_debug_utils_object_name(&info) };
}

pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_VK_BUFTRACK").as_deref() == Ok("1"))
}

fn map() -> std::sync::MutexGuard<'static, Map> {
    static MAP: OnceLock<Mutex<Map>> = OnceLock::new();
    MAP.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

fn trace() -> String {
    let s = std::backtrace::Backtrace::force_capture().to_string();
    s.lines().take(40).collect::<Vec<_>>().join("\n")
}

pub fn created(raw: vk::Buffer, name: &str) {
    if !on() {
        return;
    }
    let k = raw.as_raw();
    let mut m = map();
    m.dead.remove(&k);
    m.live.insert(k, name.to_string());
    drop(m);
    self::name(raw, name);
}

pub fn destroyed(raw: vk::Buffer) {
    if !on() {
        return;
    }
    let k = raw.as_raw();
    let bt = trace();
    let mut m = map();
    let name = m.live.remove(&k).unwrap_or_else(|| "?".into());
    if m.dead.len() > 20000 {
        m.dead.clear();
    }
    m.dead.insert(k, (name, bt));
}

/// `site` is about to record a command reading or writing `raw`.
pub fn check(raw: vk::Buffer, site: &str) {
    if !on() {
        return;
    }
    let k = raw.as_raw();
    let mut m = map();
    if let Some((name, bt)) = m.dead.get(&k).cloned() {
        if m.dead_said < 20 {
            m.dead_said += 1;
            drop(m);
            eprintln!("buftrack: {site} uses DESTROYED buffer {k:#x} \"{name}\"\n  destroyed at:\n{bt}\n  used at:\n{}", trace());
        }
    } else if !m.live.contains_key(&k) && m.unknown_said < 20 {
        m.unknown_said += 1;
        eprintln!("buftrack: {site} uses a buffer not made here {k:#x}");
    }
}
