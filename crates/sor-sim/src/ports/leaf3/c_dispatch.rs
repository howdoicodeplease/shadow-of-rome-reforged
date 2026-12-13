//! `c_dispatch`: state-machine dispatchers. Each one indexes a table of
//! handler pointers (by a state byte of the object, or by an explicit index)
//! and tail-calls the selected handler with its own arguments.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Argument registers for a `jr` tail call: `a0` = `obj`, and a1..t3 as
/// this function received them (the original never touches them).
fn tail_args(obj: u32, pass: &[u64]) -> [u64; 8] {
    let mut r = [0u64; 8];
    r[0] = obj as i32 as i64 as u64;
    for (d, s) in r[1..].iter_mut().zip(pass) {
        *d = *s;
    }
    r
}

/// Float argument registers f12..f19, passed through unchanged.
fn tail_floats(fpass: &[Ps2F32]) -> [Ps2F32; 8] {
    let mut r = [Ps2F32::ZERO; 8];
    for (d, s) in r.iter_mut().zip(fpass) {
        *d = *s;
    }
    r
}

/// `func_2e9730` at 0x2e9730.
///
/// Tail-calls entry `index` of the handler table at 0x4b1430 with
/// `(obj, arg, index)`.
pub fn func_2e9730(g: &mut dyn Guest, obj: u32, arg: u32, index: i32) {
    let slot = 0x4b1430u32.wrapping_add((index as u32) << 2);
    let handler = g.read_u32(slot);
    g.call(
        handler,
        &[
            obj as i32 as i64 as u64,
            arg as i32 as i64 as u64,
            index as i64 as u64,
        ],
        &[],
    );
}

pub fn func_2e9730_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    func_2e9730(g, i[0] as u32, i[1] as u32, i[2] as i32);
    (0, Ps2F32::ZERO)
}

/// `func_30c590` at 0x30c590.
///
/// Tail-calls entry `index` of the handler table at 0x4b1480 with
/// `(obj, arg, index)`.
pub fn func_30c590(g: &mut dyn Guest, obj: u32, arg: u32, index: i32) {
    let slot = 0x4b1480u32.wrapping_add((index as u32) << 2);
    let handler = g.read_u32(slot);
    g.call(
        handler,
        &[
            obj as i32 as i64 as u64,
            arg as i32 as i64 as u64,
            index as i64 as u64,
        ],
        &[],
    );
}

pub fn func_30c590_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    func_30c590(g, i[0] as u32, i[1] as u32, i[2] as i32);
    (0, Ps2F32::ZERO)
}

/// `func_30ccd0` at 0x30ccd0.
///
/// Tail-calls entry `index` of the handler table at 0x4b1de0 with
/// `(obj, arg, index)`.
pub fn func_30ccd0(g: &mut dyn Guest, obj: u32, arg: u32, index: i32) {
    let slot = 0x4b1de0u32.wrapping_add((index as u32) << 2);
    let handler = g.read_u32(slot);
    g.call(
        handler,
        &[
            obj as i32 as i64 as u64,
            arg as i32 as i64 as u64,
            index as i64 as u64,
        ],
        &[],
    );
}

pub fn func_30ccd0_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    func_30ccd0(g, i[0] as u32, i[1] as u32, i[2] as i32);
    (0, Ps2F32::ZERO)
}

/// `func_30d050` at 0x30d050.
///
/// Tail-calls entry `index` of the handler table at 0x4b1490 with
/// `(obj, arg, index)`.
pub fn func_30d050(g: &mut dyn Guest, obj: u32, arg: u32, index: i32) {
    let slot = 0x4b1490u32.wrapping_add((index as u32) << 2);
    let handler = g.read_u32(slot);
    g.call(
        handler,
        &[
            obj as i32 as i64 as u64,
            arg as i32 as i64 as u64,
            index as i64 as u64,
        ],
        &[],
    );
}

pub fn func_30d050_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    func_30d050(g, i[0] as u32, i[1] as u32, i[2] as i32);
    (0, Ps2F32::ZERO)
}

