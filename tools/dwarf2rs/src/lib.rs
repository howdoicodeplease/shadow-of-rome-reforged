//! The `.debug` (DWARF 1) reader of `dwarf2rs`, as a library for other
//! tools (`tools/structgen` reads function parameter and global variable
//! types with it). The generator itself is the binary.

#![forbid(unsafe_code)]

pub mod dwarf1;
pub mod elf;
