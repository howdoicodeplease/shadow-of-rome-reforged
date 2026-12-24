//! The sand blowing through the arenas: the game's own puffs of it, read
//! from its effect list. Render side only: reads go straight to RAM, never
//! through the guest bus, so the game sees nothing (RAM hashes identical on
//! or off).
//!
//! An arena has a few fixed sources (`Efc03` works drawn by `entry0b`),
//! each with some twenty puffs that drift down the wind, grow and fade over
//! eleven seconds. The game moves them all each tick, but draws a puff only
//! while its middle is in front of the camera, so the big ones vanished as
//! the camera moved past them. The list has them all.
//!
//! `classEFC_SYS` at 0x4e7490, `mpTop` +0x60; each `classEFC_WORK`:
//! `mpNext` +0xc, `mpMove_func` +0x30, `mpData` +0x38, `mEntry_type` +0x4e,
//! `mPos` +0x50. The data of an `entry0b` work: packet size +4 (u16), first
//! +8 (i16, -1: none), packets from +0x10; a packet: next +2 (i16), rgba
//! +0x18, radius +0x1c (u16, sixteenths), position +0x20.

use std::sync::atomic::{AtomicU8, Ordering};

use sor_native::smoke::{is_sand, SandPuff};

use crate::mem::{Ram, RAM_SIZE};

const EFC_SYS: u32 = 0x4e7490;
const TOP: u32 = 0x60;
/// `Efc03`, the effects placed in an area. Dust kicked up by feet comes
/// from others.
const EFC03: u32 = 0x179df0;
const PACKET_POLYGON: u8 = 0x0b;

/// 0 = unset (read `SOR_SMOKE_LOOK`), 1 = off, 2 = on.
static ON: AtomicU8 = AtomicU8::new(0);

/// Turns the reader on or off (the renderer's smoke look).
pub fn set_enabled(on: bool) {
    ON.store(if on { 2 } else { 1 }, Ordering::Relaxed);
}

/// The reader is on: [`set_enabled`], else `SOR_SMOKE_LOOK=realistic`.
pub fn enabled() -> bool {
    match ON.load(Ordering::Relaxed) {
        0 => {
            let on = std::env::var("SOR_SMOKE_LOOK").is_ok_and(|v| v.trim() == "realistic");
            ON.store(if on { 2 } else { 1 }, Ordering::Relaxed);
            on
        }
        v => v == 2,
    }
}

fn phys(addr: u32, len: usize) -> Option<usize> {
    let a = (addr & 0x1fff_ffff) as usize;
    (a >= 0x1000 && a + len <= RAM_SIZE).then_some(a)
}

fn rd<const N: usize>(ram: &Ram, addr: u32) -> [u8; N] {
    phys(addr, N).map_or([0; N], |a| ram.main[a..a + N].try_into().unwrap())
}

fn rd32(ram: &Ram, addr: u32) -> u32 {
    u32::from_le_bytes(rd(ram, addr))
}

fn rd16(ram: &Ram, addr: u32) -> u16 {
    u16::from_le_bytes(rd(ram, addr))
}

fn rdv(ram: &Ram, addr: u32) -> Option<[f32; 3]> {
    let v = [0u32, 4, 8].map(|o| f32::from_bits(rd32(ram, addr.wrapping_add(o))));
    v.iter().all(|v| v.is_finite() && v.abs() < 1e6).then_some(v)
}

/// Every puff of sand in the area, wherever the camera looks.
pub fn read(ram: &Ram) -> Vec<SandPuff> {
    let mut out = Vec::new();
    let mut p = rd32(ram, EFC_SYS + TOP);
    for _ in 0..4096 {
        if p == 0 || phys(p, 0x90).is_none() {
            break;
        }
        let [entry] = rd(ram, p + 0x4e);
        // The work carries its sources' colour: other placed effects of
        // the same kind (steam, water) are left alone.
        if entry == PACKET_POLYGON && rd32(ram, p + 0x30) == EFC03 && is_sand(rd(ram, p + 0x20)) {
            if let Some(from) = rdv(ram, p + 0x50) {
                puffs(ram, rd32(ram, p + 0x38), from, &mut out);
            }
        }
        p = rd32(ram, p + 0xc);
    }
    out
}

/// The live puffs of one source.
fn puffs(ram: &Ram, data: u32, from: [f32; 3], out: &mut Vec<SandPuff>) {
    let size = u32::from(rd16(ram, data.wrapping_add(4)));
    let mut no = rd16(ram, data.wrapping_add(8)) as i16;
    for _ in 0..256 {
        if no < 0 || size < 0x30 {
            break;
        }
        let k = data.wrapping_add(0x10 + no as u32 * size);
        let rgba: [u8; 4] = rd(ram, k.wrapping_add(0x18));
        if let Some(pos) = rdv(ram, k.wrapping_add(0x20)).filter(|_| rgba[3] != 0 && is_sand(rgba)) {
            out.push(SandPuff { id: k, pos, from, half: f32::from(rd16(ram, k.wrapping_add(0x1c))) / 16.0, rgba });
        }
        no = rd16(ram, k.wrapping_add(2)) as i16;
    }
}
