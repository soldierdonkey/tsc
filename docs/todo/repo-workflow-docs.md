# repo-workflow-docs

Give the repo the layout and contributor workflow of the modpack template:
a README, contributor rules in AGENTS.md, an area index, and a todo system
that replaces the loose design notes in `docs/`. Do this before
[repo-spec-ids](repo-spec-ids.md), which uses the area names, the todo
template and the new `tools/vscode-tsc/` path.

- **Area:** `repo`
- **Added:** 2026-12-04
- **Progress:** 12/12

## Decisions

Settled on 2026-12-04. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Model | The modpack template's workflow: README.md, AGENTS.md, CLAUDE.md (`@AGENTS.md`), `docs/README.md` index, `docs/area-map.md`, `docs/TODO.md` + `docs/todo/`, `docs/audits/`. |
| Areas | Areas take the place of the template's features. One kebab-case name per area, used for its spec file (after repo-spec-ids), todo prefix and commit prefix. `general:` is retired; repo-wide changes use `repo:`. |
| Area list | `conventions` (spec 0), `lexical` (1), `grammar` (2), `types` (3), `declarations` (4.1–4.5, 4.8), `doc-comments` (4.6), `lints` (4.7), `expressions` (5), `patterns` (6), `generics` (7.1–7.4), `traits` (7.5), `value-parameters` (7.6), `builtins` (8.1–8.9), `canonical-text` (8.10), `programs` (9), `macros` (none yet), `examples` (10), `vscode-tsc`, `repo`. |
| Macros area | New area `macros` for macro design (11.8.4, 9.7). No spec section yet. The macro tokens notes become `docs/todo/macros-macro-tokens.md`. |
| Area map | Separate `docs/area-map.md`, as the template's `feature-map.md`: every repo path by area, with the extension files that depend on each area. `docs/README.md` keeps a short area index (area \| spec location \| main path) and links the map. |
| Extension location | `vscode-tsc/` moves to `tools/vscode-tsc/`. |
| Design notes | `notes_schema.md` is folded into the todo template and `docs/todo/README.md`. Every todo has Decisions, Steps, Files, Open questions and Notes; a todo with design work adds the design parts. |
| Open questions part | Standard in every todo: after Files, or after Spec changes in a design todo. A todo with none says `None.` |
| Design-part references | Headings only, no `§` numbers. Fixed part headings: `## The model`, `## Reasoning`, `## Spec changes`, `## Open questions`, `## Constraints`. A reference names the heading and links its anchor (`[token tree](#the-token-tree)`); a cited open question gets a bold title (`**b. Nesting**`). |
| Finishing a todo | Move its reasoning into the spec as `why:` lines on the entries it changed, then delete the todo file and its `docs/TODO.md` row in the same commit. Git history keeps the full notes. |
| Interpreter notes | `docs/interpreter_prerequisites.md` becomes the audit `docs/audits/interpreter-prerequisites.md`, keeping only its §2 (what shapes the interpreter). §1 is dropped: it repeats the spec. The opening says the runtime decisions are settled in the spec, with their reasoning in its `why:` lines, in place of the dead link to `runtime_decisions.md` (deleted in 1791d7b). |
| Changelog | None for now. Area commit prefixes make `git log` the record. Revisit when an interpreter has to track spec changes. |
| `/resolve` | Stays a local, untracked command (commit 8671640). AGENTS.md mentions it but the repo does not ship it. |

## Steps

- [x] Housekeeping: add `.DS_Store` to `.gitignore` and untrack the
      tracked `.DS_Store` (`git rm --cached .DS_Store`).
- [x] Move the extension: `git mv vscode-tsc tools/vscode-tsc`. Fix every
      path that names `vscode-tsc/` (extension README, comments, docs).
      Re-point the symlink
      `~/.vscode/extensions/local.typed-symbolic-code-0.1.0` at the new
      folder (outside the repo, so ask first), reload the VS Code window,
      and check that highlighting, folding and diagnostics still work.
      Run `node test/whitespace.test.js` and `node test/lints.test.js`
      from `tools/vscode-tsc/`.
