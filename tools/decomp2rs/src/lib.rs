//! decomp2rs: turns the matching decomp's C++ into first-draft Rust for
//! `sor-sim`.
//!
//! Pipeline: [`pp`] (preprocessor) -> [`parse`] (C++ subset to [`ast`],
//! with layouts) -> [`emit`] (Rust over `sor_sim::rt::Mem`, maths through
//! `Ps2F32`, inline assembly only through `sor_sim::vu0lib`) -> [`driver`] (modules,
//! registry, reports).
#![forbid(unsafe_code)]
#![allow(clippy::type_complexity)]

pub mod ast;
pub mod cprint;
pub mod driver;
pub mod emit;
pub mod json;
pub mod lex;
pub mod lower;
pub mod parse;
pub mod pp;

use std::path::Path;

/// Preprocesses and parses one decomp source file.
pub fn parse_file(src_root: &Path, file: &Path) -> Result<ast::Unit, String> {
    let mut pp = pp::Pp::new(src_root);
    pp.file(file).map_err(|e| format!("preprocess: {}", e.0))?;
    let toks = pp.finish().map_err(|e| format!("preprocess: {}", e.0))?;
    parse::Parser::new(toks)
        .parse_unit()
        .map_err(|e| format!("parse: {}", e.0))
}
