//! Diagnostic: logs story-flow calls (event jumps, player changes, area
//! jumps, scene numbers, task changes, saves). Read-only.
use std::sync::{Arc, Mutex};
use crate::hooks::{Call, CallHook, HookCx};

const EV_OPS: &[(u32, &str)] = &[
    (0x2aab20, "script_end"), (0x2aab30, "script_call"), (0x2a92a0, "no_set"), (0x2a8a20, "telop_jmp"),
    (0x2a8e40, "area_jmp"), (0x2a8e00, "scene_chg"), (0x2a89a0, "story_jmp"), (0x2a8890, "area_return"),
    (0x2a8810, "cpsave_jmp"), (0x2a87b0, "player_change"), (0x2a8740, "event_jmp"), (0x2a8710, "scene_set"),
    (0x2a86a0, "movie_play"), (0x2a8980, "mapselect_jmp"), (0x2a8940, "result_jmp"), (0x2a82e0, "roll_jmp"),
    (0x2a92e0, "work_mem_set"), (0x2a8420, "status_set"),
];
const FNS: &[(u32, &str)] = &[
    (0x2f2190, "pl_change"), (0x2f1db0, "set_next_area"), (0x2f24d0, "set_scene_no"), (0x1e6c20, "area_jump_req_set"),
    (0x12e1d0, "task_chain"), (0x2f1a90, "save_savedata"), (0x2f1a50, "set_save_point"), (0x219e30, "item_add"),
    (0x219da0, "item_sub"), (0x2f1520, "gain_career"), (0x2f1630, "set_career"), (0x2ea0, "x"),
    (0x2abce0, "ev_scheduler_init"), (0x2a7ef0, "event_exit"), (0x3dd7f0, "result_task_init"), (0x143dd0, "game_task_init"),
];

pub type Log = Arc<Mutex<Vec<String>>>;
struct T { log: Log }
impl CallHook for T {
    fn name(&self) -> &str { "story trace" }
    fn addrs(&self) -> Vec<u32> { EV_OPS.iter().chain(FNS).map(|x| x.0).collect() }
    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let g = cx.guest();
        let s = if let Some((_, n)) = EV_OPS.iter().find(|x| x.0 == call.addr) {
            let ev = call.int.first().copied().unwrap_or(0) as u32;
            let p = g.read_u32(ev.wrapping_add(0x2b0));
            let b: Vec<String> = (0..12).map(|i| format!("{:02x}", g.read_u8(p + i))).collect();
            let extra = if *n == "script_call" {
                let t: Vec<String> = (0..8).map(|i| format!("{:x}", g.read_u32(0x4bf9e4 + 4 * i))).collect();
                format!(" scripts {} [{}]", g.read_u32(0x4bfa04), t.join(","))
            } else { String::new() };
            format!("EV {n} ev={ev:x} p={p:x}: {}{extra}", b.join(" "))
        } else {
            let n = FNS.iter().find(|x| x.0 == call.addr).map(|x| x.1).unwrap_or("?");
            let a: Vec<String> = call.int.iter().take(6).map(|v| format!("{:x}", *v as u32)).collect();
            format!("FN {n}({}) caller {:x}", a.join(","), call.caller)
        };
        if let Ok(mut l) = self.log.lock() { l.push(s); }
    }
}
pub fn install(m: &mut crate::Machine) -> Log {
    let log: Log = Arc::default();
    m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new())).add(Box::new(T { log: Arc::clone(&log) }));
    log
}
