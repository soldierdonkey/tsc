//! Helpers shared by the tests: projects held in memory, and their
//! diagnostics as report lines.

#![allow(dead_code)]

use std::path::PathBuf;

use check::{Dependencies, Resolution, resolve};
use syntax::{Project, SourceMap, parse_module};

/// A project from `(module path, text)` pairs, the entry module first, as
/// project loading would give it, the prelude last.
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
    syntax::prelude::add_prelude(&mut sources, &mut modules, &mut diagnostics);
    Project {
        dir: PathBuf::new(),
        sources,
        modules,
        diagnostics,
        example: None,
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

/// A project through every pass, the type pass and monomorphization
/// included.
pub struct Typed {
    pub project: Project,
    pub c: check::Checked,
    /// Each diagnostic as `<line> <category>`.
    pub errors: Vec<String>,
    /// Each diagnostic, rendered.
    pub reports: Vec<String>,
}

impl Typed {
    /// A define's type, as messages write it.
    pub fn ty(&self, name: &str) -> String {
        let id = self
            .c
            .res
            .define(check::ModuleId(0), name)
            .unwrap_or_else(|| panic!("no define {name}"));
        let t = self
            .c
            .typed
            .define_types
            .get(&id)
            .unwrap_or_else(|| panic!("{name} has no type"));
        self.c.typed.show(&self.c.res, t)
    }
}

/// One entry module through every pass. A main is added when the text
/// has none.
pub fn typed(text: &str) -> Typed {
    let text = if text.contains("(define main ") {
        text.to_string()
    } else {
        format!("{text}\n{MAIN}")
    };
    typed_files(&[("main", &text)])
}

/// A project of `(module path, text)` pairs through every pass.
pub fn typed_files(files: &[(&str, &str)]) -> Typed {
    let project = project(files);
    let c = check::check(&project);
    let errors = c
        .diagnostics
        .iter()
        .map(|d| {
            let (line, _) = project.sources.line_col(d.span);
            format!("{line} {}", d.category)
        })
        .collect();
    let reports = c
        .diagnostics
        .iter()
        .map(|d| d.render(&project.sources))
        .collect();
    Typed {
        project,
        c,
        errors,
        reports,
    }
}

/// The reports on each item, without the place, which is the item's line. The
/// items are one program, after `names`, and `~` in one stands for its number.
pub fn reports_of_each(names: &str, items: &[String]) -> Vec<Vec<String>> {
    let mut text = names.to_string();
    for (i, item) in items.iter().enumerate() {
        assert!(!item.contains('\n'), "{item}");
        text.push_str(&item.replace('~', &i.to_string()));
        text.push('\n');
    }
    let mut out = vec![Vec::new(); items.len()];
    for r in typed(&text).reports {
        let at = r
            .strip_prefix("src/main.tsc:")
            .and_then(|r| r.split_once(": error "));
        let (line, report) = at.unwrap_or_else(|| panic!("{r}"));
        let line: usize = line.parse().unwrap();
        let item = line.checked_sub(names.lines().count() + 1);
        out[item.unwrap_or_else(|| panic!("{r}"))].push(report.to_string());
    }
    out
}

/// One use, what its only report says to write, and the use with that done,
/// which has no report. The use is a define's value or an item of a body.
pub fn follows(items: &str, place: impl Fn(&str) -> String, table: &[(&str, &str, &str)]) {
    for (used, advice, followed) in table {
        let t = typed(&format!("{items}\n{}", place(used)));
        let line = items.lines().count() + 1;
        let start = format!("src/main.tsc:{line}: error (type): nothing settles ");
        assert_eq!(t.reports.len(), 1, "{used}\n{}", t.reports.join("\n"));
        let said = t.reports[0].strip_prefix(&start);
        assert_eq!(said, Some(*advice), "{used}\n{}", t.reports[0]);
        let t = typed(&format!("{items}\n{}", place(followed)));
        assert_eq!(t.reports, [""; 0], "{followed}");
    }
}
