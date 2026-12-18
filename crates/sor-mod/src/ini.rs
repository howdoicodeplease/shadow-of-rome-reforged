//! `mods/mods.ini` (player settings) and `mods/load-order.txt`.

use std::collections::BTreeMap;
use std::path::Path;

/// `key = value` lines, with `[section]`s. Keys before any section are in
/// the section `""`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ini {
    pub sections: BTreeMap<String, BTreeMap<String, String>>,
}

impl Ini {
    pub fn parse(text: &str) -> Ini {
        let mut ini = Ini::default();
        let mut cur = String::new();
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with(';') {
                continue;
            }
            if let Some(name) = l.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                cur = name.trim().to_string();
                continue;
            }
            if let Some((k, v)) = l.split_once('=') {
                let v = v.trim().trim_matches('"').to_string();
                ini.sections
                    .entry(cur.clone())
                    .or_default()
                    .insert(k.trim().to_string(), v);
            }
        }
        ini
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections.get(section)?.get(key).map(String::as_str)
    }

    pub fn flag(&self, section: &str, key: &str, default: bool) -> bool {
        match self
            .get(section, key)
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("true" | "1" | "yes" | "on") => true,
            Some("false" | "0" | "no" | "off") => false,
            _ => default,
        }
    }
}

pub const INI_HEADER: &str = "\
# Shadow of Rome: Reforged mod settings.
# Mods live in this folder, one folder each, with a mod.toml inside.
# The order they load in is load-order.txt (later mods win).
#
# Turns every mod on or off at once.
enabled = true
# Writes each texture the game draws to mods/_dump/textures as a PNG named
# by its id, for making texture packs (slow while it runs; off to play).
# To get every texture without playing: Options > Game > Modding > Export
# textures and models (or run the game exe with --extract). Edited models
# from there go in a mod's models folder (see extracted/README.txt).
dump_textures = false
# Prints each mod hook call to the log (for mod authors).
trace_hooks = false
# 16:9 versions of the game's 4:3 full-screen pictures (menus, briefings,
# chapter cards), from mods' wide-art folders and the game's wide-art
# folder. false: those screens stay 4:3 with side bars.
wide_art = true
#
# Each mod's own settings follow under [mod-id]; delete a line to get the
# mod's default back.
";

/// One line of `load-order.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderEntry {
    pub folder: String,
    pub enabled: bool,
}

pub const ORDER_HEADER: &str = "\
# Mod load order: one mod folder per line, first loaded first. When two
# mods change the same file, texture or memory, the one lower down wins.
# Put a - in front of a line to turn that mod off. New mods are added at
# the end when the game starts.
";

pub fn parse_order(text: &str) -> Vec<OrderEntry> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| match l.strip_prefix('-') {
            Some(r) => OrderEntry {
                folder: r.trim().to_string(),
                enabled: false,
            },
            None => OrderEntry {
                folder: l.to_string(),
                enabled: true,
            },
        })
        .collect()
}

pub fn write_order(path: &Path, order: &[OrderEntry]) -> std::io::Result<()> {
    let mut s = String::from(ORDER_HEADER);
    for e in order {
        if !e.enabled {
            s.push('-');
        }
        s.push_str(&e.folder);
        s.push('\n');
    }
    std::fs::write(path, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_sections() {
        let i = Ini::parse("enabled = false\n# c\n[a]\nx = \"1\"\n");
        assert!(!i.flag("", "enabled", true));
        assert_eq!(i.get("a", "x"), Some("1"));
        assert!(i.flag("", "missing", true));
    }

    #[test]
    fn order_lines() {
        let o = parse_order("# h\nfoo\n-bar\n\n");
        assert_eq!(
            o,
            vec![
                OrderEntry {
                    folder: "foo".into(),
                    enabled: true
                },
                OrderEntry {
                    folder: "bar".into(),
                    enabled: false
                }
            ]
        );
    }
}
