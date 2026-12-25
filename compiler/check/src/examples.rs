//! Checking doc examples (`#example_checking`): each example is a program
//! of its own, its module with its code added (`#example_scope`), and is
//! checked as a whole program is. Then its `error:` outcomes
//! (`#errors_stated`) and its `type:` and `name : T` outcomes
//! (`#type_outcomes`) are compared with what the check found.
//!
//! An `example main:` adds a main whose value is a do of its lines. That
//! main is hidden: no name reaches it, so the module's own main is still in
//! scope. An `example:` adds its items, with the module's main taken out.
//! Each type an outcome states is added as a hidden alias, so it is
//! resolved and expanded in the module's scope like any written type.
//!
//! The example's main is a define whose value is the do, not a fn: its
//! type is not known before it is checked, since the last item may have
//! any type (`#example_kinds`). Running it evaluates the do's items one by
//! one, after the defines it uses (`#example_define_order`).
//!
//! The interpreter runs no lints, so `warning:` outcomes are left
//! unchecked (Temporary choices, in compiler/README.md).

use syntax::ast::{Expr as AstExpr, ExprKind as AstExprKind, Ident, Item, ItemKind, TypeHeader};
use syntax::diag::category;
use syntax::examples::{Code, Example, OutcomeKind};
use syntax::{Diagnostic, Project, Span};

use crate::Checked;
use crate::ir::{Expr, ExprKind};
use crate::resolve::{ItemId, ModuleId};
use crate::ty::{self, Ty};

/// What running an example runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// The hidden define whose value is the do of an `example main:`.
    Do(ItemId),
    /// The main an `example:` defines.
    Main(ItemId),
}

/// An example's program, checked.
pub struct ExampleProgram {
    pub checked: Checked,
    /// What running the example runs. None when it is never run: it is a
    /// compile example, states an error, failed its check, or is an
    /// `example:` with no main (`#example_kinds`).
    pub entry: Option<Entry>,
    /// What checking found wrong: an error that no `error:` states, an
    /// outcome that did not happen, or an outcome where it may not go.
    pub failures: Vec<Diagnostic>,
    /// The outcomes left unchecked: each `warning:`, since the interpreter
    /// runs no lints. A temporary choice, in compiler/README.md.
    pub unchecked: Vec<Span>,
}

/// The name the hidden main of an `example main:` takes: a closure in it
/// has the path `m::main::fn.0` (`#example_fn_path`).
const EXAMPLE_MAIN: &str = "main";

/// Checks the project itself, which `tsym test` does beside its examples
/// (`#project_errors_tested`): the program of an example can leave out an
/// error of the project, such as one in the main that an `example:` does
/// without (`#example_scope`).
///
/// Temporary choice: as in the program of an example, no main is required,
/// since a project with no main is open (`#open_project_root`).
pub fn check_project(project: &Project) -> Checked {
    crate::check(&Project {
        dir: project.dir.clone(),
        sources: project.sources.clone(),
        modules: project.modules.clone(),
        diagnostics: project.diagnostics.clone(),
        example: Some(0),
    })
}

