//! Attaching doc comments and lint commands to the items they document
//! (`#doc_attachment`, `#lint_command_form`).
//!
//! Docs are kept with their spans on the item below them; they are read in
//! the step on doc examples. Lint commands are kept the same way, and not
//! read: the interpreter runs no lints.

use std::collections::{HashMap, HashSet};

use crate::ast::{Docs, Item, ItemKind};
use crate::diag::{Diagnostic, category};
use crate::source::{line_index, line_starts};
use crate::token::{Comment, CommentKind, Token};

/// Something a doc can attach to (`#lint_items`).
struct Target<'a> {
    docs: &'a mut Docs,
    start: u32,
    end: u32,
    /// A field or variant, which a doc may trail (`#doc_in_place`).
    may_trail: bool,
}

/// Attaches each `;:` and `;!` comment to its item, and returns the module's
/// own `;::` and `;!!` comments.
pub(crate) fn attach(
    text: &str,
    tokens: &[Token],
    comments: Vec<Comment>,
    items: &mut [Item],
    diags: &mut Vec<Diagnostic>,
) -> (Vec<Comment>, Vec<Comment>) {
    let starts = line_starts(text);
    let line_of = |offset: u32| line_index(&starts, offset as usize);

    let mut first_on_line: HashMap<usize, u32> = HashMap::new();
    let mut code_lines: HashSet<usize> = HashSet::new();
    for tok in tokens {
        let line = line_of(tok.span.start);
        first_on_line.entry(line).or_insert(tok.span.start);
        code_lines.insert(line);
    }
    let first_form = items.first().map(|item| item.span.start);

    let mut targets = Vec::new();
    for item in items.iter_mut() {
        collect_targets(item, &mut targets);
    }

    // A target can take a doc in place only when it starts its line.
    let starts_line = |t: &Target| first_on_line.get(&line_of(t.start)) == Some(&t.start);
    let eligible: Vec<bool> = targets.iter().map(starts_line).collect();

    // Comments alone on their line, by line.
    let alone: HashMap<usize, usize> = comments
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.trailing)
        .map(|(i, c)| (c.line as usize, i))
        .collect();
    let is_item_comment = |c: &Comment| matches!(c.kind, CommentKind::Doc | CommentKind::Lint);
    let mut claimed = vec![false; comments.len()];
    let mut attached: Vec<Vec<usize>> = vec![Vec::new(); targets.len()];

    // Trailing docs first: a doc that trails a field or variant, and the
    // ;: lines below it in the same column (#doc_in_place, #doc_columns).
    for (i, c) in comments.iter().enumerate() {
        if !c.trailing || !is_item_comment(c) {
            continue;
        }
        let line = c.line as usize;
        let target = (0..targets.len())
            .filter(|&t| eligible[t] && targets[t].may_trail && line_of(targets[t].end - 1) == line)
            .min_by_key(|&t| line_of(targets[t].start) != line);
        let Some(t) = target else { continue };
        claimed[i] = true;
        attached[t].push(i);
        let mut next = line + 1;
        while let Some(&j) = alone.get(&next) {
            let below = &comments[j];
            if !is_item_comment(below) || below.column != c.column || code_lines.contains(&next) {
                break;
            }
            claimed[j] = true;
            attached[t].push(j);
            next += 1;
        }
    }

    // Then docs above: the ;: and ;! lines directly above the line an item
    // starts (#doc_above_declaration).
    for t in 0..targets.len() {
        if !eligible[t] {
            continue;
        }
        let mut line = line_of(targets[t].start);
        let mut above = Vec::new();
        while line > 0 {
            line -= 1;
            match alone.get(&line) {
                Some(&j) if !claimed[j] && is_item_comment(&comments[j]) => above.push(j),
                _ => break,
            }
        }
        above.reverse();
        for &j in &above {
            claimed[j] = true;
        }
        attached[t].splice(0..0, above);
    }

    for (t, found) in attached.into_iter().enumerate() {
        let mut seen_lint = false;
        for j in found {
            let c = comments[j].clone();
            match c.kind {
                CommentKind::Lint => {
                    seen_lint = true;
                    targets[t].docs.lints.push(c);
                }
                _ => {
                    if seen_lint {
                        // #lint_after_doc
                        diags.push(Diagnostic::error(
                            category::DOC,
                            c.span,
                            "a ;: line comes before the ;! lines of its item",
                        ));
                    }
                    targets[t].docs.doc.push(c);
                }
            }
        }
    }

    let mut module_doc = Vec::new();
    let mut module_lints = Vec::new();
    for (i, c) in comments.into_iter().enumerate() {
        match c.kind {
            CommentKind::Doc | CommentKind::Lint if !claimed[i] => {
                let what = if c.kind == CommentKind::Doc {
                    "doc"
                } else {
                    "lint command"
                };
                let message = if c.trailing {
                    format!("a {what} may only trail a field or a variant")
                } else {
                    format!(
                        "this {what} documents nothing: it must sit directly above a define, struct, enum, type, trait or impl, or an entry or field in one"
                    )
                };
                // #doc_documents_nothing, #lint_items
                diags.push(Diagnostic::error(category::DOC, c.span, message));
            }
            CommentKind::ModuleDoc => module_doc.push(c),
            CommentKind::ModuleLint => {
                if first_form.is_some_and(|start| c.span.start > start) {
                    // #module_lint_commands
                    diags.push(Diagnostic::error(
                        category::DOC,
                        c.span,
                        "a ;!! comes before the module's first form",
                    ));
                }
                module_lints.push(c);
            }
            _ => {}
        }
    }
    (module_doc, module_lints)
}

fn collect_targets<'a>(item: &'a mut Item, targets: &mut Vec<Target<'a>>) {
    let Item { kind, span, docs } = item;
    let target = |docs, span: crate::source::Span, may_trail| Target {
        docs,
        start: span.start,
        end: span.end,
        may_trail,
    };
    match kind {
        ItemKind::Expr(_) | ItemKind::Mod { .. } | ItemKind::Export(_) => return,
        ItemKind::Struct {
            fields: Some(fields),
            ..
        } => {
            for field in &mut fields.params {
                targets.push(target(&mut field.docs, field.span, true));
            }
        }
        ItemKind::Enum { variants, .. } => {
            for variant in variants {
                if let Some(fields) = &mut variant.fields {
                    for field in &mut fields.params {
                        targets.push(target(&mut field.docs, field.span, true));
                    }
                }
                targets.push(target(&mut variant.docs, variant.span, true));
            }
        }
        ItemKind::Trait { entries, .. } => {
            for entry in entries {
                targets.push(target(&mut entry.docs, entry.span, false));
            }
        }
        ItemKind::Impl { entries, .. } => {
            for entry in entries {
                targets.push(target(&mut entry.docs, entry.span, false));
            }
        }
        _ => {}
    }
    targets.push(target(docs, *span, false));
}
