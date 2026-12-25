//! Running doc examples (`#doc_examples`, `#tsc_test`): each example is
//! checked as a program of its own (`check::examples`), then run, and its
//! `returns:`, `prints:` and `panics:` outcomes are checked
//! (`#example_checking`). A failure is reported at its line, with what
//! actually happened (`#failed_example_report`).
//!
//! Run these inside [`crate::with_stack`].

use std::cell::RefCell;
use std::collections::HashSet;
use std::io::{self, Write};
use std::rc::Rc;

use check::examples::{Entry, ExampleProgram, check_example, check_project};
use check::ir::{Expr, ExprKind};
use check::mono::Program;
use check::resolve::{ItemId, Owner};
use syntax::examples::{Example, OutcomeKind, read_examples};
use syntax::{Diagnostic, Project, SourceMap, Span};

use crate::fail::Failure;
use crate::interp::Interp;
use crate::layout::same_tokens;
use crate::text;
use crate::value::Value;

/// How one example went.
#[derive(Clone, Debug)]
pub struct ExampleReport {
    /// The example entry's line.
    pub entry: Span,
    /// Each failure, as the report writes it (`#failed_example_report`).
    pub failures: Vec<String>,
    /// The failures that checking found, with their exact places: some may be
    /// errors of the project itself.
    pub found: Vec<Diagnostic>,
    /// What the report says beside the failures: the outcomes left
    /// unchecked.
    pub notes: Vec<String>,
}

impl ExampleReport {
    pub fn passed(&self) -> bool {
        self.failures.is_empty()
    }
}

/// How the examples of a project went, all or the chosen ones, and what is
/// wrong with the project beside them.
#[derive(Clone, Debug)]
pub struct TestReport {
    /// Each error of the project that no example's failures show
    /// (`#project_errors_tested`).
    pub errors: Vec<String>,
    pub examples: Vec<ExampleReport>,
}

impl TestReport {
    /// The report on a project whose chosen examples went as `examples` says.
    /// Checks the project itself, once.
    pub fn new(project: &Project, examples: Vec<ExampleReport>) -> TestReport {
        // two errors can have one line in the report, so their places are
        // compared, not their lines
        fn key(d: &Diagnostic) -> (Span, &str, &str) {
            (d.span, d.category, &d.message)
        }
        let checked = check_project(project);
        let mut shown: HashSet<_> = examples.iter().flat_map(|e| &e.found).map(key).collect();
        let errors = checked
            .diagnostics
            .iter()
            .filter(|d| d.is_error() && shown.insert(key(d)))
            .map(|d| d.render(&project.sources))
            .collect();
        TestReport { errors, examples }
    }

    /// Whether every example passed and the project has no error. An error
    /// that an example shows fails that example.
    pub fn ok(&self) -> bool {
        self.errors.is_empty() && self.failed() == 0
    }

    pub fn passed(&self) -> usize {
        self.examples.iter().filter(|e| e.passed()).count()
    }

    pub fn failed(&self) -> usize {
        self.examples.len() - self.passed()
    }

    /// The report: the project's errors that no example shows, each failure
    /// and note, then the numbers passed and failed
    /// (`#failed_example_report`).
    ///
    /// Provisional: the wording of a report is open
    /// (`#open_error_categories`).
    pub fn render(&self) -> String {
        let mut out = String::new();
        let examples = self
            .examples
            .iter()
            .flat_map(|e| e.failures.iter().chain(&e.notes));
        for line in self.errors.iter().chain(examples) {
            out.push_str(line);
            out.push('\n');
        }
        out.push_str(&format!(
            "{} passed, {} failed\n",
            self.passed(),
            self.failed()
        ));
        out
    }
}