/// Builds and checks the program of an example of module `module`, and
/// checks the outcomes that checking decides.
pub fn check_example(project: &Project, module: usize, ex: &Example) -> ExampleProgram {
    let mut modules = project.modules.clone();
    let m = &mut modules[module];
    if !ex.kind.is_main()
        && let Some(i) = m
            .items
            .iter()
            .position(|it| matches!(&it.kind, ItemKind::Define { name, .. } if name.name == "main"))
    {
        // #example_scope: in an example:, the module's main is not in scope
        m.items.remove(i);
    }
    let mut entry_index = None;
    match &ex.code {
        Code::Values(vs) => {
            let span = match (vs.first(), vs.last()) {
                (Some(a), Some(b)) => a.span.to(b.span),
                _ => ex.entry,
            };
            entry_index = Some(m.items.len());
            m.hidden.push(m.items.len());
            m.items.push(Item {
                kind: ItemKind::Define {
                    name: Ident {
                        name: EXAMPLE_MAIN.into(),
                        span: ex.entry,
                    },
                    ty: None,
                    value: AstExpr {
                        kind: AstExprKind::Do(vs.clone()),
                        // written by no one, so no bracket to check
                        // (#parens_vs_braces): its last item may be a
                        // function, and its value is dropped
                        bracket: None,
                        span,
                    },
                },
                span,
                docs: Default::default(),
            });
        }
        Code::Items(items) => m.items.extend(items.iter().cloned()),
    }
    // each stated type, as a hidden alias
    let mut stated = Vec::new();
    for (k, o) in ex.outcomes.iter().enumerate() {
        let (OutcomeKind::Type(Some(t)) | OutcomeKind::Binds(_, Some(t))) = &o.kind else {
            continue;
        };
        stated.push((k, m.items.len()));
        m.hidden.push(m.items.len());
        m.items.push(Item {
            kind: ItemKind::Alias {
                header: TypeHeader {
                    name: Ident {
                        name: "type".into(),
                        span: t.span,
                    },
                    params: Vec::new(),
                    bracketed: false,
                    span: t.span,
                },
                ty: t.clone(),
            },
            span: t.span,
            docs: Default::default(),
        });
    }
    // what was wrong with the text of the example, and with the project's
    let mut diagnostics = ex.code_errors.clone();
    diagnostics.extend(project.diagnostics.iter().cloned());
    let program = Project {
        dir: project.dir.clone(),
        sources: project.sources.clone(),
        modules,
        diagnostics,
        example: Some(module),
    };
    let mid = ModuleId(module as u32);
    // the text of a returns: runs the value's Canonical impls, so the
    // defines they read come first (#example_define_order)
    let returned = ex
        .outcomes
        .iter()
        .any(|o| matches!(o.kind, OutcomeKind::Returns(_)));
    let checked = crate::check_with(
        &program,
        entry_index.filter(|_| returned).map(|index| (mid, index)),
    );
    let file = program.modules[module].file;
    let line_of = |s: Span| program.sources.file(s.file).line_index(s.start as usize);
    let end_line = |s: Span| {
        program
            .sources
            .file(s.file)
            .line_index((s.end as usize).saturating_sub(1).max(s.start as usize))
    };

    let mut failures: Vec<Diagnostic> = ex.outcome_errors.clone();
    let mut unchecked = Vec::new();
    if matches!(&ex.code, Code::Values(vs) if vs.is_empty())
        || matches!(&ex.code, Code::Items(is) if is.is_empty())
    {
        // #no_empty_entries
        failures.push(Diagnostic::error(
            category::DOC,
            ex.entry,
            "an example needs at least one line of code",
        ));
    }

    // #errors_stated: every error on a line whose error: states it, and
    // every error: met by an error on its line
    let errors: Vec<&Diagnostic> = checked
        .diagnostics
        .iter()
        .filter(|d| d.is_error())
        .collect();
    let stated_errors: Vec<(usize, &str, Span)> = ex
        .outcomes
        .iter()
        .filter_map(|o| match &o.kind {
            OutcomeKind::Error(c) => Some((o.line, c.as_str(), o.span)),
            _ => None,
        })
        .collect();
    for d in &errors {
        let line = line_of(d.span);
        let ok = d.span.file == file
            && stated_errors
                .iter()
                .any(|&(l, c, _)| l == line && c == d.category);
        if !ok {
            failures.push((*d).clone());
        }
    }
    for &(line, c, span) in &stated_errors {
        let met = errors
            .iter()
            .any(|d| d.span.file == file && line_of(d.span) == line && d.category == c);
        if !met {
            failures.push(Diagnostic::error(
                category::DOC,
                span,
                format!("error: {c} does not happen on this line"),
            ));
        }
    }

    // #type_outcomes
    let res = &checked.res;
    let typed = &checked.typed;
    let item_of = |index: usize| res.item_of.get(&(mid, index)).copied();
    let do_items: Vec<&Expr> = match entry_index
        .and_then(item_of)
        .and_then(|id| typed.define_values.get(&id))
    {
        Some(Expr {
            kind: ExprKind::Do(items),
            ..
        }) => items.iter().collect(),
        Some(e) => vec![e],
        None => Vec::new(),
    };
    let code_items: Vec<(usize, &Item)> = match &ex.code {
        Code::Items(items) => {
            let first = program.modules[module].items.len() - stated.len() - items.len();
            items
                .iter()
                .enumerate()
                .map(|(k, it)| (first + k, it))
                .collect()
        }
        Code::Values(_) => Vec::new(),
    };
    for (k, alias_index) in stated {
        let o = &ex.outcomes[k];
        let Some(want) = item_of(alias_index).and_then(|id| typed.alias_types.get(&id)) else {
            continue; // the stated type has an error of its own, reported
        };
        // the item that ends on the outcome's line
        let found: Result<Ty, String> = if ex.kind.is_main() {
            match do_items.iter().find(|e| end_line(e.span) == o.line) {
                None => Err("no item ends on this line".into()),
                Some(e) => match (&o.kind, &e.kind) {
                    (OutcomeKind::Type(_), _) => Ok(e.ty.clone()),
                    (
                        OutcomeKind::Binds(name, _),
                        ExprKind::Let {
                            local: Some(l),
                            value,
                        },
                    ) if &res.local(*l).name == name => Ok(value.ty.clone()),
                    (OutcomeKind::Binds(name, _), _) => {
                        Err(format!("the item on this line binds no {name}"))
                    }
                    _ => continue,
                },
            }
        } else {
            let define = code_items.iter().find_map(|&(index, it)| match &it.kind {
                ItemKind::Define { name, .. } if end_line(it.span) == o.line => {
                    Some((index, name.name.as_str()))
                }
                _ => None,
            });
            match (define, &o.kind) {
                (None, _) => Err("no define ends on this line".into()),
                (Some((_, n)), OutcomeKind::Binds(name, _)) if n != name => {
                    Err(format!("the define on this line binds {n}, not {name}"))
                }
                (Some((index, _)), _) => {
                    match item_of(index).and_then(|id| typed.define_types.get(&id)) {
                        Some(t) => Ok(t.clone()),
                        None => continue, // its error is reported
                    }
                }
            }
        };
        match found {
            Ok(t) if t.has_error() || ty::same(&t, want, &typed.traits) => {}
            Ok(t) => failures.push(Diagnostic::error(
                category::DOC,
                o.span,
                format!(
                    "{} {}: the item is a {}",
                    o.kind.word(),
                    typed.show(res, want),
                    typed.show(res, &t)
                ),
            )),
            Err(why) => failures.push(Diagnostic::error(
                category::DOC,
                o.span,
                format!("{}: {why}", o.kind.word()),
            )),
        }
    }
    for o in &ex.outcomes {
        if let OutcomeKind::Warning(_) = o.kind {
            unchecked.push(o.span);
        }
    }

    let runs =
        ex.kind.runs() && !ex.states_error() && failures.is_empty() && checked.program.is_some();
    let entry = if !runs {
        None
    } else if ex.kind.is_main() {
        entry_index.and_then(item_of).map(Entry::Do)
    } else {
        // #example_kinds: an example: that defines no main is never run
        res.define(mid, "main").map(Entry::Main)
    };
    ExampleProgram {
        checked,
        entry,
        failures,
        unchecked,
    }
}
