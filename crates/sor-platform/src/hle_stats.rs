//! Host-only counts of the HLE calls the game made (`SOR_PERF_SLOW_MS`):
//! IOP RPCs by (server, function) with their host time, and disc sectors
//! read. Never read by the game and never in snapshots: a slow game frame
//! in a perf test names what the game asked for on it.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

static ON: AtomicU8 = AtomicU8::new(2);
static CD_SECTORS: AtomicU64 = AtomicU64::new(0);
static CD_READS: AtomicU64 = AtomicU64::new(0);
static ANY: AtomicBool = AtomicBool::new(false);
/// (rpc server id, function, calls, host ns).
static RPCS: Mutex<Vec<(u32, u32, u32, u64)>> = Mutex::new(Vec::new());

/// Whether counting is on (`SOR_PERF_SLOW_MS` set).
pub fn on() -> bool {
    match ON.load(Ordering::Relaxed) {
        0 => false,
        1 => true,
        _ => {
            let v = std::env::var_os("SOR_PERF_SLOW_MS").is_some();
            ON.store(v as u8, Ordering::Relaxed);
            v
        }
    }
}

/// One IOP RPC that took `d` on the host.
pub fn rpc(id: u32, fno: u32, d: Duration) {
    if !on() {
        return;
    }
    ANY.store(true, Ordering::Relaxed);
    let ns = d.as_nanos() as u64;
    if let Ok(mut v) = RPCS.lock() {
        match v.iter_mut().find(|e| e.0 == id && e.1 == fno) {
            Some(e) => {
                e.2 += 1;
                e.3 += ns;
            }
            None => v.push((id, fno, 1, ns)),
        }
    }
}

/// One `sceCdRead` of `sectors`.
pub fn cd_read(sectors: u32) {
    if !on() {
        return;
    }
    ANY.store(true, Ordering::Relaxed);
    CD_READS.fetch_add(1, Ordering::Relaxed);
    CD_SECTORS.fetch_add(u64::from(sectors), Ordering::Relaxed);
}

/// What was counted since the last call ("" for nothing), then starts over.
pub fn take() -> String {
    if !ANY.swap(false, Ordering::Relaxed) {
        return String::new();
    }
    let mut out = String::new();
    let (reads, sectors) = (CD_READS.swap(0, Ordering::Relaxed), CD_SECTORS.swap(0, Ordering::Relaxed));
    if reads > 0 {
        out += &format!(" cd {reads} reads {sectors} sectors;");
    }
    let mut v = RPCS.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default();
    v.sort_by(|a, b| b.3.cmp(&a.3));
    for (id, fno, n, ns) in v.iter().take(6) {
        out += &format!(" rpc {id:#x}/{fno} x{n} {:.1} ms;", *ns as f64 / 1e6);
    }
    if v.len() > 6 {
        out += &format!(" +{} more rpc kinds;", v.len() - 6);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn take_lists_and_clears() {
        super::ON.store(1, std::sync::atomic::Ordering::Relaxed);
        super::rpc(0x8000_0001, 3, std::time::Duration::from_millis(2));
        super::rpc(0x8000_0001, 3, std::time::Duration::from_millis(1));
        super::cd_read(16);
        let t = super::take();
        assert!(t.contains("cd 1 reads 16 sectors") && t.contains("rpc 0x80000001/3 x2 3.0 ms"), "{t}");
        assert_eq!(super::take(), "");
    }
}
