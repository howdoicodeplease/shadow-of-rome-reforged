//! `c_briefing_memo`: the mission briefing memo screen task.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classBRIEFING_MEMO::exit()` at 0x350b30.
///
/// The memo task needs no teardown: always reports -1 ("finished").
pub fn briefing_memo_exit(_g: &mut dyn Guest, _this: u32) -> i32 {
    -1
}

pub fn briefing_memo_exit_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = briefing_memo_exit(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}