/// `func_314d20` at 0x314d20.
///
/// Tail-calls entry `index` of the handler table at 0x4b1e1c with
/// `(obj, arg, index)`.
pub fn func_314d20(g: &mut dyn Guest, obj: u32, arg: u32, index: i32) {
    let slot = 0x4b1e1cu32.wrapping_add((index as u32) << 2);
    let handler = g.read_u32(slot);
    g.call(
        handler,
        &[
            obj as i32 as i64 as u64,
            arg as i32 as i64 as u64,
            index as i64 as u64,
        ],
        &[],
    );
}

pub fn func_314d20_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    func_314d20(g, i[0] as u32, i[1] as u32, i[2] as i32);
    (0, Ps2F32::ZERO)
}

/// `func_314d40` at 0x314d40.
///
/// Tail-calls entry `index` of the handler table at 0x4b1e18 with
/// `(obj, arg, index)`.
pub fn func_314d40(g: &mut dyn Guest, obj: u32, arg: u32, index: i32) {
    let slot = 0x4b1e18u32.wrapping_add((index as u32) << 2);
    let handler = g.read_u32(slot);
    g.call(
        handler,
        &[
            obj as i32 as i64 as u64,
            arg as i32 as i64 as u64,
            index as i64 as u64,
        ],
        &[],
    );
}

pub fn func_314d40_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    func_314d40(g, i[0] as u32, i[1] as u32, i[2] as i32);
    (0, Ps2F32::ZERO)
}

