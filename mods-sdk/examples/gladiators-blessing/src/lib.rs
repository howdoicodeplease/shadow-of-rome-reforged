//! Gladiator's Blessing: a sample script mod.
//!
//! Each game tick, after the game's tasks have run, it keeps the player's
//! health from falling below a share of its maximum (100% by default, so
//! you cannot lose). Settings in mods/mods.ini under [gladiators-blessing].

#![no_std]

use sor_mod_api::{config, game, log, mem};

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

static ANNOUNCED: AtomicBool = AtomicBool::new(false);
static TICKS: AtomicU32 = AtomicU32::new(0);

/// `"<a><x><b><y>/<max>"` without an allocator.
fn fmt(buf: &mut [u8], a: &[u8], x: i32, b: &[u8], y: i32, max: i32) -> usize {
    fn num(buf: &mut [u8], at: &mut usize, v: i32) {
        let mut d = [0u8; 11];
        let mut n = 0;
        let mut u = v.unsigned_abs();
        loop {
            d[n] = b'0' + (u % 10) as u8;
            n += 1;
            u /= 10;
            if u == 0 {
                break;
            }
        }
        if v < 0 && *at < buf.len() {
            buf[*at] = b'-';
            *at += 1;
        }
        for k in (0..n).rev() {
            if *at < buf.len() {
                buf[*at] = d[k];
                *at += 1;
            }
        }
    }
    let mut at = 0;
    for &c in a {
        buf[at] = c;
        at += 1;
    }
    num(buf, &mut at, x);
    for &c in b {
        buf[at] = c;
        at += 1;
    }
    num(buf, &mut at, y);
    buf[at] = b'/';
    at += 1;
    num(buf, &mut at, max);
    at
}

/// Runs after `classTASK::manager` (see mod.toml).
#[no_mangle]
pub extern "C" fn after_tick() {
    if !config::bool("enabled", true) {
        return;
    }
    let pl = game::player(0);
    if pl == 0 {
        return;
    }
    let max = mem::i16(pl + game::CH_LIFE_MAX);
    if max <= 0 {
        return;
    }
    let pct = config::int("health_floor_percent", 100).clamp(0, 100) as i32;
    let floor = (i32::from(max) * pct / 100) as i16;
    let life = mem::i16(pl + game::CH_LIFE);
    if !ANNOUNCED.swap(true, Ordering::Relaxed) {
        log("blessed: the player's health is protected");
    }
    if life < floor {
        mem::set_i16(pl + game::CH_LIFE, floor);
    }
    // For mod authors: report health every N ticks (0 = never).
    let every = config::int("log_every_ticks", 0);
    if every > 0 {
        let t = TICKS.fetch_add(1, Ordering::Relaxed) as i64;
        if t % every == 0 {
            let mut buf = [0u8; 48];
            let n = fmt(&mut buf, b"health ", life as i32, b" -> ", mem::i16(pl + game::CH_LIFE) as i32, max as i32);
            log(core::str::from_utf8(&buf[..n]).unwrap_or("health"));
        }
    }
    if config::bool("endless_stamina", false) {
        let vmax = mem::i16(pl + game::CH_VITAL_MAX);
        if vmax > 0 {
            mem::set_i16(pl + game::CH_VITAL, vmax);
        }
    }
}
