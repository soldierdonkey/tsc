# repo-spec-ids

Replace the spec's numbered references with named ids, drop rule
numbering, and split `typed_symbolic_code.tsc` into one `.tscd` file per
area plus real `.tsc` example programs. Today a renumbering silently
re-points every reference to it: a stale number still names *some* rule. A
stale name names nothing, so the extension can report it. Builds on the
area names in the [area index](../README.md#area-index) and the extension
at `tools/vscode-tsc/`.

- **Area:** `repo`
- **Added:** 2026-12-04
- **Progress:** 11/12 (keep in sync with the row in [../TODO.md](../TODO.md))

## Size

Counted on 2026-12-04 in `typed_symbolic_code.tsc` (7259 lines):

| What | Count |
|------|-------|
| Headers (`;;;;`, `;;;`, `;;`) | 177 |
| Numbered rules | 759 |
| Lettered sub-items (`a.`) | 24, 1 of them cited |
| Example rule tags `[x.y.z]` | 1251, citing ~580 distinct rules |
| Numeric references in prose | ~1750, ~520 distinct targets |
| `rule N` references (within an entry) | 77 |
| `section N` references | 10 |
| `hypothetical:` comments | 13 |
| Numeric references outside the spec | ~230 (`docs/*.md`, extension code, tests, README, `package.json`) |

## Decisions

Settled on 2026-12-04. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| Id scope | Flat: one namespace across all spec files. An id does not encode where its rule sits, so a rule can move between entries or files without any reference changing. |
| Id spelling | snake_case, like lint names (`long_identifier`), so diagnostics can cite ids directly. Unique across the spec. |
| Sigil | `#`. It appears nowhere in the spec today. |
| Definition | A header: `;;; option and result #option_result`. A rule: `; - #outcome_category The first word after ...`: the id comes first on the rule's line. |
| References | `(#id)` or `(#a, #b)` in prose, only in parentheses, never inside a sentence; `[#id]` or `[#a, #b]` as example tags, `` `#<id>` `` in markdown. `rule N`, `section N` and `x.y.z` all become `#<id>`. |
| Which get ids | Every header. A rule only when something cites it. Uncited rules are plain bullets. Add an id when the first reference is written. |
| Rule numbering | Dropped. Rules are `; - ` bullets, continued with `;   `. Lettered sub-items become nested `;   - ` bullets. Header numbers are dropped too. |
| File types | `.tscd`: spec documents (prose, grammar notation, example fragments, outcomes, ids). Not valid programs. `.tsc`: real programs only. |
| Spec files | `spec/<area>.tscd`, one per area in the [area index](../README.md#area-index): `conventions`, `lexical`, `grammar`, `types`, `declarations`, `doc-comments`, `lints`, `expressions`, `patterns`, `generics`, `traits`, `value-parameters`, `builtins`, `canonical-text`, `programs`. Kebab-case like the area names; `.tscd` files are not modules, so 9.3.4 does not apply. Reading order is the row order of the area index in `docs/README.md`. Each file opens with a `;;;;` header. `macros` has no spec file until macro rules exist. |
| Example programs | Section 10 becomes `examples/<name>/src/main.tsc`, `<name>` snake_case (`examples/fizzbuzz/src/main.tsc`). One project folder each, since each defines main and is the entry module of its project (9.3.5); `src/` mirrors the spec's own examples and leaves room for a manifest once 11.8.7 is decided. Examples keep citing rules as `[#id]` tags in comments. |
| Retired ids | None kept. A deleted id is free to reuse; `check-refs.js` already forces every reference to it to go. |
| Open questions | Section 11 is distributed: each spec file ends with a `;;; open questions #open_<area>` entry holding the items for its area. Items that are really multi-step design work become todos. 11.8.4 (macros) goes to `docs/todo/macros-macro-tokens.md`. |
| Hypothetical list | 11.9 is dropped. Each `hypothetical:` comment already states its assumption. The extension lists them by search. |
| `.tscd` language | Its own VS Code language id `tscd`. `build-grammar.js` writes `syntaxes/tsc.tmLanguage.json` (`source.tsc`) and `syntaxes/tscd.tmLanguage.json` (`source.tscd`) from one source, grammar notation in the `tscd` one only. Both ids share `language-configuration.json` and `configurationDefaults`; every provider registers for `["tsc", "tscd"]`; spec-only checks test `doc.languageId === "tscd"`. |
| Tooling | New `tools/vscode-tsc/refs.js` (no VS Code dependency, with tests), a CLI `tools/vscode-tsc/check-refs.js` that also checks `examples/**/*.tsc` and `docs/**/*.md`, and VS Code features: diagnostics for unknown and duplicate ids, go to definition, hover with the rule text, find references, rename, and workspace symbols (jump to `#<id>`). |
| Migration | Scripted, one-off, not committed. Refs and the split are separate commits, so `git log --follow` and blame survive the split. |

## Steps

- [x] **Extension, both forms.** In `tools/vscode-tsc/`: register `.tscd`
      as language `tscd` (`package.json` languages, grammars,
      `configurationDefaults`, `activationEvents`, `when` clauses), make
      `build-grammar.js` write both grammar files, and register every
      provider for both ids. Teach `build-grammar.js` headers without
      numbers and with a trailing `#<id>`, rule bullets with an id, and
      `(#id)` and `[#id]` references, while still accepting the numeric
      forms. Make
      the rule-tag regex in `whitespace.js` (line 23) accept `[#id]`. Add
      `refs.js` + `test/refs.test.js` and the VS Code providers. Commit
      `vscode-tsc: ...`.
- [x] **Inventory.** A script lists every cited target with its kind
      (header, rule, lettered item, `rule N`, `section N`), resolving
      `rule N` against its entry and `section N` against the section
      header. Output: `docs/todo/repo-spec-ids.map.md`, one row per target:
      number | proposed id | first line of the rule.
- [x] **Name.** Draft ids from the header titles and rule text, then refine
      them one area at a time. Short, unique, and named for what the rule
      says (`outcome_category`, not `examples_rule_6`). You review each
      area's rows.
- [x] **Rewrite section 0.** New text for 0.1 (headers, ids, bullets, how
      to cite), 0.3.3 (tags are `[#id]`) and the opening comment (no
      section numbers). Fold in the reference forms from the Decisions
      above, with `why:` lines carrying the reasoning in Notes (flat ids,
      no rule numbers).
- [x] **Rewrite the spec in place.** A script, run on
      `typed_symbolic_code.tsc` only: add ids to headers and cited rules,
      turn rules into bullets and lettered items into nested bullets, drop
      header numbers, and replace every reference using the map. Check:
      reference counts by kind are the same before and after, the ref
      check reports nothing, and a grep for `\b\d+\.\d+(\.\d+)*\b` finds
      only number literals (go through the hits by hand). Commit
      `repo: name the spec's rules instead of numbering them`.
- [x] **Rewrite everything else.** The same map applied to `docs/**/*.md`,
      the extension's comments, messages (`whitespace.js`, `lints.js`),
      tests, README and `package.json` descriptions. Run the extension
      tests. Commit with the spec rewrite if the tests need both at once,
      otherwise separately.
- [x] **Split.** `git mv typed_symbolic_code.tsc` into the first spec file,
      then move each section out by cutting whole entries, with no edits
      to their text. Section 10 goes to `examples/`. Check that the spec
      files and examples, concatenated in reading order, hold every
      original line. Commit `repo: split the spec into one file per area`.
- [x] **Open questions.** Move each item of section 11 into the
      `;;; open questions` entry of the spec file it concerns, or into a
      todo (11.8.4 into `docs/todo/macros-macro-tokens.md`). Drop 11.9
      after checking all 13 `hypothetical:` comments state their
      assumption. Keep `(todo)` and `(old todo)`.
- [x] **Examples as programs.** Check that each
      `examples/<name>/src/main.tsc` reads as a complete program (doc comments, one main). Remove the
      spec-only notation if any is left; keep the `[#id]` tags.
- [x] **Extension, ids only.** Remove the numeric header and reference
      forms. Grammar notation (`<Value T>`, set `NOTATION_IN_TSC` in
      `build-grammar.js` to false) and the spec-only skips of
      `whitespace.js` and `lints.js` apply in `.tscd` only. Update the
      extension README. Run the tests and `check-refs.js`. Commit
      `vscode-tsc: ...`.
- [x] **Docs.** Update `README.md`, the area index in `docs/README.md`
      and `docs/area-map.md` (area → spec file), AGENTS.md (run
      `check-refs.js` after touching the spec; how to add an id), and the
      reference rule in `docs/todo/README.md` (cite the spec by
      `` `#<id>` ``).
- [ ] Delete `docs/todo/repo-spec-ids.map.md` with this todo.

## Files

- `typed_symbolic_code.tsc` → `spec/*.tscd`, `examples/*/src/main.tsc`
- `tools/vscode-tsc/package.json`, `build-grammar.js`,
  `syntaxes/tsc.tmLanguage.json`, `extension.js`, `whitespace.js`,
  `lints.js`, `README.md`
- `tools/vscode-tsc/refs.js`, `check-refs.js`, `test/refs.test.js`,
  `syntaxes/tscd.tmLanguage.json` (new)
- `tools/vscode-tsc/test/whitespace.test.js`, `test/lints.test.js`
- `docs/**/*.md`, `README.md`, `AGENTS.md`
- `docs/todo/repo-spec-ids.map.md` (temporary)

## Open questions

None.

## Notes

- 2026-12-04, id scope: considered flat ids and hierarchical ones
  (`#doc_examples.category`). Chose flat: a rule can move without any
  reference changing.
- 2026-12-04, rule numbers: considered keeping local numbers next to the
  ids. Chose to drop them: nothing can cite them, and every insertion would
  still renumber and make noisy diffs.
- 2026-12-04, extension location: `tools/vscode-tsc/` (moved in
  repo-workflow-docs).
- 2026-12-04, `.tscd` language: considered its own id with two generated
  grammars, one `tsc` language with extension checks, and a `tscd`
  grammar that includes `source.tsc`. Chose its own id with two generated
  grammars: the two file types must highlight and check differently, and
  `build-grammar.js` already generates the grammar.
- 2026-12-04, notation in `.tsc`: the `tsc` grammar keeps grammar notation
  until the split (`NOTATION_IN_TSC` in `build-grammar.js`), since the spec
  is still a `.tsc` file until then. Placeholder ids in markdown are
  written `#<id>`, which the ref check does not read as a citation.
- 2026-12-04, inventory: 177 headers and 672 cited rules get ids. No
  lettered item is cited. Ranges such as `4.6.3 to 4.6.5` cite every entry
  between their ends; the rewrite lists those ids. 15 float values in
  comments that look like numbers of the spec (`returns: 2.5`) are not
  citations. About 30 citations sit inside a sentence (`so 7.5.7.1 rejects
  it`) and need rewording into parentheses.
- 2026-12-04, section 0: rewritten in its final form ahead of the rest:
  bullets, ids on its headers and cited rules, no numbers. Its examples
  cite only its own ids, so `check-refs.js` stays clean. Its citations of
  other sections are still numbers, which step 5 converts with the rest.
  Step 5 must skip section 0's already-converted lines, and must map the
  three numeric citations of section 0 elsewhere in the spec (0.3.1,
  0.3.5, 0.3.7) through the map: a fresh inventory no longer sees section
  0's numbers. The rewrite added 24 lines, so line-keyed lists from the
  inventory (the excluded float values) shift by 24.
- 2026-12-04, spec rewrite: scripted from the inventory's citation spans
  and the map, then 114 hand rewordings that move a citation out of its
  sentence into parentheses ("by #maximal_munch" became "by maximal munch
  (#maximal_munch)"). There were more than the ~30 estimated, since bare
  `rule N`, `section N` and example context lines ("with Couple from
  7.2") count too. The rewording found citations the inventory missed:
  single-number sections (`patterns (6)`), "the warning of 8", "Because of
  3", "A rule in 7", "Rules 1 to 5", a range split over two lines, and
  "item N" between the questions of 11.7. 11.7.1 got an id for it
  (`#open_structural_equality`). Prose that grew past 76 columns was
  rewrapped from its first long line to the next sentence break, which
  keeps the one-sentence-per-line breaks. Checks: the same 1348 tags; ids
  cited 2790 times before and 2810 after, every difference one of the
  recovered citations or one of 3 repeats merged by a rewording; 850
  definitions and no ref issues; the dotted numbers left in comments are
  all float values; whitespace.js and lints.js report nothing on the spec,
  as before.
- 2026-12-04, rewrite outside the spec: 280 numbers became ids, `` `#<id>` ``
  in markdown and `#<id>` in code. In markdown a citation may stay inside a
  sentence, as the todo README's reference rule allows. Ranges, `rule N`,
  `section N` and single-digit section numbers were edited by hand. Kept
  numeric until step 10: the examples of numeric tags and references in
  `build-grammar.js`, `whitespace.js` and the extension README, and the
  `refs.test.js` case that a numbered header defines nothing. One stale
  citation turned up: `build-grammar.js` cited 6.7 for pins, which are
  6.8. Markdown paragraphs that grew past 76 columns were rewrapped,
  keeping links and code spans whole.
- 2026-12-04, split: the spec became 15 files in `spec/` and the 5
  example programs `examples/<name>/src/main.tsc`, with
  `typed_symbolic_code.tsc` moved by `git mv` to `spec/conventions.tscd`.
  Section 11 went whole to `spec/open-questions.tscd` until the open
  questions step distributes it. Five areas were an entry inside another
  section (`#doc_comments`, `#lint_commands`, `#traits`,
  `#value_parameters`, `#canonical_text`). To open their files with a
  section, each was lifted one level: `;;;` to `;;;;` and `;;` to `;;;`,
  so they kept their ids and no new id was needed. Section 10's header and
  intro became `examples/README.md`, so its id (example_programs) is gone
  and its 4 citations now name `examples/`. `spec/conventions.tscd` still opens
  with the old file comment ("TYPED SYMBOLIC CODE"), above its section.
  Checks: the non-blank lines of the new files, with the lifted headers
  taken back down one level, are the original's, each once, less the 3
  lines of section 10's header; whitespace.js and lints.js report nothing
  on any of them; `check-refs.js` reports nothing. Paths in the README,
  AGENTS.md, the area index, the area map, the extension README and
  comments, the audit and the macros todo were updated with the move; the
  docs step keeps the rest of its work.
- 2026-12-04, after the split, these lines say "this file" and mean the
  whole spec, which is no longer one file: `#comment_levels`'s example
  (`lexical.tscd`, still true per file), the intro of `#lints`
  ("Each warning in this file belongs to exactly one lint"), a rule of
  `#lints` ("this file breaks no program"), the opening comment of
  `#builtin_functions_and_forms` ("each entry of this section"),
  `#value_text` ("Examples in this file have no paths"), `#main` ("Most
  examples in this file leave main out"), and the intro and
  `#open_error_categories` of the open questions. They were left as they
  were, so the split moved text without editing it, then reworded to "the
  spec" in a commit of their own. `#lints`'s why: line on renumbering now
  says rewording or moving a rule breaks no program. The entry of
  `#builtin_functions_and_forms` kept "this section": it is still true.
- 2026-12-04, open questions: each spec file now ends with
  `;;; open questions #open_<area>`, and `spec/open-questions.tscd` is
  gone. Items went to the file that defines the rules they ask about, so
  some left the section they sat in: `#open_error_categories` to
  doc-comments, `#open_long_identifier` and `#open_linting` to lints,
  `#open_empty_struct` to declarations, `#open_bits_types` and
  `#open_to_string_text` to builtins, `#open_indirection_rule` to types,
  and the items of "generics and built-ins" to generics, traits and
  builtins. Five files have nothing open. `#open_questions` became an
  entry of conventions saying where open questions go, since the docs cite
  it, and the opening comment of `spec/conventions.tscd` says so too.
  `#open_macros` stays in programs as a pointer to
  `docs/todo/macros-macro-tokens.md`: the spec cites it in three places.
  Its two open questions were already in that todo, which gained the
  reason the spec gave for one of them. The 11 `hypothetical:` comments
  each state their assumption (the 13 counted earlier included the rule
  of `#example_annotations` that defines the mark, and the list's own
  intro), so the hypothetical list (open_hypothetical_examples) was
  dropped and `#example_annotations` says the comment states it. Checks: every line of the old file is in a
  spec file, except the group headers, the intro, the macros details now
  in the todo and the hypothetical list; whitespace.js, lints.js and
  `check-refs.js` report nothing. The step before also found that the id
  rewrite had turned the float 2.5 in `#open_float_from_integer` into
  `#syntactic_categories`; that was fixed in a commit of its own.
- 2026-12-04, examples as programs: each example opened with a spec
  header (`;;; fizzbuzz #fizzbuzz`), which defined an id nothing cites and
  left the module with no module doc, a missing_doc warning
  (`#missing_module_doc`). Each now opens with a `;::` module doc instead,
  so its five ids are gone. Outcome comments on code outside the doc
  examples (`; prints: 12`, `; inc_then_double : [u32 -> u32]`, and
  fizzbuzz's output listed with commas) are the spec's looser notation
  (`#example_outcomes`); in a program they are never checked, and each
  main's doc example already states, and checks, the whole output. They
  were dropped, keeping the explanations and the `[#id]` tags, and the
  three tags left with no words got a short one. Checked by hand against
  `#doc_needs`, `#function_docs`, `#doc_examples` and `#module_docs`:
  every declaration has a complete doc, every function an example, and
  each program one main. whitespace.js, lints.js and `check-refs.js`
  report nothing.
- 2026-12-04, extension, ids only: the grammars lost the header number,
  the numbered and lettered rule items, numeric rule tags and numeric
  references; whitespace.js's rule tags and the quick-fix titles of
  extension.js accept only `#<id>`. `NOTATION_IN_TSC` is false, so grammar
  notation is highlighted in `.tscd` only. The spec-only skips (grammar
  notation, worked breakdowns, examples that state their warning or error)
  became an option, `checkWhitespace(text, { spec })`, `fixAll` and
  `checkLints` alike, which the extension sets for language `tscd`: a
  `.tsc` program is checked on every line. Tests check each skip both ways.
  Checks: the extension tests pass; whitespace.js and lints.js report
  nothing on the spec files (as spec) or the example programs (as
  programs); `check-refs.js` reports nothing.
- 2026-12-04, docs: most paths had moved with the split, and the area
  index already gave each area its spec file. This step added the ids rule
  to AGENTS.md (cite by id, give a rule an id where it is defined, rename
  with Rename Symbol or `rename-ids.js`, run `check-refs.js`), the refs
  test and `check-refs.js` to the README, the citation rule of the todo
  README (`` `#<id>` `` in place of section numbers, also in the Spec
  changes part and the template), and noted in the area map that the
  spec-only skips apply in `.tscd` only.
