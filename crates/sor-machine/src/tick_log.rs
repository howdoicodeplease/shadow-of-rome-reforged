//! `SOR_TICK_LOG=FILE`: one row per game tick, to see what a slow one was
//! busy with: its host time, the fight (fighters standing, their life in all:
//! it falls with every hit), disc sectors read, what the native renderer was
//! sent, and the time of its named parts ([`crate::slow_parts`]). Used by
//! `sor-boot` and the game's perf test. Host-only: reads game memory, writes
//! none.

use std::io::Write as _;
use std::sync::Mutex;

struct Log {
    out: std::io::BufWriter<std::fs::File>,
    sectors: u64,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

/// Whether the log is on.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SOR_TICK_LOG").is_some())
}

/// The tick `tick` just ran: started at `at` (ms, any clock) and took `ms`.
pub fn note(m: &mut crate::Machine, native: Option<&sor_native::NativeFrame>, tick: u64, at: f64, ms: f64) {
    if !on() {
        return;
    }
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if log.is_none() {
        let Some(path) = std::env::var_os("SOR_TICK_LOG") else { return };
        let Ok(f) = std::fs::File::create(path) else { return };
        let mut out = std::io::BufWriter::new(f);
        let _ = writeln!(out, "tick,at,ms,alive,life,sectors,items,model_parts,meshes,verts,level_meshes,textures,tex_kb,parts");
        *log = Some(Log { out, sectors: 0 });
    }
    let Some(l) = log.as_mut() else { return };
    let alive = crate::enemies::alive_in(m);
    let life: i64 = [crate::enemies::NPC_LIST, crate::enemies::EM_LIST]
        .into_iter()
        .flat_map(|h| crate::enemies::works_in(m, h))
        .map(|w| i64::from(w.4.max(0)))
        .sum();
    let read = m.plat.cdvd.sectors_read;
    let sectors = read.saturating_sub(l.sectors);
    l.sectors = read;
    let (mut parts, mut verts, mut kb) = (0, 0, 0);
    let mut sent = [0usize; 4];
    if let Some(n) = native {
        for e in &n.entries {
            if let sor_native::Item::Models(s) = &e.item {
                parts += s.draws.len();
            }
        }
        verts = n.uploads.iter().map(|u| u.1.vertices.len()).sum::<usize>();
        kb = n.textures.iter().map(|t| t.texels.len() * 4).sum::<usize>() / 1024;
        sent = [n.entries.len(), n.uploads.len(), n.stage_uploads.len(), n.textures.len()];
    }
    let [items, meshes, level, tex] = sent;
    let _ = write!(l.out, "{tick},{at:.3},{ms:.3},{alive},{life},{sectors},{items},{parts},{meshes},{verts},{level},{tex},{kb},");
    for (i, (name, t, n)) in crate::slow_parts::take_tick().into_iter().enumerate() {
        let _ = write!(l.out, "{}{name}={t:.3}x{n}", if i == 0 { "" } else { ";" });
    }
    let _ = writeln!(l.out);
}

/// Writes out what is buffered (end of a perf test).
pub fn flush() {
    if let Some(l) = LOG.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let _ = l.out.flush();
    }
}
