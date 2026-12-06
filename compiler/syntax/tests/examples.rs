//! The five example programs (`examples/`) load and parse with no
//! diagnostics, and project loading follows mod forms.

use std::fs;
use std::path::{Path, PathBuf};

use syntax::ast::ItemKind;
use syntax::load_project;

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

const EXAMPLES: [&str; 5] = [
    "fizzbuzz",
    "summing_a_list",
    "shapes",
    "parsing_with_result",
    "functions_as_values",
];

#[test]
fn examples_parse_with_no_diagnostics() {
    for name in EXAMPLES {
        let project = load_project(&examples_dir().join(name)).expect(name);
        let rendered: Vec<String> = project
            .diagnostics
            .iter()
            .map(|d| d.render(&project.sources))
            .collect();
        assert!(rendered.is_empty(), "{name}:\n{}", rendered.join("\n"));
        // the entry module, then the prelude (#prelude_module)
        assert_eq!(project.modules.len(), 2);
        assert!(syntax::prelude::is_prelude(&project.modules[1].path));
        let module = &project.modules[0];
        assert_eq!(module.path, vec!["main"]);
        assert_eq!(module.doc.len(), 1, "{name}: the module doc");
        // every define, struct and enum has its doc
        for item in &module.items {
            assert!(
                !matches!(item.kind, ItemKind::Expr(_)),
                "{name}: a top-level expression"
            );
            assert!(
                !item.docs.doc.is_empty(),
                "{name}: an item with no doc at {:?}",
                item.span
            );
        }
        assert!(
            module
                .items
                .iter()
                .any(|i| matches!(&i.kind, ItemKind::Define { name, .. } if name.name == "main"))
        );
    }
}

/// A scratch project folder under the target directory.
fn scratch(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    for (path, text) in files {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

#[test]
fn loads_the_modules_mod_forms_name() {
    // #file_is_module, #module_path, #mod
    let dir = scratch(
        "loads_modules",
        &[
            (
                "src/main.tsc",
                "(mod geometry::shapes)\n(mod render::draw)\n(define main = {fn |-> Unit| ()})\n",
            ),
            (
                "src/geometry/shapes.tsc",
                "(mod geometry::internal::common)\n(define area = 1)\n",
            ),
            ("src/geometry/internal/common.tsc", "(define unit = 1)\n"),
            (
                "src/render/draw.tsc",
                "(mod geometry::shapes)\n(define draw = 2)\n",
            ),
        ],
    );
    let project = load_project(&dir).unwrap();
    assert!(project.diagnostics.is_empty(), "{:?}", project.diagnostics);
    let paths: Vec<String> = project.modules.iter().map(|m| m.path.join("::")).collect();
    assert_eq!(
        paths,
        vec![
            "main",
            "geometry::shapes",
            "render::draw",
            "geometry::internal::common",
            "std::prelude"
        ]
    );
    assert_eq!(
        project.sources.file(project.modules[1].file).name,
        "src/geometry/shapes.tsc"
    );
}

#[test]
fn reports_a_missing_module() {
    // #root_paths, #directory_namespace
    let dir = scratch(
        "missing_module",
        &[
            (
                "src/main.tsc",
                "(mod shapes)\n(mod geometry)\n(define main = {fn |-> Unit| ()})\n",
            ),
            ("src/geometry/shapes.tsc", "(define area = 1)\n"),
        ],
    );
    let project = load_project(&dir).unwrap();
    let rendered: Vec<String> = project
        .diagnostics
        .iter()
        .map(|d| d.render(&project.sources))
        .collect();
    assert_eq!(
        rendered,
        vec![
            "src/main.tsc:1: error (module): no module has the path shapes; it would be the file src/shapes.tsc",
            "src/main.tsc:2: error (module): geometry is a directory, which is only a namespace, not a module",
        ]
    );
}

#[test]
fn reports_a_missing_entry_module() {
    let dir = scratch("no_entry", &[("README.md", "")]);
    let err = load_project(&dir).unwrap_err();
    assert!(err.to_string().starts_with("cannot read the entry module"));
}