- [x] `README.md`: what TSC is (from the spec's opening lines), a layout
      table (`typed_symbolic_code.tsc`, `docs/`, `tools/vscode-tsc/`, and
      after repo-spec-ids `spec/` and `examples/`), how to read the spec
      (start at section 0), and how to install the extension (symlink into
      `~/.vscode/extensions/`) and run its tests.
- [x] `AGENTS.md`, modelled on the template's. Rules:
  - Start with `docs/area-map.md` to find what a change touches. Keep it
    and the area index in `docs/README.md` current in the same commit.
  - One logical change per commit, `git add <paths>` only, prefixed with
    the area name (`traits: ...`, `vscode-tsc: ...`, `repo: ...`). The
    body says why, and how it was checked.
  - Keep the extension in sync: a spec change that adds, renames or removes
    keywords, special forms, built-ins, types, doc entry words or lints
    updates `tools/vscode-tsc/build-grammar.js` (and reruns it) in the same
    commit.
  - After touching the extension, run its tests and reload the window.
  - Spec writing conventions (headers, example annotations, `why:` and
    `why?:`, `hypothetical:`) are in spec section 0: link to them, don't
    restate them.
  - Open questions: small ones go in the spec's open questions; multi-step
    design work gets a todo.
  - Todos section as in the template: a bare todo path means finish it if
    it is fully decided, otherwise run `/resolve` on it (a local command).
  - Commit once a change works, without waiting to be asked. Don't push
    unless asked.
- [x] `CLAUDE.md` containing `@AGENTS.md`.
- [x] `docs/README.md`: what `docs/` holds, links to `area-map.md`,
      `TODO.md`, `todo/README.md` and `audits/`, and the area index: area |
      where it is in the spec (section numbers for now; spec files after
      repo-spec-ids) | main path.
- [x] `docs/area-map.md`, modelled on the template's `feature-map.md`:
      every repo path by area (spec sections, extension files, docs), with
      the extension files that depend on each area.
- [x] `docs/TODO.md`: the template's index table (todo | added | progress |
      file), with rows for this todo and repo-spec-ids.
- [x] `docs/todo/README.md`: the template's workflow (naming
      `<area>-<slug>.md`, adding, working, finishing as in Decisions), plus
      a "Design notes" section carrying the writing rules of
      `notes_schema.md` 1.2–1.10 (references, writing, decisions table,
      reasoning bullets, open questions, constraints, notes), with the `§`
      rules replaced by heading references (see Decisions).
- [x] `docs/todo/_template.md`: header block (Area, Added, Progress), then
      Decisions, Steps, Files, the optional design parts from
      `notes_schema.md` under unnumbered headings (`## The model`,
      `## Reasoning`, `## Spec changes`), `## Open questions` (always
      there; `None.` if empty), the optional `## Constraints`, then Notes.
      No contents list. Delete `docs/notes_schema.md`.
- [x] Move the existing notes: `docs/macro_tokens.md` becomes
      `docs/todo/macros-macro-tokens.md` with a TODO.md row (it has open
      questions); rewrite its 33 `§` references as heading references and
      drop its `§` legend and contents list.
      `docs/interpreter_prerequisites.md` becomes
      `docs/audits/interpreter-prerequisites.md` with only its §2, under
      plain headings; its opening says the runtime decisions are settled
      in the spec, reasoning in the `why:` lines. Fix links to both.
- [x] Reformat this file and repo-spec-ids to the final template if it
      differs from what they use now.

## Files

- `.gitignore`, `.DS_Store`
- `vscode-tsc/` → `tools/vscode-tsc/`
- `README.md`, `AGENTS.md`, `CLAUDE.md` (new)
- `docs/README.md`, `docs/area-map.md`, `docs/TODO.md`,
  `docs/todo/README.md`, `docs/todo/_template.md` (new)
- `docs/notes_schema.md` (deleted)
- `docs/macro_tokens.md` → `docs/todo/macros-macro-tokens.md`
- `docs/interpreter_prerequisites.md` →
  `docs/audits/interpreter-prerequisites.md`

## Open questions

None.

## Notes

- 2026-12-04, plan: modelled on the modpack template
  (`~/Documents/curseforge/minecraft/Instances/modpack-template`). Chose to
  do this before repo-spec-ids: it is small, sets up the todo system and
  area names the spec split uses, and moves the extension before that plan
  edits it.
- 2026-12-04, design-part references: considered keeping `§` numbering,
  headings only, and deferring to repo-spec-ids. Chose headings only: a
  stale `§` number silently names another section, the problem
  repo-spec-ids fixes in the spec.
- 2026-12-04, finishing a todo: considered moving reasoning into the spec
  and deleting the todo, archiving finished todos in `docs/audits/`, and
  deleting by default with an opt-in archive. Chose the first: it is what
  the repo already does (`pair.md`, `arrays.md`), and archived notes go
  stale as the spec changes.
