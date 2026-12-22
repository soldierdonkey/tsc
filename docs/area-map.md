# Area map

Every path in this repo, and every part of the spec, grouped by area. Each
area name (kebab-case) is the name to use for its commit prefix and its todo
filenames. See [AGENTS.md](../AGENTS.md). The short index is in
[README.md](README.md#area-index).

Paths are repo-relative. `#<id>` names a section or entry of the spec,
`spec/*.tscd`. `ext/` = `tools/vscode-tsc/`.

---

## The spec

Each area has one spec file, `spec/<area>.tscd`, named in the
[area index](README.md#area-index). Each file ends with its area's open
questions (`#open_questions`), in an entry `#open_<area>` with the area
name in snake_case.

| Area | Spec sections | Open questions | Extension files that depend on it |
| --- | --- | --- | --- |
| conventions | `#conventions`: spec files, headers and ids, grammar notation, example annotations, reasons | `#open_conventions`, `#open_questions` | `ext/build-grammar.js` (header, rule, rule-tag, reference, id, outcome, `why:` and grammar-notation scopes); `ext/extension.js` (header folding, `#header_levels`); `ext/refs.js` (how ids are defined and cited); `ext/whitespace.js` and `ext/lints.js` (in `.tscd` only, skip grammar notation and examples that state their warning or error) |
| lexical | `#lexical`: comments, tokens and whitespace, literals, naming, layout | `#open_lexical` | `ext/build-grammar.js` (comment kinds, literal syntax); `ext/whitespace.js` (the checks of `#tokens` and `#layout`, its own lexer); `ext/lints.js` (`long_identifier`, `#long_identifier`); `ext/extension.js` (which comments are headers); `ext/language-configuration.json` (comment and bracket characters); `ext/test/` |
| grammar | `#grammar`: token classes, keywords, punctuation, delimiters, categories, worked breakdowns | `#open_grammar` | `ext/build-grammar.js` (`KEYWORDS`, delimiters, `CATEGORIES`); `ext/whitespace.js` (list-index dots, bar pairing; in `.tscd` only, skips `#worked_breakdowns` breakdowns) |
| types | `#types`: primitive types, Unit and Never, function types, List, Array, Map, Option and Result, Box, Pair | `#open_types` | `ext/build-grammar.js` (primitive and built-in type lists) |
| declarations | `#declarations`: bindings and scope, define, let, struct, enum, type aliases | `#open_declarations` | `ext/build-grammar.js` (define, let, struct, enum and type forms); `ext/whitespace.js` (`..` field copy, `#copying_fields`); `ext/defines.js` (the define form, read for hovers and signature help) |
| doc-comments | `#doc_comments` | `#open_doc_comments` | `ext/build-grammar.js` (doc entry words, code spans, outcome words, example code); `ext/whitespace.js` and `ext/lints.js` (doc examples checked as code of their own); `ext/defines.js` (doc attachment and entry words, shown in hovers) |
| lints | `#lint_commands`: form and attachment, which command applies, the lints | `#open_lints`, `docs/todo/lints-memory-lints.md` | `ext/lints.js` (checked lints and lint commands); `ext/build-grammar.js` (lint command levels); `ext/package.json` (`tsc.lints.enable`) |
| expressions | `#expressions`: literals, calls, do, fn, if, when and unless, match, loop, recur, for | `#open_expressions` | `ext/build-grammar.js` (fn form, named arguments, `@` in signatures); `ext/defines.js` (fn signatures, defaults, `@`, and positional and named arguments for signature help); `ext/whitespace.js` (`=>` alignment in match) |
| patterns | `#patterns`: wildcard, identifiers, literals, constructor, list and array, box, whole-value binding, pins | `#open_patterns` | `ext/build-grammar.js` (`^` pins, `@`, `_`); `ext/whitespace.js` (`..` in list patterns) |
| generics | `#generics`: type parameters, generic structs and enums, generic functions, type arguments | `#open_generics` | `ext/build-grammar.js` (`forall` lists, type headers, applied types) |
| traits | `#traits` | `#open_traits` | `ext/build-grammar.js` (trait and impl forms, `given`, bounds, method entries); `ext/defines.js` (trait headers and method entries, for hovers and signature help) |
| value-parameters | `#value_parameters` | `#open_value_parameters` | none |
| builtins | `#builtins`: functions and special forms, arithmetic, comparison, boolean logic, bitwise, casting, lists and arrays, boxes, output and failure | `#open_builtins` | `ext/build-grammar.js` (`SPECIAL_FORMS`, `BUILTINS`, `OPERATORS`, `ParseError`); `ext/defines.js` and `ext/extension.js` (read the notation lines and rules of `spec/builtins.tscd` and the prelude's methods, for hovers and signature help) |
| canonical-text | `#canonical_text` | `#open_canonical_text` | `ext/build-grammar.js` (`canonical`, `canonical_of`); `ext/extension.js` (reads `canonical_of`'s notation and rules, for its hover) |
| programs | `#programs`: main, memory, modules and files, mod, visibility, export, sugar, tests, builds | `#open_programs`, `docs/todo/programs-module-structure.md`, `docs/todo/lints-memory-lints.md` | `ext/build-grammar.js` (mod form, module paths); `ext/defines.js` and `ext/extension.js` (mod prefixes and module paths, to find a `prefix::name` define) |
| macros | none yet (`#sugar` says macros are planned) | `docs/todo/macros-macro-tokens.md` (`#open_macros` points to it), `docs/todo/macros-definition-expansion.md` | none |
| examples | `examples/<name>/src/main.tsc`: fizzbuzz, summing_a_list, shapes, parsing_with_result, functions_as_values, matrix_transforms (two modules: `examples/matrix_transforms/src/linalg/matrix.tsc`); `examples/README.md` | none | none (checked like any other code) |

## Tooling and repo files

| Area | Path | What it is |
| --- | --- | --- |
| builtins | `std/prelude.tsc` | The prelude, the module `std::prelude` (`#prelude`): the built-in traits, their methods and their impls for the built-in types, matching `spec/builtins.tscd`. Embedded by `compiler/syntax/src/prelude.rs` and loaded with every project. Later `std::` modules go under `std/` too. |
| compiler | `compiler/Cargo.toml`, `compiler/Cargo.lock`, `compiler/README.md` | The cargo workspace of the Rust toolchain and its lock file. The README says what each crate holds, how to build and test, the interpreter's decisions, and its temporary choices where the spec is open. Run `cargo test` there. |
| compiler | `install-tsym.sh` | For contributors: rebuilds `tsym` from the checkout with `cargo install` and adds cargo's bin folder to the `PATH` in your shell's startup file if it is missing. |
| compiler | `install.sh` | For users: the one-line install (`curl ... \| sh`). Downloads the prebuilt `tsym` of the latest release (or `TSYM_VERSION`) for this machine, checks its checksum, puts it in `~/.local/bin` and adds that to the `PATH`. Its target names match the release workflow's. |
| compiler | `release.sh`, `.github/workflows/release.yml` | Releasing (`compiler/README.md`, Releases): `./release.sh <version>` sets the workspace version, runs `cargo test`, commits, tags `v<version>` and pushes; the workflow, started by the tag, builds `tsym` for each target and publishes the GitHub Release that `install.sh` downloads. |
| compiler | `compiler/syntax/` | The lexer, the parser, project loading, the embedded prelude (`src/prelude.rs`, from `std/prelude.tsc`), and reading doc examples (`src/examples.rs`), with tests in `tests/`. Kept for the compiler. |
| compiler | `compiler/check/` | Name resolution (`src/resolve.rs`), the dependency pass (`src/deps.rs`), the types (`src/ty.rs`), the type pass (`src/typeck/`), the typed IR (`src/ir.rs`), monomorphization (`src/mono.rs`), the check of what grows without end (`src/growth.rs`) and the check of each doc example as a program of its own (`src/examples.rs`), with tests in `tests/`. Kept for the compiler. `src/builtins.rs` lists the built-in names of `#types` and `#builtins`, kept in sync with the spec as the word lists of `ext/build-grammar.js` are, and the intrinsic operations the prelude's impl entries name (`#intrinsic`). `src/prelude.rs` holds the signatures of the built-ins that are not trait methods. |
| compiler | `compiler/eval/` | The provisional interpreter's evaluator, over the typed IR: values (`src/value.rs`), the evaluator (`src/interp.rs`), the built-in functions and the prelude's intrinsic operations (`src/builtins.rs`), number text and parsing (`src/num.rs`), the integers of 128 and 256 bits (`src/bigint.rs`), canonical text (`src/text.rs`) and its layout (`src/layout.rs`), running doc examples (`src/examples.rs`), panics (`src/fail.rs`) and the stack check (`src/stack.rs`), with tests in `tests/`. Deleted when the compiler runs programs. |
| compiler | `compiler/tsym/` | The `tsym` binary: `tsym run` and `tsym test` (`src/main.rs`), and the examples a `tsym test` path names (`src/select.rs`). Its integration test (`tests/cli.rs`) runs the six programs of `examples/` and the small projects of `tests/projects/`. |
| vscode-tsc | `ext/build-grammar.js` | Word lists (keywords, special forms, built-ins, types, categories, lint levels) and the generator of the TextMate grammars. Run `node build-grammar.js`. |
| vscode-tsc | `ext/syntaxes/tsc.tmLanguage.json`, `ext/syntaxes/tscd.tmLanguage.json` | The generated grammars, for programs (`.tsc`) and spec documents (`.tscd`). Never edited by hand. |
| vscode-tsc | `ext/extension.js` | Entry point: folding, diagnostics, quick fixes, Format Document, the Fix All Whitespace command, go to definition, hover, references, rename and workspace symbols for `#<id>`s, and hover and signature help for defines, trait methods and built-ins. |
| vscode-tsc | `ext/defines.js`, `ext/test/defines.test.js` | Top-level defines and trait methods with their signatures and docs, the built-ins a spec document presents, mod prefixes, and the name or call under the cursor, with no VS Code dependency; its tests. |
| vscode-tsc | `ext/refs.js`, `ext/test/refs.test.js`, `ext/check-refs.js`, `ext/rename-ids.js` | Where each `#<id>` is defined and cited, the check for unknown and duplicate ids, and renaming, with no VS Code dependency; its tests; the command-line check and rename over the repo. |
| vscode-tsc | `ext/whitespace.js`, `ext/test/whitespace.test.js` | Whitespace checks and fixes, with no VS Code dependency. |
| vscode-tsc | `ext/lints.js`, `ext/test/lints.test.js` | Lints and lint commands, with no VS Code dependency. |
| vscode-tsc | `ext/package.json`, `ext/language-configuration.json`, `ext/README.md` | Manifest and settings, brackets and comments, user docs. |
| vscode-tsc | `.vscode/settings.json` | Workspace token colours for the bound, header and applied type scopes. |
| repo | `README.md`, `AGENTS.md`, `CLAUDE.md` | Overview, contributor rules, and the Claude Code pointer to AGENTS.md. |
| repo | `docs/README.md`, `docs/area-map.md` | The docs index with the area index, and this map. |
| repo | `docs/TODO.md`, `docs/todo/README.md`, `docs/todo/_template.md` | The todo index, workflow and template. |
| repo | `docs/roadmap.md` | The planned order of work: milestones from the prelude to packages, each with what it needs, settles, builds, and when it is done. |
| repo | `.gitignore`, `.claude/settings.json` | Ignored files; Claude Code permissions. |

## Todos and audits

Open todos are listed in [TODO.md](TODO.md), each in
`docs/todo/<area>-<slug>.md`. There are no audits at present.
