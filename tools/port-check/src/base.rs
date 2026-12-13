//! Starting cases from real game memory: `port-check run --base-ram`.
//!
//! Many functions read globals: singletons, managers, the heap objects
//! they point to. In the ELF image those are zero, so the original
//! follows null or garbage and traps. A base RAM image is a save state's
//! main RAM (and scratchpad) with the game's code put back from the ELF:
//! ports whose signature says `state{ram}` start every case from it, with
//! their generated arguments and declared globals placed on top, exactly
//! as on the ELF image. Both sides see the same memory and everything is
//! compared as usual.
//!
//! The image file is raw: 32 MB of RAM, optionally followed by the 16 KB
//! scratchpad (`structgen ram <state.p2s> <out.ram>` writes one). It is
//! game memory: keep it under `captures/` (git-ignored), never commit it.

use ee_oracle::mem::{RAM_SIZE, SPR_SIZE};
use ee_oracle::{STACK_SIZE, STACK_TOP};

/// A base RAM image, ready to load.
#[derive(Debug, Clone)]
pub struct BaseRam {
    pub ram: Vec<u8>,
    pub spr: Option<Vec<u8>>,
}

impl BaseRam {
    /// Read an image file and clean it: the bytes of every function in
    /// `code` (address, size) come back from `elf_image` (the snapshot may
    /// hold capture hooks or patched code), and the oracle's stack band
    /// is zeroed as in the ELF image, so locals start the same way they
    /// always do.
    pub fn read(
        path: &std::path::Path,
        elf_image: &[u8],
        code: &[(u32, u32)],
    ) -> Result<BaseRam, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        BaseRam::from_bytes(bytes, elf_image, code)
    }

    pub fn from_bytes(
        mut bytes: Vec<u8>,
        elf_image: &[u8],
        code: &[(u32, u32)],
    ) -> Result<BaseRam, String> {
        let ram_len = RAM_SIZE as usize;
        let spr = match bytes.len() {
            n if n == ram_len => None,
            n if n == ram_len + SPR_SIZE as usize => Some(bytes.split_off(ram_len)),
            n => {
                return Err(format!(
                    "base RAM image is {n} bytes; expected 32 MB (+ 16 KB scratchpad)"
                ))
            }
        };
        if elf_image.len() != ram_len {
            return Err("the ELF image must be the 32 MB of RAM it loads into".into());
        }
        for &(addr, size) in code {
            let (a, e) = (addr as usize, (addr + size) as usize);
            if e <= ram_len && a < e {
                bytes[a..e].copy_from_slice(&elf_image[a..e]);
            }
        }
        let (lo, hi) = ((STACK_TOP - STACK_SIZE) as usize, STACK_TOP as usize);
        bytes[lo..hi].copy_from_slice(&elf_image[lo..hi]);
        Ok(BaseRam { ram: bytes, spr })
    }
}
