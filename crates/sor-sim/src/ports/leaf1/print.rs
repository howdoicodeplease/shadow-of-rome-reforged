//! `c_print.cpp`: `classPRINT`, the debug text printer.

use sor_ps2::Ps2F32;

use super::abi::r32;
use crate::gen::GenPort;

/// `classPRINT::mm(short, short, unsigned short, const char*, ...)`
/// (0x13c990): the retail build's stubbed-out debug print. It spills the
/// variadic registers t1-t3 to its own frame and returns 0.
pub fn mm() -> u32 {
    0
}

pub const PORTS: &[GenPort] = &[GenPort {
    addr: 0x13c990,
    name: "mm__10classPRINTFssUsPCce",
    run: |_, _, _: &[Ps2F32]| r32(mm()),
}];
