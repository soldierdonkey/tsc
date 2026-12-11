# Contributor docs

Docs for contributors and agents working on the spec and its tools. Rules:
[AGENTS.md](../AGENTS.md).

- **[area-map.md](area-map.md):** every path in the repo and every part of
  the spec, grouped by area, with the extension files that depend on each
  area. Start here to find what a change touches.
- **[TODO.md](TODO.md):** open multi-step work, with date added and
  progress. Each todo's plan, and any design notes, live in `todo/`;
  workflow and writing rules in [todo/README.md](todo/README.md).
- **[roadmap.md](roadmap.md):** the planned order of work, milestone by
  milestone, with what each needs, settles and builds.
- **`audits/`:** research notes and analyses that are not a todo.

## Area index

One row per area. Name = commit prefix = todo filename prefix. Rows are in
reading order, which is also the reading order of the spec files. The Spec
column gives the id of the section each area's spec file opens with. Paths,
each area's open questions (`#open_questions`), and the extension files
that depend on each area are in [area-map.md](area-map.md).

| Area | Spec | Main path |
| --- | --- | --- |
| conventions | `#conventions` | `spec/conventions.tscd` |
| lexical | `#lexical` | `spec/lexical.tscd` |
| grammar | `#grammar` | `spec/grammar.tscd` |
| types | `#types` | `spec/types.tscd` |
| declarations | `#declarations` | `spec/declarations.tscd` |
| doc-comments | `#doc_comments` | `spec/doc-comments.tscd` |
| lints | `#lint_commands` | `spec/lints.tscd`, `tools/vscode-tsc/lints.js` |
| expressions | `#expressions` | `spec/expressions.tscd` |
| patterns | `#patterns` | `spec/patterns.tscd` |
| generics | `#generics` | `spec/generics.tscd` |
| traits | `#traits` | `spec/traits.tscd` |
| value-parameters | `#value_parameters` | `spec/value-parameters.tscd` |
| builtins | `#builtins` | `spec/builtins.tscd`, `std/prelude.tsc` |
| canonical-text | `#canonical_text` | `spec/canonical-text.tscd` |
| programs | `#programs` | `spec/programs.tscd` |
| macros | none yet (open question `#open_macros`) | `docs/todo/macros-macro-tokens.md` |
| examples | none | `examples/` |
| compiler | none | `compiler/` |
| vscode-tsc | none | `tools/vscode-tsc/` |
| repo | none | `README.md`, `AGENTS.md`, `docs/` |
