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
reading order. Spec numbers are sections of `typed_symbolic_code.tsc`.
Paths, each area's open questions in section 11, and the extension files
that depend on each area are in [area-map.md](area-map.md).

| Area | Spec | Main path |
| --- | --- | --- |
| conventions | 0 | `typed_symbolic_code.tsc` |
| lexical | 1 | `typed_symbolic_code.tsc` |
| grammar | 2 | `typed_symbolic_code.tsc` |
| types | 3 | `typed_symbolic_code.tsc` |
| declarations | 4.1–4.5, 4.8 | `typed_symbolic_code.tsc` |
| doc-comments | 4.6 | `typed_symbolic_code.tsc` |
| lints | 4.7 | `typed_symbolic_code.tsc`, `tools/vscode-tsc/lints.js` |
| expressions | 5 | `typed_symbolic_code.tsc` |
| patterns | 6 | `typed_symbolic_code.tsc` |
| generics | 7.1–7.4 | `typed_symbolic_code.tsc` |
| traits | 7.5 | `typed_symbolic_code.tsc` |
| value-parameters | 7.6 | `typed_symbolic_code.tsc` |
| builtins | 8.1–8.9 | `typed_symbolic_code.tsc` |
| canonical-text | 8.10 | `typed_symbolic_code.tsc` |
| programs | 9 | `typed_symbolic_code.tsc` |
| macros | none yet (open question 11.8.4) | `docs/todo/macros-macro-tokens.md` |
| examples | 10 | `typed_symbolic_code.tsc` |
| vscode-tsc | none | `tools/vscode-tsc/` |
| repo | none | `README.md`, `AGENTS.md`, `docs/` |
