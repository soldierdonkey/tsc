//! Helpers shared by the tests: projects held in memory, and their
//! diagnostics as report lines.

#![allow(dead_code)]

use std::path::PathBuf;

use check::{Dependencies, Resolution, resolve};
use syntax::{Project, SourceMap, parse_module};

/// A project from `(module path, text)` pairs, the entry module first, as
/// project loading would give it.
pub fn project(files: &[(&str, &str)]) -> Project {
    let mut sources = SourceMap::new();
    let mut diagnostics = Vec::new();
    let mut modules = Vec::new();
    for (path, text) in files {
        let segs: Vec<String> = path.split("::").map(str::to_string).collect();
        let file = sources.add(format!("src/{}.tsc", segs.join("/")), *text);
        modules.push(parse_module(
            file,
            segs,
            &sources.file(file).text,
            &mut diagnostics,
        ));
    }
    Project {
        dir: PathBuf::new(),
        sources,
        modules,
        diagnostics,
    }
}

/// A project checked through the dependency pass.
pub struct Checked {
    pub project: Project,
    pub res: Resolution,
    pub deps: Dependencies,
    /// Every diagnostic, rendered: loading, resolution, then cycles.
    pub reports: Vec<String>,
}

impl Checked {
    /// The names of the defines in the order they are evaluated.
    pub fn order(&self) -> Vec<String> {
        self.deps
            .order()
            .into_iter()
            .map(|d| self.res.item(d).name.clone())
            .collect()
    }
}

pub fn check(files: &[(&str, &str)]) -> Checked {
    let project = project(files);
    let res = resolve(&project);
    let deps = Dependencies::new(&project, &res);
    let cycles = deps.check(&res);
    let reports = project
        .diagnostics
        .iter()
        .chain(&res.diagnostics)
        .chain(&cycles)
        .map(|d| d.render(&project.sources))
        .collect();
    Checked {
        project,
        res,
        deps,
        reports,
    }
}

/// One module, the entry module.
pub fn check_main(text: &str) -> Checked {
    check(&[("main", text)])
}

/// The smallest main, for fragments that have none.
pub const MAIN: &str = "(define main = {fn |-> Unit| ()})\n";
