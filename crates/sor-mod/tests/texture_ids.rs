//! `texture_ids` in mod.toml: missing or 1 loads; another scheme is skipped
//! with a clear error (see `sor_gs::tex::TEXTURE_ID_VERSION`).

use sor_mod::Mods;

fn make_mod(root: &std::path::Path, id: &str, extra: &str) {
    let d = root.join(id);
    std::fs::create_dir_all(d.join("textures")).unwrap();
    std::fs::write(
        d.join("mod.toml"),
        format!("[mod]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"1\"\napi = 1\n{extra}"),
    )
    .unwrap();
}

#[test]
fn texture_id_scheme_is_checked() {
    let root = std::env::temp_dir().join(format!("sor-mod-texids-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    make_mod(&root, "no-field", "");
    make_mod(&root, "scheme-one", "texture_ids = 1\n");
    make_mod(&root, "scheme-two", "texture_ids = 2\n");
    std::fs::write(root.join("load-order.txt"), "no-field\nscheme-one\nscheme-two\n").unwrap();
    let mods = Mods::load(&root);
    let ids: Vec<&str> = mods.mods.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["no-field", "scheme-one"]);
    assert_eq!(mods.errors.len(), 1, "{:?}", mods.errors);
    let e = format!("{:?}", mods.errors[0]);
    assert!(e.contains("texture ids v2"), "{e}");
    let _ = std::fs::remove_dir_all(&root);
}
