//! Groundwork for whole-frame replay comparison.
//!
//! `ee-capture frames` hooks the top of `classSYSTEM::main_loop`'s frame
//! loop (before the task status checks and the vsync wait) and saves a
//! state at each of N consecutive passes. Because the hook pauses the main
//! thread at the same point every time, state k+1 is exactly one loop
//! iteration after state k for the main thread. What else ran in between
//! (vsync and other interrupt handlers, the task threads `manager` wakes,
//! the IOP, DMA) is the outside input a replay has to supply or mask.
//!
//! Replay comparison, once the frame path is ported, is: load frame k into
//! the sim's memory, run one tick, compare with frame k+1. [`diff`] is the
//! comparison and [`summarize`] the report; `ee-capture frame-diff` runs
//! them on two captured frames today, which shows the baseline (what one
//! real frame changes) that a replay must reproduce.

use crate::hook;
use ee_oracle::Memory;

/// `classSYSTEM::main_loop`.
pub const MAIN_LOOP: (u32, u32) = (0x1e9eb0, 1316);
/// Top of its frame loop: `lui a0, 0x4c; addiu a0, a0, -0x28e0`
/// (`&DAT_004bd720` for `classTASK::status(1)`). Both instructions move
/// cleanly; `check_site` confirms nothing branches between them.
pub const FRAME_SITE: u32 = 0x1e9ee8;

/// Check the frame site against the ELF and return its instructions.
pub fn frame_site(mem: &Memory) -> Result<[u32; 2], String> {
    hook::check_site(mem, MAIN_LOOP.0, MAIN_LOOP.1, FRAME_SITE)
}

/// Changed byte ranges between two RAM images, merging changes less than
/// `gap` bytes apart.
pub fn diff(a: &[u8], b: &[u8], gap: usize) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    let n = a.len().min(b.len());
    let mut i = 0;
    while i < n {
        // Compare 8 bytes at a time where possible.
        if i + 8 <= n && a[i..i + 8] == b[i..i + 8] {
            i += 8;
            continue;
        }
        if a[i] != b[i] {
            let at = i as u32;
            match out.last_mut() {
                Some((s, l)) if (at - (*s + *l)) as usize <= gap => *l = at + 1 - *s,
                _ => out.push((at, 1)),
            }
        }
        i += 1;
    }
    out
}

/// One line per 64 KB region that changed: bytes changed and ranges.
pub fn summarize(ranges: &[(u32, u32)]) -> Vec<String> {
    let mut by: std::collections::BTreeMap<u32, (u32, u32)> = Default::default();
    for &(s, l) in ranges {
        let e = by.entry(s & !0xFFFF).or_default();
        e.0 += l;
        e.1 += 1;
    }
    let total: u32 = ranges.iter().map(|r| r.1).sum();
    let mut v = vec![format!(
        "{} bytes changed in {} ranges across {} 64 KB regions",
        total,
        ranges.len(),
        by.len()
    )];
    for (r, (bytes, n)) in by {
        v.push(format!("  {r:#09x}  {bytes:>8} bytes in {n:>5} ranges"));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_merges_close_changes() {
        let a = vec![0u8; 256];
        let mut b = a.clone();
        b[10] = 1;
        b[12] = 1;
        b[100] = 1;
        assert_eq!(diff(&a, &b, 4), vec![(10, 3), (100, 1)]);
        assert_eq!(diff(&a, &a, 4), vec![]);
        assert_eq!(
            summarize(&diff(&a, &b, 4))[0],
            "4 bytes changed in 2 ranges across 1 64 KB regions"
        );
    }
}
