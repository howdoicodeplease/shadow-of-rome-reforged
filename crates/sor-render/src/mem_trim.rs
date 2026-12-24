//! Main memory of areas left behind.
//!
//! What was made from the mods' files (pack pictures with their maps,
//! parallax variants, ray tracing's texture copies, detailed meshes) used to
//! stay until the game closed: several GB after a few areas. Now, a while
//! after another area came on screen, what it has not used goes, on a thread
//! of its own. An area seen again reads its files again, as on the first
//! visit (what may come next is read ahead, `TextureReplacer::
//! prefetch_ahead`), so nothing of the area on screen is ever let go.
//!
//! `SOR_MEM_TRIM=0`: everything stays, as before. `SOR_MEM_LOG=1`: says what
//! holds how much, about every ten seconds and before and after letting go.

use std::time::{Duration, Instant};

use crate::Renderer;

/// Into an area before the last one's things go: by then all it shows at
/// first has been drawn (or was asked for).
const SETTLE: Duration = Duration::from_secs(10);
const LOG_EVERY: u64 = 600;

fn settle() -> Option<Duration> {
    static V: std::sync::OnceLock<Option<Duration>> = std::sync::OnceLock::new();
    *V.get_or_init(|| match std::env::var("SOR_MEM_TRIM").as_deref().map(str::trim) {
        Ok("0") => None,
        // Seconds, for tests.
        Ok(s) => Some(s.parse().map_or(SETTLE, Duration::from_secs)),
        Err(_) => Some(SETTLE),
    })
}

fn log() -> bool {
    static V: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *V.get_or_init(|| std::env::var("SOR_MEM_LOG").is_ok_and(|v| v.trim() == "1"))
}

/// Which area is on screen and since when.
#[derive(Default)]
pub(crate) struct MemTrim {
    area: u64,
    since: Option<Instant>,
}

impl MemTrim {
    /// At `area` (its count of changes) now. The first is true once when it
    /// is a new one, the second once when it has settled.
    fn step(&mut self, area: u64, now: Instant, settle: Duration, busy: bool) -> (bool, bool) {
        if area != self.area {
            self.area = area;
            self.since = Some(now);
            return (true, false);
        }
        let due = !busy && self.since.is_some_and(|t| now.duration_since(t) >= settle);
        if due {
            self.since = None;
        }
        (false, due)
    }
}

impl Renderer {
    /// Once a frame, at its end.
    pub(crate) fn mem_trim(&mut self) {
        if log() && self.frame.is_multiple_of(LOG_EVERY) {
            self.mem_log("now");
        }
        let Some(settle) = settle() else { return };
        let area = self.level_seen.changes();
        let busy = self.scene.tex_prep.busy() > 0 || self.scene.hd_loader_busy();
        let (new, settled) = self.mem.step(area, Instant::now(), settle, busy);
        if new {
            if let Some(r) = self.texture_replacer.as_mut() {
                r.new_area();
            }
            self.scene.mem_area = area;
            if let Some(rt) = self.scene.rt.as_mut() {
                rt.set_visit(area);
            }
        }
        if !settled {
            return;
        }
        if log() {
            self.mem_log("before letting go");
        }
        if let Some(r) = self.texture_replacer.as_mut() {
            r.trim();
        }
        self.scene.mem_trim();
        if log() {
            self.mem_log("after letting go");
        }
    }

    fn mem_log(&mut self, when: &str) {
        let mb = |n: usize| n >> 20;
        let [now, old, ahead] = self.texture_replacer.as_mut().map_or([0; 3], |r| r.held());
        let (parallax, meshes) = self.scene.mem_held();
        let [tex, maps] = self.scene.rt.as_ref().map_or([0; 2], |r| r.texture_memory());
        eprintln!(
            "main memory, area {}, {when}: texture packs {} MB, of other areas {} MB, read ahead {} MB; parallax {} MB; ray tracing textures {} MB, maps {} MB; detailed models {} MB",
            self.level_seen.changes(),
            mb(now),
            mb(old),
            mb(ahead),
            mb(parallax),
            mb(tex),
            mb(maps),
            mb(meshes)
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_perspective_draws_from_vu1_are_the_scene() {
        assert!(crate::scene_draw(1, false));
        // The HUD, menus: kept, also when they come by VU1's way.
        assert!(!crate::scene_draw(1, true) && !crate::scene_draw(2, false) && !crate::scene_draw(3, true));
    }

    #[test]
    fn lets_go_once_an_area_has_settled() {
        let (mut m, t, s) = (MemTrim::default(), Instant::now(), Duration::from_secs(10));
        let at = |n| t + Duration::from_secs(n);
        assert_eq!(m.step(0, at(0), s, false), (false, false), "no area yet");
        assert_eq!(m.step(1, at(1), s, false), (true, false));
        assert_eq!(m.step(1, at(9), s, false), (false, false));
        assert_eq!(m.step(1, at(12), s, true), (false, false), "still loading");
        assert_eq!(m.step(1, at(13), s, false), (false, true));
        assert_eq!(m.step(1, at(60), s, false), (false, false), "once");
        // Passing through: only the area it stays in counts.
        assert_eq!(m.step(2, at(61), s, false), (true, false));
        assert_eq!(m.step(3, at(65), s, false), (true, false));
        assert_eq!(m.step(3, at(72), s, false), (false, false));
        assert_eq!(m.step(3, at(75), s, false), (false, true));
    }
}
