//! Puts the Shadow of Rome icon (assets/shadow-of-rome.ico) into the
//! Windows exes, so Explorer, the taskbar and shortcuts show it.
//!
//! No rc.exe and no extra crates: the .ico is turned into a compiled
//! resource file (.res) here and handed to the MSVC linker, which takes
//! .res files as inputs. Icon group 1 is the exe's icon; icon.rs loads the
//! same group for the game window. Other targets: nothing to do.

use std::path::PathBuf;

fn main() {
    let ico_path = "assets/shadow-of-rome.ico";
    println!("cargo:rerun-if-changed={ico_path}");
    println!("cargo:rerun-if-changed=build.rs");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os != "windows" || env != "msvc" {
        return;
    }
    // Steam: steam_api64.dll is loaded on first use (going online through
    // Steam), so the game starts on PCs without it.
    if std::env::var_os("CARGO_FEATURE_STEAM").is_some() {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:steam_api64.dll");
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
    }
    let ico = std::fs::read(ico_path).expect("read assets/shadow-of-rome.ico");
    let res = ico_to_res(&ico).expect("assets/shadow-of-rome.ico is not a valid .ico");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("shadow-of-rome-icon.res");
    std::fs::write(&out, res).expect("write icon .res");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const LANG_EN_US: u16 = 0x0409;

/// One entry of a .res file: header with ordinal type and name, then data,
/// each padded to 4 bytes.
fn res_entry(out: &mut Vec<u8>, ty: u16, name: u16, flags: u16, data: &[u8]) {
    let u32le = |o: &mut Vec<u8>, v: u32| o.extend_from_slice(&v.to_le_bytes());
    let u16le = |o: &mut Vec<u8>, v: u16| o.extend_from_slice(&v.to_le_bytes());
    u32le(out, data.len() as u32); // DataSize
    u32le(out, 32); // HeaderSize
    u16le(out, 0xffff);
    u16le(out, ty);
    u16le(out, 0xffff);
    u16le(out, name);
    u32le(out, 0); // DataVersion
    u16le(out, flags);
    u16le(out, if ty == 0 { 0 } else { LANG_EN_US });
    u32le(out, 0); // Version
    u32le(out, 0); // Characteristics
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

fn ico_to_res(ico: &[u8]) -> Option<Vec<u8>> {
    let rd16 = |o: usize| Some(u16::from_le_bytes(ico.get(o..o + 2)?.try_into().ok()?));
    let rd32 = |o: usize| Some(u32::from_le_bytes(ico.get(o..o + 4)?.try_into().ok()?));
    if rd16(0)? != 0 || rd16(2)? != 1 {
        return None;
    }
    let count = rd16(4)? as usize;
    let mut res = Vec::new();
    res_entry(&mut res, 0, 0, 0, &[]); // the empty first entry every .res starts with
    let mut group = Vec::new();
    group.extend_from_slice(&[0, 0, 1, 0]);
    group.extend_from_slice(&(count as u16).to_le_bytes());
    for i in 0..count {
        let e = 6 + i * 16;
        let dir = ico.get(e..e + 16)?;
        let size = rd32(e + 8)? as usize;
        let off = rd32(e + 12)? as usize;
        let image = ico.get(off..off + size)?;
        let id = (i + 1) as u16;
        res_entry(&mut res, RT_ICON, id, 0x1010, image);
        // GRPICONDIRENTRY: the ICONDIRENTRY's first 12 bytes, then the id.
        group.extend_from_slice(&dir[..12]);
        group.extend_from_slice(&id.to_le_bytes());
    }
    res_entry(&mut res, RT_GROUP_ICON, 1, 0x1030, &group);
    Some(res)
}
