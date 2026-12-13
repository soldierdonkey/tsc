# AGENTS.md

Rules for contributors working in this repo. For the project layout see
[README.md](README.md).

**Start with [docs/area-map.md](docs/area-map.md).** It maps every path in
the repo, and every part of the spec, to an area name. Use it to find what
a change touches, including the extension files that depend on each area.
Keep it current: when you add, move or remove files, or add an area, update
the map and the [area index](docs/README.md#area-index) in the same commit.

## Rules

1. **One name per area.** Each area has one kebab-case name, used for its
   commit prefix, its todo filenames and (later) its spec file. The names
   are in the [area index](docs/README.md#area-index). Repo-wide changes
   (README, AGENTS.md, `docs/` layout, moves) use `repo`.
2. **Keep commits small.** One logical change per commit, staging only the
   intended files (`git add <paths>`, never `git add -A`). Prefix the
   message with the area name: `traits: ...`, `vscode-tsc: ...`,
   `repo: ...`. The first line says what changed. The body says why, and
   how it was checked.
3. **Keep the extension and the compiler in sync with the spec.** A spec
   change that adds, renames or removes a keyword, special form, built-in,
   type, doc entry word or lint also updates
   `tools/vscode-tsc/build-grammar.js` (and reruns `node build-grammar.js`)
   in the same commit. One that adds, renames or removes a special form,
   built-in or built-in type also updates `compiler/check/src/builtins.rs`,
   one that changes a built-in trait, its methods or which types implement
   it updates the prelude, `std/prelude.tsc` (and for a new intrinsic
   operation `builtins.rs` and `compiler/eval/src/builtins.rs`), one that
   changes the signature of a built-in that is not a trait method updates
   `compiler/check/src/prelude.rs`, and a keyword also
   updates `Keyword` in `compiler/syntax/src/token.rs` (then rule 5). A change to the layout rules (`#tokens`, `#layout`) or to
   a checked lint (`#lints`) updates `whitespace.js` or `lints.js` and their
   tests. The [area map](docs/area-map.md) lists which extension files
   depend on each area.
4. **Check extension changes.** After touching `tools/vscode-tsc/`, run its
   tests (`node test/whitespace.test.js`, `node test/lints.test.js`,
   `node test/refs.test.js` and `node test/defines.test.js` from that
   folder) and reload the VS Code
   window. Say in the commit body which you did.
5. **Check compiler changes.** After touching `compiler/`, run `cargo
   test` in that folder. Say in the commit body that you did.
6. **Follow the spec's own conventions.** How the spec writes headers,
   rules, references, example outcomes, `why:` and `why?:` lines and
   `hypothetical:` comments is the conventions of the spec,
   `spec/conventions.tscd` (`#conventions`).
   Follow it there; don't restate it elsewhere.
7. **Cite the spec by id, and check the ids.** Every citation of the spec,
   in the spec, the examples or the docs, is an id (`#references`). To
   cite a rule that has no id yet, give it one where it is defined
   (`#headers`). Rename an id with Rename Symbol in VS Code or
   `node tools/vscode-tsc/rename-ids.js old new`, never by hand. After
   touching `spec/`, `examples/` or a doc that cites the spec, run
   `node tools/vscode-tsc/check-refs.js`: it must report nothing.
8. **Put open questions where they fit.** A small question goes in the
   spec's open questions (`#open_questions`) under its area. Design work
   that takes several steps or a set of decisions gets a todo
   ([docs/todo/README.md](docs/todo/README.md)).
9. **Commit once a change works.** When a change works (tests pass, or the
   user confirms it), commit it without waiting to be asked, following
   rule 2. Don't push unless asked.
10. **Assign open questions to the roadmap.** Every open question, in the
    spec (`#open_questions`) or in a todo, has a row in the
    [open questions table](docs/roadmap.md#open-questions) of the roadmap
    naming the milestone that settles it, or saying it is deferred past
    1.0. A todo has one row, which covers its own open questions. When you
    add an open question or a todo, add its row in the same commit, citing
    the question by id (rule 7). When one is settled or removed, remove
    its row.

## Checklist before committing

- [ ] `docs/area-map.md` and the area index current, if files or areas
      changed
- [ ] Extension updated, if the spec change touches its word lists, layout
      rules or lints
- [ ] `std/prelude.tsc`, `builtins.rs`, `prelude.rs` or `Keyword` updated, if
      the spec change touches a built-in name or signature, or a keyword
- [ ] Extension tests run and window reloaded, if the extension changed
- [ ] `cargo test` passes in `compiler/`, if the compiler changed
- [ ] `check-refs.js` reports nothing, if the spec, the examples or a doc
      citing the spec changed
- [ ] Todo steps ticked and `docs/TODO.md` progress updated, if working on
      a todo
- [ ] Open questions table in `docs/roadmap.md` current, if an open
      question was added, settled or removed
- [ ] Only intended files staged; commit is one logical change, prefixed
      with its area

## Conventions

- Commit directly to `main` unless asked otherwise.
- Don't edit `tools/vscode-tsc/syntaxes/tsc.tmLanguage.json` by hand: it is
  generated by `build-grammar.js`.
- Don't change the version in `compiler/Cargo.toml` by hand: `./release.sh
  <version>` changes it, as part of a release
  ([compiler/README.md](compiler/README.md#releases)).
- Extension code goes in `tools/vscode-tsc/`. Checks that do not need VS
  Code live in their own module (`whitespace.js`, `lints.js`) with tests in
  `test/`, so they run with plain Node.
- Contributor docs go in `docs/` ([docs/README.md](docs/README.md)):
  multi-step work in `docs/todo/`, research and analyses in `docs/audits/`.

## Todos

Workflow in [docs/todo/README.md](docs/todo/README.md).

- **Bare todo path given** (e.g. `docs/todo/traits-example-slug.md`): first
  check whether the todo is fleshed out enough to complete (clear steps,
  decisions made, no open questions). If yes, complete it. If no, run
  `/resolve` on it. `/resolve` is a local Claude Code command, not shipped
  with the repo.
