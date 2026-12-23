//! Texture packs across mods: a maps-only pack loaded after a colour pack
//! adds its maps and keeps the colour, and the upscaled sets switch at run
//! time.

use std::sync::atomic::Ordering::Relaxed;

use sor_gs::regs::Tex0;
use sor_gs::tex::Texture;
use sor_mod::texpack::{encode_png, COLOUR_SET, EDGE_FIX, SET_ENHANCED, SET_ORIGINAL, SET_REMASTERED};
use sor_mod::Mods;

fn make_mod(root: &std::path::Path, id: &str) -> std::path::PathBuf {
    let d = root.join(id);
    std::fs::create_dir_all(d.join("textures")).unwrap();
    std::fs::write(
        d.join("mod.toml"),
        format!("[mod]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"1\"\napi = 1\n"),
    )
    .unwrap();
    d.join("textures")
}

fn tex(id: u64) -> Texture {
    Texture { id, width: 1, height: 1, texels: vec![0x8012_3456], tex0: Tex0(0) }
}

#[test]
fn sets_and_maps_only_packs() {
    let root = std::env::temp_dir().join(format!("sor-mod-sets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let enh = make_mod(&root, "enhanced-textures");
    let rem = make_mod(&root, "remastered-textures");
    let pbr = make_mod(&root, "pbr-materials");
    let other = make_mod(&root, "zz-user-pack");
    // 0xa: in both sets; 0xb: enhanced only; 0xc: another mod's colour too.
    // 0xd, 0xe: remastered only, 0xd with material maps (a model's texture).
    for (d, v, ids) in [(&enh, 1u32, &[0xa, 0xb, 0xc][..]), (&rem, 2, &[0xa, 0xc, 0xd, 0xe][..])] {
        for id in ids {
            encode_png(&d.join(format!("{id:016x}.png")), 2, 2, &[0x8000_0000 | v; 4]).unwrap();
        }
    }
    encode_png(&enh.join(format!("{:016x}_normal.png", 0xa)), 1, 1, &[0x8000_0011]).unwrap();
    encode_png(&other.join(format!("{:016x}.png", 0xc)), 2, 2, &[0x8000_0009; 4]).unwrap();
    // The maps-only pack (sor-matgen's): every kind for 0xa, 0xb and 0xd.
    for id in [0xa_u64, 0xb, 0xd] {
        for k in ["albedo", "ao", "height", "metal", "normal", "roughness", "sss"] {
            encode_png(&pbr.join(format!("{id:016x}_{k}.png")), 1, 1, &[0x8000_0022]).unwrap();
        }
    }
    std::fs::write(
        root.join("load-order.txt"),
        "enhanced-textures\nremastered-textures\npbr-materials\nzz-user-pack\n",
    )
    .unwrap();
    let mods = Mods::load(&root);
    assert!(mods.errors.is_empty(), "{:?}", mods.errors);
    let mut r = mods.texture_replacer().unwrap();
    let colour = |r: &mut Box<dyn sor_gs::tex::TextureReplacer>, id| {
        let x = r.replace(&tex(id));
        x.map(|x| (x.width, x.texels[0] & 0xff, x.maps.len(), x.id))
    };

    EDGE_FIX.store(false, Relaxed);
    COLOUR_SET.store(SET_REMASTERED, Relaxed);
    let a = colour(&mut r, 0xa).unwrap();
    // Remastered colour, and all 7 maps (pbr-materials' win over the set's normal).
    assert_eq!((a.0, a.1, a.2), (2, 2, 7));
    assert_eq!(colour(&mut r, 0xb).unwrap().1, 1, "missing from remastered: enhanced");
    assert_eq!(colour(&mut r, 0xc).unwrap().1, 9, "another mod's colour wins");

    COLOUR_SET.store(SET_ENHANCED, Relaxed);
    let a2 = colour(&mut r, 0xa).unwrap();
    assert_eq!((a2.1, a2.2), (1, 7));
    assert_ne!(a.3, a2.3, "each set has its own GPU cache id");
    assert_eq!(colour(&mut r, 0xd).unwrap().1, 2, "a model texture missing from enhanced: remastered");
    assert!(colour(&mut r, 0xe).is_none(), "other pictures stay the game's own");

    COLOUR_SET.store(SET_ORIGINAL, Relaxed);
    // The game's own texels, with the pack's maps (maps-only replacement).
    let a0 = colour(&mut r, 0xa).unwrap();
    assert_eq!((a0.0, a0.1, a0.2, a0.3), (1, 0x56, 7, 0xa));
    assert_eq!(colour(&mut r, 0xc).unwrap().1, 9);
    assert_eq!(colour(&mut r, 0xd).unwrap().1, 0x56, "the original look keeps the game's own");
    COLOUR_SET.store(SET_REMASTERED, Relaxed);

    // Edge repair on: the upscale's border takes the game's colour (a 2x
    // of a 1x texture is all border), with a GPU cache id of its own;
    // another mod's colour is left as it is.
    EDGE_FIX.store(true, Relaxed);
    let e = colour(&mut r, 0xa).unwrap();
    assert_eq!((e.0, e.1, e.2), (2, 0x56, 7));
    assert_ne!(e.3, a.3, "repaired edges have their own GPU cache id");
    assert_eq!(colour(&mut r, 0xc).unwrap().1, 9);
    EDGE_FIX.store(false, Relaxed);
    assert_eq!(colour(&mut r, 0xa).unwrap(), a, "switching back gives the pack's own again");
    EDGE_FIX.store(true, Relaxed);
    let _ = std::fs::remove_dir_all(&root);
}