/// Runs every doc example of a project, module by module in load order,
/// each in source order, and checks the project itself. debug writes to
/// `err`. The prelude's examples are not the project's, so they run only when
/// `prelude` is true.
pub fn test_project(project: &Project, prelude: bool, err: &mut dyn Write) -> TestReport {
    let mut examples = Vec::new();
    for (m, module) in project.modules.iter().enumerate() {
        if syntax::prelude::is_prelude(&module.path) != prelude {
            continue;
        }
        let text = &project.sources.file(module.file).text;
        for ex in read_examples(module, text) {
            examples.push(test_example(project, m, &ex, err));
        }
    }
    TestReport::new(project, examples)
}

/// Checks and runs one example of module `module`.
pub fn test_example(
    project: &Project,
    module: usize,
    ex: &Example,
    err: &mut dyn Write,
) -> ExampleReport {
    let sources = &project.sources;
    let prog = check_example(project, module, ex);
    let mut report = ExampleReport {
        entry: ex.entry,
        failures: prog.failures.iter().map(|d| d.render(sources)).collect(),
        notes: prog
            .unchecked
            .iter()
            .map(|&s| {
                format!(
                    "{}: warning: is not checked: the interpreter runs no lints",
                    at(sources, s)
                )
            })
            .collect(),
        found: prog.failures.clone(),
    };
    if let Some(entry) = prog.entry {
        run(&prog, entry, ex, sources, err, &mut report.failures);
    }
    report
}

/// `<file>:<line>` of a span.
fn at(sources: &SourceMap, s: Span) -> String {
    let (line, _) = sources.line_col(s);
    format!("{}:{line}", sources.file(s.file).name)
}

