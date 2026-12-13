//! `enhance_test TOOLS_DIR GAME_DIR [fast]`: runs the movie step on GAME_DIR (dev check).
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let tools = sor_enhance::Tools::setup(a[0].as_ref(), &mut |m| eprintln!("{m}")).unwrap();
    let model = if a.get(2).map(String::as_str) == Some("fast") { sor_enhance::Model::Fast } else { sor_enhance::Model::Quality };
    let opt = sor_enhance::MovieOptions { model, ..Default::default() };
    let t = std::time::Instant::now();
    sor_enhance::movies(a[1].as_ref(), &tools, &opt, &mut |m| eprintln!("{m}"), &mut |w, d, n| eprintln!("{w} {d}/{n} {:?}", t.elapsed())).unwrap();
}
