//! Sizes of a hand-over as a difference: delta_size SENDER.game RECEIVER.game LEVEL
use sor_net::delta;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let tx = std::fs::read(&a[1]).unwrap();
    let rx = std::fs::read(&a[2]).unwrap();
    let level: i32 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(9);
    let ram = |g: &[u8]| g[32..32 + (32 << 20)].to_vec();
    let (rtx, rrx) = (ram(&tx), ram(&rx));
    let phase = delta::find_phase(&tx, &rtx);
    let t = std::time::Instant::now();
    let h = delta::page_hashes(&rrx);
    let e = delta::encode(&tx, phase, &h, level);
    let te = t.elapsed();
    let t = std::time::Instant::now();
    let d = delta::decode(&e, &rrx).unwrap();
    assert_eq!(d, tx);
    let (refs, pages) = delta::stats(&e).unwrap();
    println!("phase {phase} level {level}: {:.2} MB (refs {refs}/{pages}) encode {te:?} decode {:?}", e.len() as f64 / 1e6, t.elapsed());
}