/// What print writes while an example runs, kept to check prints:.
#[derive(Clone, Default)]
struct Capture(Rc<RefCell<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Capture {
    fn len(&self) -> usize {
        self.0.borrow().len()
    }

    /// The lines written between two marks.
    fn lines(&self, from: usize, to: usize) -> Vec<String> {
        let bytes = self.0.borrow();
        let s = String::from_utf8_lossy(&bytes[from..to]).into_owned();
        let mut lines: Vec<String> = s.split('\n').map(str::to_string).collect();
        if lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        lines
    }
}

/// Runs a checked example and checks its returns:, prints: and panics:
/// outcomes (`#example_checking`).
fn run(
    prog: &ExampleProgram,
    entry: Entry,
    ex: &Example,
    sources: &SourceMap,
    err: &mut dyn Write,
    failures: &mut Vec<String>,
) {
    let checked = &prog.checked;
    let Some(program) = checked.program.as_ref() else {
        return;
    };
    let root = match entry {
        Entry::Do(id) | Entry::Main(id) => id,
    };
    let end_line = |s: Span| {
        sources
            .file(s.file)
            .line_index((s.end as usize).saturating_sub(1).max(s.start as usize))
    };
    let capture = Capture::default();
    let mut out = capture.clone();
    let mut interp = Interp::new(program, &mut out, err).checking_texts();

    // #example_define_order: the defines it uses, in the program's order
    for d in checked.deps.order_for(&[Owner::Item(root)]) {
        if d == root {
            continue;
        }
        if let Err(f) = interp.define(d) {
            failures.push(format!(
                "{}: a define this example uses failed before its first line\n{}",
                at(sources, ex.entry),
                f.render(sources)
            ));
            return;
        }
    }

    // each item's span and type, and the output each item wrote
    let items: Vec<&Expr> = match entry {
        Entry::Do(id) => do_items(program, id),
        Entry::Main(_) => Vec::new(),
    };
    // what the defines printed is no item's output
    let mut marks = vec![capture.len()];
    let result: Result<Value, (usize, Failure)> = match entry {
        Entry::Do(id) => {
            let mut after = |_k: usize| marks.push(capture.len());
            interp.run_do(id, &mut after)
        }
        // its value is evaluated here, after the marks: what that prints is
        // main's too (#outcome_placement)
        Entry::Main(id) => interp
            .run_main(id)
            .map(|()| Value::Unit)
            .map_err(|f| (0, f)),
    };
    marks.push(capture.len());
    // #returns_as_text: the last item's value as text, which may run its
    // type's own Canonical impl. What that prints is no item's output.
    let returns = ex
        .outcomes
        .iter()
        .any(|o| matches!(o.kind, OutcomeKind::Returns(_)));
    let returned = match (&result, items.last()) {
        (Ok(v), Some(item)) if returns => {
            Some(text::canonical(&mut interp, v, &item.ty, false, item.span))
        }
        _ => None,
    };
    drop(interp);

    // the line each item ends on; an example:'s one item is its main
    let item_lines: Vec<usize> = match entry {
        Entry::Do(_) => items.iter().map(|e| end_line(e.span)).collect(),
        Entry::Main(_) => ex
            .code
            .spans()
            .last()
            .map(|&s| end_line(s))
            .into_iter()
            .collect(),
    };
    let ran = match &result {
        Ok(_) => item_lines.len(),
        Err((k, _)) => k + 1,
    };
    let last = item_lines.len().saturating_sub(1);

    for o in &ex.outcomes {
        let line = |s: Span| at(sources, s);
        match &o.kind {
            OutcomeKind::Prints(want) => {
                // #prints_check: all of the item's output, line by line
                let Some(k) = item_lines.iter().position(|&l| l == o.line) else {
                    continue;
                };
                if k >= ran {
                    continue; // never ran; the panic before it is reported
                }
                let got = capture.lines(marks[k], marks[k + 1]);
                if &got != want {
                    failures.push(format!(
                        "{}: prints:\n{}",
                        line(o.span),
                        text::listing(&want.join("\n"), &got.join("\n"))
                    ));
                }
            }
            OutcomeKind::Returns(want) => {
                // #returns_as_text
                let Some(got) = &returned else { continue };
                match got {
                    Ok(got) if same_tokens(want, got) => {}
                    Ok(got) => failures.push(format!(
                        "{}: returns:\n{}",
                        line(o.span),
                        text::listing(want, got)
                    )),
                    Err(f) => failures.push(format!(
                        "{}: returns: the value cannot be written as text\n{}",
                        line(o.span),
                        f.render(sources)
                    )),
                }
            }
            OutcomeKind::Panics(want) => match &result {
                Ok(_) => failures.push(format!(
                    "{}: panics: {want}, but the example ended without a panic",
                    line(o.span)
                )),
                Err((k, f)) => {
                    if *k != last || f.kind() != Some(want.as_str()) {
                        failures.push(format!(
                            "{}: panics: {want}, but\n{}",
                            line(o.span),
                            f.render(sources)
                        ));
                    }
                }
            },
            _ => {}
        }
    }
    // #example_checking: a panic that no panics: states fails the example,
    // at the line of the item that panicked, and so does canonical text that
    // fails its check (#canonical_text_checks)
    if let Err((k, f)) = &result {
        let stated = ex
            .outcomes
            .iter()
            .any(|o| matches!(o.kind, OutcomeKind::Panics(_)));
        if !stated {
            let item_line = match entry {
                Entry::Do(_) => items.get(*k).map(|e| e.span),
                Entry::Main(_) => ex.code.spans().last().copied(),
            };
            let where_ = item_line.map_or_else(|| at(sources, ex.entry), |s| at(sources, s));
            let what = match f {
                Failure::Text { .. } => "made canonical text that fails its check",
                _ => "stopped with a panic no panics: states",
            };
            failures.push(format!(
                "{where_}: the example {what}\n{}",
                f.render(sources)
            ));
        }
    }
}

/// The items of the do an `example main:`'s main runs.
fn do_items(program: &Program, item: ItemId) -> Vec<&Expr> {
    match program.globals.get(&item) {
        Some(Expr {
            kind: ExprKind::Do(xs),
            ..
        }) => xs.iter().collect(),
        Some(e) => vec![e],
        None => Vec::new(),
    }
}
