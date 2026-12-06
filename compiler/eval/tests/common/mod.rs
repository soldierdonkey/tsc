//! Helpers shared by the tests: programs held in memory, run on the
//! evaluator's own thread.

#![allow(dead_code)]

use std::path::PathBuf;

use syntax::{Project, SourceMap, parse_module};

/// What a run did.
#[derive(Debug)]
pub struct Run {
    /// What print wrote.
    pub out: String,
    /// What debug wrote.
    pub err: String,
    /// The panic's kind, if the run panicked.
    pub kind: Option<&'static str>,
    /// The line a failure writes, if the run failed.
    pub failure: Option<String>,
}

impl Run {
    /// Asserts that the run ended without a failure, and returns its output.
    #[track_caller]
    pub fn ok(&self) -> &str {
        assert!(self.failure.is_none(), "{:?}", self.failure);
        &self.out
    }

    /// Asserts that the run panicked with `kind`.
    #[track_caller]
    pub fn panics(&self, kind: &str) {
        assert_eq!(self.kind, Some(kind), "{:?}", self.failure);
    }
}

/// A project from `(module path, text)` pairs, the entry module first.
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

/// Checks and runs a project, which must have no errors.
pub fn run_project(project: &Project) -> Run {
    let c = check::check(project);
    let errors: Vec<String> = c
        .diagnostics
        .iter()
        .filter(|d| d.is_error())
        .map(|d| d.render(&project.sources))
        .collect();
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    let mut out = Vec::new();
    let mut err = Vec::new();
    let r = eval::run(&c, &mut out, &mut err);
    Run {
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
        kind: r.as_ref().err().and_then(eval::Failure::kind),
        failure: r.err().map(|f| f.render(&project.sources)),
    }
}

/// Runs a whole program, one module, on the evaluator's thread.
pub fn run(text: &str) -> Run {
    eval::with_stack(|| run_project(&project(&[("main", text)])))
}

/// Runs `body` as main's body, after the top-level items `items`.
pub fn run_main(items: &str, body: &str) -> Run {
    run(&format!(
        "{items}\n(define main = {{fn |-> Unit| {body}}})\n"
    ))
}

/// What `(print (to_string expr))` prints, without its newline.
#[track_caller]
pub fn shown(items: &str, expr: &str) -> String {
    let r = run_main(items, &format!("(print (to_string {expr}))"));
    r.ok().trim_end_matches('\n').to_string()
}

/// Asserts that two expressions are equal by == (`#equality`), for values
/// to_string cannot show.
#[track_caller]
pub fn same(items: &str, a: &str, b: &str) {
    let r = run_main(items, &format!("(print (to_string (== {a} {b})))"));
    assert_eq!(r.ok(), "true\n", "{a} is not {b}");
}

/// The panic kind of `expr`, run as main's body.
#[track_caller]
pub fn panic_kind(items: &str, body: &str) -> Option<&'static str> {
    run_main(items, body).kind
}
