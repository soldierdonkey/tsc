//! Which doc examples `tsym test` runs (`#tsym_test`): every example of the
//! project, or those the paths name. A path names a directory, a module,
//! or a module then a top-level name in it.
//!
//! Temporary choice: the project is the modules loaded from the entry
//! module through mod forms, so a file no mod form names is not tested,
//! and a path to it is an error that says so.

use std::collections::HashSet;

use syntax::Project;
use syntax::ast::{Docs, ItemKind, Module};
use syntax::examples::{Example, read_examples};
use syntax::project::ROOT_DIR;

/// The examples to run, each with the index of its module, in the order
/// they run: path by path, and within a path in source order. An example
/// two paths name runs once, at the first.
pub fn select(project: &Project, paths: &[String]) -> Result<Vec<(usize, Example)>, Vec<String>> {
    // the prelude's examples are not the project's (#prelude_module)
    let examples: Vec<Vec<Example>> = project
        .modules
        .iter()
        .map(|m| {
            if syntax::prelude::is_prelude(&m.path) {
                Vec::new()
            } else {
                read_examples(m, &project.sources.file(m.file).text)
            }
        })
        .collect();
    if paths.is_empty() {
        return Ok(all(&examples, 0..project.modules.len()));
    }
    let mut targets = Vec::new();
    let mut errors = Vec::new();
    for path in paths {
        match target(project, path) {
            Ok(t) => targets.push(t),
            Err(e) => errors.push(format!("tsym test {path}: {e}")),
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for t in targets {
        let chosen = match t {
            Target::Modules(ms) => all(&examples, ms),
            Target::Item { module, ranges } => examples[module]
                .iter()
                .filter(|ex| ranges.iter().any(|r| r.contains(&ex.entry.start)))
                .map(|ex| (module, ex.clone()))
                .collect(),
        };
        for (m, ex) in chosen {
            if seen.insert((m, ex.entry.start)) {
                out.push((m, ex));
            }
        }
    }
    Ok(out)
}

fn all(
    examples: &[Vec<Example>],
    modules: impl IntoIterator<Item = usize>,
) -> Vec<(usize, Example)> {
    modules
        .into_iter()
        .flat_map(|m| examples[m].iter().map(move |ex| (m, ex.clone())))
        .collect()
}

/// What one path names.
#[derive(Debug, PartialEq)]
enum Target {
    /// A module, or every module under a directory, in load order.
    Modules(Vec<usize>),
    /// One item's doc, with the in-place docs inside it: the byte ranges
    /// of its module's file that hold them.
    Item {
        module: usize,
        ranges: Vec<std::ops::Range<u32>>,
    },
}

/// What `path` names, or why it names nothing.
///
/// Provisional: the wording of these errors is open
/// (`#open_error_categories`).
fn target(project: &Project, path: &str) -> Result<Target, String> {
    let segs: Vec<&str> = path.split("::").collect();
    if segs.iter().any(|s| s.is_empty()) {
        return Err("not a path: a path is written as in a mod form, as a::b::c".into());
    }
    if let Some(part) = segs.iter().find(|s| s.contains('.')) {
        // #tsym_test: only top-level names have paths
        let owner = part.split('.').next().unwrap_or(part);
        return Err(format!(
            "{part} has no path: a field or variant is tested with the doc of {owner}"
        ));
    }
    let module = |segs: &[&str]| {
        project
            .modules
            .iter()
            .position(|m| m.path.iter().map(String::as_str).eq(segs.iter().copied()))
    };
    if let Some(m) = module(&segs) {
        return Ok(Target::Modules(vec![m]));
    }
    let (last, parent) = segs.split_last().expect("a path has a segment");
    if let Some(m) = module(parent) {
        return item(&project.modules[m], last)
            .map(|ranges| Target::Item { module: m, ranges })
            .ok_or_else(|| format!("{} has no {last}", parent[parent.len() - 1]));
    }
    let joined = segs.join("/");
    let root = project.dir.join(ROOT_DIR);
    let under: Vec<usize> = (0..project.modules.len())
        .filter(|&m| {
            let p = &project.modules[m].path;
            p.len() > segs.len() && p.iter().zip(&segs).all(|(a, b)| a == b)
        })
        .collect();
    if !under.is_empty() || root.join(&joined).is_dir() {
        return Ok(Target::Modules(under));
    }
    if root.join(format!("{joined}.tsc")).is_file() {
        return Err(format!(
            "{ROOT_DIR}/{joined}.tsc is not part of the program: no mod form names it"
        ));
    }
    Err(format!("no module or directory has the path {path}"))
}

/// The ranges of `module`'s file holding the doc of its top-level name
/// `name` and the in-place docs inside it (`#tsym_test`). A trait's method
/// is a top-level name too, and names only its own doc.
fn item(module: &Module, name: &str) -> Option<Vec<std::ops::Range<u32>>> {
    let range = |docs: &Docs, span: syntax::Span| {
        let start = docs.doc.first().map_or(span.start, |c| c.span.start);
        start.min(span.start)..span.end
    };
    for it in &module.items {
        let own = match &it.kind {
            ItemKind::Define { name: n, .. } => n.name == name,
            ItemKind::Struct { header, .. }
            | ItemKind::Enum { header, .. }
            | ItemKind::Alias { header, .. }
            | ItemKind::Trait { header, .. } => header.name.name == name,
            _ => false,
        };
        if own {
            return Some(vec![range(&it.docs, it.span)]);
        }
        if let ItemKind::Trait { entries, .. } = &it.kind
            && let Some(e) = entries.iter().find(|e| e.name.name == name)
        {
            return Some(vec![range(&e.docs, e.span)]);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use syntax::load_project;

    use super::*;

    fn geometry() -> Project {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/projects/geometry");
        let p = load_project(&dir).expect("geometry loads");
        assert!(!p.has_errors(), "{:?}", p.diagnostics);
        p
    }

    /// The first line of each chosen example's code, trimmed.
    fn chosen(p: &Project, paths: &[&str]) -> Result<Vec<String>, Vec<String>> {
        let paths: Vec<String> = paths.iter().map(|s| s.to_string()).collect();
        select(p, &paths).map(|exs| {
            exs.iter()
                .map(|(m, ex)| {
                    let text = &p.sources.file(p.modules[*m].file).text;
                    let line = text.lines().nth(ex.lines.start).unwrap_or("");
                    line.trim_start_matches([';', ':', ' ']).trim().to_string()
                })
                .collect()
        })
    }

    fn err(p: &Project, path: &str) -> String {
        chosen(p, &[path]).unwrap_err().join("\n")
    }

    #[test]
    fn every_example_with_no_path() {
        // #tsym_test: tsym test
        let p = geometry();
        assert_eq!(chosen(&p, &[]).unwrap().len(), 7);
    }

    #[test]
    fn a_directory_names_every_module_under_it() {
        // #tsym_test: tsym test geometry
        let p = geometry();
        assert_eq!(chosen(&p, &["geometry"]).unwrap().len(), 6);
        assert_eq!(chosen(&p, &["geometry::solids"]).unwrap().len(), 2);
    }

    #[test]
    fn a_module_names_every_doc_in_it() {
        // #tsym_test: tsym test geometry::shapes, its module doc included
        let p = geometry();
        let exs = chosen(&p, &["geometry::shapes"]).unwrap();
        assert_eq!(exs.len(), 4);
        assert!(exs[0].starts_with("(area (Square side = 2.0))"), "{exs:?}");
    }

    #[test]
    fn an_item_names_its_doc_and_the_in_place_docs_inside_it() {
        // #tsym_test: tsym test geometry::shapes::area
        let p = geometry();
        assert_eq!(
            chosen(&p, &["geometry::shapes::area"]).unwrap(),
            ["(area (Square side = 3.0))  ; returns: 9.0"]
        );
        // a struct's doc, then its field's in-place doc
        assert_eq!(chosen(&p, &["geometry::shapes::Square"]).unwrap().len(), 2);
    }

    #[test]
    fn paths_run_in_the_order_given() {
        // #tsym_test: area's doc, then all of cube
        let p = geometry();
        let exs = chosen(&p, &["geometry::shapes::area", "geometry::solids"]).unwrap();
        assert_eq!(exs.len(), 3);
        assert!(exs[0].starts_with("(area"), "{exs:?}");
        assert!(exs[1].starts_with("(volume 3.0)"), "{exs:?}");
        // an example two paths name runs once
        let exs = chosen(&p, &["geometry::shapes::area", "geometry::shapes"]).unwrap();
        assert_eq!(exs.len(), 4);
        assert!(exs[0].starts_with("(area (Square side = 3.0))"), "{exs:?}");
    }

    #[test]
    fn a_path_that_names_nothing_is_an_error() {
        // #tsym_test
        let p = geometry();
        assert!(err(&p, "geometry::shapes::volume").ends_with("shapes has no volume"));
        assert!(err(&p, "geometry::shapes::Square.side").contains("Square.side has no path"));
        assert!(err(&p, "geometry::circles").contains("no module or directory"));
        assert!(err(&p, "geometry::").contains("not a path"));
        assert!(err(&p, "geometry::unused").contains("no mod form names it"));
    }
}
