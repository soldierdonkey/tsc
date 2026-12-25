//! Project loading: read the entry module, then each module its mod forms
//! name, parsing each file once (`#file_is_module`, `#module_path`,
//! `#mod`).
//!
//! The rules between modules (`#import_cycles`, `#no_sibling_imports`,
//! `#internal_modules`) are checked by name resolution, not here.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::ast::{ItemKind, Module};
use crate::diag::{Diagnostic, category};
use crate::parse_module;
use crate::prelude;
use crate::source::{SourceMap, Span};

/// The folder of a project's modules, under the project folder.
///
/// Temporary choice: how the root is found is open (`#open_project_root`).
/// The interpreter takes `<project>/src/main.tsc` as the entry module and
/// `<project>/src/` as the root, as `examples/` does.
pub const ROOT_DIR: &str = "src";
/// The entry module's file under [`ROOT_DIR`]; see there.
pub const ENTRY_FILE: &str = "main.tsc";

/// A loaded project: its files and their modules, entry module first.
#[derive(Debug)]
pub struct Project {
    pub dir: PathBuf,
    pub sources: SourceMap,
    /// In load order: the entry module, then each module in the order mod
    /// forms first name it, then the prelude (`crate::prelude`).
    pub modules: Vec<Module>,
    pub diagnostics: Vec<Diagnostic>,
    /// When the project is a doc example's program, the index of the
    /// documented module (`#example_scope`). Main is then not required, and
    /// that module may define one: an `example:` may define its own. It is
    /// the entry module when `tsym test` checks the project itself, which
    /// does not require main either.
    pub example: Option<usize>,
}

impl Project {
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }
}

/// The project cannot be loaded at all.
#[derive(Debug)]
pub struct LoadError {
    pub path: PathBuf,
    pub error: io::Error,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "cannot read the entry module {}: {}",
            self.path.display(),
            self.error
        )
    }
}

impl std::error::Error for LoadError {}

/// Loads the project in folder `dir`.
pub fn load_project(dir: &Path) -> Result<Project, LoadError> {
    let root = dir.join(ROOT_DIR);
    let entry = root.join(ENTRY_FILE);
    let text = fs::read_to_string(&entry).map_err(|error| LoadError {
        path: entry.clone(),
        error,
    })?;

    let mut sources = SourceMap::new();
    let mut diagnostics = Vec::new();
    let file = sources.add(format!("{ROOT_DIR}/{ENTRY_FILE}"), text);
    let text = &sources.file(file).text;
    let entry_path = vec![ENTRY_FILE.trim_end_matches(".tsc").to_string()];
    let module = parse_module(file, entry_path.clone(), text, &mut diagnostics);
    let mut modules = vec![module];
    // the prelude is never read from the project's folder
    let prelude_path: Vec<String> = prelude::PATH.iter().map(|s| s.to_string()).collect();
    let mut seen: HashSet<Vec<String>> = HashSet::from([entry_path, prelude_path]);

    let mut next = 0;
    while next < modules.len() {
        let imports: Vec<(Vec<String>, Span)> = modules[next]
            .items
            .iter()
            .filter_map(|item| match &item.kind {
                ItemKind::Mod { path, .. } => Some((
                    path.iter().map(|seg| seg.name.clone()).collect(),
                    path[0].span.to(path[path.len() - 1].span),
                )),
                _ => None,
            })
            .collect();
        next += 1;
        for (path, span) in imports {
            if !seen.insert(path.clone()) {
                continue;
            }
            let joined = path.join("/");
            let display = format!("{ROOT_DIR}/{joined}.tsc");
            let file_path = root.join(format!("{joined}.tsc"));
            let is_dir = root.join(&joined).is_dir();
            let module_name = path.join("::");
            match fs::read_to_string(&file_path) {
                Ok(text) => {
                    if is_dir {
                        // #directory_namespace
                        diagnostics.push(Diagnostic::error(
                            category::MODULE,
                            span,
                            format!("{display} and the directory {ROOT_DIR}/{joined}/ both exist; a directory is only a namespace"),
                        ));
                    }
                    let file = sources.add(display, text);
                    let module =
                        parse_module(file, path, &sources.file(file).text, &mut diagnostics);
                    modules.push(module);
                }
                Err(error) => {
                    let message = if error.kind() != io::ErrorKind::NotFound {
                        format!("cannot read {display}: {error}")
                    } else if is_dir {
                        // #directory_namespace
                        format!(
                            "{module_name} is a directory, which is only a namespace, not a module"
                        )
                    } else {
                        // #root_paths, #module_path
                        format!(
                            "no module has the path {module_name}; it would be the file {display}"
                        )
                    };
                    diagnostics.push(Diagnostic::error(category::MODULE, span, message));
                }
            }
        }
    }
    prelude::add_prelude(&mut sources, &mut modules, &mut diagnostics);
    Ok(Project {
        dir: dir.to_path_buf(),
        sources,
        modules,
        diagnostics,
        example: None,
    })
}
