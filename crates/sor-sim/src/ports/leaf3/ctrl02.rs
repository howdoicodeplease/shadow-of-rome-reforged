//! `ctrl02`: controller 0x02, the training-ground scarecrows ("kakashi").

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `DAT_004e6a10`: head of the active controller list. Each node is
/// `{ next, ctrl }`; a controller's kind byte is at +2 and its work block
/// pointer at +0x3a4.
const CTRL_LIST: u32 = 0x4e_6a10;
/// Global copy of the scarecrow break count.
const KAKASHI_BREAK_NUM: u32 = 0x4b_e330;
/// Status word whose bit 4 the scarecrow sets when it dies.
const CTRL02_STATUS: u32 = 0x55_2548;

/// Finds the first controller of kind 2 and returns its work block.
fn find_kakashi_work(g: &mut dyn Guest) -> Option<u32> {
    let mut node = g.read_u32(CTRL_LIST);
    while node != 0 {
        let ctrl = g.read_u32(node.wrapping_add(4));
        if g.read_u8(ctrl.wrapping_add(2)) == 2 {
            return Some(g.read_u32(ctrl.wrapping_add(932)));
        }
        node = g.read_u32(node);
    }
    None
}

/// `ctrl02_get_kakashi_break_num()` at 0x2a4ab0.
///
/// Returns how many scarecrows were broken (+0x5d of the scarecrow
/// controller's work block), or 0 when there is none.
pub fn ctrl02_get_kakashi_break_num(g: &mut dyn Guest) -> u8 {
    match find_kakashi_work(g) {
        Some(work) => g.read_u8(work.wrapping_add(93)),
        None => 0,
    }
}

pub fn ctrl02_get_kakashi_break_num_run(
    g: &mut dyn Guest,
    _: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    (ctrl02_get_kakashi_break_num(g) as u64, Ps2F32::ZERO)
}

/// `ctrl02_kakashi_break()` at 0x2a4b00.
///
/// Counts one more broken scarecrow when the work block is live (+0x34
/// non-zero), then publishes the count to the global.
pub fn ctrl02_kakashi_break(g: &mut dyn Guest) {
    if let Some(work) = find_kakashi_work(g) {
        if g.read_u32(work.wrapping_add(52)) != 0 {
            let n = g.read_u8(work.wrapping_add(93));
            g.write_u8(work.wrapping_add(93), n.wrapping_add(1));
        }
        let n = g.read_u8(work.wrapping_add(93));
        g.write_u32(KAKASHI_BREAK_NUM, n as u32);
    }
}

pub fn ctrl02_kakashi_break_run(g: &mut dyn Guest, _: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl02_kakashi_break(g);
    (0, Ps2F32::ZERO)
}

/// `ctrl02_move_die(classCTRL*)` at 0x2a4b70: sets bit 4 of the status
/// word at 0x552548.
pub fn ctrl02_move_die(g: &mut dyn Guest, _ctrl: u32) {
    let v = g.read_u32(CTRL02_STATUS);
    g.write_u32(CTRL02_STATUS, v | 0x10);
}

pub fn ctrl02_move_die_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    ctrl02_move_die(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