/// `func_29f830` at 0x29f830.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b0e00.
pub fn func_29f830(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b0e00u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_29f830_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_29f830(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_2a69f0` at 0x2a69f0.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b0e30.
pub fn func_2a69f0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b0e30u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_2a69f0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_2a69f0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_2efa60` at 0x2efa60.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x4b1450.
pub fn func_2efa60(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x4b1450u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_2efa60_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_2efa60(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_2efaa0` at 0x2efaa0.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b1448.
pub fn func_2efaa0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b1448u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_2efaa0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_2efaa0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_2efbc0` at 0x2efbc0.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b1458.
pub fn func_2efbc0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b1458u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_2efbc0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_2efbc0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_2f3b20` at 0x2f3b20.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b1460.
pub fn func_2f3b20(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b1460u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_2f3b20_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_2f3b20(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_3020a0` at 0x3020a0.
///
/// Tail-calls entry `index` of the handler table at 0x4697c0 with
/// `(obj, arg, index)`.
pub fn func_3020a0(g: &mut dyn Guest, obj: u32, arg: u32, index: i32) {
    let slot = 0x4697c0u32.wrapping_add((index as u32) << 2);
    let handler = g.read_u32(slot);
    g.call(
        handler,
        &[
            obj as i32 as i64 as u64,
            arg as i32 as i64 as u64,
            index as i64 as u64,
        ],
        &[],
    );
}

pub fn func_3020a0_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    func_3020a0(g, i[0] as u32, i[1] as u32, i[2] as i32);
    (0, Ps2F32::ZERO)
}

/// `func_303ce0` at 0x303ce0.
///
/// Tail-calls entry `index` of the handler table at 0x469730 with
/// `(obj, arg, index)`.
pub fn func_303ce0(g: &mut dyn Guest, obj: u32, arg: u32, index: i32) {
    let slot = 0x469730u32.wrapping_add((index as u32) << 2);
    let handler = g.read_u32(slot);
    g.call(
        handler,
        &[
            obj as i32 as i64 as u64,
            arg as i32 as i64 as u64,
            index as i64 as u64,
        ],
        &[],
    );
}

pub fn func_303ce0_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    func_303ce0(g, i[0] as u32, i[1] as u32, i[2] as i32);
    (0, Ps2F32::ZERO)
}

/// `func_3045d0` at 0x3045d0.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b1468.
pub fn func_3045d0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b1468u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_3045d0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_3045d0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_30c9f0` at 0x30c9f0.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b1488.
pub fn func_30c9f0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b1488u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_30c9f0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_30c9f0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_323960` at 0x323960.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b14b8.
pub fn func_323960(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b14b8u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_323960_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_323960(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_324240` at 0x324240.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b14c0.
pub fn func_324240(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b14c0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_324240_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_324240(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_328480` at 0x328480.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b14c8.
pub fn func_328480(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b14c8u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_328480_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_328480(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_328e80` at 0x328e80.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b14d8.
pub fn func_328e80(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b14d8u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_328e80_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_328e80(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_329140` at 0x329140.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b14e0.
pub fn func_329140(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b14e0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_329140_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_329140(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_329b70` at 0x329b70.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b14e8.
pub fn func_329b70(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b14e8u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_329b70_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_329b70(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_333230` at 0x333230.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b1580.
pub fn func_333230(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b1580u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_333230_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_333230(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_333490` at 0x333490.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b1588.
pub fn func_333490(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b1588u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_333490_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_333490(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_334a20` at 0x334a20.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b1590.
pub fn func_334a20(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b1590u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_334a20_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_334a20(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_34f860` at 0x34f860.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b15b8.
pub fn func_34f860(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b15b8u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_34f860_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_34f860(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_353840` at 0x353840.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x4b15c8.
pub fn func_353840(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x4b15c8u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_353840_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_353840(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_29f7f0` at 0x29f7f0.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x45b160.
pub fn func_29f7f0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x45b160u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_29f7f0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_29f7f0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_2a6990` at 0x2a6990.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x45c8a8.
pub fn func_2a6990(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x45c8a8u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_2a6990_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_2a6990(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_2efb80` at 0x2efb80.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x4660c0.
pub fn func_2efb80(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x4660c0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_2efb80_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_2efb80(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_2f3ae0` at 0x2f3ae0.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x466490.
pub fn func_2f3ae0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x466490u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_2f3ae0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_2f3ae0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_304590` at 0x304590.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x4698d0.
pub fn func_304590(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x4698d0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_304590_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_304590(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_30c990` at 0x30c990.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x469b90.
pub fn func_30c990(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x469b90u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_30c990_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_30c990(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_323900` at 0x323900.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x46b8d0.
pub fn func_323900(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x46b8d0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_323900_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_323900(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_3241e0` at 0x3241e0.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x46b8e0.
pub fn func_3241e0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x46b8e0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_3241e0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_3241e0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_328440` at 0x328440.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x46c490.
pub fn func_328440(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x46c490u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_328440_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_328440(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_328e40` at 0x328e40.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x46c8b0.
pub fn func_328e40(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x46c8b0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_328e40_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_328e40(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_329100` at 0x329100.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x46cd20.
pub fn func_329100(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x46cd20u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_329100_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_329100(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_329b30` at 0x329b30.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x46ea40.
pub fn func_329b30(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x46ea40u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_329b30_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_329b30(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_3331f0` at 0x3331f0.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x46edf0.
pub fn func_3331f0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x46edf0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_3331f0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_3331f0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_333450` at 0x333450.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x46efc0.
pub fn func_333450(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x46efc0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_333450_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_333450(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_3347e0` at 0x3347e0.
///
/// Tail-calls the handler that the state byte at `+0x14` selects from
/// the table at 0x46efd0.
pub fn func_3347e0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x14)) as u32;
    let handler = g.read_u32(0x46efd0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_3347e0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_3347e0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_34f820` at 0x34f820.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x470100.
pub fn func_34f820(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x470100u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_34f820_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_34f820(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_3537e0` at 0x3537e0.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x472400.
pub fn func_3537e0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x472400u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_3537e0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_3537e0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_333420` at 0x333420.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x46efc0. First resets the state bytes (+0x15 = 1, +0x16 = 0, +0x17 = 0).
pub fn func_333420(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    g.write_u8(obj.wrapping_add(0x15), 1);
    g.write_u8(obj.wrapping_add(0x16), 0);
    g.write_u8(obj.wrapping_add(0x17), 0);
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x46efc0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_333420_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_333420(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_2a69b0` at 0x2a69b0.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x45c8a8. First resets the state bytes (+0x14 = 1, +0x15 = 0, +0x16 = 0, +0x17 = 0).
pub fn func_2a69b0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    g.write_u8(obj.wrapping_add(0x14), 1);
    g.write_u8(obj.wrapping_add(0x15), 0);
    g.write_u8(obj.wrapping_add(0x16), 0);
    g.write_u8(obj.wrapping_add(0x17), 0);
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x45c8a8u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_2a69b0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_2a69b0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_30c9b0` at 0x30c9b0.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x469b90. First resets the state bytes (+0x14 = 1, +0x15 = 0, +0x16 = 0, +0x17 = 0).
pub fn func_30c9b0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    g.write_u8(obj.wrapping_add(0x14), 1);
    g.write_u8(obj.wrapping_add(0x15), 0);
    g.write_u8(obj.wrapping_add(0x16), 0);
    g.write_u8(obj.wrapping_add(0x17), 0);
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x469b90u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_30c9b0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_30c9b0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_323920` at 0x323920.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x46b8d0. First resets the state bytes (+0x14 = 1, +0x15 = 0, +0x16 = 0, +0x17 = 0).
pub fn func_323920(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    g.write_u8(obj.wrapping_add(0x14), 1);
    g.write_u8(obj.wrapping_add(0x15), 0);
    g.write_u8(obj.wrapping_add(0x16), 0);
    g.write_u8(obj.wrapping_add(0x17), 0);
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x46b8d0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_323920_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_323920(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_324200` at 0x324200.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x46b8e0. First resets the state bytes (+0x14 = 1, +0x15 = 0, +0x16 = 0, +0x17 = 0).
pub fn func_324200(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    g.write_u8(obj.wrapping_add(0x14), 1);
    g.write_u8(obj.wrapping_add(0x15), 0);
    g.write_u8(obj.wrapping_add(0x16), 0);
    g.write_u8(obj.wrapping_add(0x17), 0);
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x46b8e0u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_324200_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_324200(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_34f7e0` at 0x34f7e0.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x470100. First resets the state bytes (+0x18 = 0, +0x15 = 1, +0x16 = 0, +0x17 = 0).
pub fn func_34f7e0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    g.write_u8(obj.wrapping_add(0x18), 0);
    g.write_u8(obj.wrapping_add(0x15), 1);
    g.write_u8(obj.wrapping_add(0x16), 0);
    g.write_u8(obj.wrapping_add(0x17), 0);
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x470100u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_34f7e0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_34f7e0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_3537a0` at 0x3537a0.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x472400. First resets the state bytes (+0x18 = 0, +0x15 = 1, +0x16 = 0, +0x17 = 0).
pub fn func_3537a0(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    g.write_u8(obj.wrapping_add(0x18), 0);
    g.write_u8(obj.wrapping_add(0x15), 1);
    g.write_u8(obj.wrapping_add(0x16), 0);
    g.write_u8(obj.wrapping_add(0x17), 0);
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x472400u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_3537a0_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_3537a0(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}

/// `func_353800` at 0x353800.
///
/// Tail-calls the handler that the state byte at `+0x15` selects from
/// the table at 0x472400. First resets the state bytes (+0x14 = 1, +0x15 = 0, +0x16 = 0, +0x17 = 0).
pub fn func_353800(g: &mut dyn Guest, obj: u32, pass: &[u64], fpass: &[Ps2F32]) {
    g.write_u8(obj.wrapping_add(0x14), 1);
    g.write_u8(obj.wrapping_add(0x15), 0);
    g.write_u8(obj.wrapping_add(0x16), 0);
    g.write_u8(obj.wrapping_add(0x17), 0);
    let state = g.read_u8(obj.wrapping_add(0x15)) as u32;
    let handler = g.read_u32(0x472400u32.wrapping_add(state << 2));
    g.call(handler, &tail_args(obj, pass), &tail_floats(fpass));
}

pub fn func_353800_run(g: &mut dyn Guest, i: &[u64], f: &[Ps2F32]) -> (u64, Ps2F32) {
    func_353800(g, i[0] as u32, &i[1..], f);
    (0, Ps2F32::ZERO)
}
