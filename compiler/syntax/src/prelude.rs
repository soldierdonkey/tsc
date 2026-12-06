//! The prelude, the module `std::prelude` (`#prelude_module`): the source
//! in `std/prelude.tsc`, embedded in the compiler and loaded with every
//! project.

use crate::ast::Module;
use crate::diag::Diagnostic;
use crate::parse_module;
use crate::source::SourceMap;

/// The prelude's module path.
pub const PATH: [&str; 2] = ["std", "prelude"];

/// The prelude's file, as reports name it.
pub const FILE: &str = "std/prelude.tsc";

/// The prelude's source.
pub const TEXT: &str = include_str!("../../../std/prelude.tsc");

/// Whether a module path is the prelude's.
pub fn is_prelude(path: &[String]) -> bool {
    path.len() == PATH.len() && path.iter().zip(PATH).all(|(a, b)| a == b)
}

/// Parses the prelude and adds it to a project's modules, last.
pub fn add_prelude(
    sources: &mut SourceMap,
    modules: &mut Vec<Module>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let file = sources.add(FILE.to_string(), TEXT.to_string());
    let path = PATH.iter().map(|s| s.to_string()).collect();
    let module = parse_module(file, path, &sources.file(file).text, diagnostics);
    modules.push(module);
}
