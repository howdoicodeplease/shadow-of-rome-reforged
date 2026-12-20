//! `mod.toml`: what a mod is and what it changes.
//!
//! ```toml
//! [mod]
//! id = "gladiators-blessing"      # folder name if left out
//! name = "Gladiator's Blessing"
//! version = "1.0.0"
//! author = "you"
//! description = "Agrippa's health refills."
//! gameplay = true                 # changes gameplay (flagged in the log)
//!
//! [script]
//! wasm = "blessing.wasm"          # optional WebAssembly script
//!
//! [[hook]]                        # call the script around a game function
//! function = "manager__9classTASKFv"   # or addr = 0x12e230
//! before = "on_tick"              # exported script functions, both optional
//! after = "after_tick"
//!
//! [[patch]]                       # write guest memory, no script needed
//! addr = 0x4b2080
//! u32 = 1                         # or u8 / u16 / i32 / f32 / bytes = "00 01 ff"
//! when = "boot"                   # "boot" (once) or "tick" (every game tick)
//!
//! [files]                         # archive files by asset ID (see vfs.rs);
//! "IMAGE0/123" = "data/my.bin"    # files/IMAGE0/0123*.bin works without this
//!
//! [config]                        # defaults the player can override in mods.ini
//! refill = true
//! ```

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[serde(rename = "mod", default)]
    pub info: Info,
    #[serde(default)]
    pub script: Option<Script>,
    #[serde(default, rename = "hook")]
    pub hooks: Vec<HookDecl>,
    #[serde(default, rename = "patch")]
    pub patches: Vec<PatchDecl>,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    #[serde(default)]
    pub config: BTreeMap<String, toml::Value>,
    /// An imported character model (`sor-extract --character`): its
    /// textures and detailed meshes are drawn only while it is picked in
    /// F1 > Display for that character.
    #[serde(default)]
    pub look: Option<Look>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    /// `agrippa` or `octavianus`.
    pub character: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Info {
    pub id: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub author: Option<String>,
    pub description: Option<String>,
    /// Changes gameplay (anything beyond looks and sound).
    #[serde(default)]
    pub gameplay: bool,
    /// Lowest engine API version the mod needs (see [`crate::API_VERSION`]).
    pub api: Option<u32>,
    /// Texture id scheme the mod's file names use (see
    /// `sor_gs::tex::TEXTURE_ID_VERSION`); missing = 1.
    pub texture_ids: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    pub wasm: String,
    /// Instruction budget for one script call (default 50 million).
    pub fuel: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HookDecl {
    /// Function name as the port registry lists it (`sor-modtool find`).
    pub function: Option<String>,
    /// Or the retail address.
    pub addr: Option<u32>,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchDecl {
    pub addr: u32,
    pub u8: Option<u8>,
    pub u16: Option<u16>,
    pub u32: Option<u32>,
    pub i32: Option<i32>,
    pub f32: Option<f32>,
    /// Hex bytes, spaces allowed: `"00 01 ff"`.
    pub bytes: Option<String>,
    /// `"boot"` (default) or `"tick"`.
    pub when: Option<String>,
}

impl PatchDecl {
    /// The bytes to write, little-endian.
    pub fn data(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut n = 0;
        if let Some(v) = self.u8 {
            out = vec![v];
            n += 1;
        }
        if let Some(v) = self.u16 {
            out = v.to_le_bytes().to_vec();
            n += 1;
        }
        if let Some(v) = self.u32 {
            out = v.to_le_bytes().to_vec();
            n += 1;
        }
        if let Some(v) = self.i32 {
            out = v.to_le_bytes().to_vec();
            n += 1;
        }
        if let Some(v) = self.f32 {
            out = v.to_bits().to_le_bytes().to_vec();
            n += 1;
        }
        if let Some(b) = &self.bytes {
            let hex: String = b.chars().filter(|c| !c.is_whitespace()).collect();
            if hex.len() % 2 != 0 {
                return Err(format!(
                    "patch at {:#x}: odd number of hex digits",
                    self.addr
                ));
            }
            out = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
                .collect::<Result<_, _>>()
                .map_err(|e| format!("patch at {:#x}: {e}", self.addr))?;
            n += 1;
        }
        if n != 1 {
            return Err(format!(
                "patch at {:#x}: give exactly one of u8, u16, u32, i32, f32, bytes",
                self.addr
            ));
        }
        Ok(out)
    }

    pub fn every_tick(&self) -> Result<bool, String> {
        match self.when.as_deref() {
            None | Some("boot") => Ok(false),
            Some("tick") | Some("frame") => Ok(true),
            Some(o) => Err(format!(
                "patch at {:#x}: when = \"{o}\" (use boot or tick)",
                self.addr
            )),
        }
    }
}

pub fn parse(text: &str) -> Result<Manifest, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_manifest() {
        let m = parse(
            r#"
[mod]
id = "x"
name = "X"
gameplay = true
[script]
wasm = "x.wasm"
[[hook]]
addr = 0x12e230
after = "tick"
[[patch]]
addr = 0x100
bytes = "01 02"
when = "tick"
[files]
"IMAGE0/5" = "a.bin"
[config]
n = 3
"#,
        )
        .unwrap();
        assert_eq!(m.info.id.as_deref(), Some("x"));
        assert!(m.info.gameplay);
        assert_eq!(m.hooks[0].addr, Some(0x12e230));
        assert_eq!(m.patches[0].data().unwrap(), vec![1, 2]);
        assert!(m.patches[0].every_tick().unwrap());
        assert_eq!(m.files["IMAGE0/5"], "a.bin");
    }

    #[test]
    fn unknown_keys_are_errors() {
        assert!(parse("[mod]\nidd = 1\n").is_err());
    }

    #[test]
    fn patch_needs_one_value() {
        let p = PatchDecl {
            addr: 4,
            u8: Some(1),
            u16: Some(2),
            ..Default::default()
        };
        assert!(p.data().is_err());
    }
}
