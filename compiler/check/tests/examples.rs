//! The five example programs (`examples/`) resolve, and pass the
//! dependency pass, with no diagnostics.

use std::path::{Path, PathBuf};

use check::{Dependencies, resolve};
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
fn examples_resolve_with_no_diagnostics() {
    for name in EXAMPLES {
        let project = load_project(&examples_dir().join(name)).expect(name);
        let res = resolve(&project);
        let deps = Dependencies::new(&project, &res);
        let cycles = deps.check(&res);
        let rendered: Vec<String> = project
            .diagnostics
            .iter()
            .chain(&res.diagnostics)
            .chain(&cycles)
            .map(|d| d.render(&project.sources))
            .collect();
        assert!(rendered.is_empty(), "{name}:\n{}", rendered.join("\n"));
        // Every define is a fn, and main comes last in each file.
        let order: Vec<&str> = deps
            .order()
            .into_iter()
            .map(|d| res.item(d).name.as_str())
            .collect();
        assert_eq!(order.last(), Some(&"main"), "{name}: {order:?}");
    }
}
