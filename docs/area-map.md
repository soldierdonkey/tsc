# Area map

Every path in this repo, and every part of the spec, grouped by area. Each
area name (kebab-case) is the name to use for its commit prefix and its todo
filenames. See [AGENTS.md](../AGENTS.md). The short index is in
[README.md](README.md#area-index).

Paths are repo-relative. `spec` = `typed_symbolic_code.tsc`, and a number is
a section of it. `ext/` = `tools/vscode-tsc/`.

---

## The spec

Section 11 holds the open questions, grouped by spec section rather than by
area; the table points to each area's items. Section 11.9 lists the
`hypothetical:` examples of every area.

| Area | Spec sections | Open questions | Extension files that depend on it |
| --- | --- | --- | --- |
| conventions | 0: headers and numbering, grammar notation, example annotations, reasons | none | `ext/build-grammar.js` (header, rule, rule-tag, reference, id, outcome, `why:` and grammar-notation scopes); `ext/extension.js` (header folding, 0.1.1); `ext/refs.js` (how ids are defined and cited); `ext/whitespace.js` (skips grammar notation and examples whose outcome has a rule tag) |
| lexical | 1: comments, tokens and whitespace, literals, naming, layout | 11.1, 11.5.4 | `ext/build-grammar.js` (comment kinds, literal syntax); `ext/whitespace.js` (the checks of 1.2 and 1.5, its own lexer); `ext/lints.js` (`long_identifier`, 1.4.5); `ext/extension.js` (which comments are headers); `ext/language-configuration.json` (comment and bracket characters); `ext/test/` |
| grammar | 2: token classes, keywords, punctuation, delimiters, categories, worked breakdowns | 11.2 | `ext/build-grammar.js` (`KEYWORDS`, delimiters, `CATEGORIES`); `ext/whitespace.js` (list-index dots, bar pairing, skips 2.6 breakdowns) |
| types | 3: primitive types, Unit and Never, function types, List, Array, Map, Option and Result, Box, Pair | 11.3 | `ext/build-grammar.js` (primitive and built-in type lists) |
| declarations | 4.1–4.5, 4.8: bindings and scope, define, let, struct, enum, type aliases | 11.4 | `ext/build-grammar.js` (define, let, struct, enum and type forms); `ext/whitespace.js` (`..` field copy, 4.4.4) |
| doc-comments | 4.6 | 11.1.1 | `ext/build-grammar.js` (doc entry words, code spans, outcome words, example code); `ext/whitespace.js` and `ext/lints.js` (doc examples checked as code of their own) |
| lints | 4.7: lint commands, the lints | 11.1.2, 11.8.8 | `ext/lints.js` (checked lints and lint commands); `ext/build-grammar.js` (lint command levels); `ext/package.json` (`tsc.lints.enable`) |
| expressions | 5: literals, calls, do, fn, if, when and unless, match, loop, recur, for | 11.5 | `ext/build-grammar.js` (fn form, named arguments, `@` in signatures); `ext/whitespace.js` (`=>` alignment in match) |
| patterns | 6: wildcard, identifiers, literals, constructor, list and array, box, whole-value binding, pins | 11.6 | `ext/build-grammar.js` (`^` pins, `@`, `_`); `ext/whitespace.js` (`..` in list patterns) |
| generics | 7.1–7.4: type parameters, generic structs and enums, generic functions, type arguments | 11.7 | `ext/build-grammar.js` (`forall` lists, type headers, applied types) |
| traits | 7.5 | 11.7 | `ext/build-grammar.js` (trait and impl forms, `given`, bounds, method entries) |
| value-parameters | 7.6 | 11.3.7 | none |
| builtins | 8.1–8.9: functions and special forms, arithmetic, comparison, boolean logic, bitwise, casting, lists and arrays, boxes, output and failure | 11.3.1, 11.7 | `ext/build-grammar.js` (`SPECIAL_FORMS`, `BUILTINS`, `OPERATORS`, `ParseError`) |
| canonical-text | 8.10 | 11.7.3 | `ext/build-grammar.js` (`canonical`, `canonical_of`) |
| programs | 9: main, memory, modules and files, mod, visibility, export, sugar, tests, builds | 11.8 | `ext/build-grammar.js` (mod form, module paths) |
| macros | none yet (9.7 says macros are planned) | 11.8.4 | none |
| examples | 10: fizzbuzz, summing a list, shapes, parsing with Result, functions as values | none | none (checked like any other code) |

## Tooling and repo files

| Area | Path | What it is |
| --- | --- | --- |
| vscode-tsc | `ext/build-grammar.js` | Word lists (keywords, special forms, built-ins, types, categories, lint levels) and the generator of the TextMate grammars. Run `node build-grammar.js`. |
| vscode-tsc | `ext/syntaxes/tsc.tmLanguage.json`, `ext/syntaxes/tscd.tmLanguage.json` | The generated grammars, for programs (`.tsc`) and spec documents (`.tscd`). Never edited by hand. |
| vscode-tsc | `ext/extension.js` | Entry point: folding, diagnostics, quick fixes, Format Document, the Fix All Whitespace command, and go to definition, hover, references, rename and workspace symbols for `#<id>`s. |
| vscode-tsc | `ext/refs.js`, `ext/test/refs.test.js`, `ext/check-refs.js`, `ext/rename-ids.js` | Where each `#<id>` is defined and cited, the check for unknown and duplicate ids, and renaming, with no VS Code dependency; its tests; the command-line check and rename over the repo. |
| vscode-tsc | `ext/whitespace.js`, `ext/test/whitespace.test.js` | Whitespace checks and fixes, with no VS Code dependency. |
| vscode-tsc | `ext/lints.js`, `ext/test/lints.test.js` | Lints and lint commands, with no VS Code dependency. |
| vscode-tsc | `ext/package.json`, `ext/language-configuration.json`, `ext/README.md` | Manifest and settings, brackets and comments, user docs. |
| vscode-tsc | `.vscode/settings.json` | Workspace token colours for the bound, header and applied type scopes. |
| repo | `README.md`, `AGENTS.md`, `CLAUDE.md` | Overview, contributor rules, and the Claude Code pointer to AGENTS.md. |
| repo | `docs/README.md`, `docs/area-map.md` | The docs index with the area index, and this map. |
| repo | `docs/TODO.md`, `docs/todo/README.md`, `docs/todo/_template.md` | The todo index, workflow and template. |
| repo | `.gitignore`, `.claude/settings.json` | Ignored files; Claude Code permissions. |

## Todos and audits

Open todos are listed in [TODO.md](TODO.md), each in
`docs/todo/<area>-<slug>.md`. Audits:

| Area | Path | What it is |
| --- | --- | --- |
| programs | `docs/audits/interpreter-prerequisites.md` | What shapes an interpreter: a type pass before evaluation, hard-coded built-in traits, unsettled automatic impls. |
