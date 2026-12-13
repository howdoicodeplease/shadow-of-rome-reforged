fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let tools = sor_enhance::Tools::setup(a[0].as_ref(), &mut |m| eprintln!("{m}")).unwrap();
    let n = sor_enhance::textures(a[1].as_ref(), a[2].as_ref(), &tools, sor_enhance::Model::Fast, &mut |m| eprintln!("{m}"), &mut |w, d, t| eprintln!("{w} {d}/{t}")).unwrap();
    eprintln!("made {n}");
}
