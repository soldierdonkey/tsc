//! Name resolution, the dependency pass (`#define_dependencies`), the
//! type pass (`#settled_by_arguments`), the growth check
//! (`#no_growing_recursion`), monomorphization (`#monomorphization`) and the
//! typed IR that codegen and the evaluator read.
//!
//! Part of the front end shared with the compiler: kept when the
//! interpreter is retired.

pub mod builtins;
pub mod deps;
pub mod examples;
pub mod growth;
pub mod ir;
pub mod mono;
pub mod prelude;
pub mod resolve;
pub mod ty;
pub mod typeck;

pub use deps::{Dependencies, Node};
pub use mono::Program;
pub use resolve::{ItemId, ModuleId, Res, Resolution, resolve};
pub use typeck::Typed;

use syntax::{Diagnostic, Project};

/// A project after every pass of the front end.
pub struct Checked {
    pub res: Resolution,
    pub deps: Dependencies,
    pub typed: Typed,
    /// The instances to run; None when the program has errors.
    pub program: Option<Program>,
    /// Every define, in the order they are evaluated
    /// (`#define_evaluation_order`).
    pub order: Vec<ItemId>,
    /// Every diagnostic: loading, resolution, types, then cycles.
    pub diagnostics: Vec<Diagnostic>,
}

impl Checked {
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(Diagnostic::is_error)
    }
}

/// Resolves, type-checks and monomorphizes a loaded project, if no generic
/// fn in it grows (`#no_growing_recursion`), then checks the cycles among
/// its defines and orders them. Method calls reach the dependency pass
/// through monomorphization (`#method_dependencies`), so cycles are checked
/// last.
pub fn check(project: &Project) -> Checked {
    check_with(project, None)
}

/// [`check`], for a doc example with a `returns:`: `returned` is its hidden
/// main, by module and index, whose last item is turned into canonical text
/// (`#returns_as_text`).
///
/// Panics if an error in the program has no report. The type pass is quiet
/// about what an error is part of, so the program would be accepted, and would
/// run without it or crash the evaluator.
pub(crate) fn check_with(project: &Project, returned: Option<(ModuleId, usize)>) -> Checked {
    let res = resolve(project);
    let mut deps = Dependencies::new(project, &res);
    let typed = typeck::check(project, &res);
    let mut diagnostics: Vec<Diagnostic> = project.diagnostics.clone();
    diagnostics.extend(res.diagnostics.iter().cloned());
    diagnostics.extend(typed.diagnostics.iter().cloned());
    let program = if diagnostics.iter().any(Diagnostic::is_error) {
        None
    } else {
        if let Some(span) = typed.first_error {
            let file = &project.sources.file(span.file).name;
            let (line, _) = project.sources.line_col(span);
            panic!("tsc compiler bug: {file}:{line}: an error here has no report");
        }
        // a generic fn that grows would need copies without end
        let graph = growth::graph(&typed, &res);
        let growth = graph.errors(&typed, &res);
        if growth.is_empty() {
            let returned = returned.and_then(|at| res.item_of.get(&at).copied());
            let p = mono::monomorphize(&typed, &res, &graph, &mut deps, returned);
            diagnostics.extend(p.diagnostics.iter().cloned());
            Some(p)
        } else {
            diagnostics.extend(growth);
            None
        }
    };
    let cycles = deps.check(&res);
    let failed = !cycles.is_empty();
    diagnostics.extend(cycles);
    let order = deps.order();
    Checked {
        res,
        deps,
        typed,
        program: if failed { None } else { program },
        order,
        diagnostics,
    }
}
