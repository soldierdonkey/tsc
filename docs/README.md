# Contributor docs

Docs for contributors and agents working on the spec and its tools. Rules:
[AGENTS.md](../AGENTS.md).

- **[area-map.md](area-map.md):** every path in the repo and every part of
  the spec, grouped by area, with the extension files that depend on each
  area. Start here to find what a change touches.
- **[TODO.md](TODO.md):** open multi-step work, with date added and
  progress. Each todo's plan, and any design notes, live in `todo/`;
  workflow and writing rules in [todo/README.md](todo/README.md).
- **`audits/`:** research notes and analyses that are not a todo, such as
  [audits/interpreter-prerequisites.md](audits/interpreter-prerequisites.md).

## Area index

One row per area. Name = commit prefix = todo filename prefix. Rows are in
reading order. The Spec column gives the ids of each area's sections and
entries in `typed_symbolic_code.tsc`. Paths, each area's open questions
(`#open_questions`), and the extension files
that depend on each area are in [area-map.md](area-map.md).

| Area | Spec | Main path |
| --- | --- | --- |
| conventions | `#conventions` | `typed_symbolic_code.tsc` |
| lexical | `#lexical` | `typed_symbolic_code.tsc` |
| grammar | `#grammar` | `typed_symbolic_code.tsc` |
| types | `#types` | `typed_symbolic_code.tsc` |
| declarations | `#bindings_and_scope`, `#define`, `#let`, `#struct`, `#enum`, `#type_aliases` | `typed_symbolic_code.tsc` |
| doc-comments | `#doc_comments` | `typed_symbolic_code.tsc` |
| lints | `#lint_commands` | `typed_symbolic_code.tsc`, `tools/vscode-tsc/lints.js` |
| expressions | `#expressions` | `typed_symbolic_code.tsc` |
| patterns | `#patterns` | `typed_symbolic_code.tsc` |
| generics | `#type_parameters`, `#generic_types`, `#generic_functions`, `#type_arguments` | `typed_symbolic_code.tsc` |
| traits | `#traits` | `typed_symbolic_code.tsc` |
| value-parameters | `#value_parameters` | `typed_symbolic_code.tsc` |
| builtins | `#builtins`, all but `#canonical_text` | `typed_symbolic_code.tsc` |
| canonical-text | `#canonical_text` | `typed_symbolic_code.tsc` |
| programs | `#programs` | `typed_symbolic_code.tsc` |
| macros | none yet (open question `#open_macros`) | `docs/todo/macros-macro-tokens.md` |
| examples | `#example_programs` | `typed_symbolic_code.tsc` |
| vscode-tsc | none | `tools/vscode-tsc/` |
| repo | none | `README.md`, `AGENTS.md`, `docs/` |
