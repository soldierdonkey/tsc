//! The five example programs (`examples/`) pass every pass of the front
//! end with no diagnostics: resolution, the type pass, monomorphization
//! and the dependency pass.

use std::path::{Path, PathBuf};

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
fn examples_check_with_no_diagnostics() {
    for name in EXAMPLES {
        let project = load_project(&examples_dir().join(name)).expect(name);
        let c = check::check(&project);
        let rendered: Vec<String> = c
            .diagnostics
            .iter()
            .map(|d| d.render(&project.sources))
            .collect();
        assert!(rendered.is_empty(), "{name}:\n{}", rendered.join("\n"));
        assert!(c.program.is_some(), "{name}");
        // Every define is a fn, and main comes last in each file.
        let order: Vec<&str> = c
            .order
            .iter()
            .map(|d| c.res.item(*d).name.as_str())
            .collect();
        assert_eq!(order.last(), Some(&"main"), "{name}: {order:?}");
    }
}

#[test]
fn generic_defines_get_one_instance_per_use() {
    // #monomorphization: fold_list at i32 and at string, compose at u32
    let project = load_project(&examples_dir().join("functions_as_values")).unwrap();
    let c = check::check(&project);
    let p = c.program.unwrap();
    let mut paths: Vec<&str> = p.instances.iter().map(|i| i.def.path.as_str()).collect();
    paths.sort();
    assert_eq!(
        paths,
        [
            "main::compose",
            "main::fold_list",
            "main::fold_list",
            "main::main",
            "main::make_adder",
            // max on i32 runs PartialOrd's own body (#min_max_clamp)
            "std::prelude::max",
        ]
    );
}
